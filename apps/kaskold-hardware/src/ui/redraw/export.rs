// KasKold — Air-gapped offline signing device for Kaspa
// Copyright (C) 2025-2026 KasSigner Project (kassigner@proton.me)
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program. If not, see <https://www.gnu.org/licenses/>.
// Screen redraw — export states.
use super::{display, seed_manager};
use kaskold_hardware_core::presentation::render::{address_render_model, AddressRenderInput, AddressRenderModel};
fn draw_kpub_export(ad: &crate::runtime::data::AppData, boot_display: &mut display::BootDisplay<'_>) {
    if ad.export.kpub_len == 0 {
        boot_display.draw_tx_error_screen("Account key unavailable", "Wallet key could not be derived");
        return;
    }
    if ad.export.holds_hidden_key_watch_key() {
        if ad.export.watch_key_needs_warning() {
            boot_display.draw_hidden_key_watch_warning();
        } else {
            boot_display.draw_qr_screen(&ad.export.kpub_data[..ad.export.kpub_len]);
        }
        return;
    }
    let mut payload = [0u8; offline_signer::derivation::xpub::XPUB_PAYLOAD_LEN];
    if offline_signer::derivation::xpub::decode_kpub_or_xpub(&ad.export.kpub_data[..ad.export.kpub_len], &mut payload)
        .is_err()
    {
        boot_display.draw_error_back_screen("Account key format error");
        return;
    }
    let mut envelope = [0u8; 1 + offline_signer::derivation::xpub::XPUB_PAYLOAD_LEN];
    envelope[0] = kaskold_protocol::wire::qr_payload::PAYLOAD_V1_RAW;
    envelope[1..].copy_from_slice(&payload);
    boot_display.draw_kpub_qr_screen(&envelope);
}

fn address_model(ad: &crate::runtime::data::AppData) -> Option<AddressRenderModel> {
    let raw_key = matches!(ad.wallet.seeds.active_source, crate::wallet::seed_manager::WalletSource::RawPrivateKey);
    address_render_model(AddressRenderInput {
        receive_cache: &ad.wallet.addresses.pubkey_cache,
        change_cache: &ad.wallet.addresses.change_pubkey_cache,
        extra_receive: ad.wallet.addresses.extra_pubkey,
        extra_receive_index: ad.wallet.addresses.extra_pubkey_index,
        extra_change: ad.wallet.addresses.extra_change_pubkey,
        extra_change_index: ad.wallet.addresses.extra_change_pubkey_index,
        current_index: ad.wallet.addresses.current_addr_index,
        is_change: ad.wallet.addresses.view_is_change,
        raw_key,
        partial_redraw: ad.wallet.addresses.partial_redraw,
    })
}

fn draw_address(ad: &mut crate::runtime::data::AppData, boot_display: &mut display::BootDisplay<'_>) {
    if ad.qr.scan.address_length == 0 && !ad.wallet.addresses.pubkeys_cached {
        boot_display.draw_saving_screen("Deriving addresses...");
        #[cfg(feature = "m5stack")]
        boot_display.update_progress_bar(ad.wallet.addresses.cache_progress);
        ad.wallet.addresses.partial_redraw = false;
        return;
    }
    if ad.qr.scan.address_length > 0 {
        let addr = core::str::from_utf8(&ad.qr.scan.address[..ad.qr.scan.address_length]).unwrap_or("(invalid)");
        let title = if ad.qr.scan.address_valid { "SCANNED ADDRESS" } else { "ADDRESS (INVALID)" };
        boot_display.draw_titled_address_screen(addr, title, ad.qr.scan.address_valid);
        return;
    }
    let Some(model) = address_model(ad) else {
        boot_display.draw_error_back_screen("Address key unavailable");
        ad.wallet.addresses.partial_redraw = false;
        return;
    };
    let mut address_buffer = [0u8; offline_signer::address::MAX_ADDR_LEN];
    let length =
        crate::wallet::receive_address::encode(&ad.wallet.seeds.seed_mgr, &model.public_key, &mut address_buffer);
    let address = core::str::from_utf8(&address_buffer[..length]).unwrap_or("");
    if model.partial_update {
        boot_display.update_address_content(address, model.index.unwrap_or(0), model.is_change);
        ad.wallet.addresses.partial_redraw = false;
    } else {
        match model.index {
            Some(index) => boot_display.draw_address_screen(address, index, model.is_change),
            None => boot_display.draw_titled_address_screen(address, "WALLET ADDRESS", true),
        }
    }
}

fn draw_address_qr(ad: &crate::runtime::data::AppData, boot_display: &mut display::BootDisplay<'_>) {
    if ad.qr.scan.address_length == 0 && !ad.wallet.addresses.pubkeys_cached {
        boot_display.draw_saving_screen("Deriving addresses...");
        #[cfg(feature = "m5stack")]
        boot_display.update_progress_bar(ad.wallet.addresses.cache_progress);
        return;
    }
    if ad.qr.scan.address_length > 0 {
        boot_display.draw_qr_screen(&ad.qr.scan.address[..ad.qr.scan.address_length]);
        return;
    }
    let Some(model) = address_model(ad) else {
        boot_display.draw_error_back_screen("Address key unavailable");
        return;
    };
    let mut address_buffer = [0u8; offline_signer::address::MAX_ADDR_LEN];
    let length =
        crate::wallet::receive_address::encode(&ad.wallet.seeds.seed_mgr, &model.public_key, &mut address_buffer);
    boot_display.draw_qr_screen(&address_buffer[..length]);
}

mod account_keys;
mod addresses;
mod menus;
mod seed_qr;

pub(super) fn redraw(ad: &mut crate::runtime::data::AppData, boot_display: &mut display::BootDisplay<'_>) -> bool {
    seed_qr::redraw(ad, boot_display)
        || menus::redraw(ad, boot_display)
        || account_keys::redraw(ad, boot_display)
        || addresses::redraw(ad, boot_display)
}
