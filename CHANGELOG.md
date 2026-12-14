<!-- KasKold: Kaspa signing and wallet platform -->

- Every signature the device, the Vaults and the hot wallet make is checked against the signing key before it leaves the signer, and a signature that fails the check is never released (kaspa-portal `c8d62234`). Nonces were already derived from the key, the transaction and fresh randomness, as BIP-340 specifies, so a weak random number generator could not leak a key the way older Ledger Taproot signing did; this check also covers a fault or bit flip during signing.
- On the device, a SeedQR scanned from Home and a seed backup opened from Wallet → Recovery → "Seed / XPrv Backup" restore through the same steps as "Restore Wallet" under Wallet → Switch / Add Wallet → Add Wallet: a BIP39 passphrase, a name, the address type the words already used, and the storage. Nothing is saved until all four are chosen. Before, both saved a Standard wallet as soon as the passphrase was chosen, which would show none of a hidden-key wallet's coins. A multisig setup that was waiting for a key resumes once the wallet is saved. When all 16 wallet slots are in use, the scan or backup is refused before anything changes.
- Saving a wallet asks for a PIN or a password, on the device and in the Web Vault alike. A PIN is 4 to 12 digits and a password at least 6 characters, with no rule about letters or numbers. Before, the Web Vault offered only a password of 12 or more characters with a letter and a number, and the device asked for a PIN of at least 6 digits or a password of at least 12 characters (its hint wrongly said 8). This is a UX invariant, recorded in `docs/security/CREDENTIAL_POLICY.md` and in `shared-signer`'s `credential_policy`, which both apps enforce. Wallets and backups saved under the old rules still open.
- The Web Vault's network pickers offer Mainnet, Testnet-10 and Testnet-12. They used to offer a bare Testnet, Devnet and Simnet, which have no public Kaspa network to use.
- The Web, Android and iOS Vaults refuse a request that contradicts an amount they already signed under, as the device does. Kaspa's sighash commits only to the amount of the input being signed, so a computer stating a different amount for one coin in each of two requests could combine the two signatures into a transaction paying a far larger fee than either review showed. Each Vault now records the amount every signed request stated for each input, through the same `InputClaimLedger` as the device, and refuses a contradicting request without signing it; the refusal explains why and says to check the computer running Companion.
  - Each approval starts from the saved record, and the signed response is shown only after the updated record is saved: in IndexedDB on the web, in `vault-input-claims-v1.bin` on Android, and with complete file protection on iOS. When the record cannot be read or saved, the request ends without a signature.
  - The record holds only tags keyed by each wallet's secret, never keys, outpoints or amounts. It keeps the newest 128 claims, survives locking, and is kept when saved wallets are erased.
- Every lockfile moves to `serde_json` 1.0.157 for RUSTSEC-2026-0649 (a `RawValue` read from a map skipped JSON validation) and RUSTSEC-2026-0650 (parsing a `Value` from untrusted input could overflow the stack).
- The firmware simulator's lockfile moves from `serde` 1.0.229, which was yanked, to 1.0.230. The other lockfiles were on 1.0.228 and stay there.
- Lockfiles move to `ark-crypto-primitives` 0.6.1 for RUSTSEC-2026-0664 (a Merkle multi-proof was accepted when only its first opening was valid) and to `ecdsa` 0.17.1, because 0.17.0 was yanked.
- `qa/fuzz/Cargo.lock` is committed and checked like the other eight lockfiles. It was git-ignored, so each fuzz build resolved whatever crates.io and Kaspa Portal's default branch served that day. That is how the qa workflow's fuzz job went red: Portal renamed a field the fuzz harness used, and the fuzz build picked up the rename before the rest of KasKold did. cargo-fuzz has no `--locked`, so every fuzz entry point now runs Cargo's `--locked` check before it builds, and both release scripts reconcile this lockfile with the others.
- The lockfile gate fails when two workspaces lock different Kaspa Portal commits. A test fails when a Cargo workspace has no checked lockfile, or when either release script skips one.
- `make qa` fails when a Cargo workspace declares a dependency it never uses (`static.unused-dependencies`). The pinned nightly's cargo lints check every workspace with a committed lockfile, in the configuration its tests build; the Xtensa-only firmware is the exception. Newer stable Cargo already printed these as warnings in CI without failing it.
  - `offline-signer` no longer depends on `kaskold-protocol`, and `online-watcher` no longer depends on `js-sys`. Neither crate used them. The signer has taken its wire formats from Kaspa Portal since the signer core moved there, so the architecture check that still required its `kaskold-protocol` line now checks the firmware, the device crate that uses `kaskold-protocol`, and requires it to turn off the host features. The SDK distribution check, which built `kaskold-protocol` without host features only through the signer, now builds it that way directly.
  - `online-watcher` declares `wasm-bindgen`, `wasm-bindgen-futures` and `web-sys` for WebAssembly builds only, where its code uses them, and `web-sys` with only the `console` feature it calls.
- The firmware no longer depends on `k256` directly, which it reaches through `offline-signer` with the same features, or on a second ESP32-S3 peripheral-access crate, `esp32s3` 0.30, beside the 0.34 that `esp-hal` uses. It referenced neither. Both peripheral-access crates' build scripts put a `device.x` linker script on the search path, so which one the link read depended on search order.
- The device's cross-core worker mailbox, which carries signing jobs and their results between the two cores, gives each step to exactly one caller. One atomic word holds the job's generation and phase, and a caller touches a slot only after its compare-exchange wins that step. Before, a job was written into its slot before the reservation was checked, writing over an occupied slot first destroyed the old value, and finishing a cancelled job freed the mailbox blindly. A stale, repeated or concurrent call could reach the same memory as another call through safe code; the firmware never made such calls, so no device was affected.
  - Cancelling marks the step's owner to discard the value, and the caller who cancels destroys a queued job or an unclaimed result itself. Each value is destroyed exactly once and its memory wiped, and the new tests count every drop.
  - A second publication of the same job now fails and keeps the first. Progress reads 0 once a job is cancelled or finished, and the generation advances by one per reservation.
- Firmware builds restore `apps/kaskold-hardware/src/firmware_hash.rs` to its committed bytes from the git index, not to the bytes they started with. A build interrupted before it could restore the file used to leave a generated hash behind, and every later build then kept it. Where no git index tracks the file, as in a container without repository metadata, the starting bytes are still used. An unchanged file is still not rewritten, so its timestamp does not force a rebuild.
- The web build installs its pinned `wasm-bindgen-cli` with the install's own `bin` directory on `PATH`, so `cargo install` no longer warns that the binaries are unreachable. The CLI's other install warnings come from its published lockfile and remain: the yanked `der` 0.8.0 and `pin-project-lite` 0.2.17, and the future-incompatible `buf_redux` 0.8.4 and `multipart` 0.18.0. Its newest release, 0.2.130, still locks all of them except `der`.
- The iOS Companion project sets `COPY_PHASE_STRIP = NO` in both configurations, as Xcode's templates do, and the iOS architecture check requires it. Its test builds tried to strip Apple's signed XCTest frameworks while copying them, which logged 16 warnings in each CI run. Release builds still strip the app when it is installed.
- The iOS test destination names the host architecture as well as the simulator, so xcodebuild no longer warns that an Apple-silicon simulator also matches its Rosetta (x86_64) variant and picks one itself.
- On Windows, `make qa` now deletes the `qa/fuzz/artifacts` and `qa/fuzz/corpus` folders cargo-fuzz creates when it exits, as Linux already did. Before, the next stand-alone inventory check found them as new directories.
- `docs/development/REPOSITORY_ARCHITECTURE.md` points the BIP39, BIP32, BIP85, transaction model, sighash, KSPT and standard PSKT rows at their Kaspa Portal modules, which `offline-signer` re-exports, and the stealth row at Kaspa Portal's `privacy::stealth`. They named `offline-signer` and `online-watcher` paths deleted when that code moved to Kaspa Portal.
- On Windows, `make test` and `make qa` wait while a reproducible release runs, as they already did on Linux. Before, they failed at once: the release holds the workflow lock file open exclusively, so opening it raised a permission error. A dry run never waits.
- The QEMU test run no longer passes a `timer.esp32c3.timg` watchdog option. The ESP32-S3 machine has no such device, so QEMU ignored it with a warning, and the firmware's own watchdog was running under QEMU all along. Any QEMU warning now fails the run.
- A PayJoin claim's fee pays for its KIP-9 storage mass as well as its compute mass, as every other send does. Before, a claim whose mixing coin left a small change paid a fraction of the node's feerate and could sit unmined. A claim whose change would be too small to spend at all is refused before it reaches the device; one at exactly the consensus storage-mass limit is still accepted, and a test now pins that boundary.
- A PayJoin claim joins the smallest coin at the mixing address that can pay its share of the fee and leave a spendable change. Before, it always took the smallest coin, so one dust coin at that address blocked the claim even when a larger coin there could pay. The funded testnet run hit this once the claim's fee began paying for storage mass. When no coin can pay, the refusal gives the largest coin's reason. A hidden-key wallet still joins every coin at the address.
- The Android and iOS Vaults ask for a second, explicit confirmation before they erase saved wallets, as the Web Vault already did. Before, one tap on Settings → "Delete local Vault wallet", next to "Lock Vault", erased every wallet saved on the phone. The button now reads "Delete Saved Wallets", and its confirmation warns that wallets without a separate recovery backup cannot be restored.
- The Android Vault replaces its saved-wallet file and its wrapped key whole: it writes a synced copy and renames it into place, as the iOS Vault already did. Before, it rewrote the file in place, so a crash or power loss mid-save could tear the one file that holds every saved wallet, leaving them all unreadable until restored from their recovery words.
- The Web Vault reports a wallet saved only once the browser has committed it and flushed it to disk. Before, it reported the save when the write was queued, so a commit that failed, on a full disk for example, still read as saved.
- The Web Vault asks the browser for persistent storage once a wallet is saved, so the browser does not clear saved wallets on its own when the disk runs low. The browser may grant it, refuse, or ask first; the save stands either way, and the recovery words remain the backup.
- The iOS Vault writes its saved wallets with complete file protection, as its README states, so they cannot be read while the phone is locked. Before, a local alias of that name applied the weaker "complete unless open" class.
- The Web Vault's WebAssembly shell hands recovery words, account keys and decrypted secrets to the page straight from the runtime's self-wiping buffers instead of first copying them into ordinary strings that were freed without being wiped. Its three response types that were declared twice are now declared once.
- Every transaction KasKold builds or signs refuses an input or output total above Kaspa's 29 billion KAS supply, as consensus does. This comes from Kaspa Portal's new `MAX_SOMPI`; before, only a total that wrapped a 64-bit integer was refused.
- The device review screens show every amount through one helper, `kaskold_hardware_core::presentation::amount::ExactKas`, with all eight decimals. It replaces eight hand-written copies of the same division.
- The hot wallet reaches its BIP44 account key through one helper, `with_account_key`, which derives a short-lived, self-wiping key from the seed when the wallet holds no account key. It replaces seven copies of that fallback.
- Dice rolls on the device use the shared `DICE_ROLL_TARGETS` (25, 50, 100 or 200 rolls) and refuse any other target. The 12-word-only dice constructor is gone. The device's multisig limits in the advertised capabilities come straight from Kaspa Portal's `MAX_MULTISIG_KEYS` and `MAX_MULTISIG_WALLETS`.
- The original-release parity contract (`qa/contracts/parity/original_feature_capabilities.json`) is now checked by `make qa`. Every path must exist, in KasKold or the locked Kaspa Portal source. Every numeric limit must match the value the code holds. Every original firmware flag must still exist or be listed as an accepted removal.
  - Corrections the gate forced:
    - Dice is now listed as optional additive entropy, not 99 or 198 dice-only rolls.
    - The QR decoder accepts versions 1 to 40.
    - The original KSPT v4 is now numbered Kaspa Portal KSPT v1.
    - The camera and IMU flags of the retired second board are listed as accepted removals.
- The online-watcher coverage-target manifest is checked against the code. Every target must be defined in the file it names, and every test seam must call it. Its summary must equal what its lists hold, and the lists must meet its requirements.
  - Five targets that moved are re-pointed. Six that were deleted or moved to Kaspa Portal are removed.
  - Eight seams that never called their target now name the tests that do.
  - The stale line numbers and the frozen 2.0 counts are gone, and the requirements are today's counts: 99 targets, 36 warnings, 1 parser target (12 lines) and 13 transaction-construction targets.
