//! Dev-only raw WDEV_RND measurement capture for offline NIST SP 800-90B.
//! This is measurement output, never seed material and never a production gate.
//! Every run streams over the USB serial console through `serial_stream`.

use alloc::vec::Vec;
use esp_hal::delay::Delay;

use super::serial_stream;
use crate::services::entropy::{wdev_capture_prepare, wdev_capture_sample, WDEV_PRODUCTION_SPACING};

/// 250 000 words are 1 000 000 bytes: one SP 800-90B 8-bit dataset per run.
const WORDS_PER_CAPTURE: usize = 250_000;
const SPACINGS: [u32; 4] = [0, 16, WDEV_PRODUCTION_SPACING, 1024];

pub(crate) fn run_and_halt(delay: &mut Delay) -> ! {
    // META fields are whitespace-separated `key=value` pairs, so the list is
    // written without spaces.
    let [first, second, third, fourth] = SPACINGS;
    crate::log!(
        "KSTREAM META wdev words_per_run={} spacings={},{},{},{} production_spacing={}",
        WORDS_PER_CAPTURE,
        first,
        second,
        third,
        fourth,
        WDEV_PRODUCTION_SPACING
    );
    for (run, spacing) in (0u8..).zip(SPACINGS) {
        match capture_one(spacing) {
            Ok(blob) => serial_stream::emit(format_args!("wdev {} {}", run, spacing), &blob),
            Err(error) => crate::log!("KSTREAM FAIL wdev {} {}", run, error),
        }
    }
    crate::log!("KSTREAM DONE wdev");
    crate::halt_forever(delay)
}

fn capture_one(spacing: u32) -> Result<Vec<u8>, &'static str> {
    wdev_capture_prepare().map_err(|_| "RNG source enable failed")?;
    let bytes = WORDS_PER_CAPTURE.checked_mul(4).ok_or("capture size overflow")?;
    let mut blob = Vec::new();
    blob.try_reserve_exact(bytes).map_err(|_| "PSRAM allocation failed")?;
    for _ in 0..WORDS_PER_CAPTURE {
        blob.extend_from_slice(&wdev_capture_sample().to_le_bytes());
        for _ in 0..spacing {
            core::hint::spin_loop();
        }
    }
    Ok(blob)
}
