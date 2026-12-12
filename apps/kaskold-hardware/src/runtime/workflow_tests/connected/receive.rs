use crate::{
    hw::{display::BootDisplay, touch::TouchZone},
    runtime::{data::AppData, input::AppState},
};
use esp_hal::{delay::Delay, i2c::master::I2c, Blocking};

struct ReceiveContext<'ctx, 'display, 'hal> {
    ad: &'ctx mut AppData,
    display: &'ctx mut BootDisplay<'display>,
    i2c: &'ctx mut I2c<'hal, Blocking>,
    delay: &'ctx mut Delay,
    list: [TouchZone; 4],
    up: TouchZone,
    down: TouchZone,
}

impl ReceiveContext<'_, '_, '_> {
    fn touch(&mut self, x: u16, y: u16) -> bool {
        let input = crate::runtime::touch_dispatch::physical_touch_input(x, y);
        crate::runtime::interactions::export::handle_export_touch(
            crate::runtime::interactions::export::ExportTouchContext {
                ad: &mut *self.ad,
                boot_display: &mut *self.display,
                delay: &mut *self.delay,
                liveness: &mut || {},
                i2c: &mut *self.i2c,
                list_zones: &self.list,
                page_up_zone: &self.up,
                page_down_zone: &self.down,
                input,
            },
        )
        .unwrap_or(false)
    }

    fn redraw(&mut self) {
        super::redraw_step(&mut *self.ad, &mut *self.display, &mut *self.i2c);
    }

    fn show_step(&mut self) {
        super::show_step(&mut *self.delay);
    }
}

pub(super) fn exercise(
    ad: &mut AppData,
    display: &mut BootDisplay<'_>,
    i2c: &mut I2c<'_, Blocking>,
    delay: &mut Delay,
) -> bool {
    let (_, list, up, down) = crate::runtime::touch_dispatch::touch_zones();
    let mut ctx = ReceiveContext { ad, display, i2c, delay, list, up, down };
    log!("KASKOLD_WORKFLOW_TESTS: RECEIVE CONTROLS BEGIN");

    // workflow-runtime-auto deliberately disables the old public-key fixture.
    // Install a deterministic mnemonic test wallet and run the real production
    // derivation so Receive exercises genuine address data instead of a fake
    // cache. The later runtime-GUI tranche separately proves the cooperative
    // Core1 address-cache driver under the physical watchdog.
    if !super::signing::fixture::install_wallet(ctx.ad) {
        log!("KASKOLD_WORKFLOW_TESTS: RECEIVE REAL DERIVATION FAILED");
        return false;
    }
    log!("KASKOLD_WORKFLOW_TESTS: RECEIVE REAL DERIVATION READY");
    if !open_receive(ctx.ad) {
        log!("KASKOLD_WORKFLOW_TESTS: RECEIVE ROUTE FAILED");
        return false;
    }

    qr_round_trip(&mut ctx)
        && chain_toggle(&mut ctx)
        && index_step_boundaries(&mut ctx)
        && custom_index(&mut ctx)
        && hidden_key_address(&mut ctx)
        && return_home(&mut ctx)
}

/// A hidden-key wallet's Receive shows the KIP-22 P2SH address over the key at
/// m/22'/111111'/0'/0/0, never a P2PK address. The fixture is standard again
/// afterwards.
fn hidden_key_address(ctx: &mut ReceiveContext<'_, '_, '_>) -> bool {
    use shared_signer::address_scheme::AddressScheme;
    let shown = use_address_scheme(ctx.ad, AddressScheme::HiddenKey)
        && open_receive(ctx.ad)
        && receive_key_is_hidden_key(ctx.ad)
        && receive_address_is_p2sh(ctx.ad)
        && watch_key_warning(ctx);
    let restored = use_address_scheme(ctx.ad, AddressScheme::Standard);
    if !shown || !restored {
        log!("KASKOLD_WORKFLOW_TESTS: RECEIVE HIDDEN KEY FAILED");
        return false;
    }
    log!("KASKOLD_WORKFLOW_TESTS: RECEIVE HIDDEN KEY OK");
    open_receive(ctx.ad)
}

/// A hidden-key wallet's watch key waits behind its warning: "Pair Instead"
/// leaves for Home, "Show Anyway" shows the key.
fn watch_key_warning(ctx: &mut ReceiveContext<'_, '_, '_>) -> bool {
    const PAIR_INSTEAD_X: u16 = 92;
    const SHOW_ANYWAY_X: u16 = 228;
    const WARNING_BUTTON_Y: u16 = 200;
    let warned = hold_hidden_key_watch_key(ctx.ad)
        && ctx.touch(PAIR_INSTEAD_X, WARNING_BUTTON_Y)
        && super::root::home_ok(ctx.ad)
        && hold_hidden_key_watch_key(ctx.ad)
        && ctx.touch(SHOW_ANYWAY_X, WARNING_BUTTON_Y)
        && ctx.ad.navigation.app.state == AppState::ExportKpub
        && !ctx.ad.export.watch_key_needs_warning();
    ctx.ad.export.zeroize_sensitive();
    if warned {
        log!("KASKOLD_WORKFLOW_TESTS: RECEIVE HIDDEN-KEY WATCH KEY WARNING OK");
    }
    warned
}

