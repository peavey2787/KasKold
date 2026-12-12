use crate::{
    hw::{display::BootDisplay, touch::TouchZone},
    runtime::input::AppState,
    runtime::interactions::{sd::SdTouchContext, stego::StegoTouchContext, TouchInput},
};

use super::super::backup::WorkflowBackupDevice;
use super::OnboardingContext;

mod qr;
mod raw_key;
mod routes;
mod words;

pub(super) const KEY_OK: (u16, u16) = (295, 210);
pub(super) const BUTTON_X: u16 = 160;
pub(super) const RESTORE_ROWS: [u16; 4] = [66, 112, 158, 204];

pub(super) struct RestoreIo<'ctx, 'display, 'hal> {
    pub(super) base: OnboardingContext<'ctx, 'display, 'hal>,
    pub(super) list: [TouchZone; 4],
    pub(super) up: TouchZone,
    pub(super) down: TouchZone,
    backup_device: WorkflowBackupDevice,
}

impl RestoreIo<'_, '_, '_> {
    pub(super) fn redraw_step(&mut self) {
        self.base.redraw_step();
    }

    pub(super) fn source_touch(&mut self, item: usize) -> Option<bool> {
        crate::runtime::interactions::persistence::workflow_handle_seed_source_choice(
            TouchInput::new(BUTTON_X, RESTORE_ROWS[item], false),
            self.base.ad,
        )
    }

    /// Chooses to restore from a card, which reads the card as a real tap does.
    pub(super) fn card_source_touch(&mut self) -> Option<bool> {
        crate::runtime::interactions::persistence::workflow_handle_source_touch(
            TouchInput::new(BUTTON_X, RESTORE_ROWS[2], false),
            self.base.ad,
            &mut *self.base.display,
            &mut *self.base.delay,
            &mut *self.base.i2c,
        )
    }

    pub(super) fn source_back(&mut self) -> Option<bool> {
        crate::runtime::interactions::persistence::workflow_handle_seed_source_choice(
            TouchInput::new(20, 20, true),
            self.base.ad,
        )
    }

    pub(super) fn advanced_touch(&mut self, item: usize) -> Option<bool> {
        crate::runtime::interactions::persistence::workflow_handle_advanced_restore(
            TouchInput::new(BUTTON_X, RESTORE_ROWS[item], false),
            self.base.ad,
        )
    }

    /// Chooses to restore from a photo, which reads the card as a real tap does.
    pub(super) fn photo_source_touch(&mut self) -> Option<bool> {
        crate::runtime::interactions::persistence::workflow_handle_advanced_touch(
            TouchInput::new(BUTTON_X, RESTORE_ROWS[2], false),
            self.base.ad,
            &mut *self.base.display,
            &mut *self.base.delay,
            &mut *self.base.i2c,
        )
    }

    pub(super) fn advanced_back(&mut self) -> Option<bool> {
        crate::runtime::interactions::persistence::workflow_handle_advanced_restore(
            TouchInput::new(20, 20, true),
            self.base.ad,
        )
    }

    pub(super) fn detected_touch(&mut self, y: u16, is_back: bool) -> Option<bool> {
        crate::runtime::interactions::persistence::workflow_handle_restore_12_detected(
            TouchInput::new(BUTTON_X, y, is_back),
            self.base.ad,
        )
    }

    pub(super) fn sd_touch(&mut self, input: TouchInput) -> Option<bool> {
        crate::runtime::interactions::sd::handle_sd_touch(SdTouchContext {
            ad: &mut *self.base.ad,
            boot_display: &mut *self.base.display,
            delay: &mut *self.base.delay,
            liveness: &mut || {},
            i2c: &mut *self.base.i2c,
            backup_device: &mut self.backup_device,
            list_zones: &self.list,
            page_up_zone: &self.up,
            page_down_zone: &self.down,
            input,
        })
    }

    pub(super) fn stego_back(&mut self) -> Option<bool> {
        crate::runtime::interactions::stego::handle_stego_touch(StegoTouchContext {
            ad: &mut *self.base.ad,
            boot_display: &mut *self.base.display,
            delay: &mut *self.base.delay,
            liveness: &mut || {},
            i2c: &mut *self.base.i2c,
            backup_device: &mut self.backup_device,
            list_zones: &self.list,
            page_up_zone: &self.up,
            page_down_zone: &self.down,
            input: TouchInput::new(20, 20, true),
        })
    }
}

