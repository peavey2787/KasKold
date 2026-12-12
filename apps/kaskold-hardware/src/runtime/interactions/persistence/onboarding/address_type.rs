//! Address-type stage: a recovery-phrase wallet chooses hidden-key (KIP-22)
//! or standard addresses before it is stored. New words are recommended
//! hidden keys; restored words are asked which type they already used.

use shared_signer::address_scheme::AddressScheme;

use super::{show_rejection, AppData, BootDisplay, ErrorSound, TouchInput, BUTTON_X, FRESH_BUTTON_Y, SAVE_BUTTON_Y};

/// Whether the words at Address Type were restored rather than created.
/// Restored words hold coins only at addresses of the type they already
/// used, so they are asked that type instead of being recommended one.
pub(crate) fn restoring_recovery_phrase(ad: &AppData) -> bool {
    ad.wallet.seeds.pending_add_wallet_is_restore() || super::finalize::staged_onboarding_mnemonic(ad)
}

pub(super) fn handle_address_type_choice(
    input: TouchInput,
    ad: &mut AppData,
    display: &mut BootDisplay<'_>,
    delay: &mut esp_hal::delay::Delay,
) -> Option<bool> {
    if input.is_back {
        let route = back_route(ad);
        crate::runtime::effects::route(ad, route);
        return Some(true);
    }
    let scheme = touched_scheme(input)?;
    if !choose_address_scheme(ad, scheme) {
        show_rejection(display, delay, "Address type unavailable", 1_500, ErrorSound::Silent);
        return Some(true);
    }
    let adding_generated = ad.wallet.seeds.has_pending_add_wallet() && !ad.wallet.seeds.pending_add_wallet_is_restore();
    let route = if adding_generated {
        ad.wallet.seeds.clear_pending_wallet_protection();
        crate::runtime::navigation::route!(StorageProtectionChoice)
    } else {
        crate::runtime::navigation::route!(StorageFinalizeChoice)
    };
    crate::runtime::effects::route(ad, route);
    Some(true)
}

#[cfg(feature = "workflow-test-auto")]
pub(crate) fn workflow_handle_address_type_choice(
    input: TouchInput,
    ad: &mut AppData,
    display: &mut BootDisplay<'_>,
    delay: &mut esp_hal::delay::Delay,
) -> Option<bool> {
    handle_address_type_choice(input, ad, display, delay)
}

/// Back from the address type: to the name of a restored wallet, otherwise
/// to the recovery-word acknowledgement.
fn back_route(ad: &AppData) -> crate::runtime::navigation::UiRoute {
    if restoring_recovery_phrase(ad) {
        return crate::runtime::navigation::route!(WalletNameEntry { purpose: 3 });
    }
    crate::runtime::navigation::route!(StorageRecoveryAcknowledgement)
}

fn touched_scheme(input: TouchInput) -> Option<AddressScheme> {
    if !BUTTON_X.contains(&input.x) {
        return None;
    }
    if FRESH_BUTTON_Y.contains(&input.y) {
        Some(AddressScheme::HiddenKey)
    } else if SAVE_BUTTON_Y.contains(&input.y) {
        Some(AddressScheme::Standard)
    } else {
        None
    }
}

/// A wallet not yet stored takes `scheme` when it is. A first wallet whose
/// words were stored before this screen takes it now and is activated again,
/// so no key or address derived for the other type outlives the choice.
fn choose_address_scheme(ad: &mut AppData, scheme: AddressScheme) -> bool {
    if ad.wallet.seeds.has_pending_add_wallet() || !ad.wallet.seeds.seed_loaded {
        ad.wallet.seeds.seed_mgr.set_pending_address_scheme(scheme);
        return true;
    }
    let active = usize::from(ad.wallet.seeds.seed_mgr.active);
    ad.wallet.seeds.seed_mgr.set_slot_address_scheme(active, scheme)
        && crate::services::wallet_session::activate_slot(ad, active).is_ok()
}
