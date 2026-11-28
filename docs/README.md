[KasKold](../README.md) › Documentation

# Documentation

Use this page as the navigation hub for project documentation. Component READMEs stay beside the code or artifact they explain; cross-cutting reference material lives under `docs/`.

## Start here

- [Features](features/FEATURES.md) — complete product capability summary and compatibility notes.
- [Building](development/BUILDING.md) — contributor setup, Make targets, firmware builds, and release entry points.
- [Companion](companion/COMPANION.md) — Web/Android/iOS watch-only wallet, kpub management, signing-request transport, and safety model.
- [Security overview](security/SECURITY_OVERVIEW.md) — key lifecycle, trust boundaries, limitations, and assurance model.
- [Hardware](hardware/HARDWARE.md) — supported boards, qualification, and hardware references.

## Develop and integrate

- [Repository Architecture](development/REPOSITORY_ARCHITECTURE.md) — dependency direction, responsibility boundaries, and original→current ownership map.
- [Custody test matrix](development/CUSTODY_TEST_MATRIX.md) — automated signer/custody coverage versus physical qualification.
- [Firmware Architecture](development/FIRMWARE_ARCHITECTURE.md) — signer firmware layers and hardware/runtime boundaries.
- [Wallet Integration](integration/WALLET_INTEGRATION.md) — integrate KasKold into third-party wallets through the Rust/WASM SDK.
- [`COVENANT SIGN`](protocol/COVENANT_SIGN.md) — covenant-signing protocol contract.

## Build, qualify, and recover

- [Build, Sign & Flash](development/BUILD_FLASH_GUIDE.md) and [Reproducible Builds](development/REPRODUCIBLE_BUILD.md).
- [eFuse Runbook](EFUSE_RUNBOOK.md), [Entropy Sources](security/ENTROPY_SOURCES.md), [Pop It! and owner-authorized firmware](security/POP_IT_SECURE_BOOT.md), [Steganographic Backup](security/STEGANOGRAPHY.md), and [PSKT parser and covenant hardening](security/PSKT_PARSER_COVENANT_HARDENING.md).
- Printable/user-facing PDFs remain under [`docs/guides/`](guides/).

For vulnerability reporting and repository security policy, use the top-level [SECURITY.md](../SECURITY.md). What the apps and kaskold.com send where is in the [privacy notice](legal/PRIVACY_NOTICE.md). For release and compatibility history, use [CHANGELOG.md](../CHANGELOG.md).
## Product-family guides

- [KasKold Hardware](getting-started/HARDWARE.md)
- [KasKold Vault](getting-started/VAULT.md)
- [KasKold Companion](getting-started/COMPANION.md)
- [Companion watch-only model](companion/WATCH_ONLY_MODEL.md)
- [Companion Web](companion/WEB.md) · [Android](companion/ANDROID.md) · [iOS](companion/IOS.md)
- [Vault Web](vault/WEB.md)
- [Android Vault](vault/ANDROID.md)
- [iOS Vault](vault/IOS.md)
- [Vault air-gap model](vault/AIR_GAP_MODEL.md)
