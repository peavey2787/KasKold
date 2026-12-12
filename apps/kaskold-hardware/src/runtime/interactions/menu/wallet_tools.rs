//! The Wallet Advanced item that owns the SD bus.

use crate::hw::touch;
use crate::runtime::interactions::{menu_selection::selected_visible_item, DeviceIo, TouchInput};
use crate::runtime::{data::AppData, input::AppState};

const KPUB_TO_SD: u8 = 4;

/// The hardware-free menu layer hands this item over to [`handle`].
pub(super) fn owns_item(item: u8) -> bool {
    item == KPUB_TO_SD
}

pub(super) fn handle(
    ad: &mut AppData,
    io: &mut DeviceIo<'_, '_, '_>,
    list_zones: &[touch::TouchZone; 4],
    input: TouchInput,
) -> Option<bool> {
    if ad.navigation.app.state != AppState::WalletAdvancedMenu {
        return None;
    }
    let DeviceIo { boot_display, delay, i2c, liveness } = io;
    if selected_visible_item(&ad.navigation.production.wallet_advanced_menu, list_zones, input.x, input.y)
        != Some(KPUB_TO_SD)
    {
        return Some(false);
    }
    crate::runtime::interactions::export::export_kpub_to_sd(ad, boot_display, delay, liveness, i2c);
    Some(true)
}
