#!/usr/bin/env python3
"""E-12/WDEV capture streams verify every record, derive exact SP 800-90B datasets, and read the tool's verdicts."""
from __future__ import annotations

import hashlib
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[4]
FIRMWARE_CHECKS = ROOT / "qa/checks/firmware"
if str(FIRMWARE_CHECKS) not in sys.path:
    sys.path.insert(0, str(FIRMWARE_CHECKS))

from entropy import datasets, kstream, nist  # noqa: E402
from entropy.kstream import Record  # noqa: E402


def framed(label: str, data: bytes) -> list[str]:
    return [
        f"KSTREAM BEGIN {label} {len(data)}",
        data[: len(data) // 2].hex(),
        data[len(data) // 2 :].hex(),
        f"KSTREAM END {label} {hashlib.sha256(data).hexdigest()}",
    ]


def healthy_records(count: int) -> list[str]:
    lines = []
    for index in range(count):
        lines += framed(f"e12 {index} 0", bytes([index % 256]) * 8)
    return lines


class KstreamTests(unittest.TestCase):
    def test_verified_records_meta_failures_and_done_are_collected(self) -> None:
        lines = [
            "boot noise",
            "KSTREAM META e12 session=3 healthy=true",
            *framed("e12 3 0", b"\x01\x02\x03"),
            "KSTREAM FAIL e12 4 PSRAM allocation failed",
            "KSTREAM DONE e12",
        ]
        stream = kstream.parse(lines)
        self.assertEqual(stream.records, [Record(("e12", "3", "0"), b"\x01\x02\x03")])
        self.assertEqual(stream.meta, [{"source": "e12", "session": "3", "healthy": "true"}])
        self.assertEqual(stream.failures, ["e12 4 PSRAM allocation failed"])
        self.assertEqual(stream.done, {"e12"})
        self.assertEqual(stream.dropped, [])

    def test_a_truncated_record_is_abandoned_whole_and_listed(self) -> None:
        truncated = ["KSTREAM BEGIN e12 0 1 8", "0303", "0303   Camera entropy auto-retry 2/3"]
        lines = truncated + ["KSTREAM META e12 session=1 healthy=true"] + healthy_records(200)
        stream = kstream.parse(lines)
        self.assertEqual(len(stream.records), 200)
        self.assertNotIn(("e12", "0", "1"), [record.label for record in stream.records])
        self.assertEqual(stream.dropped, ["line 5: e12 0 1: interrupted by KSTREAM META"])
        self.assertEqual(len(stream.meta), 1)

    def test_size_digest_and_label_faults_drop_the_record(self) -> None:
        data = b"\xaa\xbb"
        cases = {
            "2 bytes, expected 3": ["KSTREAM BEGIN e12 0 0 3", data.hex(), f"KSTREAM END e12 0 0 {hashlib.sha256(data).hexdigest()}"],
            "SHA-256 mismatch": ["KSTREAM BEGIN e12 0 0 2", data.hex(), "KSTREAM END e12 0 0 " + "0" * 64],
            "closed by END e12 0 9": ["KSTREAM BEGIN e12 0 0 2", data.hex(), f"KSTREAM END e12 0 9 {hashlib.sha256(data).hexdigest()}"],
        }
        for reason, lines in cases.items():
            with self.subTest(reason=reason):
                stream = kstream.parse(lines + healthy_records(100))
                self.assertEqual(stream.dropped, [f"line 3: e12 0 0: {reason}"])
                self.assertEqual(len(stream.records), 100)

    def test_orphan_end_malformed_control_and_unterminated_tail_are_listed(self) -> None:
        lines = healthy_records(400) + [
            "KSTREAM END e12 9 9 " + "0" * 64,
            "KSTREAM BEGIN e12 nonsize",
            "KSTREAM META e12 broken",
            "KSTREAM BEGIN e12 5 5 4",
            "00",
        ]
        stream = kstream.parse(lines)
        self.assertEqual(
            stream.dropped,
            [
                "line 1601: END e12 9 9 without BEGIN",
                "line 1602: malformed BEGIN 'e12 nonsize'",
                "line 1603: malformed META line",
                "line 1605: e12 5 5: log ended inside the record",
            ],
        )

    def test_losing_more_than_one_percent_of_records_rejects_the_stream(self) -> None:
        lines = ["KSTREAM BEGIN e12 0 0 1", "zz", "KSTREAM END e12 0 0 " + "0" * 64] + healthy_records(99)
        with self.assertRaisesRegex(kstream.StreamError, "1 dropped against 99 verified records"):
            kstream.parse(lines)
        self.assertEqual(len(kstream.parse(lines + healthy_records(1)).records), 100)


def frame(session: int, tag: int, data: bytes) -> Record:
    return Record(("e12", str(session), str(tag)), data)


class DatasetTests(unittest.TestCase):
    def test_only_sessions_reported_healthy_may_stream_frames(self) -> None:
        meta = [
            {"source": "e12", "full_sessions": "8"},
            {"source": "e12", "session": "0", "healthy": "false"},
            {"source": "e12", "session": "1", "healthy": "true"},
            {"source": "wdev", "session": "2", "healthy": "true"},
        ]
        healthy = datasets.healthy_sessions(meta)
        self.assertEqual(healthy, {1})
        self.assertEqual(len(datasets.camera_frames([frame(1, 0, b"x")], healthy)), 1)
        with self.assertRaisesRegex(datasets.DatasetError, "session 0 streamed frames"):
            datasets.camera_frames([frame(0, 0, b"x")], healthy)
        with self.assertRaisesRegex(datasets.DatasetError, "not an E-12 camera record"):
            datasets.camera_frames([Record(("wdev", "0", "1"), b"x")], healthy)

    def test_deltas_pair_only_consecutive_frames_of_one_window(self) -> None:
        frames = [
            datasets.Frame(0, 8, b"\x01"), datasets.Frame(0, 9, b"\x03"),
            datasets.Frame(0, 15, b"\x05"), datasets.Frame(0, 16, b"\x07"),
            datasets.Frame(1, 17, b"\x09"),
        ]
        pairs = [(a.tag, b.tag) for a, b in datasets.window_pairs(frames)]
        self.assertEqual(pairs, [(8, 9)])
        self.assertEqual(datasets.delta(b"\x05\x00", b"\x03\x01"), b"\xfe\x01")
        with self.assertRaises(datasets.DatasetError):
            datasets.delta(b"\x00", b"\x00\x00")

    def test_columns_transpose_a_full_frame(self) -> None:
        width, height = datasets.FRAME_WIDTH, datasets.FRAME_HEIGHT
        image = bytes((row * 7 + column) % 256 for row in range(height) for column in range(width))
        columns = datasets.transpose(image)
        self.assertEqual(columns[:3], bytes([image[0], image[width], image[2 * width]]))
        self.assertEqual(columns[height], image[1])

    def test_restart_rows_come_from_the_first_pair_of_each_accepted_window(self) -> None:
        columns = datasets.RESTART_COLUMNS
        frames = []
        for session in range(datasets.RESTART_ROWS + 1):
            start = 8 * (session % 3)
            frames += [
                datasets.Frame(session, start, bytes([session % 256]) * columns),
                datasets.Frame(session, start + 1, bytes([(session + 1) % 256]) * columns),
                datasets.Frame(session, start + 2, bytes([0]) * columns),
            ]
        matrix = datasets.restart_matrix(frames)
        self.assertEqual(len(matrix), datasets.RESTART_ROWS * columns)
        self.assertEqual(set(matrix), {1})
        with self.assertRaisesRegex(datasets.DatasetError, "999 usable sessions"):
            datasets.restart_matrix(frames[: 3 * 999])

    def test_sequential_camera_datasets_need_enough_deltas(self) -> None:
        size = datasets.FRAME_WIDTH * datasets.FRAME_HEIGHT
        frames = [datasets.Frame(0, tag, bytes([tag]) * size) for tag in range(8)]
        with self.assertRaisesRegex(datasets.DatasetError, "e12-delta: capture holds"):
            datasets.camera_datasets(frames)

    def test_wdev_datasets_are_named_by_spacing_and_sized_exactly(self) -> None:
        records = [Record(("wdev", "2", "40"), b"\x07" * (datasets.SAMPLES + 5))]
        self.assertEqual(datasets.wdev_datasets(records), {"wdev-spacing-40": b"\x07" * datasets.SAMPLES})
        with self.assertRaisesRegex(datasets.DatasetError, "wdev spacing 40: 3 samples"):
            datasets.wdev_datasets([Record(("wdev", "2", "40"), b"abc")])



def report(overall: dict[str, object], error_level: int = 0) -> dict[str, object]:
    return {"errorLevel": error_level, "testCases": [{"testCaseDesc": "MCV", "hAssessed": 9.0}, overall]}


class NistReportTests(unittest.TestCase):
    def test_non_iid_result_is_the_overall_assessed_entropy(self) -> None:
        overall = {"testCaseDesc": "Overall", "hAssessed": 0.25, "hOriginal": 0.3}
        self.assertEqual(nist.assessed_entropy(nist.Assessment("d", "", "", report(overall))), 0.25)

    def test_a_tool_error_or_missing_overall_is_refused(self) -> None:
        overall = {"testCaseDesc": "Overall", "hAssessed": 0.25}
        with self.assertRaisesRegex(RuntimeError, "did not finish cleanly"):
            nist.assessed_entropy(nist.Assessment("d", "", "", report(overall, error_level=-1)))
        with self.assertRaisesRegex(RuntimeError, "no Overall result"):
            nist.assessed_entropy(nist.Assessment("d", "", "", report({"testCaseDesc": "MCV"})))

    def test_restart_result_is_the_validated_minimum_only_when_validation_passed(self) -> None:
        overall = {"testCaseDesc": "Overall", "h_r": 0.4, "h_c": 0.3, "h_i": 0.2}
        passed = nist.Assessment("r", "", f"H_I: 0.2\n\n{nist.RESTART_PASSED}...\n", report(overall))
        self.assertEqual(nist.validated_entropy(passed), 0.2)
        with self.assertRaisesRegex(RuntimeError, "restart validation did not pass"):
            nist.validated_entropy(nist.Assessment("r", "", "Validation Test Failed...", report(overall)))
        with self.assertRaisesRegex(RuntimeError, "Overall result has no h_c"):
            no_h_c = {"testCaseDesc": "Overall", "h_r": 0.4, "h_i": 0.2}
            nist.validated_entropy(nist.Assessment("r", "", nist.RESTART_PASSED, report(no_h_c)))


if __name__ == "__main__":
    unittest.main()
