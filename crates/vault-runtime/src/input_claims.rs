//! The software Vault's record of the input amounts it has signed under.
//!
//! [`VaultRuntime::approve`] admits a request's input amounts into this ledger
//! before it signs anything, and refuses a request whose amounts contradict an
//! earlier signing (see `hot_wallet::HotWallet::admit_input_claims`). The
//! record outlives the process only through its shell: the shell saves
//! [`VaultRuntime::input_claims`] after every approval, before it shows the
//! response, and hands the saved ledger back through
//! [`VaultRuntime::load_input_claims`] before the next.
//! Locking the Vault keeps the ledger; it holds only tags keyed by each
//! wallet's secret, never outpoints or amounts.

use hot_wallet::INPUT_CLAIM_LEDGER_LEN;

use super::{VaultRuntime, VaultRuntimeError};

impl VaultRuntime {
    /// The ledger encoded for the shell to save.
    #[must_use]
    pub fn input_claims(&self) -> Vec<u8> {
        let mut encoded = [0u8; INPUT_CLAIM_LEDGER_LEN];
        self.input_claims.encode(&mut encoded);
        encoded.to_vec()
    }

    /// Replace the ledger with one the shell saved earlier. A ledger that no
    /// Vault could have saved is refused and the current one kept.
    pub fn load_input_claims(&mut self, encoded: &[u8]) -> Result<(), VaultRuntimeError> {
        let encoded: &[u8; INPUT_CLAIM_LEDGER_LEN] = encoded
            .try_into()
            .map_err(|_| VaultRuntimeError::InvalidInputClaims)?;
        self.input_claims
            .decode_from(encoded)
            .map_err(|_| VaultRuntimeError::InvalidInputClaims)
    }

    /// Admit the input amounts `transaction` claims under the active wallet.
    pub(crate) fn admit_input_claims(
        &mut self,
        transaction: &[u8],
    ) -> Result<(), VaultRuntimeError> {
        let index = self.active_wallet.ok_or(VaultRuntimeError::Locked)?;
        let wallet = self.wallets.get(index).ok_or(VaultRuntimeError::Locked)?;
        wallet
            .admit_input_claims(&mut self.input_claims, transaction)
            .map_err(VaultRuntimeError::Custody)
    }
}
