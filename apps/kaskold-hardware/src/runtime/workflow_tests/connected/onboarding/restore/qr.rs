use crate::{runtime::input::AppState, runtime::interactions::TouchInput, wallet::seed_manager};

use super::{begin_restore, choose_no_passphrase, finish_restored_session, name_restored_wallet, RestoreIo, BUTTON_X};

pub(super) fn standard_seedqr(ctx: &mut RestoreIo<'_, '_, '_>) -> bool {
    if !begin_restore(ctx) || ctx.source_touch(1) != Some(true) || ctx.base.ad.navigation.app.state != AppState::ScanQR
    {
        return false;
    }
    let invalid = [b'0'; 48];
    scan_seed(ctx, &invalid, false);
    if ctx.base.ad.navigation.app.state != AppState::ScanQR {
        return false;
    }
    let mut indices = [0u16; 24];
    indices[11] = 3;
    let mut encoded = [0u8; 96];
    let length = seed_manager::encode_seedqr(&indices, 12, &mut encoded);
    scan_seed(ctx, &encoded[..length], false);
    if ctx.base.ad.navigation.app.state != AppState::PassphraseChoice
        || !choose_no_passphrase(ctx)
        || !name_restored_wallet(ctx, b"SeedQR 12")
        || !finish_restored_session(ctx, 12)
    {
        return false;
    }
    log!("KASKOLD_WORKFLOW_TESTS: RESTORE STANDARD SEEDQR INVALID/VALID 12 PASS");
    true
}

pub(super) fn compact_seedqr(ctx: &mut RestoreIo<'_, '_, '_>) -> bool {
    if !begin_restore(ctx)
        || ctx.source_touch(3) != Some(true)
        || ctx.advanced_touch(0) != Some(true)
        || ctx.base.ad.navigation.app.state != AppState::ScanQR
    {
        return false;
    }
    let invalid = [0u8; 15];
    scan_seed(ctx, &invalid, true);
    if ctx.base.ad.navigation.app.state != AppState::ScanQR {
        return false;
    }
    let entropy = [0u8; 32];
    scan_seed(ctx, &entropy, true);
    if ctx.base.ad.navigation.app.state != AppState::PassphraseChoice
        || !choose_no_passphrase(ctx)
        || !name_restored_wallet(ctx, b"SeedQR 24")
        || !finish_restored_session(ctx, 24)
        || !home_seedqr_restore(ctx)
    {
        return false;
    }
    log!("KASKOLD_WORKFLOW_TESTS: RESTORE COMPACT SEEDQR INVALID/VALID 24 PASS");
    true
}

/// A SeedQR scanned from Home starts an Add Wallet restore. Nothing is stored
/// until the passphrase, the name, the address type the words already use and
/// the storage are chosen, and the saved wallet keeps the chosen type.
fn home_seedqr_restore(ctx: &mut RestoreIo<'_, '_, '_>) -> bool {
    let zone = crate::ui::layout::HOME_GRID_ZONES[1];
    if !crate::runtime::interactions::menu::handle_connected_root_probe(
        ctx.base.ad,
        zone.x + zone.w / 2,
        zone.y + zone.h / 2,
    ) || ctx.base.ad.navigation.app.state != AppState::ScanQR
    {
        return false;
    }
    scan_seed(ctx, &[0x5a; 16], true);
    let reserved = usize::from(ctx.base.ad.wallet.seeds.pending_add_wallet_slot);
    if ctx.base.ad.navigation.app.state != AppState::PassphraseChoice
        || !ctx.base.ad.wallet.seeds.pending_add_wallet_is_restore()
        || ctx.base.ad.wallet.seeds.seed_mgr.find_free() != Some(reserved)
        || !choose_no_passphrase(ctx)
        || !name_restored_wallet(ctx, b"Home SeedQR")
    {
        return false;
    }
    if crate::runtime::interactions::persistence::workflow_handle_finalize_choice(
        TouchInput::new(BUTTON_X, 142, false),
        ctx.base.ad,
        ctx.base.display,
        ctx.base.delay,
    ) != Some(true)
        || ctx.base.ad.navigation.app.state != AppState::SeedList
        || ctx.base.ad.wallet.seeds.has_pending_add_wallet()
        || usize::from(ctx.base.ad.wallet.seeds.seed_mgr.active) != reserved
        || ctx.base.ad.wallet.seeds.active_source.mnemonic_word_count() != Some(12)
        || !super::super::active_wallet_is_hidden_key(ctx.base.ad)
    {
        return false;
    }
    log!("KASKOLD_WORKFLOW_TESTS: RESTORE HOME SEEDQR ADDRESS TYPE OK");
    true
}

fn scan_seed(ctx: &mut RestoreIo<'_, '_, '_>, payload: &[u8], compact: bool) {
    crate::runtime::interactions::camera_loop::workflow_process_seed_payload(
        payload,
        compact,
        ctx.base.ad,
        ctx.base.display,
        ctx.base.delay,
    );
}
