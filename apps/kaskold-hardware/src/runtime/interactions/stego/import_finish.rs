// KasKold — Air-gapped offline signing device for Kaspa
// Copyright (C) 2025-2026 KasSigner Project (kassigner@proton.me)
// License: GPL-3.0

//! Finalize a recovered steganographic seed, with an optional passphrase.

use super::{display, AppData, RedrawFlag};
use crate::controllers::TouchInput;
use crate::runtime::input::AppState;
use crate::runtime::interactions::keyboard::{handle_passphrase_keyboard, KeyboardAction};

pub(super) fn handle(ad: &mut AppData, boot_display: &mut display::BootDisplay<'_>, input: TouchInput) -> Option<bool> {
    let TouchInput { x, y, is_back } = input;
    let mut needs_redraw = RedrawFlag::default();
    match ad.navigation.app.state {
        AppState::StegoHintReveal => {
            if is_back {
                finish_recovery(ad, &[]);
            } else {
                ad.wallet.seeds.pp_input.reset();
                crate::runtime::effects::route(ad, crate::runtime::navigation::route!(StegoHintPassphrase));
            }
            needs_redraw.set(true);
        }
        AppState::StegoHintPassphrase => {
            if is_back {
                finish_recovery(ad, &[]);
                needs_redraw.set(true);
            } else if handle_passphrase_keyboard(&mut ad.wallet.seeds.pp_input, boot_display, x, y)
                == KeyboardAction::Submitted
            {
                let passphrase_len = ad.wallet.seeds.pp_input.len.min(64);
                let mut passphrase = [0u8; 64];
                passphrase[..passphrase_len].copy_from_slice(&ad.wallet.seeds.pp_input.buf[..passphrase_len]);
                finish_recovery(ad, &passphrase[..passphrase_len]);
                shared_signer::bytes::zeroize_bytes(&mut passphrase);
                needs_redraw.set(true);
            }
        }
        _ => return None,
    }
    Some(needs_redraw.value())
}

/// Stage the BIP39 passphrase the hint recalled; the restore then names the
/// wallet and asks its address type and storage like every other restore.
fn finish_recovery(ad: &mut AppData, passphrase: &[u8]) {
    ad.wallet.seeds.stage_bip39_passphrase(passphrase);
    ad.wallet.seeds.pp_input.reset();
    shared_signer::bytes::zeroize_bytes(&mut ad.stego.import.recovered_hint);
    ad.stego.import.recovered_hint_len = 0;
    crate::runtime::effects::route(ad, crate::runtime::navigation::route!(WalletNameEntry { purpose: 3 }));
}
