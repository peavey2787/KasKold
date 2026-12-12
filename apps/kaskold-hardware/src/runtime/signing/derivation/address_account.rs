// KasKold — Air-gapped offline signing device for Kaspa
//! The account behind a wallet's addresses, standard or hidden-key (KIP-22).

use super::{derive_slot_account_key_with_checkpoint, derive_slot_seed_with_checkpoint, zeroize_seed};
use crate::runtime::data::AppData;
use crate::wallet::seed_manager::SeedSlot;

/// The account a slot's addresses come from: the KIP-22 account of a
/// hidden-key recovery phrase, otherwise the slot's BIP44 account. Address
/// keys sit at the same `chain/index` beneath either one.
#[inline(never)]
pub(crate) fn derive_slot_address_account_with_checkpoint(
    slot: &SeedSlot,
    checkpoint: &mut (impl FnMut() + ?Sized),
) -> Result<offline_signer::derivation::bip32::ExtendedPrivKey, &'static str> {
    if !slot.address_scheme.is_hidden_key() {
        return derive_slot_account_key_with_checkpoint(slot, checkpoint);
    }
    let mut seed = derive_slot_seed_with_checkpoint(slot, checkpoint)?;
    checkpoint();
    let account = offline_signer::derivation::kip22::derive_account_key(&seed.bytes, 0);
    zeroize_seed(&mut seed.bytes);
    checkpoint();
    account.map_err(|_| "Account key derivation failed")
}

/// The active wallet's address account; see
/// [`derive_slot_address_account_with_checkpoint`].
#[inline(never)]
pub(crate) fn derive_active_address_account_with_checkpoint(
    ad: &AppData,
    checkpoint: &mut (impl FnMut() + ?Sized),
) -> Result<offline_signer::derivation::bip32::ExtendedPrivKey, &'static str> {
    let slot = ad.wallet.seeds.seed_mgr.active_slot().ok_or("No active wallet")?;
    derive_slot_address_account_with_checkpoint(slot, checkpoint)
}
