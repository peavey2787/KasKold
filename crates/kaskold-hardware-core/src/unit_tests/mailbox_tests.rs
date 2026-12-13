use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

use crate::runtime::worker::{CancelAction, CrossCoreMailbox, ReserveError, WorkerLifecycle};

/// A payload that counts its drops, so each path proves it destroys a value exactly once.
struct Probe {
    id: u8,
    drops: Arc<AtomicUsize>,
}

impl Probe {
    fn new(id: u8, drops: &Arc<AtomicUsize>) -> Self {
        Self {
            id,
            drops: Arc::clone(drops),
        }
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        self.drops.fetch_add(1, Ordering::SeqCst);
    }
}

fn counter() -> Arc<AtomicUsize> {
    Arc::new(AtomicUsize::new(0))
}

fn drops(counter: &Arc<AtomicUsize>) -> usize {
    counter.load(Ordering::SeqCst)
}

fn ready_mailbox() -> CrossCoreMailbox<Probe, Probe> {
    let mailbox = CrossCoreMailbox::new();
    mailbox.mark_ready();
    mailbox
}

fn ready_lifecycle() -> WorkerLifecycle {
    let lifecycle = WorkerLifecycle::new();
    lifecycle.mark_ready();
    lifecycle
}

/// A fresh lifecycle whose only generation is BUSY on the worker.
fn busy_lifecycle() -> (WorkerLifecycle, u8) {
    let lifecycle = ready_lifecycle();
    let generation = lifecycle.reserve().expect("reserve");
    assert!(lifecycle.begin_job_write(generation));
    assert!(lifecycle.finish_job_write(generation, 1));
    assert_eq!(lifecycle.claim_job(), Some(generation));
    assert!(lifecycle.finish_claim(generation));
    (lifecycle, generation)
}

#[test]
fn a_round_trip_reports_progress_only_while_its_generation_is_live() {
    let mailbox = CrossCoreMailbox::<u32, u64>::default();
    assert_eq!(mailbox.reserve(), Err(ReserveError::Unavailable));
    assert!(mailbox.is_idle());
    mailbox.mark_ready();
    let generation = mailbox.reserve().expect("reserve");
    assert_eq!(mailbox.reserve(), Err(ReserveError::Busy));
    assert!(!mailbox.is_idle());
    assert!(mailbox.publish_job(generation, 0x1122_3344, 7));
    assert_eq!(mailbox.progress(generation), 7);
    assert_eq!(mailbox.progress(generation.wrapping_add(1)), 0);
    assert_eq!(mailbox.take_job(), Some(0x1122_3344));
    assert_eq!(mailbox.take_job(), None);
    mailbox.set_progress(63);
    assert_eq!(mailbox.progress(generation), 63);
    assert!(mailbox.publish_result(generation, 0x5566_7788_99aa_bbcc));
    assert!(!mailbox.publish_result(generation, 1));
    assert_eq!(mailbox.take_result(generation), Some(0x5566_7788_99aa_bbcc));
    assert_eq!(mailbox.take_result(generation), None);
    assert!(mailbox.is_idle());
    assert_eq!(mailbox.progress(generation), 0);

    let next = mailbox.reserve().expect("reserve again");
    assert_eq!(next, generation.wrapping_add(1));
    assert_eq!(mailbox.progress(next), 0);
}

#[test]
fn a_repeated_stale_or_unreserved_publication_leaves_the_queued_job_untouched() {
    let mailbox = ready_mailbox();
    let rejected = counter();
    assert!(!mailbox.publish_job(1, Probe::new(9, &rejected), 1));
    assert_eq!(drops(&rejected), 1);

    let queued = counter();
    let generation = mailbox.reserve().expect("reserve");
    assert!(mailbox.publish_job(generation, Probe::new(1, &queued), 5));
    assert!(!mailbox.publish_job(generation, Probe::new(2, &rejected), 6));
    assert!(!mailbox.publish_job(generation.wrapping_sub(1), Probe::new(3, &rejected), 6));
    assert_eq!(drops(&rejected), 3);
    assert_eq!(drops(&queued), 0);
    assert_eq!(mailbox.progress(generation), 5);

    let job = mailbox.take_job().expect("the first job stays queued");
    assert_eq!(job.id, 1);
    drop(job);
    assert_eq!(drops(&queued), 1);
}

#[test]
fn cancelling_a_reservation_frees_the_mailbox_and_rejects_its_publication() {
    let mailbox = ready_mailbox();
    let rejected = counter();
    let generation = mailbox.reserve().expect("reserve");
    mailbox.cancel(generation);
    assert!(mailbox.is_idle());
    assert!(!mailbox.publish_job(generation, Probe::new(1, &rejected), 1));
    assert_eq!(drops(&rejected), 1);
    assert!(mailbox.is_idle());
    assert_eq!(mailbox.reserve(), Ok(generation.wrapping_add(1)));
}

