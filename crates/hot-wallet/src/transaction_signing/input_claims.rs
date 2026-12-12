//! Input-amount claims for the transactions a software Vault signs.
//!
//! Kaspa's sighash commits to the amount of the input being signed but not to
//! the amounts of the transaction's other inputs. A host that understates a
//! different input in each of two signing sessions can show the user a small
//! fee twice, then combine the two sessions' valid signatures into one
//! transaction that pays far more. The M5 keeps a durable ledger of the amounts
//! it signed under and refuses any claim that contradicts one; a software Vault
//! admits claims into the same ledger here, and its shell saves the ledger
//! between sessions.

pub use offline_signer::transaction::input_claims::{
    ClaimConflict, InputClaimLedger, ENCODED_LEN as INPUT_CLAIM_LEDGER_LEN,
};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::{transaction_codec::parse_transaction, HotWallet, HotWalletError};

const CLAIM_KEY_DOMAIN: &[u8] = b"KasKold/Vault/input-claims/wallet-key/v1";

impl HotWallet {
    /// Admit every input amount the transaction in `wire` claims, or none of
    /// them: an amount that contradicts one this wallet signed under before
    /// refuses the transaction and leaves `ledger` unchanged.
    pub fn admit_input_claims(
        &self,
        ledger: &mut InputClaimLedger,
        wire: &[u8],
    ) -> Result<(), HotWalletError> {
        let parsed = parse_transaction(wire)?;
        let key = self.input_claim_key()?;
        ledger
            .admit(&key, &parsed.transaction)
            .map(|_| ())
            .map_err(HotWalletError::InputClaimConflict)
    }

    /// A key only this wallet's secret yields, so the saved ledger's tags
    /// reveal nothing about its outpoints to anyone without that secret. A
    /// recovery phrase and the account XPrv it exports hold the same keys, so
    /// both derive this from the account key and share one record of claims.
    fn input_claim_key(&self) -> Result<Zeroizing<[u8; 32]>, HotWalletError> {
        let mut hasher = Sha256::new();
        hasher.update(CLAIM_KEY_DOMAIN);
        match self.raw_key_bytes() {
            Some(raw_key) => hasher.update(raw_key),
            None => self.with_account_key(|account| {
                hasher.update(account.private_key_bytes());
                hasher.update(account.chain_code_bytes());
                Ok(())
            })?,
        }
        Ok(Zeroizing::new(hasher.finalize().into()))
    }
}
