//! Host-testable lifecycle for single-slot cross-core workers.
//!
//! One atomic word packs the current generation with the lifecycle phase, so a
//! transition succeeds only from exactly the generation and phase it names.
//! Each phase gives at most one [`CrossCoreMailbox`] slot to exactly one owner:
//!
//! - `RESERVED`: the reserving caller, before any slot is touched.
//! - `WRITING`: `publish_job`, which fills the empty job slot.
//! - `READY`: nobody; the job slot is parked full.
//! - `CLAIMING`: `take_job`, or `cancel` of a parked job, which empties the job slot.
//! - `BUSY`: the computing worker, which holds no slot.
//! - `PUBLISHING`: `publish_result`, which fills the empty result slot.
//! - `DONE`: nobody; the result slot is parked full.
//! - `TAKING`: `take_result`, `discard_completed` or `cancel`, which empties the result slot.
//!
//! Cancellation never touches a slot that another call owns. It claims a parked
//! slot through the same transition a consumer would use, or it marks an owned
//! phase `CANCELLED` so that the owner destroys what it holds and returns the
//! mailbox to `IDLE`. A cancelled job therefore cannot strand a stale result or
//! permanently wedge the worker.

mod mailbox;
pub use mailbox::CrossCoreMailbox;

use core::sync::atomic::{AtomicBool, AtomicU16, AtomicU8, Ordering};

const IDLE: u8 = 0;
const RESERVED: u8 = 1;
const WRITING: u8 = 2;
const READY: u8 = 3;
const CLAIMING: u8 = 4;
const BUSY: u8 = 5;
const PUBLISHING: u8 = 6;
const DONE: u8 = 7;
const TAKING: u8 = 8;
/// Marks an owned phase whose generation was cancelled. Only the owner clears it.
const CANCELLED: u8 = 0x80;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReserveError {
    Unavailable,
    Busy,
}

/// What [`WorkerLifecycle::cancel`] leaves the canceller to destroy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CancelAction {
    /// Nothing: the generation was idle, already cancelled, being taken, or only reserved.
    None,
    /// The canceller owns the parked job slot and must empty it, then release.
    DropQueuedJob,
    /// The owner of the phase in progress destroys what it holds, then releases.
    OwnerWillDiscard,
    /// The canceller owns the parked result slot and must empty it, then release.
    DropCompletedResult,
}

const fn pack(generation: u8, phase: u8) -> u16 {
    u16::from_be_bytes([generation, phase])
}

/// Split a lifecycle word into `[generation, phase]`.
const fn unpack(word: u16) -> [u8; 2] {
    word.to_be_bytes()
}

/// The phase that cancellation moves `phase` to, and what it leaves the canceller.
const fn cancel_step(phase: u8) -> Option<(u8, CancelAction)> {
    match phase {
        RESERVED => Some((IDLE, CancelAction::None)),
        READY => Some((CLAIMING | CANCELLED, CancelAction::DropQueuedJob)),
        DONE => Some((TAKING | CANCELLED, CancelAction::DropCompletedResult)),
        WRITING | CLAIMING | BUSY | PUBLISHING => {
            Some((phase | CANCELLED, CancelAction::OwnerWillDiscard))
        }
        _ => None,
    }
}

/// Whether `phase` belongs to a job that is in flight and not cancelled.
const fn is_live(phase: u8) -> bool {
    phase != IDLE && phase & CANCELLED == 0
}

pub(crate) struct WorkerLifecycle {
    ready: AtomicBool,
    word: AtomicU16,
    progress: AtomicU8,
}

impl WorkerLifecycle {
    pub(crate) const fn new() -> Self {
        Self {
            ready: AtomicBool::new(false),
            word: AtomicU16::new(pack(0, IDLE)),
            progress: AtomicU8::new(0),
        }
    }

    pub(crate) fn mark_ready(&self) {
        self.ready.store(true, Ordering::Release);
    }

    fn load(&self) -> [u8; 2] {
        unpack(self.word.load(Ordering::Acquire))
    }

    pub(crate) fn is_idle(&self) -> bool {
        let [_, phase] = self.load();
        phase == IDLE
    }

    pub(crate) fn active_generation(&self) -> Option<u8> {
        let [generation, phase] = self.load();
        (phase != IDLE).then_some(generation)
    }

