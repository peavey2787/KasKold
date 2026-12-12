//! Hidden-key (KIP-22) wallets watched by the address batches a KasKold
//! pairing answers with, so no watch key ever leaves the signer.

pub use kaskold_protocol::HiddenKeyBatch;

use kaskold_protocol::WalletData;

pub fn import_batch(batch: &HiddenKeyBatch, prefix: &str) -> Result<WalletData, String> {
    kaskold_protocol::companion::import_hidden_key_batch(batch, prefix)
}

pub fn append_batch(
    wallet: &WalletData,
    batch: &HiddenKeyBatch,
    prefix: &str,
) -> Result<WalletData, String> {
    kaskold_protocol::companion::append_hidden_key_batch(wallet, batch, prefix)
}
