//! Stealth-scan custody adapter.
//!
//! Protocol math lives in `offline-signer::stealth`; this module only hands it
//! the wallet's account key (a raw private key has none).

use crate::{HotWallet, HotWalletError};

impl HotWallet {
    pub fn stealth_scan_request(&self, request: &[u8]) -> Result<Vec<u8>, HotWalletError> {
        self.with_account_key(|account| {
            offline_signer::stealth::scan_request(account, request)
                .map_err(|_| HotWalletError::CryptoOperationFailed)
        })
    }
}