#[test]
fn cancelling_a_queued_job_destroys_it_once_before_the_worker_can_claim_it() {
    let mailbox = ready_mailbox();
    let jobs = counter();
    let generation = mailbox.reserve().expect("reserve");
    assert!(mailbox.publish_job(generation, Probe::new(1, &jobs), 4));
    mailbox.cancel(generation);
    assert_eq!(drops(&jobs), 1);
    assert!(mailbox.is_idle());
    assert_eq!(mailbox.progress(generation), 0);
    assert!(mailbox.take_job().is_none());
    mailbox.cancel(generation);
    assert_eq!(drops(&jobs), 1);
}

#[test]
fn a_computation_cancelled_mid_flight_is_discarded_when_the_worker_publishes() {
    let mailbox = ready_mailbox();
    let values = counter();
    let generation = mailbox.reserve().expect("reserve");
    assert!(mailbox.publish_job(generation, Probe::new(1, &values), 4));
    let job = mailbox.take_job().expect("claim");
    mailbox.set_progress(50);
    mailbox.cancel(generation);
    mailbox.cancel(generation);
    assert_eq!(mailbox.progress(generation), 0);
    assert!(!mailbox.is_idle());
    assert_eq!(mailbox.reserve(), Err(ReserveError::Busy));

    drop(job);
    assert!(!mailbox.publish_result(generation, Probe::new(2, &values)));
    assert_eq!(drops(&values), 2);
    assert!(mailbox.is_idle());
    assert!(mailbox.take_result(generation).is_none());
    assert_eq!(mailbox.reserve(), Ok(generation.wrapping_add(1)));
}

#[test]
fn cancelling_a_completed_result_destroys_it_once() {
    let mailbox = ready_mailbox();
    let jobs = counter();
    let results = counter();
    let generation = mailbox.reserve().expect("reserve");
    assert!(mailbox.publish_job(generation, Probe::new(1, &jobs), 4));
    drop(mailbox.take_job());
    assert!(mailbox.publish_result(generation, Probe::new(2, &results)));
    mailbox.cancel(generation);
    assert_eq!(drops(&results), 1);
    assert!(mailbox.is_idle());
    assert!(mailbox.take_result(generation).is_none());
    assert_eq!(drops(&jobs), 1);
}

#[test]
fn discarding_destroys_only_a_completed_result() {
    let mailbox = ready_mailbox();
    mailbox.discard_completed();
    assert!(mailbox.is_idle());

    let jobs = counter();
    let results = counter();
    let generation = mailbox.reserve().expect("reserve");
    assert!(mailbox.publish_job(generation, Probe::new(1, &jobs), 4));
    mailbox.discard_completed();
    assert_eq!(drops(&jobs), 0);
    drop(mailbox.take_job().expect("the queued job survives"));
    mailbox.discard_completed();
    assert!(!mailbox.is_idle());
    assert!(mailbox.publish_result(generation, Probe::new(2, &results)));
    mailbox.discard_completed();
    assert_eq!(drops(&results), 1);
    assert!(mailbox.is_idle());
    mailbox.discard_completed();
    assert_eq!(drops(&results), 1);
}

#[test]
fn a_stale_generation_cannot_cancel_take_or_publish_newer_work() {
    let mailbox = ready_mailbox();
    let values = counter();
    let old = mailbox.reserve().expect("reserve old");
    mailbox.cancel(old);
    let current = mailbox.reserve().expect("reserve current");
    assert_ne!(old, current);
    assert!(mailbox.publish_job(current, Probe::new(1, &values), 2));
    mailbox.cancel(old);
    assert_eq!(mailbox.progress(current), 2);
    assert_eq!(mailbox.progress(old), 0);

    let job = mailbox.take_job().expect("current job");
    assert_eq!(job.id, 1);
    assert!(!mailbox.publish_result(old, Probe::new(2, &values)));
    assert!(!mailbox.is_idle());
    assert!(mailbox.publish_result(current, Probe::new(3, &values)));
    assert!(mailbox.take_result(old).is_none());
    let result = mailbox.take_result(current).expect("current result");
    assert_eq!(result.id, 3);
    drop((job, result));
    assert_eq!(drops(&values), 3);
}

#[test]
fn cancel_active_cancels_whichever_generation_owns_the_mailbox() {
    let mailbox = CrossCoreMailbox::<Probe, Probe>::new();
    mailbox.cancel_active();
    assert!(mailbox.is_idle());
    mailbox.mark_ready();

    let values = counter();
    let queued = mailbox.reserve().expect("reserve queued");
    assert!(mailbox.publish_job(queued, Probe::new(1, &values), 3));
    mailbox.cancel_active();
    assert_eq!(drops(&values), 1);
    assert!(mailbox.is_idle());

    let busy = mailbox.reserve().expect("reserve busy");
    assert!(mailbox.publish_job(busy, Probe::new(2, &values), 3));
    drop(mailbox.take_job().expect("claim"));
    mailbox.cancel_active();
    mailbox.cancel_active();
    assert!(!mailbox.is_idle());
    assert!(!mailbox.publish_result(busy, Probe::new(3, &values)));
    assert_eq!(drops(&values), 3);
    assert!(mailbox.is_idle());
}

