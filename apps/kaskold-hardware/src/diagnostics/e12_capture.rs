//! E-12 raw camera-input capture for offline NIST SP 800-90B characterization.
//!
//! This module performs no entropy estimation and never influences seed
//! acceptance. Each session runs the production camera entropy path
//! (`services::entropy::camera::mix_frames`, GC0308 entropy mode, unchanged
//! windows and timing) and records exactly the frame bytes that path mixes.
//! Frames are buffered for the whole session, so streaming them afterwards
//! cannot stretch the production inter-frame timing. The buffer holds only the
//! session's latest health window, because that is the window production
//! accepts. Only healthy sessions are streamed: production refuses to generate
//! a seed from an unhealthy camera, so those frames never back a seed. Every
//! session still reports its health on a META line.
//!
//! The first `FULL_SESSIONS` healthy sessions stream every byte; the later
//! ones are the SP 800-90B restart sessions and stream only each frame's first
//! `RESTART_PREFIX_BYTES`. Fifty spare restart sessions cover the 1 000 that
//! the restart test needs should a record be lost in transport. Capture stops
//! after `MAX_SESSIONS` attempts, so a dark or covered camera cannot run it
//! forever. The feature policy forbids this module in silent / production
//! firmware.

use alloc::vec::Vec;

use esp_hal::{delay::Delay, i2c::master::I2c, Blocking};

use super::serial_stream;
use crate::hw::shared::dvp::CameraPort;

const FULL_SESSIONS: u16 = 8;
const RESTART_SESSIONS: u16 = 1_050;
const RESTART_PREFIX_BYTES: usize = 1_000;
const MAX_SESSIONS: u16 = 3 * (FULL_SESSIONS + RESTART_SESSIONS);
const EXPECTED_SESSION_BYTES: usize = 8 * 76_800;

struct Frame {
    tag: u8,
    start: usize,
    len: usize,
}

pub(crate) struct Capture {
    blob: Vec<u8>,
    frames: Vec<Frame>,
}

impl Capture {
    fn new() -> Result<Self, &'static str> {
        let mut blob = Vec::new();
        blob.try_reserve(EXPECTED_SESSION_BYTES).map_err(|_| "PSRAM allocation failed")?;
        Ok(Self { blob, frames: Vec::new() })
    }

    /// Start a new health window; only the latest window is kept.
    pub(crate) fn begin_window(&mut self) {
        shared_signer::bytes::zeroize_bytes(&mut self.blob);
        self.blob.clear();
        self.frames.clear();
    }

    /// Record exactly the byte slice already presented to the production
    /// camera entropy tracker/mixer, under its production frame tag.
    pub(crate) fn push_frame(&mut self, tag: u8, pixels: &[u8]) {
        self.frames.push(Frame { tag, start: self.blob.len(), len: pixels.len() });
        self.blob.extend_from_slice(pixels);
    }

    fn stream(&self, session: u16, limit: usize) {
        for frame in &self.frames {
            let bytes = &self.blob[frame.start..frame.start + frame.len.min(limit)];
            serial_stream::emit(format_args!("e12 {} {}", session, frame.tag), bytes);
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        shared_signer::bytes::zeroize_bytes(&mut self.blob);
    }
}

pub(crate) fn run_and_halt(i2c: &mut I2c<'_, Blocking>, delay: &mut Delay, camera: &mut CameraPort<'_>) -> ! {
    crate::log!(
        "KSTREAM META e12 full_sessions={} restart_sessions={} restart_prefix_bytes={} max_sessions={}",
        FULL_SESSIONS,
        RESTART_SESSIONS,
        RESTART_PREFIX_BYTES,
        MAX_SESSIONS
    );
    let mut healthy: u16 = 0;
    let mut session: u16 = 0;
    while healthy < FULL_SESSIONS + RESTART_SESSIONS && session < MAX_SESSIONS {
        let limit = if healthy < FULL_SESSIONS { usize::MAX } else { RESTART_PREFIX_BYTES };
        match run_session(i2c, delay, camera, session, limit) {
            Ok(true) => healthy += 1,
            Ok(false) => {}
            Err(error) => crate::log!("KSTREAM FAIL e12 {} {}", session, error),
        }
        session += 1;
    }
    if healthy < FULL_SESSIONS + RESTART_SESSIONS {
        crate::log!("KSTREAM FAIL e12 only {} healthy sessions in {}", healthy, session);
    }
    crate::log!("KSTREAM DONE e12");
    crate::halt_forever(delay)
}

fn run_session(
    i2c: &mut I2c<'_, Blocking>,
    delay: &mut Delay,
    camera: &mut CameraPort<'_>,
    session: u16,
    limit: usize,
) -> Result<bool, &'static str> {
    let mut capture = Capture::new()?;
    let report = crate::services::entropy::e12_capture_session(i2c, delay, camera, &mut capture)
        .map_err(|_| "RNG source enable failed")?;
    crate::log!(
        "KSTREAM META e12 session={} frames={} live={} deltas={} stale_run={} healthy={}",
        session,
        report.frames_captured,
        report.live_deltas,
        report.deltas_observed,
        report.max_consecutive_stale_deltas,
        report.healthy()
    );
    if report.healthy() {
        capture.stream(session, limit);
    }
    Ok(report.healthy())
}
