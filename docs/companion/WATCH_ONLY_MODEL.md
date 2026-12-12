[KasKold](../../README.md) › [Documentation](../README.md) › [Companion](COMPANION.md) › Watch-only model

# Companion Watch-Only Model

All three Companion applications have one custody model: **Watch Only - no private keys**.

- Public input: kpubs, addresses, descriptors, network state, unsigned/signing-request data, signed responses.
- Allowed online actions: balances/history, transaction construction, multisig/multi-spend, covenants, signing-request transport, finalization, broadcast.
- Forbidden custody actions: wallet creation, mnemonic restore, private-key storage, seed derivation, local signing, software signer unlock.

The repository enforces this structurally: Companion Web cannot depend on `hot-wallet`, `vault-runtime`, or `offline-signer`; Android/iOS Companion shells cannot contain native persistent software-wallet stores. Signing code belongs to Vault/Hardware.

## Hidden-key wallets

A hidden-key (KIP-22) wallet receives and keeps change only at `kaspa:p…` addresses, so the chain sees a script hash and no key until an address first spends. Companion watches one of two ways:

- **Pair with KasKold (recommended).** Companion shows a one-frame pairing request; the signer answers with 20 receive and 20 change addresses and the key behind each, and Companion checks every address against its key before watching it. When the addresses run low, **Add addresses from KasKold** asks the same signer for 20 more. No key that can derive further addresses leaves the signer.
- **`hkpub1:` watch key.** It derives every address of the wallet, so anyone who sees it can link them all. The signer and Companion both warn before it is shown or used.

The dashboard privacy indicator reads **Private**, **Coins exposed** (an address has spent once, so its key is public: move its coins to a fresh hidden address) or **Watch key shared**, and its **?** button explains each state. A spend takes every coin at a hidden-key address together, so no coin stays behind at an address whose key is already public.

The same recovery words hold different coins as a hidden-key wallet and as a standard one. If a restored wallet shows none of the coins it had, it was probably restored with the other address type: the coins are still on chain, at the other type's addresses. Restoring asks which type the wallet already used (`kaspa:p…` hidden key, `kaspa:q…` standard; wallets from other apps and older KasKold wallets are standard). To fix it, restore the words again with the right type. The device holds the same words and passphrase only once, so delete the wrongly restored wallet there first.