- `make android-qa` now runs the Android mutation gate on Windows. It used to look for the SDK only in places the Windows build never uses, so it reported "requires an Android SDK containing API 37" and skipped even when `make android` had just built with that SDK. Mutation and instrumentation now share one SDK lookup, `qa/checks/android/android_sdk.py`, that searches where the build does, including `%LOCALAPPDATA%\Android\Sdk`, and reads `android-37.0` platforms. The Android and iOS mutation runners now restore each mutated file byte for byte; on Windows they used to rewrite its line endings.
- The funded testnet E2E waits for a caught-up node before it builds an escrow or shipment spend, as it already did before it checked a payment. The spend builders read coins through a randomly resolved public node; one run hit a node that had not seen the shipment pickup and refused the 3 KAS coin it still listed. Only that stale view is waited out, for at most two minutes; any other refusal still fails at once.
- Production firmware is pinned to a new KasKold release key, `13cda7073a48d26425c67b7d751d18870dfcf461c7510c1b3179ca2e89ce0c7d`. The key it replaced came with the 2.0.0 import and its private half was never available here, so no production image could be signed. `SECURITY.md` publishes the new public key.
- Every text file now checks out with LF line endings, whatever `core.autocrlf` says; only `.ps1` and `.cmd` keep CRLF. With Git for Windows' default `core.autocrlf=true`, a checkout turned `qa/config/toolchains.env` into CRLF, and `make release` failed in Docker with "toolchain '1.95.0' is not installed" because the pin was read as `1.95.0\r`.
- Generators that rewrite tracked files write LF on Windows too, and the architecture gate fails on any tracked file whose working-tree line endings break `.gitattributes`. A full `make qa` on Windows had regenerated the Companion Web `index.html` and `css/app.css` with CRLF, because Python's `write_text` translates newlines there, and their staleness check compared decoded text, so it passed. The web asset, production UI graph, E2E coverage, runtime qualification and repository inventory writers now pin `newline="\n"`, the web and UI graph freshness checks compare bytes, and the deployable cache-busting rewrite keeps each file's bytes.
- Every Portal-dependent lockfile moves to kaspa-portal `3f901b7`, which takes `ed25519-dalek` 3.0 and `curve25519-dalek` 5.1.0. RUSTSEC-2026-0620 is a wrong scalar multiplication in the AVX-512 backend of `curve25519-dalek` 1.1.0 through 5.0.0 on x86_64. KasKold's builds do not enable that backend, but the advisory gate refuses every unaccepted advisory, so `make test` failed. `curve25519-dalek` 4 and its `pkcs8` chain leave the root and Companion Web lockfiles.
- `.gitignore` excludes `dev_signing_key.bin` anywhere, every `.pem` and `.key` file, and `gen-keypair`'s `production_release_pubkey.rs` output.
- kaskold.com says plainly what the missing Secure Boot means: replaced firmware can look and behave normally while it steals your recovery words.

- Companion: the Oracle Model B price-oracle workflow is removed: its card and panel, the proving and polling screens, and the watcher's `covenant_oracle_mb`, `create_oracle_mb_publish` and `pskb_append_output` exports. It depended on a hosted prover that KasKold never ran. The architecture checks reject any `oracle_mb` surface that returns. The oracle-v1 attestation tools stay.
- Companion: the Stealth Indexer setting is removed. Companion always scans for stealth payments in the browser through the public Kaspa REST API, so KasKold runs no server of its own. The unused `gateway.pinata.cloud` image allowance is gone from the content security policy.
- The privacy notice is final at `docs/legal/PRIVACY_NOTICE.md`. It covers Vault and Companion on web, Android and iOS, every network service Companion contacts, and the kaskold.com sites, whose access logs are kept for at most 30 days.
- Security reports go through GitHub private vulnerability reporting; there is no security email address any more. Conduct reports go to GitHub issues.
- `SECURITY.md`, the README and the security overview state the one accepted exception: Secure Boot has never been enabled on a real device, so someone with physical access can replace or read the firmware. Because of it, the retail firmware never saves a wallet; device-bound storage needs a Pop It!-locked device.
- New top-level `website/`: the kaskold.com landing page, which opens the Vault at vault.kaskold.com and the Companion at companion.kaskold.com. `make website` builds all three static sites under `target/website/`, each with a generated `.htaccess` (HTTPS, HSTS, no framing, camera only on the apps), a `SHA256SUMS` manifest and a reproducible upload zip. `website/README.md` gives the Hostinger deployment steps.
- E-12 is measured. The new top-level `entropy-characterization/` holds the camera and WDEV captures from a CoreS3, their NIST SP 800-90B assessments (pinned reference tool v1.1.8, run in a network-isolated container) and the device runs that produced them. The most conservative camera estimate is 0.0458 bits per pixel sample: about 3 519 bits per hashed frame and 24 637 bits per accepted health window. The restart test passed. WDEV measures 7.2 bits per byte at the production spacing.
  - `make release-readiness` re-derives every assessed dataset from the committed captures, checks the tool pin, and fails if one camera window assesses below 256 bits.
  - The diagnostic firmware streams integrity-framed records over the USB serial console, so no SD card is needed. A record damaged in transport is dropped whole and listed in the capture manifest; a capture that loses more than 1% of its records is rejected.
  - The camera capture keeps sampling until it has the healthy sessions it needs, and streams only the health window production accepts. A dark or covered camera never passes the health test, and production refuses to generate a seed from it.
  - The WDEV capture's META line lists its spacings without spaces. Before, the stream parser rejected the whole capture.
  - The first camera run is kept as evidence: for 571 sessions every frame repeated the one before it, every health window failed, and production would have refused to create a seed.

- Device: a host can no longer hide a fee by signing one transaction in two sessions. Kaspa's sighash commits only to the amount of the input being signed, so each session could understate a different input. The device now journals the amount every signed transaction claimed for each input, through Kaspa Portal's `InputClaimLedger`. A later transaction that contradicts one is refused with `SIGN-CLAIM-01`, and nothing is signed when the journal cannot be read or saved (`SIGN-CLAIM-02`).
  - The journal is A/B in two sectors of a new 16 KiB `kaskold_claims` partition at `0xFF4000`, below `kaskold_qa`. The auto-run workflow image uses the other two sectors, so device tests never touch the owner's journal. Wiping the device erases it.
  - It holds tags keyed by the active wallet's secret, never outpoints or amounts, and keeps the newest 128 claims.
  - Runtime-HIL gains `input-claim-ledger-flash`, which journals a fresh claim on real flash and checks that a contradicting one is refused after reloading.
- Every anti-klepto nonce now depends on the host's commitment as well as the device RNG. Transaction, covenant and Private Swap adaptor signing, on the device and in the hot wallet, hash the device sample with the full 32-byte host commitment (Kaspa Portal's `session_signing_entropy`). Before, a repeated RNG output reused a nonce across sessions with different commitments, which reveals the key. `HotWallet::covenant_begin_signature` takes the host commitment.
- Password-protected device storage uses Kaspa Portal's v3 KDF profile: Argon2id 6 MiB with six passes instead of three. A PIN or password unlock takes about 21 seconds on a CoreS3. Wallets saved under the old profile do not open; re-import them from the recovery words.
- The watcher's `decoder_progress` always returns JSON; before the first frame it is `{"total":0,"count":0,"bits":[]}`.
- Firmware clears secrets through `shared_signer::bytes::zeroize_bytes` alone; Kaspa Portal removed `zeroize_buf`.

- The root and Companion Web lockfiles take `url` 2.5.9, which fixes RUSTSEC-2026-0592: `Url::origin()` overflowed the stack on nested `blob:` URLs.
- Firmware and the firmware simulator use `heapless` 0.9.4, which fixes nine unsoundness advisories (RUSTSEC-2026-0574 to 0582). The latest esp-hal, mipidsi and usb-device still require heapless 0.8, so 0.8.0 stays in those two lockfiles. The dependency gate accepts its nine advisories there only. None of those crates calls an affected function, apart from drops during unwinding, which the firmware never does because it aborts on panic.
- The qa workflow runs the mutation section as its own parallel job, as it already did for fuzz. A slow runner had pushed the full catalog past the hosted runner's six-hour limit, which cancelled the job during mutation. Both run-all scripts gain `--skip-mutation` for this.
- Companion: a shipment escrow is funded with exactly its total, or not at all. Before, hand-picked UTXOs a little short of the total plus fee funded it with whatever they held, less the fee. The escrow's script dispatches on its exact amount, so such a deposit could never be spent and was lost. The deposit is now refused, through Kaspa Portal's new `CovenantFundingPolicy::Exact`. Other families keep their behaviour.
- The funded testnet E2E funds each covenant with automatic coin selection. Before, it used only the wallet's largest coin. Earlier runs had split the test wallet into coins of a few KAS, so its six shipment deposits came up 0.014 KAS short.
- The dependency gate accepts RUSTSEC-2026-0543 (chrono unmaintained). chrono is locked only as an optional dependency of `serde_with` under `ark-serialize`, and no build compiles it.
- Companion: every standard send pays the node's feerate on its full mass, through Kaspa Portal's mass-priced planner. Before, a 0.2 KAS payment paid 300,000 sompi on about 50,000 grams of storage mass (6 sompi/gram), and it sat unmined.
- Companion: an earlier unconfirmed send no longer blocks its coins. When a new signed send double-spends that pending transaction, Finalize + broadcast asks whether to replace it, warning that the earlier one will then never be sent. The node accepts the replacement only at a higher feerate. The watcher exports `pskt_finalize_and_replace` for this. The funded testnet E2E replaces a send that an earlier run left unconfirmed, and records `replaced_pending_transaction`.
- On Windows, `make release` builds and verifies the reproducible release end to end. Before, it could not complete:
  - Its Linux helper container lacked `libudev-dev`, so prefetching `espflash` failed.
  - Removing a missing `kaskold-ubuntu-rootfs` image on a first build threw.
  - Its final manifest check passed inline Python, whose quotes Windows PowerShell 5.1 strips. The check now uses `Get-FileHash`, the Windows counterpart of `sha256sum -c`.
  - It also finds a per-user Docker Desktop install (under `%LOCALAPPDATA%\Programs\DockerDesktop`) as well as a machine-wide one. It adds that install's CLI to PATH when the shell predates the install, and starts the engine when it is stopped.
- The Android Studio launcher on Windows checks the debug APK's Companion assets natively, for the same PowerShell quoting reason.
- The release `Dockerfile` takes its platform from `docker build --platform`, which every caller passes. A constant `FROM --platform` drew a BuildKit warning.
- `make workflow-hil` with no SD card no longer fails at boot. It says the physical SD tranche is skipped, runs every other workflow on the controller's SD view, and passes with a `SKIPPED:` line. The run report records `physical_sd_tranche` as `skipped-no-card` or `run`. With a card present, the physical SD tranche still runs and must pass, and its evidence markers stay required. The firmware simulator now runs the HIL image both with and without a card. HIL also honours each tranche's deadline refresh; before, it only extended the deadline for a locked card's forced erase, so a full HIL run timed out after 480 seconds.
- On Windows, the UART monitor that `make flash` opens in its own console no longer blocks the next serial command. `make flash`, `make flash-release`, `make test-hardware`, `make workflow-e2e` and `make workflow-hil` first close a monitor that an earlier flash left on the port. Before, they failed with "Serial port not found".
- Secure Boot signing, the owner key digest and the read-only security evidence collectors all use the esptool version pinned in the release policy. It is installed once into `target/qa/state/tools` and they no longer use whichever `espsecure` is on PATH. `make owner-firmware` no longer needs a separately installed `espsecure`. The application signer also finds its pad and hash helpers again. It was resolving them under `tools/` instead of the repository root. Secure Boot padding now runs on the pinned environment's interpreter, and it takes the esptool version it expects from the release policy, not from a second copy of the pin. It also names each image segment before esptool pads it. Without that, esptool 5.3.1 failed while padding an application image read from disk.
- `make firmware-qemu-setup`, `make firmware-qemu` and `make firmware-qemu-test` work when `make` is started from Git Bash or an MSYS2 shell on Windows. ESP-IDF's tool installer refuses to run while `MSYSTEM` is set, so the setup now hides that variable from the installer alone.
- `make owner-firmware`, `make secure-provisioning` and `make secure-owner-only` put `firmware_hash.rs` back when they finish, as the development, HIL and workflow builds already did. Every hash-converging build now shares one restore. Before, an owner or secure build left the generated hash in the checkout, and `make qa` then failed its format gate. The hash generator also writes its byte arrays in rustfmt's layout.
- On Windows, `make release` without Docker now explains that the reproducible build needs Docker Desktop with the WSL 2 engine, as the Linux release path already did. Before, it only said `docker` was not found.
- Device: a signature now covers only the transaction that was reviewed. Approving the review keeps Kaspa Portal's `review_digest` of everything on the screen: inputs, outputs, hints, covenant data, payload and network. The signer refuses a transaction that no longer matches it. Only a review that is on screen can be approved. The flag that used to stand for "reviewed" is gone.
- Device: anti-klepto signing keeps its session ID, host commitment and starting signature counts only while a session is open, and wipes them when it ends. Its phase moves only forward, from review to awaiting the reveal to the final response. Ending a session for any reason takes back the signatures it added.
- Device: Private Swap's phase alone says which request is in flight. A key handout, a bind, a pre-signature and a claim completion each have their own phase. Only a pre-signature can wait for a host reveal. Covenant signing tracks whether its nonce QR was shown as part of that wait, so the flag cannot outlive it.
- Device: a multisig wallet being assembled, reviewed or kept is one explicit draft state. It replaces the `active` and `reviewing_own_descriptor` flags, and a reviewed description is marked kept only after it saves.
- Device: a panic or CPU exception wipes the wallet state through its own zeroizers and then zeros every byte of the application root, so a field no zeroizer knows about cannot survive the fault.
- Device: a hostile camera frame can no longer crash the QR decoder. The bundled rqrr fork rejects such a frame instead of panicking: a white or forgotten region, an image size that overflows, an unknown mask or a degenerate capstone. Its unused bitmap constructor was removed.
- Device: the touch release barrier's progress is one explicit stage instead of three flags.
- Every KasKold crate denies `clippy::cast_possible_truncation`, `undocumented_unsafe_blocks`, `struct_excessive_bools` and `fn_params_excessive_bools`.
  - A value that might not fit is now converted with a checked step, which refuses it or caps it. It used to wrap silently: a FAT32 file over 4 GiB, a CMD42 password over 255 bytes, a card export over 64 KiB or an oversized EXIF directory each now fail cleanly.
  - Constants are narrowed at compile time with `shared_signer::narrow!`.
  - Firmware FAT32 code uses the shared sector-size constant from `kaskold-hardware-core`.
  - Every `unsafe` block states why it is sound.
