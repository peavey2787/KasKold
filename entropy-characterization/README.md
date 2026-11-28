# Entropy characterization (E-12)

This folder holds the evidence for KasKold's two mandatory physical entropy
sources: the camera's sensor noise and the ESP32-S3 WDEV hardware RNG. It has
the raw captures from a real CoreS3, their NIST SP 800-90B assessments and the
device runs that produced them. Everything here can be checked again from the
committed files.

## Result

Measured on one M5Stack CoreS3, indoors, on 2026-11-27.

| Source | Dataset | Min-entropy, bits per 8-bit sample |
| --- | --- | --- |
| Camera | Temporal deltas, row order (`e12-delta`) | 0.0839 |
| Camera | Temporal deltas, the next 1 000 000 samples (`e12-delta-replica`) | 0.1243 |
| Camera | Temporal deltas, column order (`e12-delta-columns`) | 0.1396 |
| Camera | Raw frames (`e12-raw`) | **0.0458** |
| Camera | Restart test, 1 000 power-on windows (`e12-restart`) | 0.0839, validation passed |
| WDEV | Back-to-back reads (`wdev-spacing-0`) | 6.638 |
| WDEV | 16 spin-loop iterations between reads (`wdev-spacing-16`) | 7.229 |
| WDEV | 160 iterations, as in production (`wdev-spacing-160`) | 7.205 |
| WDEV | 1024 iterations (`wdev-spacing-1024`) | 7.056 |

All values are the tool's final non-IID estimate, `hAssessed`. For the restart
test the value is min(H_r, H_c, H_I).

**What this supports:** production hashes each full 320×240 camera frame with
SHA-256 and folds the digest into a 256-bit pool. The lowest camera estimate,
0.0458 bits per sample, gives about 3 519 bits per frame and about 24 637 bits
over the 537 600 delta samples of one accepted 8-frame health window. A single
frame is far above the 256 + 64 bits that SP 800-90B Section 3.1.5 asks of the
input to a vetted conditioning function before its 256-bit output counts as
full entropy. The camera alone therefore covers the 256-bit seed, with a large
margin, under the conditions measured. WDEV adds an independent source at about
7.2 bits per byte.

**What it does not claim:**

- It is not a certification. It is the NIST reference tool run on one device in
  one setting.
- The scene was not controlled. A brighter, darker or moving scene can change
  the figures.
- The estimates assume the noise behaves the same over time. The restart test
  is the check SP 800-90B provides for that assumption, and it passed.

## How it was produced

1. `qa/checks/firmware/run_entropy_capture.py` builds a development image with
   the `e12-capture` or `wdev-capture` feature, flashes it over USB and records
   the serial console. It never touches eFuses or production security state.
2. The diagnostic image runs the production camera path unchanged and streams
   every frame of the window that production would accept as integrity-framed
   records (`KSTREAM`): byte count and SHA-256 on every record. Windows that fail
   the health test are not used for a seed in production, so they are not
   assessed. The first 8 healthy sessions stream whole frames; the next 1 050
   stream the first 1 000 bytes of each frame, for the restart test.
3. `qa/checks/firmware/entropy/kstream.py` accepts only records whose size and
   digest verify. The USB console can lose bytes when the host is busy, so a
   damaged record is dropped whole and listed. A capture that loses more than 1%
   of its records is refused. Both captures here lost none.
4. `qa/checks/firmware/run_entropy_assessment.py` derives the datasets
   (`qa/checks/firmware/entropy/datasets.py`) and runs the NIST SP 800-90B
   EntropyAssessment tool, release v1.1.8, built from the pinned commit in
   [`nist/Dockerfile`](nist/Dockerfile), in a container with no network.

`make release-readiness` re-derives every dataset from the committed capture,
checks its SHA-256 against the summary and the tool pin, and fails if the
camera's most conservative estimate over one window is below 256 bits
(`qa/checks/release/readiness/entropy_characterization.py`).

## Layout

| Path | Contents |
| --- | --- |
| `data/<source>-<time>/` | `records.bin.gz` holds the verified records and `manifest.json` their labels, offsets and per-session health reports, plus the capture condition, firmware ELF digest and UART log digest. |
| `results/<capture>/` | `summary.json` with each dataset's digest and estimate, and the tool's own JSON report and full console output for every dataset. |
| `runs/<time>/` | The HIL report of each device run, its `SHA256SUMS` and the compressed UART log. Run `gunzip -k uart.log.gz && sha256sum -c SHA256SUMS` to check it. |
| `nist/Dockerfile` | The commit-pinned build of the NIST tool. |

## Runs

| Run | Source | Outcome |
| --- | --- | --- |
| `runs/20261127T183955Z` | Camera | Not assessed. For its first 571 sessions every frame was identical to the one before it (`live=0`, `stale_run=7`), so every health window failed and production would have refused to create a seed. The camera then recovered. This run used the earlier firmware and parser, which streamed unhealthy windows and stopped at the first damaged serial line. |
| `runs/20261127T194610Z` | Camera | Passed: 1 058 sessions, all healthy, 8 464 records, none dropped. Assessed as `data/e12-20261127T201452Z`. |
| `runs/20261127T201511Z` | WDEV | Passed: 4 records of 1 000 000 samples each, none dropped. Assessed as `data/wdev-20261127T201952Z`. |

## Reproduce

With a CoreS3 on USB and Docker running:

```bash
python qa/checks/firmware/run_entropy_capture.py --source e12 --port COM3 --timeout 9000 --condition "<where and how the device sat>"
python qa/checks/firmware/run_entropy_capture.py --source wdev --port COM3 --condition "<where and how the device sat>"
python qa/checks/firmware/run_entropy_assessment.py entropy-characterization/data/<capture> ...
```

Avoid heavy work on the host during a capture, or serial records will be lost.
