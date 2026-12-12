//! Privacy-pairing custody adapter.

use offline_signer::derivation::{bip32, kip22};

use crate::{HotWallet, HotWalletError};

impl HotWallet {
    /// Answer a Companion pairing request with keys of this wallet's own
    /// address scheme; a request for the other scheme is refused.
    pub fn privacy_pairing_response(&self, request: &[u8]) -> Result<Vec<u8>, HotWalletError> {
        if self.raw_key_bytes().is_some() {
            return Err(HotWalletError::UnsupportedForWalletType);
        }
        let scheme = self.address_scheme();
        if let Some(account) = self.account_key() {
            return offline_signer::privacy_pairing::respond(account, scheme, request)
                .map_err(|_| HotWalletError::CryptoOperationFailed);
        }
        let seed = self.seed_bytes()?;
        let mut account = if scheme.is_hidden_key() {
            kip22::derive_account_key(seed, 0)?
        } else {
            bip32::derive_account_key(seed)?
        };
        let response = offline_signer::privacy_pairing::respond(&account, scheme, request)
            .map_err(|_| HotWalletError::CryptoOperationFailed);
        account.zeroize();
        response
    }
}