/// Hold the active wallet's KIP-22 watch key on the export screen, as Connect
/// leaves it.
fn hold_hidden_key_watch_key(ad: &mut AppData) -> bool {
    use offline_signer::derivation::xpub;
    let Some(slot) = ad.wallet.seeds.seed_mgr.active_slot() else {
        return false;
    };
    let Ok(mut seed) = crate::services::wallet_keys::derive_slot_seed(slot) else {
        return false;
    };
    let mut text = [0u8; xpub::KPUB_MAX_LEN];
    let length = xpub::derive_and_serialize_kip22_kpub(&seed.bytes, &mut text);
    shared_signer::bytes::zeroize_bytes(&mut seed.bytes);
    let held = length
        .ok()
        .and_then(|length| text.get(..length))
        .is_some_and(|key| ad.export.set_watch_key(shared_signer::address_scheme::AddressScheme::HiddenKey, key));
    shared_signer::bytes::zeroize_bytes(&mut text);
    crate::runtime::effects::route(ad, crate::runtime::navigation::route!(ExportKpub));
    held && ad.navigation.app.state == AppState::ExportKpub && ad.export.watch_key_needs_warning()
}

fn use_address_scheme(ad: &mut AppData, scheme: shared_signer::address_scheme::AddressScheme) -> bool {
    let active = usize::from(ad.wallet.seeds.seed_mgr.active);
    ad.wallet.seeds.seed_mgr.set_slot_address_scheme(active, scheme)
        && crate::services::wallet_session::activate_slot(ad, active).is_ok()
        && crate::runtime::signing::populate_active_pubkeys_with_checkpoint(ad, &mut || {}).is_ok()
}

fn receive_key_is_hidden_key(ad: &AppData) -> bool {
    use offline_signer::derivation::kip22;
    let Some(slot) = ad.wallet.seeds.seed_mgr.active_slot() else {
        return false;
    };
    let Ok(mut seed) = crate::services::wallet_keys::derive_slot_seed(slot) else {
        return false;
    };
    let key = kip22::derive_account_key(&seed.bytes, 0)
        .and_then(|account| kip22::derive_address_key(&account, kip22::Chain::Receive, 0))
        .and_then(|key| key.public_key_x_only());
    shared_signer::bytes::zeroize_bytes(&mut seed.bytes);
    key.is_ok_and(|xonly| xonly == ad.wallet.addresses.pubkey_cache[0])
}

/// The address Receive shows for the first receive key is a P2SH address.
fn receive_address_is_p2sh(ad: &AppData) -> bool {
    use offline_signer::address::{decode_address, AddressType, MAX_ADDR_LEN};
    let mut address = [0u8; MAX_ADDR_LEN];
    let length = crate::wallet::receive_address::encode(
        &ad.wallet.seeds.seed_mgr,
        &ad.wallet.addresses.pubkey_cache[0],
        &mut address,
    );
    core::str::from_utf8(&address[..length])
        .ok()
        .and_then(|text| decode_address(text).ok())
        .is_some_and(|(version, _)| version == AddressType::P2sh as u8)
}

fn open_wallet_menu(ad: &mut AppData) -> bool {
    crate::runtime::effects::home(ad);
    let zone = crate::ui::layout::HOME_GRID_ZONES[2];
    crate::runtime::interactions::menu::handle_connected_root_probe(ad, zone.x + zone.w / 2, zone.y + zone.h / 2)
        && ad.navigation.app.state == AppState::SeedsMenu
        && crate::runtime::navigation::reconcile(ad)
}

fn open_receive(ad: &mut AppData) -> bool {
    open_wallet_menu(ad)
        && crate::runtime::interactions::menu::primary::workflow_wallet_select(ad, 0)
        && ad.navigation.app.state == AppState::ShowAddress
        && crate::runtime::navigation::reconcile(ad)
}

fn qr_round_trip(ctx: &mut ReceiveContext<'_, '_, '_>) -> bool {
    let (qr_x, qr_y) = crate::ui::layout::zone_center(crate::ui::layout::ADDRESS_QR_ZONE);
    if !ctx.touch(qr_x, qr_y)
        || ctx.ad.navigation.app.state != AppState::ShowAddressQR
        || !crate::runtime::navigation::reconcile(ctx.ad)
    {
        return false;
    }
    ctx.redraw();
    ctx.show_step();
    let (back_x, back_y) = crate::ui::layout::zone_center(crate::ui::layout::BACK_ZONE);
    if !ctx.touch(back_x, back_y) || ctx.ad.navigation.app.state != AppState::ShowAddress {
        return false;
    }
    log!("KASKOLD_WORKFLOW_TESTS: RECEIVE QR OPEN/CLOSE OK");
    true
}

