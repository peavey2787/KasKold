# Entropy Sources and Credit Policy

KasKold mixes multiple independent and supplemental observations before BIP39 mnemonic creation. The mixer is designed so that adding an attacker-influenced supplemental input cannot subtract entropy supplied by a healthy trusted source. **Source count is not treated as an entropy estimate.**

## New mnemonic creation

| Input | Role | Requirement / credit policy |
|---|---|---|
| ESP32-S3 WDEV hardware RNG | Primary physical source | Mandatory. Continuous structural health checks must pass. Measured at 7.2 bits per byte at the production read spacing. |
| Camera temporal sensor noise | Physical source | Mandatory and liveness/health checked over complete descriptor-bounded captures. Partial/timed-out DVP buffers are rejected; seed creation may retry a fresh eight-capture health window up to three times, but the liveness thresholds are not relaxed. E-12 is measured: the most conservative NIST SP 800-90B estimate is 0.0458 bits per pixel sample, about 3 519 bits per hashed frame (see [Measured min-entropy](#measured-min-entropy-e-12)). |
| Board IMU gyroscope noise | Physical source | CoreS3 BMI270 is configured at boot and at least one complete healthy pre/post-camera window is mandatory for seed creation; CoreS3 Lite uses the shared CoreS3 hardware profile pending physical qualification. |
| SYSTIMER timing observations | Timing/context source | Mandatory usable/diverse observations bracket the checked WDEV sampling loop, preserving loop/interrupt timing variation. “SYSTIMER” and “timing jitter” are one measurement family, not two independent entropy sources. |
| Factory base MAC | Device binding only | Mixed as deterministic per-device context and assigned **zero entropy credit**. |
| `OPTIONAL_UNIQUE_ID` (128-bit eFuse field) | Device binding only | Restored from the original seed path and mixed with an explicit domain separator. It is public/deterministic identity context, receives **zero entropy credit**, and never satisfies a mandatory entropy gate. |
| User idle/touch timing | Supplemental context | Mixed when available; assigned zero guaranteed entropy credit. |
| SAR/ADC observation | Supplemental analog context | Mixed during final whitening; assigned zero guaranteed entropy credit. |
| Manual d6 rolls | User-supplied additive source | Optional during new-mnemonic onboarding (Always Start Fresh or Device-Bound) and mixed only **after** the mandatory hardware/camera/IMU/timing path passes. |
| Deliberate Touch entropy | User-supplied additive source | Optional after the Dice choice for new mnemonic creation. A domain-separated touch digest is mixed only **after** the mandatory hardware/camera/IMU/timing path passes; declining Touch does not alter the already validated staged pool. |

The final pool is repeatedly domain-separated and whitened with SHA-256 and fresh checked hardware-RNG bytes. No deterministic identifier, timer, ADC sample, touch sample, or IMU sample is allowed to replace the mandatory WDEV RNG and camera gates.

## Measured min-entropy (E-12)

The camera and WDEV sources were captured on an M5Stack CoreS3 and assessed with the NIST SP 800-90B reference tool (v1.1.8, pinned commit). The captures, reports and device runs are in [`entropy-characterization/`](../../entropy-characterization/README.md).

- **Camera:** only the health window production accepts is assessed. The lowest estimate across the raw frames, three temporal-delta orderings and the restart test is 0.0458 bits per 8-bit sample. That is about 3 519 bits per 320×240 frame, which production hashes with SHA-256, and about 24 637 bits per accepted 8-frame window. The restart test passed.
- **WDEV:** 6.6 to 7.2 bits per byte across four read spacings, and 7.2 at the production spacing.

These are measurements of one device in one uncontrolled indoor scene, not a certification. `make release-readiness` re-derives every assessed dataset from the committed captures and fails if one camera window falls below 256 bits.

## Camera capture boundary

Camera health is evaluated only from complete capture buffers. The shared ESP-HAL DVP acquisition primitive uses a bounded poll of the transfer's completion signal; if that signal never arrives, the transfer is stopped, the partial buffer is rejected, and no camera-health observation is recorded from it. Seed creation evaluates eight-capture health windows and may start a new window after a transient unhealthy result, up to three windows total. Each window starts with a fresh liveness tracker, and a seed is accepted only when one complete window satisfies the unchanged captured-frame, live-delta, and consecutive-stale limits. Retrying acquisition does not convert stale or partial frames into credited entropy.

## CoreS3 BMI270 boundary

The CoreS3 BMI270 requires a vendor configuration upload on every power-up. KasKold uses an exact-pinned `bmi2` dependency only for that configuration/power-control operation. KasKold itself owns collection of fresh gyro data, per-axis diversity checks, completeness checks, seed-policy enforcement, domain separation, and zeroization. CoreS3 entropy acquisition keeps the documented 200 Hz normal filter mode but selects the ±250 dps data-register range so ordinary sensor noise remains visible at raw low-byte resolution; this is a health/liveness configuration and does **not** create a numerical min-entropy claim. Failure to initialize or obtain a healthy BMI270 seed window prevents **new CoreS3 mnemonic generation**; it does not block importing/recovering an existing mnemonic or signing with an existing wallet.

## eFuse provisioning

The factory-programmed base MAC and ESP32-S3 `OPTIONAL_UNIQUE_ID` do not require KasKold Secure Boot/HMAC provisioning. Both are retained only as deterministic device binding and receive **zero entropy credit**. `OPTIONAL_UNIQUE_ID` is mixed whether programmed or all-zero; either case is harmless deterministic context and cannot satisfy a mandatory source gate. Future provisioned *secret* eFuse/HMAC material requires a separate lifecycle and threat-model review before any entropy credit is assigned.