pub(super) fn exercise(
    ad: &mut crate::runtime::data::AppData,
    display: &mut BootDisplay<'_>,
    i2c: &mut esp_hal::i2c::master::I2c<'_, esp_hal::Blocking>,
    delay: &mut esp_hal::delay::Delay,
) -> bool {
    // Each restore subprobe enters the authoritative storage-choice state on
    // its own so a prior create/restore failure cannot suppress later restore
    // cases in the same connected hardware run.
    let (_, list, up, down) = crate::runtime::touch_dispatch::touch_zones();
    let base = OnboardingContext { ad, display, i2c, delay };
    let mut ctx = RestoreIo { base, list, up, down, backup_device: WorkflowBackupDevice };
    log!("KASKOLD_WORKFLOW_TESTS: RESTORE/IMPORT TRANCHE BEGIN");
    let mut summary = super::super::probe_status::ProbeSummary::new("RESTORE/IMPORT");

    summary.begin("MENU-ROUTES");
    summary.record("MENU-ROUTES", routes::menu_routes(&mut ctx));
    summary.begin("WORDS-12");
    summary.record("WORDS-12", words::restore_12(&mut ctx));
    summary.begin("WORDS-24");
    summary.record("WORDS-24", words::restore_24(&mut ctx));
    summary.begin("INVALID-24");
    summary.record("INVALID-24", words::reject_invalid_24(&mut ctx));
    summary.begin("STANDARD-SEEDQR");
    summary.record("STANDARD-SEEDQR", qr::standard_seedqr(&mut ctx));
    summary.begin("COMPACT-SEEDQR");
    summary.record("COMPACT-SEEDQR", qr::compact_seedqr(&mut ctx));
    summary.begin("RAW-KEY");
    summary.record("RAW-KEY", raw_key::restore(&mut ctx));
    summary.begin("SD-EMPTY-BACK");
    summary.record("SD-EMPTY-BACK", routes::sd_empty_back(&mut ctx));
    summary.begin("FINISH-HOME");
    summary.record("FINISH-HOME", finish_home(&mut ctx));
    summary.finish(9)
}

pub(super) fn begin_restore(ctx: &mut RestoreIo<'_, '_, '_>) -> bool {
    if !super::reset_to_storage_choice(ctx.base.ad) {
        return false;
    }
    if crate::runtime::interactions::persistence::workflow_handle_mode_choice(
        TouchInput::new(BUTTON_X, 142, false),
        ctx.base.ad,
    ) != Some(true)
        || ctx.base.ad.navigation.app.state != AppState::StorageSeedSourceChoice
    {
        return false;
    }
    ctx.redraw_step();
    true
}

pub(super) fn choose_no_passphrase(ctx: &mut RestoreIo<'_, '_, '_>) -> bool {
    ctx.base.seed_touch(TouchInput::new(BUTTON_X, 143, false)) == Some(true)
        && ctx.base.ad.navigation.app.state == (AppState::WalletNameEntry { purpose: 3 })
}

/// A named restore reaches Address Type asked which type its words used.
pub(super) fn name_restored_wallet(ctx: &mut RestoreIo<'_, '_, '_>, name: &[u8]) -> bool {
    ctx.base.ad.wallet.seeds.pp_input.reset();
    for byte in name {
        ctx.base.ad.wallet.seeds.pp_input.push_char(*byte);
    }
    ctx.base.seed_touch(TouchInput::new(KEY_OK.0, KEY_OK.1, false)) == Some(true)
        && ctx.base.ad.navigation.app.state == AppState::AddressTypeChoice
        && crate::runtime::interactions::persistence::restoring_recovery_phrase(ctx.base.ad)
        && super::choose_address_type(&mut ctx.base, true, AppState::StorageFinalizeChoice)
}

pub(super) fn finish_restored_session(ctx: &mut RestoreIo<'_, '_, '_>, word_count: u8) -> bool {
    if ctx.base.ad.wallet.seeds.seed_loaded || ctx.base.ad.navigation.app.state != AppState::StorageFinalizeChoice {
        return false;
    }
    if crate::runtime::interactions::persistence::workflow_handle_finalize_choice(
        TouchInput::new(BUTTON_X, 142, false),
        ctx.base.ad,
        ctx.base.display,
        ctx.base.delay,
    ) != Some(true)
    {
        return false;
    }
    // The staged words took the chosen hidden-key type when they were stored.
    ctx.base.ad.wallet.seeds.seed_loaded
        && ctx.base.ad.wallet.seeds.active_source.mnemonic_word_count() == Some(word_count)
        && super::active_wallet_is_hidden_key(ctx.base.ad)
        && super::super::root::home_ok(ctx.base.ad)
}

fn finish_home(ctx: &mut RestoreIo<'_, '_, '_>) -> bool {
    if !crate::runtime::navigation::workflow_cleanup_onboarding_to_home(ctx.base.ad)
        || !super::super::root::home_ok(ctx.base.ad)
    {
        return false;
    }
    log!("KASKOLD_WORKFLOW_TESTS: RESTORE/IMPORT TRANCHE PASS");
    true
}