fn chain_toggle(ctx: &mut ReceiveContext<'_, '_, '_>) -> bool {
    if ctx.ad.wallet.addresses.view_is_change {
        return false;
    }
    let (x, y) = crate::ui::layout::zone_center(crate::ui::layout::ADDRESS_CHAIN_ZONE);
    if !ctx.touch(x, y) || !ctx.ad.wallet.addresses.view_is_change || ctx.ad.wallet.addresses.current_addr_index != 0 {
        return false;
    }
    if !ctx.touch(x, y) || ctx.ad.wallet.addresses.view_is_change {
        return false;
    }
    log!("KASKOLD_WORKFLOW_TESTS: RECEIVE CHAIN TOGGLE OK");
    true
}

fn index_step_boundaries(ctx: &mut ReceiveContext<'_, '_, '_>) -> bool {
    let (prev_x, prev_y) = crate::ui::layout::zone_center(crate::ui::layout::ADDRESS_PREV_ZONE);
    if ctx.touch(prev_x, prev_y) {
        return false;
    }
    if ctx.ad.wallet.addresses.current_addr_index != 0 {
        return false;
    }
    let (next_x, next_y) = crate::ui::layout::zone_center(crate::ui::layout::ADDRESS_NEXT_ZONE);
    if !ctx.touch(next_x, next_y) || ctx.ad.wallet.addresses.current_addr_index != 1 {
        return false;
    }
    if !ctx.touch(prev_x, prev_y) || ctx.ad.wallet.addresses.current_addr_index != 0 {
        return false;
    }
    log!("KASKOLD_WORKFLOW_TESTS: RECEIVE INDEX STEP/BOUNDARY OK");
    true
}

fn custom_index(ctx: &mut ReceiveContext<'_, '_, '_>) -> bool {
    let (index_x, index_y) = crate::ui::layout::zone_center(crate::ui::layout::ADDRESS_INDEX_ZONE);
    if !ctx.touch(index_x, index_y) || ctx.ad.navigation.app.state != AppState::AddrIndexPicker {
        return false;
    }
    enter_repeated_digit(ctx);
    if ctx.ad.wallet.addresses.input_len != 5 {
        return false;
    }
    clear_index(ctx);
    submit_index_three(ctx)
}

fn enter_repeated_digit(ctx: &mut ReceiveContext<'_, '_, '_>) {
    for _ in 0..6 {
        let _ = ctx.touch(75, 90);
    }
}

fn clear_index(ctx: &mut ReceiveContext<'_, '_, '_>) {
    let _ = ctx.touch(75, 190);
}

fn submit_index_three(ctx: &mut ReceiveContext<'_, '_, '_>) -> bool {
    if ctx.ad.wallet.addresses.input_len != 0 {
        return false;
    }
    let _ = ctx.touch(230, 90);
    if !ctx.touch(230, 190)
        || ctx.ad.navigation.app.state != AppState::ShowAddress
        || ctx.ad.wallet.addresses.current_addr_index != 3
    {
        return false;
    }
    let (qr_x, qr_y) = crate::ui::layout::zone_center(crate::ui::layout::ADDRESS_QR_ZONE);
    let (back_x, back_y) = crate::ui::layout::zone_center(crate::ui::layout::BACK_ZONE);
    if !ctx.touch(qr_x, qr_y)
        || ctx.ad.navigation.app.state != AppState::ShowAddressQR
        || ctx.ad.wallet.addresses.current_addr_index != 3
        || !ctx.touch(back_x, back_y)
        || ctx.ad.navigation.app.state != AppState::ShowAddress
    {
        return false;
    }
    log!("KASKOLD_WORKFLOW_TESTS: RECEIVE CUSTOM INDEX OK");
    log!("KASKOLD_WORKFLOW_TESTS: RECEIVE CUSTOM INDEX/QR JOURNEY OK");
    true
}

fn return_home(ctx: &mut ReceiveContext<'_, '_, '_>) -> bool {
    let (x, y) = crate::ui::layout::zone_center(crate::ui::layout::BACK_ZONE);
    if !ctx.touch(x, y)
        || ctx.ad.navigation.app.state != AppState::SeedsMenu
        || !crate::runtime::navigation::reconcile(ctx.ad)
    {
        return false;
    }
    let input = crate::runtime::touch_dispatch::physical_touch_input(x, y);
    if crate::runtime::interactions::menu::handle_navigation_touch(
        ctx.ad,
        &crate::ui::layout::HOME_GRID_ZONES,
        &ctx.list,
        &ctx.up,
        &ctx.down,
        input,
    ) != Some(true)
        || !super::root::home_ok(ctx.ad)
    {
        return false;
    }
    log!("KASKOLD_WORKFLOW_TESTS: RECEIVE CONTROLS PASS");
    true
}
