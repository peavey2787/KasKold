//! A SeedQR scanned while a multisig key waits is restored as a new wallet:
//! its BIP39 passphrase, name, address type and storage come first, and the
//! setup then resumes at the key that was waiting, still empty.

use super::MultisigContext;
use crate::controllers::TouchInput;
use crate::runtime::input::AppState;

const BUTTON_X: u16 = 160;
const NO_PASSPHRASE_Y: u16 = 143;
const KEY_OK: (u16, u16) = (295, 210);
const STANDARD_Y: u16 = 142;
const SESSION_ONLY_Y: u16 = 142;
/// Entropy of a 12-word wallet that is not in the multisig fixture.
const SEEDQR_ENTROPY: [u8; 16] = [0x3c; 16];

/// The camera is open for `key_idx`. Restores a compact SeedQR as a Standard
/// wallet kept for this session, expects the wallet picker for the same key,
/// then goes Back and reopens the camera for it.
pub(super) fn exercise(ctx: &mut MultisigContext<'_, '_, '_>, key_idx: u8) -> bool {
    crate::runtime::interactions::camera_loop::workflow_process_seed_payload(
        &SEEDQR_ENTROPY,
        true,
        ctx.ad,
        ctx.display,
        ctx.delay,
    );
    let reserved = usize::from(ctx.ad.wallet.seeds.pending_add_wallet_slot);
    if ctx.ad.navigation.app.state != AppState::PassphraseChoice
        || !ctx.ad.wallet.seeds.pending_add_wallet_is_restore()
        || ctx.ad.wallet.seeds.multisig_wallet_return() != Some(key_idx)
        || ctx.ad.wallet.seeds.seed_mgr.find_free() != Some(reserved)
        || !restore_as_standard(ctx)
        || !resumes_key(ctx, key_idx, reserved)
    {
        return false;
    }
    if ctx.tx_touch(TouchInput::new(20, 20, true)) != Some(true)
        || ctx.ad.navigation.app.state != (AppState::MultisigAddKey { key_idx })
        || ctx.tx_touch(TouchInput::new(BUTTON_X, 112, false)) != Some(true)
        || ctx.ad.navigation.app.state != AppState::ScanQR
    {
        return false;
    }
    log!("KASKOLD_WORKFLOW_TESTS: MULTISIG SEEDQR RESTORE RESUMES KEY PASS");
    true
}

/// No BIP39 passphrase, a name, Standard (the words' existing type), and
/// "Use for This Session Only".
fn restore_as_standard(ctx: &mut MultisigContext<'_, '_, '_>) -> bool {
    if seed_touch(ctx, TouchInput::new(BUTTON_X, NO_PASSPHRASE_Y, false)) != Some(true)
        || ctx.ad.navigation.app.state != (AppState::WalletNameEntry { purpose: 3 })
    {
        return false;
    }
    ctx.ad.wallet.seeds.pp_input.reset();
    for byte in b"Cosigner SeedQR" {
        ctx.ad.wallet.seeds.pp_input.push_char(*byte);
    }
    if seed_touch(ctx, TouchInput::new(KEY_OK.0, KEY_OK.1, false)) != Some(true)
        || ctx.ad.navigation.app.state != AppState::AddressTypeChoice
        || !crate::runtime::interactions::persistence::restoring_recovery_phrase(ctx.ad)
    {
        return false;
    }
    crate::runtime::interactions::persistence::workflow_handle_address_type_choice(
        TouchInput::new(BUTTON_X, STANDARD_Y, false),
        ctx.ad,
        ctx.display,
        ctx.delay,
    ) == Some(true)
        && ctx.ad.navigation.app.state == AppState::StorageFinalizeChoice
        && crate::runtime::interactions::persistence::workflow_handle_finalize_choice(
            TouchInput::new(BUTTON_X, SESSION_ONLY_Y, false),
            ctx.ad,
            ctx.display,
            ctx.delay,
        ) == Some(true)
}

/// The restored wallet is saved in the slot its restore held, as Standard, and
/// the multisig key it interrupted is offered again, still empty.
fn resumes_key(ctx: &MultisigContext<'_, '_, '_>, key_idx: u8, reserved: usize) -> bool {
    let seeds = &ctx.ad.wallet.seeds;
    let multisig = &ctx.ad.signing.multisig;
    ctx.ad.navigation.app.state == (AppState::MultisigPickSeed { key_idx })
        && !seeds.has_pending_add_wallet()
        && seeds.multisig_wallet_return().is_none()
        && usize::from(seeds.seed_mgr.active) == reserved
        && seeds.active_source.mnemonic_word_count() == Some(12)
        && !seeds.seed_mgr.active_address_scheme().is_hidden_key()
        && multisig.draft == crate::runtime::data::MultisigDraft::Assembling
        && multisig.creating.slot_empty(usize::from(key_idx))
}

fn seed_touch(ctx: &mut MultisigContext<'_, '_, '_>, input: TouchInput) -> Option<bool> {
    crate::runtime::interactions::seed::handle_seed_touch(ctx.ad, ctx.display, ctx.delay, &mut || {}, input)
}