    pub(crate) fn reserve(&self) -> Result<u8, ReserveError> {
        if !self.ready.load(Ordering::Acquire) {
            return Err(ReserveError::Unavailable);
        }
        let [current, _] = self.load();
        let generation = current.wrapping_add(1);
        self.word
            .compare_exchange(
                pack(current, IDLE),
                pack(generation, RESERVED),
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .map_err(|_| ReserveError::Busy)?;
        self.progress.store(0, Ordering::Relaxed);
        Ok(generation)
    }

    /// Move `generation` from `from` to `to`. Success hands over what the phases
    /// own, and AcqRel orders the previous owner's slot accesses before the next.
    fn transition(&self, generation: u8, from: u8, to: u8) -> bool {
        self.word
            .compare_exchange(
                pack(generation, from),
                pack(generation, to),
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    }

    /// Take write ownership of the empty job slot for a reserved generation.
    pub(crate) fn begin_job_write(&self, generation: u8) -> bool {
        self.transition(generation, RESERVED, WRITING)
    }

    /// Publish the written job. Failure means cancellation marked the write and
    /// the caller still owns the job slot.
    pub(crate) fn finish_job_write(&self, generation: u8, initial_progress: u8) -> bool {
        self.progress.store(initial_progress, Ordering::Relaxed);
        self.transition(generation, WRITING, READY)
    }

    /// Take ownership of the parked job slot on the worker core.
    pub(crate) fn claim_job(&self) -> Option<u8> {
        let [generation, _] = self.load();
        self.transition(generation, READY, CLAIMING)
            .then_some(generation)
    }

    /// Hand the claimed job to the computing worker. Failure means cancellation
    /// marked the claim and the caller still owns the job slot.
    pub(crate) fn finish_claim(&self, generation: u8) -> bool {
        self.transition(generation, CLAIMING, BUSY)
    }

    /// Take write ownership of the empty result slot. If cancellation arrived
    /// during the computation, resolve it instead: a BUSY worker holds no slot,
    /// so nothing is left to destroy.
    pub(crate) fn begin_publish(&self, generation: u8) -> bool {
        if self.transition(generation, BUSY, PUBLISHING) {
            return true;
        }
        self.transition(generation, BUSY | CANCELLED, IDLE);
        false
    }

    /// Publish the written result. Failure means cancellation marked the
    /// publication and the caller still owns the result slot.
    pub(crate) fn finish_publish(&self, generation: u8) -> bool {
        self.transition(generation, PUBLISHING, DONE)
    }

    /// Take ownership of the parked result of `generation`.
    pub(crate) fn claim_result(&self, generation: u8) -> bool {
        self.transition(generation, DONE, TAKING)
    }

    /// Take ownership of whichever result is parked.
    pub(crate) fn claim_any_result(&self) -> Option<u8> {
        let [generation, _] = self.load();
        self.claim_result(generation).then_some(generation)
    }

    /// Return the mailbox to IDLE after the owner of the current phase has
    /// emptied its slot. While a phase is owned, the only change another call
    /// can make is cancellation adding the CANCELLED mark, which this release
    /// also answers, so a plain store is exact.
    pub(crate) fn release(&self, generation: u8) {
        self.word.store(pack(generation, IDLE), Ordering::Release);
    }

    /// Cancel `generation` and report what the canceller now owns.
    pub(crate) fn cancel(&self, generation: u8) -> CancelAction {
        // A failed exchange means another call moved this generation forward.
        // A generation passes through finitely many phases, so the loop ends.
        loop {
            let word = self.word.load(Ordering::Acquire);
            let [current, phase] = unpack(word);
            if current != generation {
                return CancelAction::None;
            }
            let Some((next, action)) = cancel_step(phase) else {
                return CancelAction::None;
            };
            if self
                .word
                .compare_exchange(
                    word,
                    pack(generation, next),
                    Ordering::AcqRel,
                    Ordering::Acquire,
                )
                .is_ok()
            {
                return action;
            }
        }
    }

    pub(crate) fn progress(&self, generation: u8) -> u8 {
        let [current, phase] = self.load();
        if current == generation && is_live(phase) {
            self.progress.load(Ordering::Relaxed)
        } else {
            0
        }
    }

    pub(crate) fn set_progress(&self, progress: u8) {
        self.progress.store(progress, Ordering::Relaxed);
    }
}
