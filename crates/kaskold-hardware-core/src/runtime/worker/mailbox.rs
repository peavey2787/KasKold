//! Typed single-slot cross-core mailbox built on [`WorkerLifecycle`].
//!
//! The mailbox centralizes `UnsafeCell`, `MaybeUninit`, slot initialization
//! tracking, volatile storage scrubbing, publication ordering, and cancellation
//! cleanup. A method touches a slot only inside a lifecycle phase that the
//! method itself won, so a stale, repeated, or concurrent call fails without
//! touching a slot. Domain workers only provide `Send` job/result types and
//! processing.

use core::{
    cell::UnsafeCell,
    mem::{size_of, MaybeUninit},
    sync::atomic::{AtomicBool, Ordering},
};

use super::{CancelAction, ReserveError, WorkerLifecycle};

struct SharedSlot<T> {
    value: UnsafeCell<MaybeUninit<T>>,
    initialized: AtomicBool,
}

// SAFETY: only the call that owns a slot through a `WorkerLifecycle` phase
// accesses it, and the lifecycle's acquire/release transitions order each
// owner's accesses before the next owner's. Values only move between cores,
// so `T: Send` is sufficient.
unsafe impl<T: Send> Sync for SharedSlot<T> {}

impl<T> SharedSlot<T> {
    const fn new() -> Self {
        Self {
            value: UnsafeCell::new(MaybeUninit::uninit()),
            initialized: AtomicBool::new(false),
        }
    }

    /// Fill the slot. The caller owns it through a write phase, which the
    /// lifecycle grants only while the slot is empty.
    fn write(&self, value: T) {
        // SAFETY: the caller's write phase grants exclusive ownership of this
        // empty slot, so no other reference to its storage exists.
        unsafe { (*self.value.get()).write(value) };
        // Record initialization only after the complete value is present.
        self.initialized.store(true, Ordering::Release);
    }

    /// Move the value out, if any, and scrub the storage it occupied.
    fn take(&self) -> Option<T> {
        if !self.initialized.swap(false, Ordering::AcqRel) {
            return None;
        }
        // SAFETY: the flag is set only after a complete write, and the
        // caller's lifecycle phase grants exclusive ownership of the slot.
        let value = unsafe { (*self.value.get()).assume_init_read() };
        self.scrub_storage();
        Some(value)
    }

    /// Destroy the held value. `take` has already scrubbed its storage.
    fn discard(&self) {
        drop(self.take());
    }

    fn scrub_storage(&self) {
        // SAFETY: the caller owns the slot, and a `MaybeUninit<u8>` view of the
        // storage is valid whatever bytes it holds, padding included.
        let bytes = unsafe {
            core::slice::from_raw_parts_mut(
                self.value.get().cast::<MaybeUninit<u8>>(),
                size_of::<MaybeUninit<T>>(),
            )
        };
        shared_signer::bytes::volatile_clear(bytes, MaybeUninit::new(0));
    }
}

pub struct CrossCoreMailbox<Job: Send, Output: Send> {
    lifecycle: WorkerLifecycle,
    job: SharedSlot<Job>,
    result: SharedSlot<Output>,
}

impl<Job: Send, Output: Send> CrossCoreMailbox<Job, Output> {
    pub const fn new() -> Self {
        Self {
            lifecycle: WorkerLifecycle::new(),
            job: SharedSlot::new(),
            result: SharedSlot::new(),
        }
    }

    pub fn mark_ready(&self) {
        self.lifecycle.mark_ready();
    }

    pub fn reserve(&self) -> Result<u8, ReserveError> {
        self.lifecycle.reserve()
    }

    /// Destroy the job this call owns and free the mailbox.
    fn discard_job(&self, generation: u8) {
        self.job.discard();
        self.lifecycle.release(generation);
    }

    /// Destroy the result this call owns and free the mailbox.
    fn discard_result(&self, generation: u8) {
        self.result.discard();
        self.lifecycle.release(generation);
    }

    /// Write and publish one job for a reserved generation. A stale, repeated,
    /// or cancelled publication fails and leaves any queued job untouched.
    pub fn publish_job(&self, generation: u8, job: Job, initial_progress: u8) -> bool {
        if !self.lifecycle.begin_job_write(generation) {
            return false;
        }
        self.job.write(job);
        let published = self
            .lifecycle
            .finish_job_write(generation, initial_progress);
        if !published {
            // Cancellation arrived during the write; this call still owns the slot.
            self.discard_job(generation);
        }
        published
    }

    /// Claim one published job on the worker core.
    pub fn take_job(&self) -> Option<Job> {
        let generation = self.lifecycle.claim_job()?;
        let job = self.job.take();
        if job.is_some() && self.lifecycle.finish_claim(generation) {
            return job;
        }
        // Cancellation arrived during the claim, or the slot was unexpectedly
        // empty: destroy the job and free the mailbox rather than wedge it.
        drop(job);
        self.lifecycle.release(generation);
        None
    }

    /// Publish a completed result, or destroy it if cancellation won the race.
    pub fn publish_result(&self, generation: u8, result: Output) -> bool {
        if !self.lifecycle.begin_publish(generation) {
            return false;
        }
        self.result.write(result);
        let published = self.lifecycle.finish_publish(generation);
        if !published {
            // Cancellation arrived during publication; this call still owns the slot.
            self.discard_result(generation);
        }
        published
    }

    pub fn take_result(&self, generation: u8) -> Option<Output> {
        if !self.lifecycle.claim_result(generation) {
            return None;
        }
        let result = self.result.take();
        self.lifecycle.release(generation);
        result
    }

    pub fn discard_completed(&self) {
        if let Some(generation) = self.lifecycle.claim_any_result() {
            self.discard_result(generation);
        }
    }

    /// Cancel one generation. A parked job or result is destroyed here; a
    /// write, claim, computation, or publication in progress is marked so that
    /// its owner destroys what it holds.
    pub fn cancel(&self, generation: u8) {
        match self.lifecycle.cancel(generation) {
            CancelAction::None | CancelAction::OwnerWillDiscard => {}
            CancelAction::DropQueuedJob => self.discard_job(generation),
            CancelAction::DropCompletedResult => self.discard_result(generation),
        }
    }

    /// Cancel whichever generation currently owns this mailbox, if any.
    pub fn cancel_active(&self) {
        if let Some(generation) = self.lifecycle.active_generation() {
            self.cancel(generation);
        }
    }

    pub fn progress(&self, generation: u8) -> u8 {
        self.lifecycle.progress(generation)
    }

    pub fn set_progress(&self, progress: u8) {
        self.lifecycle.set_progress(progress);
    }

    pub fn is_idle(&self) -> bool {
        self.lifecycle.is_idle()
    }
}

impl<Job: Send, Output: Send> Default for CrossCoreMailbox<Job, Output> {
    fn default() -> Self {
        Self::new()
    }
}
