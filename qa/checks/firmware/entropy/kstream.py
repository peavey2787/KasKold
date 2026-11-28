"""Parse and verify KSTREAM measurement records from a device UART log.

The firmware frames every record as ``KSTREAM BEGIN <label> <bytes>``,
lowercase-hex data lines, then ``KSTREAM END <label> <sha256>``. A record is
accepted only when its labels agree and both its byte count and SHA-256
match.

The USB serial console drops output when the host falls behind, so a record
can arrive truncated or interleaved with later log lines. Such a record is
never repaired or partly used: it is abandoned whole and listed in
``Stream.dropped``. Transport loss is independent of the sample values, so
dropping whole records does not bias the accepted data. A stream that loses
more than ``MAX_DROPPED_PERCENT`` of its records is rejected.
"""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass, field
import hashlib

PREFIX = "KSTREAM "
MAX_DROPPED_PERCENT = 1


class StreamError(ValueError):
    """The UART log does not contain a usable, verified measurement stream."""


@dataclass(frozen=True)
class Record:
    label: tuple[str, ...]
    data: bytes


@dataclass
class Stream:
    records: list[Record] = field(default_factory=list)
    meta: list[dict[str, str]] = field(default_factory=list)
    failures: list[str] = field(default_factory=list)
    done: set[str] = field(default_factory=set)
    dropped: list[str] = field(default_factory=list)

    def drop(self, number: int, reason: str) -> None:
        self.dropped.append(f"line {number}: {reason}")


@dataclass
class _Open:
    label: tuple[str, ...]
    size: int
    chunks: list[bytes] = field(default_factory=list)
    fault: str | None = None

    @property
    def name(self) -> str:
        return " ".join(self.label)


def _meta(fields: list[str]) -> dict[str, str] | None:
    values = {"source": fields[0]} if fields else {}
    for item in fields[1:]:
        key, separator, value = item.partition("=")
        if not separator:
            return None
        values[key] = value
    return values


def _begin(stream: Stream, number: int, current: _Open | None, fields: list[str]) -> _Open | None:
    if current is not None:
        stream.drop(number, f"{current.name}: {current.fault or 'unterminated'}")
    if len(fields) < 2 or not fields[-1].isdigit():
        stream.drop(number, f"malformed BEGIN {' '.join(fields)!r}")
        return None
    return _Open(tuple(fields[:-1]), int(fields[-1]))


def _fault(current: _Open, label: tuple[str, ...], digest: str) -> str | None:
    """Why ``current`` cannot be accepted, or ``None`` when it verifies."""
    if current.fault is not None:
        return current.fault
    if label != current.label:
        return f"closed by END {' '.join(label)}"
    data = b"".join(current.chunks)
    if len(data) != current.size:
        return f"{len(data)} bytes, expected {current.size}"
    if hashlib.sha256(data).hexdigest() != digest:
        return "SHA-256 mismatch"
    return None


def _end(stream: Stream, number: int, current: _Open | None, fields: list[str]) -> None:
    label, digest = tuple(fields[:-1]), fields[-1] if fields else ""
    if current is None:
        stream.drop(number, f"END {' '.join(label)} without BEGIN")
        return
    fault = _fault(current, label, digest)
    if fault is None:
        stream.records.append(Record(current.label, b"".join(current.chunks)))
    else:
        stream.drop(number, f"{current.name}: {fault}")


def _data(current: _Open | None, line: str) -> None:
    if current is None or current.fault is not None:
        return
    try:
        current.chunks.append(bytes.fromhex(line))
    except ValueError:
        current.fault = "corrupt data line"


def _note(stream: Stream, number: int, kind: str, fields: list[str]) -> None:
    """Record a META, FAIL or DONE line."""
    meta = _meta(fields) if kind == "META" else None
    if meta is not None:
        stream.meta.append(meta)
    elif kind == "FAIL":
        stream.failures.append(" ".join(fields))
    elif kind == "DONE" and fields:
        stream.done.add(fields[0])
    else:
        stream.drop(number, f"malformed {kind or 'empty'} line")


def _control(stream: Stream, number: int, current: _Open | None, line: str) -> _Open | None:
    kind, *fields = line[len(PREFIX):].split() or [""]
    if kind == "BEGIN":
        return _begin(stream, number, current, fields)
    if kind == "END":
        _end(stream, number, current, fields)
        return None
    if current is not None:
        # A control line inside a record means record bytes were lost.
        current.fault = f"interrupted by KSTREAM {kind}"
    _note(stream, number, kind, fields)
    return current


def _check_losses(stream: Stream) -> None:
    if len(stream.dropped) * 100 > len(stream.records) * MAX_DROPPED_PERCENT:
        raise StreamError(
            f"{len(stream.dropped)} dropped against {len(stream.records)} verified records "
            f"exceeds {MAX_DROPPED_PERCENT}%: {stream.dropped[:5]}"
        )


def parse(lines: Iterable[str]) -> Stream:
    """Return every verified record; abandon damaged ones and bound the loss."""
    stream = Stream()
    current: _Open | None = None
    number = 0
    for number, raw in enumerate(lines, 1):
        line = raw.strip()
        if line.startswith(PREFIX):
            current = _control(stream, number, current, line)
        elif line:
            _data(current, line)
    if current is not None:
        stream.drop(number, f"{current.name}: log ended inside the record")
    _check_losses(stream)
    return stream