- Device: the CMD42 card-unlock buffer, which holds the card password, is wiped on every path. Before, a password that was too long returned before the wipe.
- Device: the QR camera lends its decode and crop buffers to each capture cycle instead of sharing them through raw pointers, and it wipes them when the camera screen closes. The last scanned frame no longer stays in memory.
- Device: display coordinates go through one saturating helper, and the device has one icon drawer instead of three copies.
- Device: the screen-dim and PIN-after-dim settings have their own actions instead of one handler that took four flags.
- rqrr: pixel coordinates saturate instead of wrapping. The Galois-field tables use byte arithmetic. An oversized Kanji character is a decode error instead of a truncated one. An ECI designator is skipped by its declared length.
- The firmware simulator's SD card model tracks a block write as one explicit state (awaiting the data token, then collecting the payload) instead of three fields that could disagree.
- `run-all` lints the Companion web shell and the bundled rqrr fork with warnings denied on Windows and Linux. Before, only their CI workflows did.
- The firmware simulator's encrypted-export tests take the PSRAM heap one at a time, as the device does. Run in parallel, two 6 MiB Argon2 workspaces could not both fit in the 8 MiB heap, so the tests failed at random.
- `rustix` 1.1.6 in the `qa` and `tools` lockfiles clears RUSTSEC-2026-0486.
- The CRAP report parser reads reports as UTF-8. On Windows without `PYTHONUTF8` it used the locale encoding, so it misread the report's box-drawing characters and said the summary was missing.
- The security evidence checks follow the new review state. They now require the wallet app to approve and revoke `TransactionReview`, and the input tests to check `review_approved`.
- The firmware's lint and build matrices cover every feature profile. The owner-firmware, secure-provisioning, secure-owner-only, mirror, skip-tests and hardware-tests profiles were never linted, and some had rotted: unchecked casts, `unsafe` blocks with no stated reason, an owner build that still compiled the release-key check, and on-device workflow tests that read a field that no longer exists. Each now builds and lints with warnings denied.
- Device: owner firmware is staged one 4 KiB sector at a time. An image larger than the install request can describe is refused instead of wrapping its length.
- Device: the developer screenshot mirror no longer holds a second, unused framebuffer copy, and it cannot panic when its memory layout is refused. The shadow framebuffer writes only pixels that lie on the panel.
- Device: the destructive-action hold timer computes its progress in one place. The PSRAM benchmark probe moved into its own module, which only the benchmark build includes.
- The architecture contracts follow the new state types: the multisig draft, the anti-klepto session, both derivation hints that anti-klepto binds, and the Portal covenant mass module.
- `online-watcher` no longer has a `browser-api` feature. Only the fuzz targets turned it off, and that build had rotted into 278 dead-code warnings.

- Device: passwords and PINs work on the CoreS3 again. Encrypted card exports, steganographic backups and restores, and a wallet saved with a PIN or password all failed with an allocation error. Each derived an 8 MiB Argon2id key, which could never fit in the device's 8 MiB of PSRAM because that memory is also its heap. Kaspa Portal's embedded profile is now 6 MiB. Encrypted files and saved wallets made before this change do not open. A steganographic restore also releases the photo's memory before deriving the key.

- `make test-hardware` and `make workflow-e2e` now run on Windows. They used to start the Bash build script directly and stop with "not a valid Win32 application".
- Every firmware build now uses the CoreS3's quad PSRAM. The hardware and workflow test runners used to force octal mode, where no PSRAM is mapped and the device halts at boot. The test runner now also stops on a firmware `FATAL:` line instead of waiting out its timeout.
- `make workflow-e2e` runs the repository's full Python QA before it flashes. It used to run a hand-written list of test files that had since moved, so it stopped before reaching the device, and its regression pattern matched no files at all.
- `make workflow-e2e` and `make test-hardware` work from a plain Windows console. Their tools read UTF-8 sources and device output in the console's code page, so the Python QA failed six tests before flashing, and the serial reader stopped at the device's first non-ASCII byte and waited out its timeout. Every `make` target now runs its Python tools in UTF-8 mode, as the run-all does, and the device and build readers replace bytes that are not UTF-8.
- The Windows CRAP gate measures the Companion web shell again. Its test build command outgrew Windows' 32,767-character limit, so cargo passed it in a file that the coverage wrapper could not read. Nothing was instrumented and the step failed for lack of coverage data. Windows coverage no longer uses that wrapper, and the Companion shell has its first unit tests.
- The on-device Argon2 benchmark compares against the outputs of the Kaspa Portal KDF the device actually uses. Its expected values predated that KDF, so it failed on a correct device. The values now live in `offline-signer` with a host test that recomputes them, and they match the reference libargon2.

- Covenant spends from the Companion now complete. Every one was refused before: the transaction carried no selector path, so the signer returned no signatures and the finalizer rejected it. Each spend path of every covenant type has now been made on testnet-10.
- Escrow, shipment and partial covenant documents are built by Rust instead of JavaScript. The JavaScript versions failed in the real encoder, and test stubs had hidden that.
- Whitelist, commit-reveal, oracle and private swap claims can be reviewed and signed. They used to fail their summary until they already held a signature.
- Crowdfund contributors can sign a timeout refund. The script used to exceed what a signer could resolve or hold, so a contribution could only leave through a successful sweep. A crowdfund now takes at most 8 inputs, one per contribution its proof covers. A script built before this change is not compatible.
- Timelocked covenant owners no longer see a partial withdrawal, which the node would always reject, and crowdfund Timeout Refund now sets its lock time.
- Device: Back now reaches each screen's own handler first, so screens clear their secrets and stop showing "Navigation error" on the way out. A new device can no longer loop back through the welcome screen.
- Device: with no wallet left, the device opens on the wallet list instead of a Home screen whose Wallet menu could not work. A failed address derivation now shows its error once; it used to raise the error and beep again on every frame.
- Device: Back and Home now leave the "HOLD 4s" prompt when deleting a wallet or a card file, and ENCRYPT FILE? steps back to the file name. Back and Home icons no longer draw a black box on red warning screens.
- Device: restoring from a steganographic photo lists the card's photos. The list was never filled, so this restore could not be used.
- Device: the screen no longer freezes on FILENAME after OK. Long card file names stay clear of the delete button.
- Device: a card put in after power-on is found when it is needed, and one taken out is noticed. The card used to be looked for only at power-on, so it needed a restart. On the Storage screen with no card, tapping the screen looks again.
- Device: cancelling a transaction now ends at Home. "TX Cancelled" then OK used to return to CONFIRM SEND with the transaction still open. Anti-klepto signing in Manual QR mode now shows every commitment frame and no longer loses the signed answer on the first tap.
- Device: restoring an encrypted extended-key card backup on a new device no longer ends in "Navigation error".
- Device: a shared wallet description from a card or a QR code now waits for review. Tapping SAVE keeps it, which is what makes its change addresses count as change, and it survives a restart. Before, "Restore from SD" only displayed the description, a scanned code was trusted silently, and duplicates piled up. A description that leaves this wallet out cannot be kept, and five-key descriptions now appear in the file list.
- Device: a multisig address file from a card opens on its own screen with the right QR. It used to open a blank "0-of-0 multisig" screen, and text that only looked like an address was accepted. Back now leaves the DESCRIPTOR screen instead of bouncing to MULTISIG WALLET, and shared wallet labels are no longer cut off.
- Device: hiding a phrase in a photo that already holds one now removes the earlier encrypted backup and the replaced caption from the photo's EXIF. Both stayed in the file behind the word OVERWRITE. A hidden-in-the-picture backup leaves the EXIF alone, so a descriptor backup made earlier in that photo stays until it is hidden there again.
- Device: photos from one camera can be told apart in the picker. A long name now keeps both ends, because the part that differs is at the end.
- Device: the second button on the description screens now says "Load .TXT from SD", which is what it does. It said "Scan message QR", so a description kept in a text file looked impossible to use.
- Device: a refused text file now says why, such as that it is empty, instead of "Read failed". A description must be readable text.
- Device: the photo, backup and text file lists say when a card holds more than the 8 files they can show. The extra files used to go unmentioned.
- Device: deleting a file with a long name now removes that name from the card too. A computer could still read it afterwards. Its clusters are zeroed before they are freed, so its contents do not stay on the card either.
- Device: "Descriptor saved" and similar messages stay up for a full second.
- KIP-22 hidden-key wallets: a recovery-phrase wallet chooses its address type once, when it is created or restored on the device or in Vault. A new wallet is offered Hidden Key, marked Recommended, or Standard, and is told to write the type down with its recovery words. A restore instead asks which type the wallet already used, and recommends neither: its coins are only at addresses of that type. The buttons name each type's address prefix (`kaspa:p…` or `kaspa:q…`), and the screen says that wallets from other apps and older KasKold wallets are Standard. Every receive and change address of a hidden-key wallet is a P2SH `kaspa:p…` address at `m/22'/111111'/0'/change/index`, which keeps the public key off chain until the first spend. The separate "Hidden Key Addr" menu entries are gone. Raw-key, account-xprv and BIP85 child wallets stay standard.
- Companion watches a hidden-key wallet by pairing with KasKold (recommended): it shows a one-frame pairing request, scans the signer's batch of addresses and keys, and asks for 20 more addresses with "Add addresses from KasKold". A hidden-key wallet can also export an `hkpub1:` watch key. The device, Vault and Companion each warn before it is shown or used, because anyone who sees it can link every address of the wallet.
- Companion shows a privacy indicator on the dashboard, with a "?" explanation: Private, Coins exposed (an address has spent once, so move its coins to a fresh hidden address) or Watch key shared. A spend takes every coin at a hidden-key address together, so no coin stays behind at an address whose key is already public. Payments, consolidations, global-thread top-ups and PayJoin claims all spend wallet coins through one path, and a hidden-key PayJoin takes its change at a fresh change address. In coin control, one tap on a hidden-key coin selects every coin at its address.
- The device and Vault prove hidden-key change belongs to the wallet before labelling it, within 20 addresses per chain; anything further shows as a payment.
- Vault Android's Keystore key now requires the device credential, confirmed within the last 60 seconds, on an unlocked device; before, only the app's own UI asked for it. Saves that fall outside that window prompt and retry, and removing the device lock tells the user to restore from recovery words. Vault Android now requires Android 11.
- Companion web modules and stylesheets no longer use `x_and_y` names.
- Companion console output is silent unless `kaskold.debug=1` is set in that browser profile, and Android forwards WebView console lines to logcat only in debug builds.
- Companion CSP no longer allows inline styles or remote `ws:`; `ws://` works only for a loopback node. Web fonts were replaced by system fonts, so loading the app no longer contacts Google.
- Vault Web refuses to render inside another page's frame. jsQR copies are pinned to the npm 1.4.0 release hash.
- The firmware lint gate denies every default Clippy group (`clippy::all`) on all 21 build profiles, now including the runtime-HIL images it never compiled before. The firmware simulator and its esp-hal stand-ins are linted like the other host workspaces. It used to allow the style and complexity groups, so only correctness, suspicious and performance findings failed it. Long argument lists became small typed groups, such as one `Envelope` for device-bound sealing and opening and one `TouchInput` per touch.
- Every committed lockfile is audited with `cargo audit --deny warnings` (`preflight.dependency-advisories`, which installs the pinned cargo-audit 0.22.2 itself, so every runner and workflow audits the same way); CI no longer treats the audit as advisory. k256 0.14 removes the crypto-bigint timing advisory (RUSTSEC-2026-0387) from every signer path, the unused arkworks dependencies leave `online-watcher`, and each remaining accepted advisory is a build-time or developer-tool crate named with its reason. The `qa`, `tools` and Vault web workspaces now pass Clippy with warnings denied.
- Move the signer core onto Kaspa Portal 1.4: `offline-signer` and `shared-signer` now re-export Portal's keys, derivation, mnemonics, transaction model, sighash, KSPT/PSKT codecs, anti-klepto, covenant and Private Swap protocols, QR framing and power-on self-tests instead of carrying copies. Only KasKold's own formats (device-bound storage, containers, pairing, stealth, seed QR, stego) remain local.
- Compact KSPT and covenant-sign wires are version 1 everywhere; hosts and the hardware share one version byte from Portal. The companion's covenant-sign host commitment and Oracle statements use Portal's domains, and Private Swap adaptor math on the host is Portal's.
- The hardware parses and signs with `kaskold_protocol::SIGNER_TRANSACTION_LIMITS` (32 inputs, 768 payload bytes), the same caps advertised in `SIGNER_CAPABILITIES`.
- Account keys are canonical `kpub1:` text or an account-level BIP32 xpub; the retired Base58Check kpub and the 111-character `multi_hd45` descriptor form are no longer accepted or exported.
- Harden Vault PSKT consensus semantics: `subnetworkId`, `gas`, and `txPayload` are now first-class transaction fields and are serialized canonically from the signed model rather than preserved as opaque extensions.
- Replace count-only PSKT/KSPT completion and consumer signature-progress status with key-bound BIP340 verification over the exact SIGHASH_ALL transaction digest; invalid, duplicate, extra, or misbound signatures cannot satisfy completion.
- Companion wallet selection now returns to the dashboard immediately after local kpub activation while balance/UTXO refresh continues in the background, and Advanced → View kpub renders the generated QR code as an image instead of escaped SVG text.
<!-- Copyright (C) 2025-2026 KasSigner Project (kassigner@proton.me) -->
<!-- License: GPL-3.0-only -->


- Companion dashboard UX: reorganized loaded-wallet actions into a 2×2 icon grid (Send KAS, Receive, Multisig, Advanced), moved Tokens/History/Portfolio into a subtle one-line dashboard row, made the settings cog open Node Connection directly, renamed visible kpub-management language to Wallet Management, added the requested conventional Advanced menu, restored "Unload wallet", and suppresses redundant bottom navigation for short asset inventories.
# Changelog

All notable changes to KasKold are documented in this file. Historical KasSigner entries are retained for upstream provenance and compatibility context.

