// KasKold — Air-gapped offline signing device for Kaspa
// Copyright (C) 2025-2026 KasSigner Project (kassigner@proton.me)
// License: GPL-3.0

use super::super::{display, seed_manager, sound, validate_mnemonic, AppData};
use crate::runtime::interactions::feedback::{show_rejection, ErrorSound};
use crate::services::wallet_session::SLOTS_FULL_MESSAGE;
use shared_signer::bytes::zeroize_u16;

pub(super) fn process_seedqr(
    data: &[u8],
    ad: &mut AppData,
    boot_display: &mut display::BootDisplay<'_>,
    delay: &mut esp_hal::delay::Delay,
) {
    // Standard SeedQR — numeric digit string (48=12w, 96=24w)
    let mut indices = [0u16; 24];
    let word_count = seed_manager::decode_seedqr(data, &mut indices);
    finish_seed_import(ad, boot_display, delay, &indices, word_count, "SeedQR");
    zeroize_u16(&mut indices);
}

pub(super) fn process_raw_entropy(
    data: &[u8],
    ad: &mut AppData,
    boot_display: &mut display::BootDisplay<'_>,
    delay: &mut esp_hal::delay::Delay,
) {
    // CompactSeedQR — raw entropy (16=12w, 32=24w)
    let mut indices = [0u16; 24];
    let word_count = seed_manager::decode_compact_seedqr(data, &mut indices);
    finish_seed_import(ad, boot_display, delay, &indices, word_count, "CompactSeedQR");
    zeroize_u16(&mut indices);
}

fn finish_seed_import(
    ad: &mut AppData,
    boot_display: &mut display::BootDisplay<'_>,
    delay: &mut esp_hal::delay::Delay,
    indices: &[u16; 24],
    word_count: u8,
    format_name: &str,
) {
    if word_count == 0 || !validate_mnemonic(indices, word_count) {
        log!("   → {}: invalid checksum", format_name);
        sound::error();
        return;
    }
    // A SeedQR scanned outside a restore starts one, so its address type is
    // asked like any other restore's.
    if !crate::runtime::navigation::adopt_imported_words(ad) {
        log!("   → {}: no free wallet slot", format_name);
        show_rejection(boot_display, delay, SLOTS_FULL_MESSAGE, 2_000, ErrorSound::Beep);
        return;
    }
    stage_imported_words(ad, indices, word_count, format_name);
}

fn stage_imported_words(ad: &mut AppData, indices: &[u16; 24], word_count: u8, format_name: &str) {
    ad.wallet.seeds.mnemonic_indices = *indices;
    ad.wallet.seeds.word_count = word_count;
    log!("   → {} imported ({} words) → passphrase choice", format_name, word_count);
    sound::qr_decoded();
    ad.wallet.seeds.pp_input.reset();
    crate::runtime::effects::route(ad, crate::runtime::navigation::route!(PassphraseChoice));
    crate::runtime::effects::redraw(ad);
}

/// Plain BIP39 words are read only while a restore scan is open, so they
/// already belong to that restore.
pub(super) fn process_plain_words(data: &[u8], ad: &mut AppData) -> bool {
    if !restore_scan_active(ad) {
        return false;
    }
    let Ok(text) = core::str::from_utf8(data) else {
        return false;
    };
    let mut indices = [0u16; 24];
    let word_count = parse_plain_words(text, &mut indices);
    if let Some(word_count) = word_count {
        stage_imported_words(ad, &indices, word_count, "Plain-text SeedQR");
    }
    zeroize_u16(&mut indices);
    word_count.is_some()
}

/// Read 12 or 24 checksum-valid BIP39 words from `text` into `indices`.
fn parse_plain_words(text: &str, indices: &mut [u16; 24]) -> Option<u8> {
    let mut count = 0usize;
    for word in text.split_ascii_whitespace() {
        let Ok(index) = offline_signer::derivation::bip39::word_to_index(word) else {
            return None;
        };
        *indices.get_mut(count)? = index;
        count += 1;
    }
    let word_count = u8::try_from(count).ok().filter(|count| matches!(count, 12 | 24))?;
    validate_mnemonic(indices, word_count).then_some(word_count)
}

fn restore_scan_active(ad: &AppData) -> bool {
    ad.wallet.seeds.pending_add_wallet_is_restore()
        || (ad.storage.persistence.device_storage_intent.is_seed_onboarding()
            && ad.storage.persistence.onboarding_imported_mnemonic)
}
