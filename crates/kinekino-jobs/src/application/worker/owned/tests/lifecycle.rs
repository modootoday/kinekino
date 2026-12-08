use super::super::*;
use super::{Mode, finish, fixture, pending, start};
use crate::application::SourceBlobStore;
use std::sync::atomic::Ordering;

#[test]
fn late_cancel_keeps_unpublished_candidate_until_original_release() {
    let (store, blobs, executor) = fixture(Mode::Success);
    executor.closed.store(true, Ordering::SeqCst);
    executor.counts.hold_release.store(true, Ordering::SeqCst);
    let mut outcome = start(&store, &blobs, &executor);
    store.cancel();
    for _ in 0..8 {
        outcome = pending(outcome).poll();
    }
    let owner = pending(outcome);
    assert_eq!(store.current().state, JobState::Cancelling);
    assert_eq!(executor.counts.candidate_dropped.load(Ordering::SeqCst), 0);
    assert_eq!(executor.counts.publish.load(Ordering::SeqCst), 0);
    executor.counts.hold_release.store(false, Ordering::SeqCst);
    assert_eq!(
        finish(OwnedRunOutcome::Pending(owner)).state,
        JobState::Cancelled
    );
    assert_eq!(executor.counts.candidate_dropped.load(Ordering::SeqCst), 1);
}

#[test]
fn release_panic_retains_original_candidate_and_is_not_repolled_as_closed() {
    let (store, blobs, executor) = fixture(Mode::Success);
    executor.closed.store(true, Ordering::SeqCst);
    executor
        .counts
        .panic_release_once
        .store(true, Ordering::SeqCst);
    let mut outcome = start(&store, &blobs, &executor);
    for _ in 0..10 {
        outcome = pending(outcome).poll();
    }
    let owner = pending(outcome);
    assert!(owner.release_poisoned && owner.panic_payload.is_some());
    assert!(owner.verified().is_some());
    assert_eq!(executor.counts.release_calls.load(Ordering::SeqCst), 1);
    assert_eq!(executor.counts.candidate_dropped.load(Ordering::SeqCst), 0);
    assert_eq!(store.current().state, JobState::Verifying);
    assert_eq!(executor.counts.publish.load(Ordering::SeqCst), 1);
    assert_eq!(executor.counts.verify.load(Ordering::SeqCst), 1);
}

#[test]
fn publication_failure_stays_primary_while_candidate_cleanup_is_pending() {
    let (store, blobs, executor) = fixture(Mode::Success);
    executor.closed.store(true, Ordering::SeqCst);
    executor.counts.fail_publish.store(true, Ordering::SeqCst);
    executor
        .counts
        .fail_release_once
        .store(true, Ordering::SeqCst);
    executor.counts.hold_release.store(true, Ordering::SeqCst);
    let mut outcome = start(&store, &blobs, &executor);
    for _ in 0..10 {
        outcome = pending(outcome).poll();
    }
    let owner = pending(outcome);
    assert_eq!(
        owner.first_error().unwrap().message,
        "Original fixture publish failure"
    );
    assert!(owner.verified().is_none());
    assert_eq!(executor.counts.candidate_dropped.load(Ordering::SeqCst), 0);
    executor.counts.hold_release.store(false, Ordering::SeqCst);
    assert_eq!(
        finish(OwnedRunOutcome::Pending(owner)).state,
        JobState::Failed
    );
    assert_eq!(executor.counts.publish.load(Ordering::SeqCst), 1);
    assert_eq!(executor.counts.verify.load(Ordering::SeqCst), 0);
}

#[test]
fn original_start_cas_session_and_publication_are_each_used_once() {
    let (store, blobs, executor) = fixture(Mode::Success);
    let mut owner = pending(start(&store, &blobs, &executor));
    for _ in 0..3 {
        owner = pending(owner.poll());
    }
    assert_eq!(store.current().state, JobState::Running);
    assert_eq!(executor.counts.publish.load(Ordering::SeqCst), 0);
    assert_eq!(executor.counts.dropped.load(Ordering::SeqCst), 0);
    executor.closed.store(true, Ordering::SeqCst);
    let job = finish(OwnedRunOutcome::Pending(owner));
    assert_eq!(job.state, JobState::Completed);
    for count in [
        &executor.counts.prepare,
        &executor.counts.run,
        &executor.counts.publish,
        &executor.counts.verify,
        &executor.counts.dropped,
    ] {
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }
}

