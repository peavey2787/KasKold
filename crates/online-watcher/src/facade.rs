use crate::{
    account::{
        balance::{self, BalanceInfo},
        utxo::UtxoEntry,
    },
    account::{bip32, paired},
    contracts::covenant::script_terms,
    network::{queries, submission},
    transaction_builder, WalletData,
};
use std::vec::Vec;

/// The single online business facade. Browser bindings translate arguments
/// into these operations; focused modules retain derivation, RPC, planning,
/// serialization, and broadcast algorithms.
#[derive(Debug, Default, Clone, Copy)]
pub struct WatchWallet;

impl WatchWallet {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    pub fn import_account(&self, kpub: &str, network_prefix: &str) -> Result<WalletData, String> {
        bip32::import_kpub(kpub, network_prefix)
    }

    pub fn import_raw_account(
        &self,
        payload: &[u8],
        network_prefix: &str,
    ) -> Result<WalletData, String> {
        bip32::import_kpub_raw(payload, network_prefix)
    }

    /// Watch a hidden-key wallet through the first address batch a KasKold
    /// pairing answered with.
    pub fn import_paired_account(
        &self,
        batch: &paired::HiddenKeyBatch,
        network_prefix: &str,
    ) -> Result<WalletData, String> {
        paired::import_batch(batch, network_prefix)
    }

    /// Extend a paired hidden-key wallet with a later batch from the same
    /// signer account.
    pub fn extend_paired_account(
        &self,
        wallet: &WalletData,
        batch: &paired::HiddenKeyBatch,
        network_prefix: &str,
    ) -> Result<WalletData, String> {
        paired::append_batch(wallet, batch, network_prefix)
    }

    pub async fn synchronize_balance(
        &self,
        wallet: &WalletData,
        websocket_url: &str,
    ) -> Result<BalanceInfo, String> {
        let utxos = queries::utxos::fetch_all(websocket_url, wallet).await?;
        balance::summarize_balance(wallet, &utxos)
    }

    pub async fn synchronize_utxos(
        &self,
        wallet: &WalletData,
        websocket_url: &str,
    ) -> Result<Vec<UtxoEntry>, String> {
        queries::utxos::fetch_all(websocket_url, wallet).await
    }

    /// Fetch a complete wallet UTXO set for manual coin control by reconciling
    /// bounded address batches instead of relying on one aggregate node reply.
    pub async fn synchronize_utxos_complete(
        &self,
        wallet: &WalletData,
        websocket_url: &str,
    ) -> Result<Vec<UtxoEntry>, String> {
        queries::utxos::fetch_all_complete(websocket_url, wallet).await
    }

    pub async fn build_transaction(
        &self,
        wallet: &WalletData,
        destination: &str,
        amount: u64,
        fee: u64,
        websocket_url: &str,
    ) -> Result<String, String> {
        transaction_builder::create_send(wallet, destination, amount, fee, websocket_url).await
    }

    pub async fn build_selected_transaction(
        &self,
        wallet: &WalletData,
        destination: &str,
        amount: u64,
        fee: u64,
        indices: &[usize],
        websocket_url: &str,
    ) -> Result<String, String> {
        transaction_builder::create_send_selected(
            wallet,
            destination,
            amount,
            fee,
            indices,
            websocket_url,
        )
        .await
    }

    pub async fn build_consolidation(
        &self,
        wallet: &WalletData,
        fee: u64,
        websocket_url: &str,
    ) -> Result<String, String> {
        transaction_builder::create_consolidation(wallet, fee, websocket_url).await
    }

    pub async fn build_multisig_transaction(
        &self,
        request: transaction_builder::MultisigTransactionRequest<'_>,
        websocket_url: &str,
    ) -> Result<String, String> {
        crate::multisig::require_signer_descriptor(request.descriptor_text)?;
        kaspa_portal::transaction::builder::create_multisig(
            &crate::network::client(websocket_url)?,
            request,
        )
        .await
    }

    pub fn build_pskb_with_utxos(
        &self,
        wallet: &WalletData,
        destination: &str,
        amount: u64,
        fee: u64,
        selected: Vec<UtxoEntry>,
    ) -> Result<String, String> {
        transaction_builder::create_pskb_with_utxos(wallet, destination, amount, fee, selected)
    }

    pub fn verify_message(
        &self,
        public_key: &[u8; 32],
        message_hash: &[u8; 32],
        signature: &[u8; 64],
    ) -> Result<bool, String> {
        Ok(kaspa_portal::crypto::schnorr::schnorr_verify(
            public_key,
            message_hash,
            &kaspa_portal::crypto::schnorr::SchnorrSignature { bytes: *signature },
        )
        .is_ok())
    }

    pub async fn finalize_and_broadcast(
        &self,
        signed_envelope_hex: &str,
        websocket_url: &str,
    ) -> Result<String, String> {
        let transaction = verified_pskt(signed_envelope_hex)?;
        self.submit_verified(&transaction, websocket_url).await
    }

    /// Finalize a signed PSKT/PSKB and submit it in place of the unconfirmed
    /// transaction it double-spends.
    pub async fn finalize_and_replace(
        &self,
        signed_envelope_hex: &str,
        websocket_url: &str,
    ) -> Result<String, String> {
        let transaction = verified_pskt(signed_envelope_hex)?;
        submission::replace(websocket_url, &transaction.to_consensus()?).await
    }

    pub async fn broadcast(
        &self,
        signed_transaction_hex: &str,
        websocket_url: &str,
    ) -> Result<String, String> {
        let bytes =
            hex::decode(signed_transaction_hex).map_err(|error| format!("Invalid hex: {error}"))?;
        let transaction = kaskold_protocol::companion::verify_complete_kspt(&bytes)?;
        self.submit_verified(&transaction, websocket_url).await
    }

    /// Verify a covenant invite or stored record against its redeem script and
    /// return, as JSON, the terms read from that script.
    pub fn verified_covenant_terms(
        &self,
        covenant_type: &str,
        redeem_script_hex: &str,
        address: &str,
        network: &str,
        attestation_statement: &str,
    ) -> Result<String, String> {
        script_terms::verified_terms_json(
            covenant_type,
            redeem_script_hex,
            address,
            network,
            attestation_statement,
        )
    }

    /// Only the opaque verified token reaches the node, so nothing decoded after
    /// authorization can be broadcast.
    async fn submit_verified(
        &self,
        transaction: &kaskold_protocol::companion::VerifiedTransaction,
        websocket_url: &str,
    ) -> Result<String, String> {
        submission::submit(websocket_url, &transaction.to_consensus()?).await
    }
}

/// Verify every signature of a complete PSKT/PSKB before any consensus bytes
/// leave the Companion.
fn verified_pskt(
    signed_envelope_hex: &str,
) -> Result<kaskold_protocol::companion::VerifiedTransaction, String> {
    kaskold_protocol::companion::verify_complete_pskt(
        signed_envelope_hex,
        kaskold_protocol::Network::Mainnet,
    )
    .map_err(|error| format!("PSKT cryptographic verification failed: {error}"))
}

#[cfg(test)]
mod unit_tests;
