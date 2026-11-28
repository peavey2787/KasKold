#!/usr/bin/env python3
"""Build, flash, and record a raw entropy-source capture for SP 800-90B (E-12).

The diagnostic image streams integrity-framed records over the USB serial
console, so no SD card is needed. This runner only builds and flashes a
development image. It never burns eFuses or touches production security
state. Verified records are written under ``entropy-characterization/data``
together with the image and UART log digests that produced them.
"""

from __future__ import annotations

import argparse
from datetime import datetime, timezone
import gzip
import json
from pathlib import Path
import subprocess
import sys

CHECKS_DIR = Path(__file__).resolve().parent
if str(CHECKS_DIR) not in sys.path:
    sys.path.insert(0, str(CHECKS_DIR))

from run_hardware_tests import ROOT, build, flash_and_monitor, require_tool  # noqa: E402
from hil_evidence import HilEvidence, reportable_interruptions, sha256_file  # noqa: E402
from entropy.kstream import StreamError, parse  # noqa: E402

FEATURES = {"e12": "e12-capture", "wdev": "wdev-capture"}
DATA_ROOT = ROOT / "entropy-characterization" / "data"


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--board", default="m5stack", choices=("m5stack", "m5stack-lite"))
    parser.add_argument("--source", required=True, choices=tuple(FEATURES))
    parser.add_argument("--port", help="Serial port; omit for safe auto-selection when unambiguous")
    parser.add_argument("--timeout", type=int, default=5400, help="Monitor timeout in seconds")
    parser.add_argument("--condition", required=True, help="Physical capture condition, recorded verbatim")
    args = parser.parse_args()
    if args.timeout < 1:
        parser.error("--timeout must be positive")
    return args


def write_capture(uart_log: Path, source: str, condition: str, evidence: HilEvidence) -> Path:
    """Verify the UART stream and persist its records with their provenance."""
    with uart_log.open(encoding="utf-8", errors="replace") as lines:
        stream = parse(lines)
    if source not in stream.done:
        raise StreamError(f"stream has no KSTREAM DONE {source}")
    if stream.failures:
        raise StreamError(f"device reported capture failures: {stream.failures}")
    stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    directory = DATA_ROOT / f"{source}-{stamp}"
    directory.mkdir(parents=True, exist_ok=False)
    index, offset = [], 0
    with gzip.GzipFile(directory / "records.bin.gz", "wb", mtime=0) as packed:
        for record in stream.records:
            packed.write(record.data)
            index.append({"label": list(record.label), "offset": offset, "bytes": len(record.data)})
            offset += len(record.data)
    manifest = {
        "schema": "kaskold-entropy-capture-1",
        "source": source,
        "condition": condition,
        "captured_at": stamp,
        "firmware": evidence.firmware,
        "uart_log_sha256": sha256_file(uart_log),
        "uart_log_bytes": uart_log.stat().st_size,
        "meta": stream.meta,
        "dropped_records": stream.dropped,
        "records": index,
    }
    (directory / "manifest.json").write_text(json.dumps(manifest, indent=1) + "\n", encoding="utf-8")
    print(f"Verified {len(index)} records ({offset} bytes), dropped {len(stream.dropped)} -> {directory}", flush=True)
    return directory


def _capture(args: argparse.Namespace, evidence: HilEvidence) -> int:
    require_tool("cargo")
    require_tool("espflash")
    evidence.set_phase("firmware-build")
    image = build(args.board, FEATURES[args.source])
    evidence.bind_firmware(image)
    evidence.set_phase("flash-and-uart")
    with evidence.open_uart() as uart_log:
        code = flash_and_monitor(
            args.board,
            image,
            args.port,
            args.timeout,
            pass_marker=f"KSTREAM DONE {args.source}",
            fail_marker="KSTREAM FAIL",
            success_label=f"{args.source} entropy capture",
            status_interval=60,
            uart_log=uart_log,
        )
    if code != 0:
        return code
    evidence.set_phase("stream-verification")
    directory = write_capture(evidence.uart_log, args.source, args.condition, evidence)
    evidence.update_details(capture_directory=directory.relative_to(ROOT).as_posix())
    return 0


@reportable_interruptions()
def main() -> int:
    args = parse_args()
    evidence = HilEvidence(
        kind="entropy",
        board=args.board,
        port=args.port,
        timeout_seconds=args.timeout,
        profile=f"{args.board},{FEATURES[args.source]}",
        include_build_log=False,
    )
    code, error_text = 1, None
    try:
        code = _capture(args, evidence)
    except subprocess.CalledProcessError as error:
        code, error_text = error.returncode or 1, f"command failed: {error.cmd}"
    except (OSError, RuntimeError, StreamError) as error:
        error_text = str(error)
        print(f"ERROR: {error}", file=sys.stderr)
    except KeyboardInterrupt:
        code, error_text = 130, "entropy capture interrupted"
    finally:
        evidence.finalize(code, error=error_text)
    return code


if __name__ == "__main__":
    raise SystemExit(main())