#[test]
fn cooperative_cancel_ack_requires_original_graceful_owner_closure() {
    for forced in [false, true] {
        let (store, blobs, executor) = fixture(Mode::Cooperative { forced });
        let owner = pending(start(&store, &blobs, &executor)).poll();
        assert_eq!(store.current().state, JobState::Cancelling);
        assert_eq!(executor.counts.dropped.load(Ordering::SeqCst), 0);
        executor.closed.store(true, Ordering::SeqCst);
        let job = finish(owner);
        assert_eq!(
            job.state,
            if forced {
                JobState::Failed
            } else {
                JobState::Cancelled
            }
        );
        assert_eq!(executor.counts.publish.load(Ordering::SeqCst), 0);
    }
}

#[test]
fn cancelled_error_is_durably_failed_instead_of_becoming_cancel_ack() {
    let (store, blobs, executor) = fixture(Mode::CancelledError);
    let outcome = start(&store, &blobs, &executor);
    executor.closed.store(true, Ordering::SeqCst);
    let job = finish(outcome);
    assert_eq!(job.state, JobState::Failed);
    let failure = job.failure.unwrap();
    assert_eq!(failure.code, ErrorCode::Cancelled);
    let reference: SourceBlobRef =
        serde_json::from_value(failure.details["owned_attempt_diagnostic"].clone()).unwrap();
    let body: serde_json::Value =
        serde_json::from_str(&blobs.read_utf8(&reference).unwrap()).unwrap();
    assert_eq!(
        body["first_error"]["reported_error_request_id"],
        "original-engine-diagnostic"
    );
    assert_eq!(body["input_sha256"], job.input_sha256);
    assert_eq!(executor.counts.publish.load(Ordering::SeqCst), 0);
}

#[test]
fn diagnostic_and_record_write_failures_keep_original_attempt_and_first_error() {
    let (store, blobs, executor) = fixture(Mode::CancelledError);
    let outcome = start(&store, &blobs, &executor);
    executor.closed.store(true, Ordering::SeqCst);
    blobs.fail_write.store(true, Ordering::SeqCst);
    let owner = pending(pending(outcome).poll());
    let owner = pending(owner.poll());
    assert_eq!(store.current().state, JobState::Cancelling);
    assert_eq!(
        owner.first_error.as_ref().unwrap().code,
        ErrorCode::Cancelled
    );
    blobs.fail_write.store(false, Ordering::SeqCst);
    store.fail_failure_cas.store(true, Ordering::SeqCst);
    let owner = pending(owner.poll());
    assert_eq!(store.current().state, JobState::Cancelling);
    let job = finish(OwnedRunOutcome::Pending(owner));
    assert_eq!(
        job.failure.unwrap().message,
        "Original engine failure while cancelling"
    );
    assert!(blobs.bodies.lock().unwrap().len() >= 2);
}

#[test]
fn changed_input_on_original_attempt_never_reaches_publication() {
    let (store, blobs, executor) = fixture(Mode::Success);
    let outcome = start(&store, &blobs, &executor);
    {
        let mut job = store.job.lock().unwrap();
        job.input.parameters = serde_json::json!({"changed":true});
        job.input_sha256 = job.input.sha256().unwrap();
    }
    executor.closed.store(true, Ordering::SeqCst);
    let mut owner = pending(outcome);
    for _ in 0..4 {
        owner = pending(owner.poll());
    }
    assert!(owner.first_error.is_some());
    assert_eq!(executor.counts.publish.load(Ordering::SeqCst), 0);
    assert!(store.current().output.is_none());
}

#[test]
fn actual_driver_preserves_session_and_panic_payload_before_recording_failure() {
    let (store, blobs, executor) = fixture(Mode::Panic);
    let owner = pending(start(&store, &blobs, &executor));
    assert!(owner.panic_payload.is_some());
    assert_eq!(executor.counts.dropped.load(Ordering::SeqCst), 0);
    executor.closed.store(true, Ordering::SeqCst);
    let job = finish(OwnedRunOutcome::Pending(owner));
    assert_eq!(job.state, JobState::Failed);
    assert_eq!(job.failure.unwrap().code, ErrorCode::Internal);
    assert_eq!(executor.counts.dropped.load(Ordering::SeqCst), 1);
}

#[test]
fn late_parent_cancel_discards_unpublished_success_after_graceful_closure() {
    let (store, blobs, executor) = fixture(Mode::Success);
    let outcome = start(&store, &blobs, &executor);
    store.cancel();
    executor.closed.store(true, Ordering::SeqCst);
    let job = finish(outcome);
    assert_eq!(job.state, JobState::Cancelled);
    assert_eq!(executor.counts.publish.load(Ordering::SeqCst), 0);
    assert_eq!(executor.counts.dropped.load(Ordering::SeqCst), 1);
}