#[test]
fn cancellation_during_a_job_write_is_resolved_by_the_writer() {
    let lifecycle = ready_lifecycle();
    let generation = lifecycle.reserve().expect("reserve");
    assert!(lifecycle.begin_job_write(generation));
    assert!(!lifecycle.begin_job_write(generation));
    assert_eq!(lifecycle.cancel(generation), CancelAction::OwnerWillDiscard);
    assert_eq!(lifecycle.cancel(generation), CancelAction::None);
    assert!(!lifecycle.finish_job_write(generation, 9));
    assert_eq!(lifecycle.progress(generation), 0);
    assert_eq!(lifecycle.claim_job(), None);
    assert!(!lifecycle.is_idle());
    lifecycle.release(generation);
    assert!(lifecycle.is_idle());
}

#[test]
fn cancellation_during_a_job_claim_is_resolved_by_the_claimer() {
    let lifecycle = ready_lifecycle();
    let generation = lifecycle.reserve().expect("reserve");
    assert!(lifecycle.begin_job_write(generation));
    assert!(lifecycle.finish_job_write(generation, 1));
    assert_eq!(lifecycle.claim_job(), Some(generation));
    assert_eq!(lifecycle.claim_job(), None);
    assert_eq!(lifecycle.cancel(generation), CancelAction::OwnerWillDiscard);
    assert!(!lifecycle.finish_claim(generation));
    assert!(!lifecycle.begin_publish(generation));
    assert!(!lifecycle.is_idle());
    lifecycle.release(generation);
    assert!(lifecycle.is_idle());
}

#[test]
fn cancellation_during_a_computation_is_resolved_when_the_worker_publishes() {
    let (lifecycle, generation) = busy_lifecycle();
    assert_eq!(lifecycle.cancel(generation), CancelAction::OwnerWillDiscard);
    assert_eq!(lifecycle.reserve(), Err(ReserveError::Busy));
    assert!(!lifecycle.finish_publish(generation));
    assert!(!lifecycle.begin_publish(generation.wrapping_add(1)));
    assert!(!lifecycle.is_idle());
    assert!(!lifecycle.begin_publish(generation));
    assert!(lifecycle.is_idle());
}

#[test]
fn cancellation_during_a_publication_is_resolved_by_the_publisher() {
    let (lifecycle, generation) = busy_lifecycle();
    assert!(lifecycle.begin_publish(generation));
    assert_eq!(lifecycle.cancel(generation), CancelAction::OwnerWillDiscard);
    assert!(!lifecycle.finish_publish(generation));
    assert!(!lifecycle.claim_result(generation));
    assert_eq!(lifecycle.claim_any_result(), None);
    assert!(!lifecycle.is_idle());
    lifecycle.release(generation);
    assert!(lifecycle.is_idle());
}

#[test]
fn cancellation_claims_a_parked_slot_for_the_canceller() {
    let lifecycle = ready_lifecycle();
    let queued = lifecycle.reserve().expect("reserve");
    assert!(lifecycle.begin_job_write(queued));
    assert!(lifecycle.finish_job_write(queued, 1));
    assert_eq!(lifecycle.cancel(queued), CancelAction::DropQueuedJob);
    assert_eq!(lifecycle.claim_job(), None);
    assert_eq!(lifecycle.cancel(queued), CancelAction::None);
    lifecycle.release(queued);
    assert!(lifecycle.is_idle());

    let (lifecycle, completed) = busy_lifecycle();
    assert!(lifecycle.begin_publish(completed));
    assert!(lifecycle.finish_publish(completed));
    assert_eq!(
        lifecycle.cancel(completed),
        CancelAction::DropCompletedResult
    );
    assert!(!lifecycle.claim_result(completed));
    assert_eq!(lifecycle.claim_any_result(), None);
    lifecycle.release(completed);
    assert!(lifecycle.is_idle());
}

#[test]
fn a_result_being_taken_cannot_be_cancelled() {
    let (lifecycle, generation) = busy_lifecycle();
    assert!(lifecycle.begin_publish(generation));
    assert!(lifecycle.finish_publish(generation));
    assert_eq!(lifecycle.claim_any_result(), Some(generation));
    assert_eq!(lifecycle.cancel(generation), CancelAction::None);
    assert_eq!(lifecycle.active_generation(), Some(generation));
    lifecycle.release(generation);
    assert_eq!(lifecycle.active_generation(), None);
}

#[test]
fn reservations_advance_the_generation_by_one_and_wrap() {
    let lifecycle = ready_lifecycle();
    let mut expected = 1u8;
    for _ in 0..=u8::MAX {
        let generation = lifecycle.reserve().expect("reserve");
        assert_eq!(generation, expected);
        assert_eq!(lifecycle.cancel(generation), CancelAction::None);
        assert!(lifecycle.is_idle());
        expected = expected.wrapping_add(1);
    }
}
