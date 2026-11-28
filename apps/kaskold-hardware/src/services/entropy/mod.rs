// Hardware entropy façade. UI/controllers only request checked entropy.

mod ambient;
mod camera;
mod collection;
mod health;
mod imu;
mod mixer;
mod platform;
mod seed;
mod touch;
mod trng;

#[cfg(all(not(feature = "hardware-tests"), not(feature = "workflow-test-auto")))]
pub use ambient::stage_touch as stage_ambient_touch;
pub use collection::{collect, fill};
pub use health::EntropyError;
#[cfg(any(test, feature = "verbose-boot"))]
pub(crate) use health::{inspect, HEALTH_SAMPLE_COUNT};
pub use imu::initialize as initialize_imu;
#[cfg(not(feature = "hardware-tests"))]
pub use mixer::mix_additive_touch;
pub use mixer::{mix_additive_dice, zeroize};
#[cfg(not(feature = "hardware-tests"))]
pub use touch::touch_timestamp;

#[cfg(feature = "wdev-capture")]
pub(crate) fn wdev_capture_prepare() -> Result<(), EntropyError> {
    trng::enable_hardware_rng()
}

#[cfg(feature = "wdev-capture")]
#[inline]
pub(crate) fn wdev_capture_sample() -> u32 {
    trng::sample()
}

/// The spin-loop spacing production places between checked WDEV samples.
#[cfg(feature = "wdev-capture")]
pub(crate) const WDEV_PRODUCTION_SPACING: u32 = trng::SAMPLE_SPACING;

/// Run one production camera entropy session into a throwaway pool while
/// `capture` records the exact frames it mixes.
#[cfg(feature = "e12-capture")]
pub(crate) fn e12_capture_session(
    i2c: &mut esp_hal::i2c::master::I2c<'_, esp_hal::Blocking>,
    delay: &mut esp_hal::delay::Delay,
    port: &mut crate::hw::shared::dvp::CameraPort<'_>,
    capture: &mut crate::diagnostics::e12_capture::Capture,
) -> Result<kaskold_hardware_core::entropy::frame_noise::CameraEntropyReport, EntropyError> {
    trng::enable_hardware_rng()?;
    let mut pool = [0u8; 32];
    let report = camera::mix_frames(&mut pool, i2c, delay, &mut || {}, 0, port, Some(capture));
    mixer::zeroize(&mut pool);
    Ok(report)
}

#[cfg(feature = "rng-probe")]
pub(crate) fn log_rng_probe(label: &str) {
    let (distinct, ones, zero_words, repeats) = trng::probe(256);
    crate::log!(
        "[rng-probe] {}: distinct {}/256 ones {}/8192 zeros {} repeats {}",
        label,
        distinct,
        ones,
        zero_words,
        repeats
    );
}

#[cfg(feature = "rng-probe")]
pub(crate) fn finish_rng_probe(delay: &mut esp_hal::delay::Delay) -> ! {
    log_rng_probe("after lockdown");
    crate::log!("[rng-probe] diagnostic complete; wallet routing disabled");
    crate::halt_forever(delay)
}