#[test]
fn persistence_panics_retain_original_carrier_and_first_engine_error() {
    let (store, blobs, executor) = fixture(Mode::CancelledError);
    let outcome = start(&store, &blobs, &executor);
    executor.closed.store(true, Ordering::SeqCst);
    let owner = pending(pending(outcome).poll());
    let original = std::ptr::from_ref(owner.as_ref());
    blobs.panic_write.store(true, Ordering::SeqCst);
    let owner = pending(owner.poll());
    assert!(std::ptr::eq(original, owner.as_ref()));
    assert!(owner.panic_payload.is_some());
    assert_eq!(owner.first_error().unwrap().code, ErrorCode::Cancelled);
    assert_eq!(store.current().state, JobState::Cancelling);
    assert_eq!(executor.counts.dropped.load(Ordering::SeqCst), 1);
    store.panic_failure_cas.store(true, Ordering::SeqCst);
    let owner = pending(owner.poll());
    assert!(std::ptr::eq(original, owner.as_ref()));
    assert_eq!(owner.first_error().unwrap().code, ErrorCode::Cancelled);
    assert_eq!(store.current().state, JobState::Cancelling);
    assert_eq!(executor.counts.dropped.load(Ordering::SeqCst), 1);
    let job = finish(OwnedRunOutcome::Pending(owner));
    assert_eq!(job.state, JobState::Failed);
    assert_eq!(job.failure.unwrap().code, ErrorCode::Cancelled);
    assert_eq!(executor.counts.prepare.load(Ordering::SeqCst), 1);
    assert_eq!(executor.counts.run.load(Ordering::SeqCst), 1);
    assert_eq!(executor.counts.publish.load(Ordering::SeqCst), 0);
    assert_eq!(executor.counts.dropped.load(Ordering::SeqCst), 1);
}

#[test]
fn settled_observation_panic_keeps_original_candidate_until_durable_failure() {
    let (store, blobs, executor) = fixture(Mode::Success);
    let owner = pending(start(&store, &blobs, &executor));
    executor.closed.store(true, Ordering::SeqCst);
    let owner = pending(owner.poll());
    let original = std::ptr::from_ref(owner.as_ref());
    blobs.fail_write.store(true, Ordering::SeqCst);
    store.panic_get.store(true, Ordering::SeqCst);
    let owner = pending(owner.poll());
    assert!(std::ptr::eq(original, owner.as_ref()));
    assert!(owner.panic_payload.is_some());
    assert_eq!(owner.first_error().unwrap().code, ErrorCode::Internal);
    assert_eq!(store.current().state, JobState::Running);
    assert_eq!(executor.counts.dropped.load(Ordering::SeqCst), 1);
    assert_eq!(executor.counts.candidate_dropped.load(Ordering::SeqCst), 0);
    assert_eq!(executor.counts.publish.load(Ordering::SeqCst), 0);
    blobs.fail_write.store(false, Ordering::SeqCst);
    let job = finish(OwnedRunOutcome::Pending(owner));
    assert_eq!(job.state, JobState::Failed);
    assert_eq!(executor.counts.dropped.load(Ordering::SeqCst), 1);
    assert_eq!(executor.counts.candidate_dropped.load(Ordering::SeqCst), 1);
}

#[test]
fn committed_publication_cas_panic_cannot_release_original_candidate() {
    let (store, blobs, executor) = fixture(Mode::Success);
    let owner = pending(start(&store, &blobs, &executor));
    executor.closed.store(true, Ordering::SeqCst);
    let owner = pending(owner.poll());
    let original = std::ptr::from_ref(owner.as_ref());
    blobs.fail_write.store(true, Ordering::SeqCst);
    store
        .panic_after_publication_cas
        .store(true, Ordering::SeqCst);
    let owner = pending(owner.poll());
    assert!(std::ptr::eq(original, owner.as_ref()));
    assert!(owner.panic_payload.is_some());
    assert!(store.current().publication_started);
    assert_eq!(executor.counts.dropped.load(Ordering::SeqCst), 1);
    assert_eq!(executor.counts.candidate_dropped.load(Ordering::SeqCst), 0);
    assert_eq!(executor.counts.publish.load(Ordering::SeqCst), 0);
    blobs.fail_write.store(false, Ordering::SeqCst);
    let job = finish(OwnedRunOutcome::Pending(owner));
    assert_eq!(job.state, JobState::Failed);
    assert!(job.output.is_none());
    assert_eq!(executor.counts.prepare.load(Ordering::SeqCst), 1);
    assert_eq!(executor.counts.run.load(Ordering::SeqCst), 1);
    assert_eq!(executor.counts.publish.load(Ordering::SeqCst), 0);
    assert_eq!(executor.counts.dropped.load(Ordering::SeqCst), 1);
    assert_eq!(executor.counts.candidate_dropped.load(Ordering::SeqCst), 1);
}