The format is based on [Keep a Changelog](https://keepachangelog.com/),
and this project adheres to [Semantic Versioning](https://semver.org/).

## [2.0.0] - Unreleased
- Vault photo backups (format v2) derive the JPEG permutation key with Argon2id and embed the backup with no length prefix, so a photo no longer reveals cheaply that it carries a wallet. v1 photos still restore, read-only, for this release.
- Vault hides seed words and keys from capture: Android blocks screenshots, recordings and the recents preview; iOS covers the Vault while the screen is recorded or mirrored and in the app switcher.
- The Vault native runtime wipes every string of a workflow's input JSON (passwords, passphrases, recovery phrases) once the workflow returns, and its C ABI exports are `unsafe extern "C"` with a documented pointer contract.
- Photo backups are read back before they are returned, so a carrier that would not restore is never saved, and JPEGs whose Huffman tables break the Kraft inequality are refused.
- Raw binary QR payloads are capped at 2952 bytes so the framed form, header included, always fits one version-40 QR code.
- Hardware faults fail closed: a firmware panic or CPU exception wipes the live wallet secrets, then resets the device instead of halting with keys in RAM.
- Fixed a QR decoder panic found by fuzzing: a camera frame whose finder-pattern corners collapse after rotation is now rejected instead of crashing the scanner.
- Covenant invites are verified against their redeem scripts: every term and the wallet's role come from the script, and an invite whose address, network, script or Oracle statement disagree is refused. Escrow shipments pay the script-proven seller and buyer addresses.
- Fixed Companion Advanced → Addresses → Verify Address so QR codes render normally instead of exposing escaped SVG markup, long addresses remain contained and readable, and Copy Address stays on the verification screen with copy feedback.
- Simplified Vault transaction review to the hardware-style essentials (total amount, total fee, verified destination address(es), and change), defaulted amounts to comma-grouped 8-decimal KAS with a KAS/SOMPI toggle, removed the signed-QR mode-choice step, added Back/Pause/Forward response controls with click-to-copy QR Frame Hex, changed signed-response saving to QR PNG images, and added per-frame hex ingestion to Companion signed-QR scanning.
- Vault footer now reads `Secure signer · No network access`, and Companion Send KAS formats Available balances like the dashboard (grouped with two KAS decimal places).

- Fixed Companion Web CRAP/runtime coverage so the malformed-boundary sweep no longer boots the long-lived application entrypoint or startup node retry loop; refreshed stale unload, Send Max, camera-fallback, and View-kpub architecture contracts so Windows QA completes without runaway resolver logging or Node heap exhaustion.
- Refined Vault/Companion public-key UX: Vault saved-wallet credentials now submit on Enter, Connect places the textual kpub below its QR, Scan QR receives the shared Back/Home navigation pair, and About no longer repeats the Vault wordmark; Companion Advanced now exposes View kpub with both QR and full text plus copy support.
- Unified Vault Web startup and Wallet → Switch / Add Wallet on the same persisted-wallet picker, with saved-wallet credential unlock and a single + add/import entry; moved Web signer/version copy to the app footer, made the Vault wordmark a Home control, moved Home beside iconized Back controls, normalized Wallet → Backup styling across Vault Web/Android/iOS, and kept recovery-word Continue enabled after Show All.
- Corrected Companion loading-screen state copy: startup node connection messaging is now reserved for the actual connection gate, wallet load/switch operations retain wallet-specific wording while balances refresh, and the loading-screen note is dynamically matched to the operation instead of always claiming the app is waiting for a node.
- Companion now uses an in-theme confirmation dialog for wallet unload instead of the browser-native confirmation prompt.
### KasKold migration
- Rebased KasKold on the hardened KasSigner 2.0 architecture while preserving upstream GPL attribution, historical provenance, and compatibility-critical legacy protocol/domain identifiers.
- Rebranded the product family as **KasKold Hardware**, **KasKold Companion**, and **KasKold Vault**, with canonical shared logo assets for firmware, Web, Android, iOS, and documentation.
- Enforced a strict watch-only boundary for **KasKold Companion Web/Android/iOS**: Companion manages kpubs and online wallet state, constructs transactions, transports signing requests, finalizes signed responses, and broadcasts, but cannot create/restore wallets, own private keys, or sign locally. Removed the prior Session/Persistent Hot Wallet product paths from every Companion surface.
- Added the shared Rust software-custody backend behind `vault-runtime` and dedicated **Vault Web/Android/iOS** applications. Vault apps own wallet creation/restore/public-account export, KSPT QR scan/review/explicit approval/signing, and signed-response framing. Vault Web contains no blockchain watcher/node/broadcast path; Android intentionally omits the `INTERNET` permission and iOS has no networking implementation.
- Retired the unqualified Waveshare target and its board-specific camera, SDHOST, touch, power, display, boot, diagnostic, partition, enclosure, release, HIL, and QA paths. CoreS3 remains the hardware-qualified production target; CoreS3 Lite shares the CoreS3 implementation profile but remains qualification-pending.
- Added automated KasKold branding, custody-boundary, Vault network-isolation, CoreS3 Lite profile, repository inventory, and security-evidence regression gates.
- Fixed the KasKold brand-audit gate so the security-guide generator's explicit compatibility wording is allowed only at its owned documentation source, while the same upstream wording remains rejected from ordinary UI/product surfaces.
- Regenerated the user-facing guide PDFs under KasKold/Companion names and updated build/release/developer documentation for the CoreS3 family.

### Security hardening
- Retired all pre-production KasKold PBKDF2 compatibility readers and migration paths. KasKold-owned password protection now accepts only authenticated Argon2id formats; old `KASDB004`, `KAS\x03`, and `KSWLT003` containers fail closed. PBKDF2 remains only for standards-mandated BIP39 seed derivation (HMAC-SHA512, 2048 rounds).

### Highlights
- Refined transaction-review UX: Vault Inspect now mirrors Companion’s technical card theme with metadata, UTXO/output cards, and totals; Companion QR Frame Hex inputs now auto-validate pasted frames and accept Enter without separate acceptance buttons.
- Polished Companion transaction review with the standard teal-accent card/status treatment, consistent secondary-button hover/focus behavior, and a guaranteed signing action: ordinary unsigned PSKBs show **Send to signer**, multisig work shows **Relay to next signer**, and ready transactions show **Finalize + broadcast**.
- Fixed Companion startup presentation so the loading surface is present from the first paint and remains until a real Kaspa wRPC call succeeds; the app no longer flashes before the loader, connection copy is no longer duplicated, and failed node attempts continue retrying behind the blocking loader instead of exposing an unusable UI.
- Added an older-Android camera fallback for Companion QR scanning: live `getUserMedia` remains preferred (with legacy WebKit/Mozilla aliases), while browsers that hide/omit live camera capture—commonly Chrome on non-HTTPS local origins—can invoke the device camera through an `image/*` capture input or choose an existing QR image for local jsQR decoding.
- Added non-TTY mutation-test progress reporting for managed launchers: fresh/incremental cargo-mutants runs now print periodic completed/total percentage, elapsed time, rolling throughput, estimated remaining time, outcome counts, reuse count, and the most recently completed mutant, with the same status persisted to `target/qa/mutation/mutation-progress.log`.
- Fixed native Windows ESP32-S3 QEMU bootstrap for the observed `3221225781` (`0xC0000135`) post-extraction failure: the setup now locates or self-provisions an MSYS2 MinGW64 runtime, installs the QEMU runtime DLL packages when needed, and places `mingw64\bin` on `PATH` before ESP-IDF validates `qemu-xtensa`, preventing the otherwise-valid emulator from being deleted as unusable.
- Improved Companion amount presentation: Send fees default to KAS and use a compact alternate-unit toggle instead of verbose “view in …” text, while the dashboard balance defaults to comma-grouped KAS with two decimal places and makes the KAS/SOMPI unit itself the exact-value toggle. Transaction and balance arithmetic continue to retain canonical integer sompi internally.
- Reworked native Windows QEMU failure reporting end-to-end: the QA master runner now captures the QEMU facade itself and replays all persisted logs on failure, the PowerShell test entrypoint runs the emulator harness directly instead of nesting through another script, records a PowerShell transcript, and prints exception type/category/source position/script stack, while the shared Windows QEMU harness owns setup/build/UART execution. This guarantees a concrete diagnostic even when a managed launcher suppresses a child PowerShell stream.
- Hardened native Windows QEMU QA so Project Repo Manager can no longer collapse emulator failures to a bare exit code: the QEMU PowerShell child is byte-streamed through the Make Python facade, mirrored live, persisted to `target/qa/qemu/windows-qemu.log`, emits explicit setup/build/guest-UART stage markers, avoids PowerShell 5.1 `NativeCommandError` promotion around the Python harness, and converts the remaining Rustup installer `exit` path into a catchable error.
- Updated the CoreS3 production flash regression to follow the refactored flashing ownership boundary: `make_tasks.py` is now verified as the public dispatcher while signed-release image and `espflash write-bin` policy assertions target the canonical `make_flash.py` implementation.
- Fixed firmware flashing from captured/non-terminal launchers such as Project Repo Manager: Make now resolves an unambiguous ESP/CoreS3 serial port without an interactive picker (or requires `PORT` when multiple devices remain ambiguous), always passes the selected port explicitly to `espflash`, flashes without raw-terminal mode in the captured launcher, then opens the interactive UART monitor in a separate Windows console without resetting the freshly flashed CoreS3. Real terminals keep the integrated `espflash flash --monitor` flow. Connected hardware tests share the same serial-port selection policy.
- Fixed native Windows QEMU QA startup and diagnostics: Make now passes the exact launching Python interpreter into native wrappers (including Python 3.14/Windows Python Manager installs), the PowerShell selector recognizes Python 3.14 directly, QEMU provisioning/build/UART output is streamed instead of discarded through `Out-Null`, setup verifies that the selected emulator actually advertises the ESP32-S3 machine, and failures now report the concrete setup/test error rather than collapsing to a bare `make: *** [qa] Error 1`.
- Fixed Web Vault startup for multiple persisted wallets: the welcome screen now renders each saved wallet by name, each wallet keeps its own encrypted ciphertext/credential metadata, saving another wallet preserves the existing saved-wallet inventory, and only the wallet selected by the user is restored into the in-memory signing runtime. Existing schema-1/schema-2 browser records are migrated on read. Also fixed native Windows firmware hash convergence parsing so `make flash BOARD=m5stack` can read the generated `EXPECTED_FIRMWARE_HASH` under Windows PowerShell 5.1.
- Companion dashboard polish: moved Tokens/History/Portfolio into the bottom of the Balance card, replaced the large Refresh Balance action with a compact accessible refresh icon in the card's top-right corner, and made Advanced → Broadcast Transaction return to Advanced when Back is pressed.
- Restored the Companion Web runtime function-coverage ratchet after the dashboard redesign by exercising the newly bound wallet/descriptor QR-import and transaction scanner/input handlers through the real browser event wiring; updated the Portfolio regression to the current consumer-facing "Load a wallet" error wording.
- Aligned the Companion custody-boundary regression and public documentation with the current **Multisig** startup label and Spend/Descriptor Management submenu, removing stale `Multisig / Multi-spend` terminology from consumer-facing docs and regenerated guides.
- Refined Companion wallet/network UX: changing the selected network now immediately rerenders only the saved kpubs for that network, the loaded-account action is consistently labeled **Unload kpub**, Broadcast Back/Home alignment is owned by the shared navigation row, Send/Receive are paired with directional icons, and Multisig Descriptor management can import descriptors by camera QR scan or uploaded QR image.
- Refined Companion transaction/privacy navigation: Stealth Fetch Announcements now inserts its manual-R controls safely alongside shared Back/Home navigation, the main Stealth screen again has Back/Home controls, Covenant++ categories open collapsed, Receive exposes an Advanced receive/change index selector, and loaded-wallet Multisig now opens a Spend/Descriptor Management hub with saved public descriptor reuse. Shared Back/Home controls now use an identical fixed height.
- Reconciled Companion header UI with the 14px readability floor and 50px header sizing contract, hid the saved-kpub startup prompt once selection is required, and added hover/focus feedback to both the Home logo and kaspa.stream explorer control while preserving the explorer glyph's slightly smaller visual footprint.
- Refined Companion stealth and transaction UX: stealth helper copy now flows naturally without forced line breaks, the redundant main Stealth Back/Home pair is removed, announcement fetching gives immediate busy/error feedback with null-safe event binding, testnet identity is shown as a smaller second line beneath connection status, multisig branch guidance names the KasKold signer explicitly, broadcast actions have clearer vertical spacing, and the kaspa.stream glyph is slightly smaller within its unchanged 50px click target.
- Made Linux QA dry-run/catalog inspection independent of `flock`, preserving mandatory release-workflow serialization for real executions while allowing Windows Git Bash parity tests to inspect the canonical catalog.
- Fixed the software Vault wallet-name boundary regression test so an accepted 64-byte rename remains the expected inventory value after rejected renames and wallet deletion; enlarged the Companion kaspa.stream SVG to a full 50px header visual with viewBox compensation so it matches the surrounding header icon scale.
- Refined Companion kpub management and software Vault consumer UX: empty saved-kpub lists are hidden, redundant import helper copy was removed, the kaspa.stream header link now uses the supplied SVG artwork, Vault onboarding defaults to 24 recovery words with a 12-word secondary choice, software wallet names support up to 64 UTF-8 bytes, recovery words can be shown all at once, success-status noise was removed, recovery/storage copy was simplified, About screens show the KasKold wordmark, and Web Vault menu controls share the Home-menu hover border treatment.
- Fixed the remaining native-Windows shared-QA catalog parity failures by invoking the Linux QA facade through a repository-relative POSIX path (`qa/linux/run-all.sh`) instead of passing Git Bash a `C:\...` backslash path; the shared test helpers now also surface captured stdout/stderr when the Linux facade fails.
- Consolidated the project Code of Conduct into `CONTRIBUTING.md` and removed the standalone `CODE_OF_CONDUCT.md` and root `NOTICE` files.
- Retired the Constellation browser explorer and all of its authored assets, generators, architecture checks, and QA wiring.
- Removed the obsolete `external/hardware` reference directory and retired the root/macOS installer facades; GNU Make is now the documented public developer interface across Linux, Windows, and macOS, while platform-specific installer helpers that remain under `scripts/` are internal implementation support.
- Updated the public tagline to **Keep your KAS, safe!**, added the KasKold wordmark to the main README, and replaced pre-production warning copy with the current production-oriented self-custody disclaimer and security guidance.
- Made shared repository Python QA diagnostics durable on Windows: verbose unittest output is mirrored to stdout and `target/qa/repository-python-qa/shared.log`, failures print a concise failing-test summary plus the log path, Python runs unbuffered under the Windows catalog runner, and every failed catalog step now prints an exact `make qa RESUME_FROM=<step>` command.
- Made native Windows QA self-provision the repository-pinned ESP Rust toolchain before hardware Cargo resolution and before resumable firmware unit/build/lint stages; missing host Rust or `espup` is installed automatically using the pinned versions instead of failing on `rust-toolchain.toml`.
- Fixed native Windows strict QA bootstrap so the pinned branch-coverage setup also provisions Node.js LTS with winget when `node` is missing, refreshes the current process PATH, and verifies the runtime before browser coverage starts.
- Standardized Companion header controls to a 50px visual height while keeping external-link glyphs at a balanced 32px inside those controls, enlarged online status/dot indicators, replaced the labeled watch-only divider with a single rule, added spacing between startup tools, raised all shared Companion microcopy to a 14px minimum across Web/Android/iOS, simplified kpub-entry helper copy/placeholders, and restyled Back to match the shared Home control.
- Retired the Companion donation popup and donation-specific assets/configuration; the header logo is now a Home control.
- Hardened Companion Web deployment cache coherence: deployable CSS, JavaScript, images, libraries, and every relative ES-module edge now share a deterministic content revision, preventing stale browser modules from being mixed with regenerated HTML. Optional settings/wallet event targets are null-safe so removed controls cannot abort sibling bindings.
- Removed the duplicate **Wallet → Recovery → Multisig Descriptor** entry. Multisig descriptor restore is now owned exclusively by **Wallet → Multisig → Descriptors → Restore from SD**, with view / backup / restore / delete management remaining there.
- Mirrored the authoritative hardware multisig descriptor navigation into Vault Web and the mobile Vault menus. Web Vault now stores public descriptor records by the active wallet multisig kpub, prompts before saving newly created/imported descriptors, and scopes view/backup/delete listings to the active wallet.
- Removed the retired BIP39 last-word calculator implementation/export from `offline-signer`. The six missed crypto mutants from the completed mutation run all targeted that dead calculator path (`complete_last_word_24`, `write_word_bits`, and `checksum_matches`), so those mutation sites no longer exist in the production crypto surface. BIP39 mnemonic generation/validation and standards-required PBKDF2 seed derivation remain unchanged.
- Fixed the hardware home grid so the **Scan QR**, **Wallet**, and **Settings** card icons use pure-black transparent backgrounds on the black cards, restored the dedicated Settings artwork on the home tile, and kept the Connect companion card on the original companion artwork path.
- Shortened the Connect watch-only export header to **COMPANION QR** so the title no longer clips on the device top rail.
- Completed the hardware multisig descriptor-management flow: newly created multisig descriptors prompt for immediate save, saved descriptors persist into device storage, and Wallet → Multisig now exposes a **Descriptors** menu for view / backup-to-SD / restore-from-SD / delete management. Descriptor listings remain filtered so only descriptors involving the currently open mnemonic wallet are shown.
- Reorganized Wallet backup/recovery navigation so **Backup** and **Recovery** are direct Wallet menu entries. Backup owns mnemonic/SeedQR/SD and advanced export methods; Recovery owns restore/import methods. Successful SD backups return to the menu that launched them.
- Restored wallets now begin with an explicit **Words / SeedQR / SD / Advanced** source picker. Mnemonic restores follow **source -> optional BIP39 passphrase -> wallet name -> Save Securely / Session Only**; XPrv/raw-key restores skip the inapplicable BIP39 step and use the same final storage choice. Session-only wallets remain non-serialized.
- Removed redundant recovery-word redisplay after mnemonic import and hardened navigation ownership/Back transitions so restore completion does not fall into `UI-NAV-01`.
- Replaced parallel Add Wallet booleans with an explicit `PendingAddWalletKind` state to keep the firmware within the strict Clippy boolean-structure policy.
- Fixed multisig review so proven P2SH change is excluded from the displayed send amount, while the hardware independently verifies descriptor-backed ownership before classifying change.
- Fixed multisig standard-fee planning and finalization for the signed transaction shape, including KIP-9 storage mass and threshold signature-script mass, so standardness fees match node requirements.
- Preserved exact partially signed KSPT relay payloads between hardware cosigners and corrected partial/complete status handling for M-of-N signing.
- Fixed testnet multisig branch discovery, next receive/change derivation, descriptor Back routing, and zero-balance guidance.
- Refactored the PSKT consensus-finalization boundary into smaller helpers while preserving owned-value semantics, consensus output construction, persistent-vault binding, and KIP-9 calculations.
- Qualified the iOS application path on macOS/Xcode; remaining meaningful hardware qualification gaps are non-CoreS3 ESP32-S3 variants.
- Kept the canonical production E2E requirements and versionless production-surface ratchet aligned with the current Wallet/Backup/Recovery UI.
- Added optional CoreS3 owner-authorized application firmware: an RSA-3072 owner key may be enrolled before Pop It! alongside the official Secure Boot authority, development builds simulate irreversible actions without eFuse writes, and owner-signed applications are verified by the vendor bootloader against the dedicated owner digest plus hardware anti-rollback before OTA selection.
- Separated normal production firmware from the destructive CoreS3 provisioning profile: `make release` omits Pop It!/owner-authority UI and boot-control staging, the dedicated secure-provisioning bootloader defers flash-encryption/Secure-Boot/anti-rollback eFuse transitions until explicit Pop It consent, and `make flash-release` flashes only an existing checksum-verified signed merged normal-release image without rebuilding, provisioning, or unsigned fallback.
- Restored the original owner-only CoreS3 Secure Boot policy as the distinct `secure-owner-only` profile: the owner RSA-3072 key signs the special boot chain, is enrolled as the sole live Secure Boot digest (slot 0), unused digest slots are revoked, Pop It cannot proceed without owner enrollment, and no vendor hardware signing authority remains trusted.
- Kept development/workflow-test firmware aligned with the provisioning UI feature split and added resumable full QA through `make qa RESUME_FROM=<stable-step-id>`, which reruns the named failed step and every later canonical QA stage.


A major architecture, security, and integration release. KasSigner 2.0 keeps the
hardware signer air-gapped while separating protocol, signing, firmware, watcher,
and host-integration responsibilities into reviewable crates. The release also
turns KasSee into a shared Rust/WASM runtime used by the browser and mobile
shells, adds a supported wallet-integration SDK, introduces optional encrypted
on-device wallet persistence, and substantially expands automated assurance.

### Added
- **Direct wallet integration SDK.** `kassigner-sdk` provides the supported
  network-free pair/prepare/complete/finalize flow for third-party wallets, while
  `kassigner-protocol` exposes lower-level PSKT/KSPT/QR primitives. Wallets pair
  directly with the hardware; KasSee is the reference consumer rather than an
  intermediary.
- **Optional encrypted wallet persistence.** Hardware users can choose
  **Always Start Fresh** for RAM-only operation or opt into device-bound encrypted
  wallet storage protected by the ESP32-S3 HMAC eFuse service plus the user's
  credential. Portable recovery remains the BIP39 mnemonic plus optional
  passphrase.
- **Expanded wallet model.** Up to 16 active slots can hold BIP39 mnemonic
  wallets, account XPrv wallets, or raw secp256k1 private keys, with explicit
  wallet selection, protection, activation, deletion, and recovery flows.
- **Shared KasSee runtime across browser and mobile.** KasSee Web remains the
  watch-only reference wallet; Android and iOS shells host the same Rust/WASM
  runtime with platform-native integration rather than independent wallet logic.
- **Session-bound KSPT v4 and standard PSKT interoperability.** Compact KSPT
  carries KasSigner-specific framing/network context, while standard PSKT remains
  ecosystem-compatible and does not gain a KasSigner network field. QR and SD
  signing share the canonical parser/signing path.
- **Richer transaction review.** Compact confirmation is the default, with an
  optional detailed review path for inputs, outputs, fees, ownership/change,
  lock time, multisig, covenants, stealth, and other supported transaction
  metadata before signing.
- **Broader hardware and runtime qualification.** ESP32-S3 QEMU vectors,
  connected-device workflow E2E, physical HIL tranches, browser real-node and
  funded-testnet flows, Android tests, fuzzing, mutation testing, coverage/CRAP,
  and reproducible-build evidence are integrated into the QA system.

### Changed
- **Repository architecture.** Security-sensitive logic is split into
  `offline-signer`, `shared-signer`, `signer-firmware-core`,
  `kassigner-protocol`, and related focused crates instead of accumulating in one
  firmware/application surface. Host/watch-only code cannot depend upward into
  private-key ownership.
- **KasSee transaction and node layers.** Amounts that participate in signing
  stay integer-safe end to end, public-node discovery follows the official Kaspa
  resolver pool and browser TLS policy, WebSocket lifecycles are bounded, and
  transaction construction/broadcast use the same stable WASM facade consumed by
  integration tests.
- **Entropy and key lifecycle.** Seed generation combines mandatory
  health-checked hardware RNG and camera entropy with additional board/timing
  context; signing, encryption, and seed creation fail closed when required
  entropy or key state is unavailable. Secret-bearing session state is wiped at
  ownership boundaries and on abandonment paths.
- **Firmware navigation and long-running work.** UI state ownership is explicit,
  blocking operations are supervised with liveness budgets, camera/SD resources
  have single owners, and firmware update now presents USB update guidance rather
  than reusing the transaction QR scanner.
- **Error presentation.** Device errors wrap by rendered pixel width over
  multiple lines instead of truncating by character count, preserving complete
  actionable messages on the 320x240 displays.
- **Build entrypoints.** GNU Make is the stable Linux/Windows/macOS contributor
  interface. Toolchains, Gradle, WASM generation, firmware builds, release
  packaging, and source-archive construction are pinned or verified and fail
  closed when required dependencies are missing.

### Fixed
- **Fuzz evidence ZIP timestamp hardening.** Fuzz-result archiving now writes deterministic ZIP metadata instead of inheriting filesystem mtimes, so extracted or synthetic files dated before 1980 cannot crash `make qa`.
- **CoreS3 PIN/password key audio feedback.** Credential-cue resume is now idempotent, so ordinary queued key-click feedback is no longer discarded on non-credential frames and continues to obey the persisted global mute/volume policy.
- **Initial WALLETS navigation chrome.** The WALLETS screen hides Back while startup wallet resolution has no active wallet, matching the existing fail-closed Back-navigation guard.
- **Offline signer warning hygiene.** `MAX_REDEEM_SIZE` is imported only by the KSPT wire-adapter unit tests that exercise the redeem boundary, keeping the production library warning-free without weakening the test.
- **Mutation boundary regressions.** Added exact boundary/oracle coverage identified by full-repository mutation testing: HD45 sorting verifies depth and child-number metadata move with encoded participants, current backup framing pins the exact header-plus-tag short-input boundary, and covenant dust folding preserves change at the KIP-9 minimum.
- **PSKT output derivation mutation baseline.** Corrected the output `bip32Derivations` mutation fixture to use the canonical keyed-object grammar, preserving MS45 hint coverage while allowing the unmutated `offline-signer` baseline to execute.
- **Mutation baseline compilation.** Corrected the survivor-regression tests so the fresh repository mutation baseline compiles: the crowdfunding WASM test now imports the intended bounded-hex helper from its contracts module, and the oracle heartbeat-empty assertion no longer requires `UtxoEntry: PartialEq`.
- **Mutation-test hardening.** Added targeted coverage for viable Rust mutation gaps identified across multisig descriptor parsing, encrypted-container framing, KSPT/PSKT boundaries, signed-KSPT threshold handling, transaction builders, covenant/shipping/vault/oracle/ZK paths, and exact amount/count limits. Equivalent/no-progress mutation sites were rewritten into checked or typed operations, and targeted boundary/round-trip tests distinguish the intended semantics without mutation exclusions.
- **iOS/macOS application qualification.** Qualified the iOS shell on macOS/Xcode with simulator-tested shared KasSee rendering, loopback HTTP framing/load-health checks, native App Lock test seams, weather-cover behavior fixes, XCTest/XCUITest coverage, and the focused iOS mutation campaign that killed all 85 discovered native-shell mutants. Added the iOS-only `scripts/mac/` setup/build/run entrypoints and native Make dispatch while keeping generated KasSee runtime output under `target/`.
- **Connected Receive E2E reachability.** Restored the implemented Receive address-control journey as an authoritative connected-device tranche, routes it through the production Home -> Wallet -> Receive controllers, and keeps host/Rust tranche registries synchronized so required runtime markers cannot remain orphaned behind unreachable harness code. Existing tranche numbers 1-10 remain stable; Receive is tranche 11.
- **Connected-device operation lifecycle parity.** The physical workflow E2E Connect KasSee probe now renders the queued loading surface exactly once and advances `Presented -> Running` through the same authoritative operation transition used by production before driving the real cooperative kpub derivation. This prevents the HIL harness from falsely tripping `OP-ORDER-01` by replaying the one-shot loading-render boundary.
- **Android mutation-test liveness.** App-lock coroutine tests now prove that authentication actually enters an in-flight state without waiting indefinitely for a callback that a mutant can suppress. Mutant-specific process timeouts after a green baseline are classified as killed mutants, allowing the full mutation campaign to continue while preserving the 100% score requirement.
- **Standard PSKT review/signing.** Standard PSKT no longer passes through the
  compact-KSPT network-trailer check. The selected wallet network is bound only
  to the in-memory review/signing context, leaving the PSKT wire format unchanged.
- **KasSee signed-PSKT completion.** Browser and funded-testnet flows use the
  supported SDK completion boundary and consume the serialized `psktHex` result,
  avoiding stale low-level WASM facade calls or field names.
- **Public-node integration.** HTTP/loopback clients request the resolver's
  `any` class while HTTPS clients request `tls` and require `wss://`; resolver
  exhaustion now reports the individual resolver failures rather than only a
  generic connectivity error.
- **Wallet-list workflow parity.** Connected-device wallet inventory tests and
  navigation now match the production ordering where **Add Wallet** precedes
  loaded wallet rows, preserving explicit activation semantics after deletion.
- **Android build and mutation qualification.** API-37 SDK and pinned Gradle
  discovery work from project/cache locations without requiring global Kotlin
  CLI tools. Generated KasSee assets participate in the real Gradle dependency
  graph so unit tests and mutation runs cannot consume their output before the
  sync task completes. Weather validation/cache behavior and the native app-lock
  lifecycle now have deterministic Robolectric coverage, including exact lock
  delay boundaries, concurrent/cancelled authentication, and privacy-cover state.
- **QEMU and hardware workflow parity.** Transaction touch vectors, firmware
  update/runtime probes, scanner ownership, connected reset isolation, and
  failure replay now track the same production controller semantics used on the
  device.

### Security
- **Fail-closed parser and signing boundaries.** Parsers enforce declared counts,
  framing/length limits, full-consumption rules, monetary bounds, ownership and
  derivation constraints before signing-sensitive state is reached.
- **Anti-klepto and transaction identity checks** are integrated into the
  supported signing flow, with transaction/reveal mismatches rejected rather
  than silently accepted.
- **Device-bound persistence does not replace mnemonic recovery.** The eFuse/HMAC
  binding protects local encrypted state; the mnemonic plus optional BIP39
  passphrase remains the durable cross-device recovery material.
- **Production architecture gates** prevent debug/measurement features, generated
  artifacts, host private-key access, and dependency inversions from entering
  release builds.
- **Release assurance** includes pinned toolchains, source inventory checks,
  deterministic flat archives, reproducible builds, signed release evidence,
  mutation/fuzz campaigns, critical-domain coverage thresholds, complexity/CRAP
  checks, and connected hardware/runtime qualification.

### Developer and test-suite cleanup
- Consolidated the Python regression suite
  into domain-oriented tests. Behavioral/security regressions remain, while
  duplicate source-shape locks, temporary build-metadata checks, and tests-of-tests are
  removed so the permanent suite describes product invariants rather than the
  implementation history of the refactor.
- Canonical architecture, feature-parity, fuzz, mutation, release, browser,
  mobile, QEMU, connected-device, and funded/real-node gates remain first-class
  QA entrypoints.

### Compatibility and validation notes
- All first-party crates/packages in this release are versioned **2.0.0**.
- Standard PSKT interoperability is preserved; KasSigner-specific network/session
  metadata remains in KSPT rather than extending PSKT.
- The 2.0.0 line has been hardware-tested on M5Stack CoreS3 and exercised
  through KasSee Web, Android, and the iOS app on macOS Sonoma with Xcode 16.2
  using an iPhone 16 Pro Simulator. iOS is therefore no longer a meaningful
  unresolved application-qualification gap. Waveshare boards and other ESP32-S3
  hardware variants remain unverified until independently tested; signed iOS
  Release plus physical-device smoke remains formal release evidence.
- The maintained hardware signer runs on consumer ESP32-S3 hardware; automated
  assurance complements independent review, physical attack testing, entropy
  characterization, and accumulated field evidence.

## [1.0.7]: 2026-08-27

An **auditability** release. The security-critical half of the firmware moves
into a separate crate that builds and tests on any host, so a reviewer needs no
hardware and no Xtensa toolchain to run the same known-answer tests the device
runs at boot. The parsers were then held against the rusty-kaspa 2.0.1
reference implementation and its own fixtures, which surfaced and closed a
real signing gap, and a defect in the release pipeline that had made the
published unsigned hashes meaningless was found and fixed.

### Added
- **`core/`, the `kassigner-core` crate**: key derivation, mnemonics, the
  transaction parsers and serializers, sighash, Schnorr, storage encryption
  and the FAT32 layer, as a `no_std` crate with no peripheral access.
  `cd core && cargo test`, 58 tests; the crate carries its own
  `rust-toolchain.toml` pinning 1.85.0, the host compiler the release build
  uses, and rustup fetches it on first run. The firmware
  consumes it as a path dependency and re-exports the old paths, so no call
  site changed. The two things it needs from hardware arrive through
  registration points that fail closed: no logger registered means nothing
  prints, and no entropy source registered means **no signature is produced**.
- **Fuzzing**: nine parser fuzz targets with one total function per parser,
  run three ways: a deterministic mutation smoke loop under plain
  `cargo test`, a cargo-fuzz project over the same bodies for coverage-guided
  runs, and CI on every push (`.github/workflows/core.yml`).
- **Vectors from the reference implementation**: the boot sighash set grows
  from 27 to 30, Bitcoin-versioned `xprv`/`xpub` are refused by all six import
  entry points, and the 45' multisig KAT reproduces the Go implementation's
  address. The V8 and V9 multisig hint vectors are now host tests, with a
  cross-format check that KSPT v4 and PSKB agree on every signed field and
  hint.
- **Lock time on the review screens**: a timelocked transaction shows
  "Locked until DAA n" or "Locked until YYYY-MM-DD HH:MM UTC" in orange on
  TX REVIEW, and a LOCKED marker on CONFIRM SEND. Zero lock time draws
  nothing, so existing screens are pixel-identical. The device discloses; it
  does not refuse.
- **The release build tests itself**: the Docker build now runs the core host
  tests before building any image, so a failing vector stops the release
  instead of shipping.

### Changed
- **One SD layer**: the two per-board FAT32 copies collapse into
  `core/fat32.rs` over a `BlockDevice` trait, keeping the stricter guard from
  each, and host-tested against an in-memory card image. FAT writes are
  batched per sector rather than per cluster (a 7-cluster file costs 2 writes,
  not 26), ordered so a power loss leaks clusters rather than leaving a live
  entry over reusable ones. Waveshare reuses a held card via CMD13+CMD7
  instead of re-initialising.
- **Camera lifecycle in one place**: the camera-state sets are defined once,
  the touch debounce lives on `AppData`, and every one of the 28 camera exit
  paths arms it at the exit: 25 through `leave_camera`, and three where
  `start_review` sets the next state itself and the exit arms the guard
  directly, each with a comment saying so. The Waveshare scan-exit
  freeze was the path the old per-board cleanup missed.
- **PSKB compatibility, on both sides of the QR**: an unset `sequence` signs
  as `u64::MAX` as the rusty-kaspa signer hashes it, an explicit value is
  signed as given, the lock time is the largest `minTime` across the inputs,
  and creator-role zero counts over populated arrays are read as unset.
  rusty-kaspa's own committed fixture now parses. KasSee follows the same
  rules, and gains a reachable paste and copy-hex control and an "already
  accepted" broadcast reply treated as the success it is.

### Fixed
- **Published unsigned hashes now stand for the real firmware.**
  `FIRMWARE_SIGNED` was a `const bool`, so with `false` the compiler could
  prove boot never reached the wallet and delete it: 244-271 kB stubs against
  904-912 kB signed, and a verifier rebuilding unsigned reproduced the stub.
  The flag is now read through `core::ptr::read_volatile`, a guarantee where a
  hint is not, and the release build refuses to ship an unsigned image that is
  not full-sized and within 64 KiB of its signed pair. Compare unsigned
  against unsigned.
- **The device could not sign a timelocked transaction, in either
  direction.** `minTime` was skipped on parse, so the device signed lock time
  0 while the sender's extractor built the requested value. The emitter had
  the same gap in mirror, writing `"minTime":null` on every input, so a
  returned bundle reconstructed to lock time 0 and a second multisig signer
  saw no lock time at all. Fail closed both ways, no funds at risk, but the
  capability did not exist. Both fixed, with a roundtrip test that pins it.
  KSPT was never affected.
- **An absent PSKB sequence signed as 0**, producing signatures reference
  wallets reject. Now `u64::MAX`, per the rules above.
- **A test in `ecies.rs` had never compiled**; the `cfg(test)` code was
  unbuildable before the crate split made it buildable, and the assertion is
  fixed.
- **A scanned transaction could halt the device.** Values were never bounded
  at parse time, so two outputs near `u64::MAX` overflowed the review sums and
  trapped before anything was signed. Both parsers now check each value and
  the running total against the consensus `MAX_SOMPI`. (a)
- **A covenant backup could be written corrupt**: the hex decode validated
  only the first eight characters, so garbage was saved and the failure would
  have surfaced at restore. (a)
- **The formatter declared space the FAT could not address**, 7.5 GiB behind a
  FAT covering about 4 GiB, and left a previous filesystem's chains live past
  sector 32. Geometry now comes from the card's CSD, both FATs are cleared,
  and every format write is read back. Cards formatted by 1.0.6 keep working;
  formatting a large card takes longer. (a)
- **Further hardening from the same passes**: a failed delete no longer passes
  silently before a same-name create; a duplicate derivation hint is refused;
  a seed backup word index outside the wordlist is refused; a third multisig
  config in one session is registered rather than dropped; an over-range
  redeem script is refused rather than truncated; the signing slot is claimed
  only once a mnemonic is present; the SD helpers bounds-check the caller's
  buffer; the Waveshare viewfinder repaints on the first back tap; and in
  KasSee the values that reach a signature are BigInt end to end. (a)

### Removed
- **`Install.sh`.** It downloaded the latest release over curl and flashed it
  with no checksum, no signature and no tag pin, on devices that at that
  point have no Secure Boot burned. That contradicted everything the
  reproducible-build design stands for. Build from source or flash a release
  binary whose hash you verified.
- **The single-PSKT envelope**, dead on both ends: nothing anywhere emits it
  and rusty-kaspa's own branch for it is `unimplemented!`.
- **Every GPIO edge-counting camera probe.** They aliased: a working camera
  read as a dead clock and vice versa. The real proof of a live camera is a
  full DMA frame and a decode, and the code now says so where the probes
  were.
- **The dead M5 SPI2 debug stub**, a 1 MHz path that was never wired in. The
  schematic shows the M5 socket is 1-bit SPI on the shared display bus, so
  the imagined fast path does not exist on this hardware.

### Security
- **Signing fails closed without entropy**: with no hardware source
  registered, `schnorr_sign` returns an error and produces no signature,
  pinned by a host test, rather than ever signing with a predictable nonce.
- **The signing keypair is written `0600`** by `gen-keypair` instead of the
  platform default.
- The build scripts pass the build configuration through verbatim and print
  which signing key, if any, they found; the embedded hash is read from the
  generated file rather than parsed out of logs.
- **Scratch buffers are cleared on every path, including the failures.** A
  caller cannot reach a callee's frame, so `base58check_decode` left a decoded
  xprv, private key included, in its own scratch; `import_xprv` the same. The
  session wipe now also covers the message being signed, the commit-reveal
  buffers that hold it on the heap, and the last parsed transaction. (a)

(a) Reported by [KodinglsFun](https://x.com/KodinglsFun); fixed in PRs #14
and #15.

### Known limitations
- A byte-diff of a signed image against an unsigned one is not confined to
  the signature region: the differing constants shift the compiler's output
  broadly. This is why verification compares unsigned against unsigned; a
  build where the code segments are byte-identical is on the roadmap.
- The lock-time screens disclose; they do not gate. A signer who ignores the
  orange text signs the lock time as given.

## [1.0.6]: 2026-08-18

A **multisig and hardening** release. Multisig moves to the Kaspa 45' scheme,
proven end to end on mainnet between two devices. Several security reviews of
v1.0.5 were answered: every finding was checked against the source and either
fixed, disputed with evidence, or declined with the reasoning recorded. What
shipped is below.

### Added
- **45' multisig**: cosigners derive at `m/45'/111111'/0'/<cosigner>/<chain>/<index>`,
  keys sorted so every implementation computes the same address, chain 1 for
  change. Create on device from scanned cosigner kpubs, co-sign between devices
  by QR, spend from several addresses in one transaction. The scheme is written
  up in [KIP: Multisig Wallet Conventions for Kaspa](https://github.com/kaspanet/kips/pull/39).
  Existing 44' wallets still load and spend; new wallets are 45' only.
- **Multisig change verification**: when a transaction claims an output as
  change, the device tries to reproduce it from a loaded descriptor that already
  reproduces one of the inputs. Verified is teal, unverifiable is orange with a
  `?`, and a claim the descriptor contradicts is marked FORGED and refused.
- **Descriptor backup**: the multisig descriptor is shown as a QR and can be
  saved to SD, plain or encrypted. A seed alone cannot find or spend multisig
  funds; back up seed and descriptor.
- **Multisig kpub export**: a separate, labelled `kpub Multisig QR` exports the
  45' key. The 44' export stays as the watch-only key. The two are
  byte-indistinguishable in form, so the label is the only distinction.
- **KSPT v4**: derivation hints ride the transaction so a device signs a
  multisig input without scanning its address table. Chosen by content: a
  single-sig transaction is byte-identical to before, and older firmware refuses
  the new version cleanly rather than reporting a corrupt scan.
- **Consensus sighash tests at every boot**: 27 vectors taken from the
  rusty-kaspa 2.0.1 consensus tests, all six sighash types and both transaction
  versions, run before the menu on every power-on and halt the device on
  divergence. See Fixed below for why this matters.
- **Secure Boot state on the verification screen**: five read-only eFuse bits
  shown so a user can see whether the unit is provisioned. (a)
- **KasSee multisig**: import a 45' descriptor, watch the wallet, pick UTXOs
  across addresses, consolidate, relay between cosigners, broadcast.
- **KasSee network layer reworked**: the public node is held for the session,
  failing resolvers are remembered and skipped, the WebSocket is pooled, a
  timeout drops the socket instead of counting as success, and history scans run
  spaced instead of all at once. Wallet load went from minutes to seconds on a
  wallet with deep history and the CORS noise is gone.

### Fixed
- **The sighash self-tests had never executed in any build.** They halted on
  the stack guard before reaching the test and nothing reported it. Moved to the
  heap, promoted into the boot known-answer set, and measured 27/27 on hardware.
- **Covenant binding validation**: a malformed `covenantId` could leave the
  field zeroed with the binding still active, or carry an attacker-chosen prefix.
  Both members are now required, range and duplicate checked, and a decode error
  rejects the transaction rather than warning. (a)
- **`covenantId` was dropped from the round trip** and covenant outputs lost
  their binding when re-emitted. Both restored.
- **Covenant spends were under-paying fees** and would have been rejected at
  broadcast; fee floor corrected, proven on mainnet.
- **PSKB round trip**: the device accepted more inputs than it could return.
  Emit buffer raised, a pre-flight check before any key operation, capacity from
  5 inputs to 9. SD transaction files were capped at 1,024 bytes in three places;
  the encrypted KSPT round trip could not complete; the emitted frame count could
  wrap above 255. All fixed, and a QR density that will not fit is greyed out
  with the reason shown.
- **Parser hardening**: declared counts are now checked, `{` and `[` are
  tracked separately with a depth ceiling, all duplicate keys are guarded, and
  both binary parsers require the buffer to be fully consumed. (a)
- **SD reads**: a short FAT chain and a circular FAT chain are now both
  detected and named on screen instead of returning a truncated file as success. (a)
- **KasSee amounts** above 2^53 sompi lost precision in `Number()`; all spend
  paths now use BigInt. (a)
- **QR decoder bounds**: three grid bounds added after host fuzzing of
  `rqrr_nostd`, one reachable at real capture geometry. Decode rates unchanged.
- **Multi-frame QR limit** raised from 40 to 64 frames, matched between KasSee
  and firmware. (a)
- **Multisig signing was doing hundreds of derivations per input**: the hinted
  key was derived once per input and once per cosigner position. Hoisted; signing
  is now effectively independent of N.
- **A created 45' wallet did not sort its cosigners** and produced an address no
  other implementation computes; the kpub export still emitted 44' after
  creation moved to 45'; the output serializer stripped every output's
  derivation map; a multisig transaction matching no key still emitted a
  signature. All fixed and verified on two devices.
- **The descriptor QR was drawn under signed-transaction overlays.**
- **The camera XCLK check reported a dead clock on a working device.**

### Security
- Several security reviews of v1.0.5 answered in full. Every claim was verified
  against the code before anything changed; several were refuted from source.
  What was fixed is in this entry; the reasoning behind what was declined is in
  [SECURITY.md](SECURITY.md).
- **Backup KDF stays at PBKDF2-HMAC-SHA256, 100,000 rounds, by decision.** A
  six-fold increase buys under three bits against rented GPUs; the salt and the
  password are where the security is. The container reserves a KDF id for a
  memory-hard replacement.
- **Integer overflow checks** now enabled on the KasSee release profile. (a)
- **Measurement features cannot reach a shipped build**: every diagnostic flag
  is a compile error together with `production`.
- **Hardware RNG min-entropy measured for the first time** (SP 800-90B, offline)
  and health checks enforced on every draw: a degraded window refuses to sign,
  encrypt or generate a salt.

(a) Reported by [KodinglsFun](https://x.com/KodinglsFun) in a review of v1.0.5.

### Known limitations
- A 45' PSKB from an external coordinator that carries no derivation hints
  cannot yet be signed; KasSee always writes them, so this affects other
  coordinators only.
- Multi-frame QR transfers still carry no session identifier. Every mixed
  assembly we can construct fails the parse, so the practical effect is a
  failed scan, but universal rejection is not proven; the device review
  screen remains the control on what is signed.
- The multisig descriptor is a second secret with the same backup requirement as
  the seed. Losing it loses access to the funds.

## [1.0.5]: 2026-08-03

A **security and hardening** release. A full security review of the codebase
was answered; this release closes most of what it found. It also adds a second
way to hide a seed backup inside a photograph, and fixes three defects that made
the existing one identifiable.

Two of the findings date from the start of the project and are described in the
Security section below.

### Added
- **Picture carrier for seed backups**: a second way to hide an encrypted seed in
  a JPEG, this time in the image's own compressed data rather than in its metadata.
  Choose at export:
  - **Descriptor** (the existing carrier) survives re-saving the photo, and is
    destroyed if anything strips metadata, which messaging apps and most social
    platforms do routinely.
  - **Picture** (new) ignores metadata stripping entirely, and is destroyed if the
    photo is re-compressed.
- **EXIF template for photos with no metadata**: screenshots and messaging-app
  downloads have no EXIF at all. Rather than leaving a two-tag block that no camera
  would produce, the device now synthesises a plausible software-export profile.
  It deliberately claims no camera make or model, because a fabricated camera
  identity can be contradicted by the photo's own compression parameters.
- **Camera and QR scanning reworked**: many rounds of work on the capture and
  decode path, alongside a hardware change on the Waveshare board. The visible
  result is a smoother viewfinder: capture, display and decoding used to share a
  single CPU core, so the preview froze for the length of every decode attempt.
  The ESP32-S3's second core was sitting idle, and decoding now runs there, so
  the image keeps moving while a scan is in progress.
- **Structural entropy health tests**: the hardware RNG is now checked for
  *structure*, not only for being stuck. A free-running counter, a stuck half-word
  and a stuck register are all refused. Boot logs report `stuck n/32 mono false`.

### Fixed
- **Steganography artifacts were identifiable three ways**: an audit hid one
  backup among 200 photographs and found it every time, with no false positives:
  a fixed text string at the head of every artifact, an EXIF tag count no camera
  produces, and a segment order no encoder writes. All three are closed and the
  same test now finds nothing. The photo's own camera metadata. Make, model, date,
  thumbnail. Is preserved intact rather than discarded.
- **Re-exporting onto the same photo left the previous encrypted seed in the file.**

### Security
- **The hardware random number generator had never been read.** It was addressed at
  the wrong location for this chip and returned zeros on every device since the
  project started. Found by measurement, not by inspection.

  **This does not mean seeds from earlier versions rested on nothing.** Seed
  generation mixes eight camera captures into the entropy pool, and the camera
  carried it while the RNG contributed nothing. But the per-pixel health checks
  that verify those captures actually varied shipped in this release, not before:
  on 1.0.0 through 1.0.4 the camera check was satisfied by the capture buffer
  pointer being non-null and never tested the data. So for those releases the
  camera contribution is unverified rather than absent, and users holding
  significant funds on an automatically generated seed from that era should
  consider migrating. It is rated Critical because a redundant source silently
  returning zeros for the life of a project is exactly the failure that must
  never go undetected.
- **Releases 1.0.0 through 1.0.4 carry signatures that cannot be verified.** The
  signing tool computed the challenge incorrectly, so no BIP-340 verifier accepts
  them. **This affects only the check that a downloaded firmware file is authentic.**
  It never touched transaction signing, key derivation or funds. Those use a
  separate, correct code path, and every release signed transactions normally.
  Both sides are now anchored to a published test vector, checked at every boot.
- **Radio lockdown was not doing what it claimed.** It wrote to the wrong register,
  so the WiFi/Bluetooth power domain stayed energised from reset, and on M5Stack
  neither lockdown phase ran at all. **Nothing was transmitted:** the firmware
  contains no network stack, no drivers and no radio initialisation, so there is
  nothing on the device capable of using those radios. The defect left a powered
  peripheral where the design called for an unpowered one. Defence in depth that
  was not actually in place. Rather than an open radio.
- **Verification codes widened from 4 bytes to 8.** The firmware attestation and
  the transaction payload code are compared by a human against another screen.
  32 bits can be brute-forced by the very attacker they exist to catch; 64 cannot.
- **Constant-time key derivation**: BIP32 child-key comparison and reduction no
  longer branch on secret values.
- **Anti-glitch counter now detects order, not just count**: the previous version
  could be satisfied by skipping one stage and gaining another elsewhere.
- **Entropy failures refuse to sign** rather than silently falling back to a
  deterministic nonce.
- **Secrets wiped on drop** for mnemonics and extended public keys.
- **KasSee no longer publishes wallet state on `window`**: the derived addresses,
  UTXO set and pending transaction are no longer reachable by page scripts.

### Known limitations
- Backup password stretching is still PBKDF2. A memory-hard replacement is
  designed but deferred, so a weak backup password can be attacked offline.
  Use a strong one, and a strong passphrase.
- Multi-frame QR transfers still carry no session identifier. Every mixed
  assembly we can construct fails the parse, so the practical effect is a
  failed scan, but universal rejection is not proven; the device review
  screen remains the control on what is signed.

## [1.0.4]: 2026-07-02

The **Covenants++ (cov++)** release. KasSee builds covenant transactions; KasSigner
reviews and signs them air-gapped; KasSee broadcasts. The same
unsigned-build → sign-offline → broadcast flow, now for programmable covenants on
**Kaspa Toccata** (script introspection, `OP_CAT`, `OP_ZK_PRECOMPILE`). Exercised on
the TN10 test network.

### Added
- **Covenant suite (KasSee)**: build, fund, and spend a family of on-chain covenants:
  - **Piggy Bank**: save toward a goal or deadline; break it open to withdraw.
  - **Time-Locked Savings**: lock funds until a date; no early access, not even by you.
  - **Dead Man's Switch**: heir inherits after inactivity; a heartbeat resets the timer.
  - **Allowance**: a beneficiary withdraws up to a cap, with a cooldown between withdrawals.
  - **Spending Limit**: a per-withdrawal cap with cooldown, across the whole balance.
  - **Merkle Whitelist**: spend only to an approved set, proven with a Merkle proof (`OP_CAT`).
  - **Direct Channel**: payment channel with arbiter dispute resolution.
  - **Oracle**: release on an oracle attestation.
  - **PayJoin**: anonymous payment covenant.
  - **Commit-Reveal**: MEV-resistant inscriptions.
  - **Private Swap**: atomic swap via adaptor signatures: no preimage, no on-chain link.
- **ZK Price Oracle (KasSee)**: live KAS/USD sourced from Pyth + Wormhole and proven on-chain with a zero-knowledge proof; ambient read plus pay-to-refresh.
- **Stealth payments (KasSee)**: dual-key stealth addresses (ECDH with view tags) so anyone can pay you without linking payments to your public address; send, scan, and an optional stealth indexer for recovery.
- **Covenant-aware PSKB signing (KasSigner)**: the KSPT format gains v3 (u16 redeem length for larger covenant scripts) and a covenant-binding flag (`0x04`): outputs carry a `covenant_id` and auth-input index, parsed and preserved through the sign round-trip. The signer recognizes the P2SH covenant redeem scripts and signs the matching input.
- **On-device covenant review (KasSigner)**: a transaction spending a covenant P2SH is labelled as such on the confirm screen, and every output is shown with its amount and its bech32 destination. Before any of that, the redeem script supplied by the host is checked to hash to the P2SH commitment in the UTXO being spent, and an input whose script does not match is reported as unrecognised and left unsigned. The device does not decode covenant parameters such as recipient, cap, timelock or heir.
- **ECIES (KasSigner, `wallet/ecies.rs`)**: encrypt-to-pubkey / decrypt-with-key via ECDH + BLAKE2B-256 + AES-256-GCM (33-byte ephemeral pubkey, 12-byte nonce, AEAD tag), for stealth / recovery payloads.

### Changed
- **KasSee WASM refactor**: split `lib.rs` (7291 → ~1,190 lines) and `kspt.rs` into per-feature modules (adaptor / stealth / oracle-mb / vault / covenant / zk, plus the `kspt_*` covenant-builder modules). All `wasm-bindgen` export names and behaviour unchanged.
- **KasSee tooling**: crate/module documentation, `rustfmt.toml`, a CI workflow, and SPDX / repository Cargo metadata; kassee crate version aligned to 1.0.4.

## [1.0.3]: 2026-04-16

### Added
- **Menu & Export restructure**: Tools reorganized into Seed Tools / Import-Export / Single Signature / Multisig; Export into Seed Backup / Watch-Only / Signing Keys / Steganography, with a distinct icon per item.
- **Sign TX screen** gains "EXP. KPUB" and "SCAN PSKB" buttons (PSKB replaces KSPT in the step guide).
- **Sign-message SD save** prompts for a filename (auto-incremented `SG…TXT`) instead of overwriting a fixed file.
- **SeedQR numeric mode** for standard compliance (12-word → V2 25×25, 24-word → V3 29×29).
- **Expanded entropy sources**: SYSTIMER, eFuse MAC + unique ID, idle timing; camera sensor noise remains primary.
- **HD multisig address browser** (v1.1.0 foundations): navigate the shared cosigner address series on `MultisigShowAddress`; index is RAM-only.
- **UX polish**: SIGNER/FRAMES badges on multi-frame QR, unified multi-QR layout, single-sig skips the density picker, unlimited change-chain address browsing (on-demand derivation).

### Fixed
- **CRITICAL: Waveshare seed generation was deterministic**: every entropy source returned zeros (TRNG at the wrong register, camera reading stale PSRAM, SYSTIMER unlatched); the pool was SHA-256 of zeros on every generation. Fixed by reading the DMA write buffer, latching SYSTIMER, and mixing eFuse chip-unique data.
- **CRITICAL: all change addresses rendered as `kaspa:qqqqq…`**: the change chain was never derived; all three derive paths now populate `change_pubkey_cache`.
- **Multisig P2SH mismatch across devices**: own-key select now uses the account-level x-only pubkey (matching `import_kpub()`), so both devices build byte-identical scripts and the same P2SH address.
- **Multisig SD workflow**: descriptor buffer-overflow panic fixed (parse from the read buffer, no undersized copy); descriptor/address loads no longer route through the signed-TX pipeline; keyboard full-screen flashing removed (partial redraws); the trash button on file lists now deletes; M5 QR progress dots no longer hidden by the viewfinder.
- **Navigation & UX**: dead-space blink eliminated across menus and dialogs (redraw only on state change); context-aware back buttons; delete-active-seed auto-activates the next slot; instant sign-message feedback.

### Changed
- Zero clippy warnings (auto + manual fixes; targeted `#[allow]`s for embedded patterns).
- Labels: "Phone" → "Wallet" on kpub export; outputs are 1-indexed in the QR view.

## [1.0.2]: 2026-04-13

### Added: Device Firmware
- **cam_dma camera pipeline**: new DMA-based 480×480 YUV422 capture for Waveshare, replacing DvpCamera. Direct SYSTIMER register reads for QR decode performance timing.
- **OV2640 runtime auto-detect**: Waveshare now probes sensor ID at boot; OV2640 wide-angle supported alongside OV5640 (`camera_ov2640.rs`, `cam_dma.rs`)
- **kpub multi-frame QR export**: choose 2/3/4 frames, auto-cycle or manual navigation, save to SD, import from SD. New states: `ExportKpubFrameCount`, `ExportKpubModeChoice`, `ExportKpubPopup`, `KpubScannedPopup`, `SdKpubFileList`, `SdKpubFilename`
- **Signed QR frame size choice**: `ShowQrFrameChoice` lets user pick single vs multi-frame signed KSPT export
- **Multisig address SD save**: `MultisigSaveAddrAsk` state with optional encryption
- **SD overwrite confirmation**: generic `sd_overwrite_next`/`sd_overwrite_back` state machine prompts before overwriting existing files
- **SD file helpers**: extracted `sd_file_exists()`, `build_filename_83()`, `write_file_to_sd()`, `generate_trng_nonce()` as reusable functions
- **Multi-frame QR buffers expanded**: `MF_BUF` 2KB→5KB, `MF_RECEIVED`/`MF_FRAG_SIZE` 8→20 slots for larger KSPT payloads
- **Account-level PSKT signing fallback**: when address-level key doesn't match, tries account xonly pubkey (`acct.public_key_x_only()`)

### Fixed: Device Firmware
- **CST816D touch sensitivity**: threshold 0x28→0x50, low-power scan 0x10→0x20, auto-sleep disabled. Fixes ghost touches on Waveshare.

### Code Quality
- **Clippy cleanup**: zero warnings on `clippy::all` for both bootloader and KasSee WASM
- Inlined 38 format args, removed 9 unnecessary casts, added digit separators
- Eliminated 3× `Vec::clone()` in UTXO selection (sort in place, consume by value)
- QR SVG generation: `write!()` instead of `&format!()`: zero allocation per module
- `ws_rpc_call`: `.take()` instead of `.clone()` on WebSocket result
- `funded_addresses`: counts unique script_public_keys by reference
- Removed 7 redundant `#[allow(dead_code)]` directives
- 36 well-documented pedantic-tier `#[allow]` directives in `main.rs` for embedded patterns
- Removed dead code: `key_rect()` in pin_ui, `_word_idx` in sdcard_ws
- Removed orphaned zero-width text steganography code from `features/stego.rs` (unused constants, templates, `decode_stego_text()`, `contains_stego()`): JPEG EXIF stego uses base64, not ZW characters

### KasSee Web
- **Donate card**: rebuilt with fully inline styles, no CSS conflicts with app screens
- **Broadcast → Donate flow**: after successful TX, user sees donate card before dashboard
- **UTXO selection fix**: sort in place + consume by value; sweep now takes top 5 UTXOs by size
- Fixed `manifest.json`, `lib.rs`, `Cargo.toml` version strings to 1.0.2
- Orphan file cleanup: removed stale WASM copies and leftover CSS
- Three-way sync verified (GitHub, gh-pages, source repo)

### QR Decoder
- **rqrr no_std fork**: replaced custom per-platform decoders (`decoder_ws.rs`, `decoder_m5.rs`) with `rqrr_nostd`, a no_std zero-dependency fork of rqrr 0.10.1
- Supports V1 to V13, all ECC levels, full Reed-Solomon error correction
- Single-pass accept. Rqrr's RS verification replaces the old 5-pass voting (Waveshare) and 3-consecutive match (M5Stack) heuristics
- Unified `rqrr_decode()` in `camera_loop.rs` for both platforms
- Deleted `bootloader/src/qr/decoder_ws.rs` and `bootloader/src/qr/decoder_m5.rs`

### Infrastructure
- Bootloader `Cargo.toml` version bumped to 1.0.2
- Docker build tags updated to v1.0.2
- **Version cleanup**: removed hardcoded version strings from filenames, titles, and docs; splash screen now reads version dynamically from `CURRENT_VERSION`

### Hardware
- **OV2640 wide-angle camera**: full driver + DMA pipeline for Waveshare 24-pin connector
- Evaluated camera modules (OV2640, OV5640, OV3660, GC2145) for Waveshare ESP32-S3 24-pin connector


## [1.0.1]: 2026-03-31

### Milestone: First Air-Gapped Multisig on Kaspa Mainnet
- **P2SH multisig**: fund and spend from M-of-N Pay-to-Script-Hash multisig addresses
- **Co-signing flow**: device A signs partial → QR → device B adds signature → fully signed
- **Two co-signing modes**: direct device-to-device QR, or via KasSee relay
- TX `8a6652fb...`: first P2SH multisig funding on Kaspa mainnet (air-gapped)
- TX `d1ffdb9f...`: first P2SH multisig spend (2-of-2, direct device-to-device)
- TX `2b53e35a...`: second P2SH funding (reversed kpub order, sorted keys verified)
- TX `2b718bd5...`: second P2SH multisig spend (2-of-2, via KasSee relay)

### Added: Device Firmware
- **P2SH script detection** (`OP_BLAKE2B OP_DATA_32 <hash> OP_EQUAL`) in transaction analysis
- **Redeem script** field on transaction inputs for P2SH round-trip
- **v2 KSPT serializer/parser** carries redeem scripts between signers
- **KSPT v1 flags 0x02**: optional redeem script per input for P2SH spending
- **ShowQR sig status overlay**: "PARTIAL 1/2" (orange) or "FULLY SIGNED 2/2" (teal)
- **Multi-frame v2 KSPT detection** in camera. Previously only single-frame v2 was recognized
- **QR frame padding**: last frame padded to minimum 20 bytes for reliable scanning
- **"No seed loaded"** warning replaces generic "TX Cancelled" when signing without a seed
- **BIP85 auto-load**: derived child seed loads into slot immediately after derivation
- **BIP85 success sound**: plays "tururi" (success) instead of "bip" (task_done)
- **Home button** on SD format warning screen (was dead zone)
- **Click sound** on back/home during format warning
- **SD backup delete** with hold-to-confirm (matches seed delete UX: CANCEL left, DELETE right, HOLD 4s)
- **SD file list** fingerprint matching ("Seed #1", "Seed #2" labels)
- **SD progress bars** on seed restore decrypt and xprv import
- **Pre-signing size check**: rejects transactions exceeding 1024-byte buffer with "Too many inputs! N inputs. Max 5. Compound first."
- **KSSN hex dump** as single line (was multi-line, required manual cleanup)
- **Hex buffer overflow** handled gracefully with warning (no panic)

### Fixed: Device Firmware
- **Sighash**: All sub-hashes and final digest now use keyed Blake2b-256 with `TransactionSigningHash` domain key (was unkeyed)
- **Output hash**: Added `script_len` (u64 LE) prefix before script bytes in `hash_output`
- **Schnorr challenge**: Switched from plain `SHA256(R||P||msg)` to BIP-340 tagged hash `SHA256(tag||tag||R||P||msg)`
- **Change address signing**: `find_address_index_for_pubkey` now searches both receive (m/.../0/x) and change (m/.../1/x) chains; returns `(index, is_change)` tuple; all 3 callers updated
- **No JPEG on SD loop**: stego export now returns to menu instead of looping
- **Import from SD "Saving"**: all read operations now show "Loading" screen
- **Multisig slot label overlap**: "Slot N" moved above delete button
- **MAX_SCRIPT_SIZE**: bumped from 64 to 170 bytes (supports up to 5-of-5 multisig)
- **QR frame payload**: reduced from 103 to 53 bytes for reliable device-to-device scanning
- "Wrong passphrase" → "Wrong password" on SD import failure
- Remaining Spanish comments translated to English

### Added: KasSee Web
- **KasSee Web**: browser-based watch-only companion wallet (Pure Rust → WASM)
  - Import kpub via QR scan or paste
  - Derive receive and change addresses
  - Track UTXOs and balance via Kaspa node (public or custom)
  - Build unsigned KSPT transactions
  - Fee estimation via GetFeeEstimate RPC with low / normal / priority levels
  - Send Max (sweep all UTXOs)
  - Broadcast signed transactions from KasSigner
  - UTXO explorer with manual selection
  - Address list with tap-to-verify and long-press-to-copy
  - Address verification with QR + derivation path
  - Animated QR frame indicator for multi-frame scanning
  - P2SH multisig address creation and multisig spend transactions
  - Custom node connection via Settings (WebSocket)
  - WebSocket retry logic on connection drops
  - Storage mass awareness (KIP-9/Crescendo): warns < 0.2 KAS
  - Camera QR scanner (kpub, signed TX, descriptors)
  - PWA installable on mobile
  - Sorted pubkeys. Deterministic P2SH addresses regardless of kpub input order
  - v2 KSPT broadcast. Parses multisig signatures, builds P2SH sig_script
  - GPL v3 license headers on all source files
  - Zero clippy warnings

### Verified on Mainnet
- TX `2faa58b2...`: 1-input, 1-output (first air-gapped broadcast)
- TX `450e2e2d...`: 1-input, 1-output (fee logic)
- TX `35013c16...`: 1-input, 1-output (storage mass)
- TX `277517da...`: 3-input, 1-output (multi-UTXO across receive + change chains)

## [1.0.0]: 2026-03-28

### Added
- Air-gapped Kaspa offline signing device: 100% Rust, no_std, no network stack
- BIP39 seed generation (12/24 words) from hardware TRNG + camera + ADC entropy
- BIP39 passphrase (25th word) support with hidden wallet derivation
- BIP32 HD key derivation (Kaspa path m/44'/111111'/0')
- BIP85 child mnemonic derivation (deterministic child wallets)
- Schnorr signing (secp256k1) for Kaspa transactions
- KSPT (KasSigner Packed Transaction) scanning, review, and signing
- Message signing with address keys (type or load from SD)
- M-of-N multisig address generation, co-signing, and wallet descriptor export
- Change address detection in TX review (flags OWN and CHANGE outputs)
- Multi-seed management in RAM (up to 16 slots, never persisted to flash)
- Dice roll seed generation (verifiable entropy, 99 rolls)
- Steganographic backup. Encrypted seeds hidden in JPEG EXIF on SD card
- AES-256-GCM encrypted SD card backup with PBKDF2 key derivation
- CompactSeedQR import/export (SeedSigner compatible)
- Standard SeedQR and Plain Words QR export
- QR code scanning via camera with multi-frame confirmation
- KRC-20 token transaction detection during TX review
- kpub export for watch-only wallets
- xprv encrypted export to SD card
- ESP32-S3 Secure Boot V2 (RSA-3072 ROM verification)
- Software-level Schnorr firmware signature verification at every boot
- Radio lockdown (WiFi, Bluetooth, USB OTG disabled at boot)
- JTAG disabled post-boot
- Panic handler with SRAM zeroization
- SD card format with hold-to-confirm safety (4-second red button)
- Reproducible builds via Docker
- Live display mirror. Stream screen to Mac/PC via serial for presentations
- Cross-platform build environment checker (tools/setup_check.rs)

### Hardware Support
- **Waveshare ESP32-S3-Touch-LCD-2**
  - ST7789T3 320x240 display (SPI)
  - CST816D capacitive touch with hardware gestures (I2C)
  - OV5640 5MP camera (DVP)
  - SDHOST SD card controller (native 1-bit mode, PLL clock)
  - Battery ADC monitoring (GPIO5)
  - Secure Boot V2 ready (eFuse)

- **M5Stack CoreS3 / CoreS3 Lite**
  - ILI9342C 320x240 display (SPI)
  - FT6336U capacitive touch (I2C)
  - GC0308 QVGA camera (DVP, Y-only grayscale)
  - Bitbang SPI SD card
  - AW88298 I2S speaker with volume control
  - AXP2101 PMU + AW9523B IO expander
  - Battery gauge via PMU

### Code Quality
- 80 source files, ~42,900 lines of Rust
- Zero compiler warnings on both platforms (clippy clean)
- 1,549 lines of dead code removed during pre-release audit
- All comments in English
- Zero TODO/FIXME comments remaining
- Targeted per-module `#[allow]` directives (no blanket crate-level suppression)
- GPL v3.0 license header on every source file
- Module description headers on all source files
