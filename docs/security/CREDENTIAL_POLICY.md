# Credential policy

## UX invariant: PIN ≥ 4 digits or password ≥ 6 characters

This is an owner decision. Do not raise these minimums, add rules about which characters a password must contain, or remove the PIN option.

- **A choice:** when saving a wallet, users pick a **PIN** or a **password**. This applies to the device and the Web Vault alike.
- **PIN:** 4–12 digits.
- **Password:** 6–128 characters, with no letter, number or symbol requirements.
- **Why:** unlocking has to be smooth. A wallet its owner is unwilling to unlock is a wallet nobody uses.
- **Single source:** the policy is defined in one place, `crates/shared-signer/src/credential_policy.rs`.
  - The device and `hot-wallet` (Web Vault) enforce it from there.
  - `apps/kaskold-vault-web/web/js/vault_bytes.js` mirrors it only so the form can explain a rejection.
- **Opening existing ciphertext:** passwords typed for this (`validate_entered_password`) are bounded by length only. Backups sealed under older rules stay openable.

## What protects a short secret

On the device, a short PIN is backed by more than its length:

- the device-bound key;
- retry delays;
- the attempt limit that wipes the wallet.

Ciphertext that leaves the device has none of this protection, and that includes Web Vault browser storage and exported backup files. That ciphertext rests on Argon2id alone. Users who want strong offline protection for an exported file should choose a longer password, but the product must not require one.
