use super::*;

#[test]
fn contradictory_original_exit_observation_blocks_publication() {
    let control = Control::new();
    let (scope, gate) = fixture(&control);
    let (owner, _, _) = owner(vec![
        Ok(OwnerObservation::Exited {
            exit_code: 7,
            family_empty: false,
            streams_eof: true,
            forced: false,
        }),
        Ok(exited(false, 0)),
    ]);
    let pending = retained(scope.retain(owner, Ok(1)).poll_close(control.deadline));
    let mut result = settled(pending.poll_close(control.deadline));
    assert_eq!(
        result.diagnostic().first().unwrap().code(),
        ErrorCode::Internal
    );
    assert!(gate.reserve(&mut result).is_err());
}

#[test]
fn expired_original_deadline_blocks_cas_even_after_clean_settlement() {
    let mut control = Control::new();
    control.deadline = Instant::now() - Duration::from_secs(1);
    let (scope, gate) = fixture(&control);
    let (owner, _, _) = owner(vec![Ok(exited(false, 0))]);
    let mut result = settled(scope.retain(owner, Ok(1)).poll_close(control.deadline));
    assert_eq!(
        gate.reserve(&mut result).err().unwrap().code,
        ErrorCode::Timeout
    );
    assert_eq!(control.reservations.load(Ordering::SeqCst), 0);
}

#[test]
fn permit_from_other_binding_does_not_release_candidate() {
    let control = Control::new();
    let (scope, gate) = fixture(&control);
    let (other_scope, other_gate) = fixture(&control);
    let (original_owner, _, _) = owner(vec![Ok(exited(false, 0))]);
    let (other_owner, _, _) = owner(vec![Ok(exited(false, 0))]);
    let mut original = settled(
        scope
            .retain(original_owner, Ok(1))
            .poll_close(control.deadline),
    );
    let mut other = settled(
        other_scope
            .retain(other_owner, Ok(2))
            .poll_close(control.deadline),
    );
    let original_permit = gate.reserve(&mut original).unwrap();
    let other_permit = other_gate.reserve(&mut other).unwrap();
    let rejected = original.into_candidate(other_permit).err().unwrap();
    let (original, other_permit) = rejected.into_parts();
    assert_eq!(original.into_candidate(original_permit).ok(), Some(1));
    assert_eq!(other.into_candidate(other_permit).ok(), Some(2));
}

#[test]
fn post_cas_deadline_keeps_reservation_and_candidate_without_repeating_cas() {
    let control = Control::new();
    let (scope, gate) = fixture(&control);
    let (owner, _, _) = owner(vec![Ok(exited(false, 0))]);
    let mut result = settled(scope.retain(owner, Ok(3)).poll_close(control.deadline));
    control.delay_cas.store(true, Ordering::SeqCst);
    assert_eq!(
        gate.reserve(&mut result).err().unwrap().code,
        ErrorCode::Timeout
    );
    assert!(result.publication_reserved());
    assert!(!result.permit_issued);
    assert!(result.candidate.is_some());
    assert_eq!(
        result.diagnostic().first().unwrap().code(),
        ErrorCode::Timeout
    );
    assert!(gate.reserve(&mut result).is_err());
    assert_eq!(control.reservations.load(Ordering::SeqCst), 1);
}

#[test]
fn expired_permit_keeps_candidate_permit_and_original_timeout() {
    let control = Control::new();
    let (scope, gate) = fixture(&control);
    let (owner, _, _) = owner(vec![Ok(exited(false, 0))]);
    let mut result = settled(scope.retain(owner, Ok(4)).poll_close(control.deadline));
    let permit = gate.reserve(&mut result).unwrap();
    control.clock.advance(Duration::from_secs(60));
    let rejected = result.into_candidate(permit).err().unwrap();
    let (mut result, permit) = rejected.into_parts();
    assert!(result.publication_reserved());
    assert!(result.candidate.is_some());
    assert_eq!(
        result.diagnostic().first().unwrap().code(),
        ErrorCode::Timeout
    );
    assert!(gate.reserve(&mut result).is_err());
    assert!(result.into_candidate(permit).is_err());
    assert_eq!(control.reservations.load(Ordering::SeqCst), 1);
}

#[test]
fn panic_payload_and_original_owner_are_retained_together() {
    let control = Control::new();
    let (scope, _) = fixture(&control);
    let (mut owner, drops, _) = owner(vec![]);
    let payload_drops = Arc::new(AtomicUsize::new(0));
    owner.panic_payload_drops = Some(Arc::clone(&payload_drops));
    let pending = retained(scope.retain(owner, Ok(5)).poll_close(control.deadline));
    assert!(pending.poll_poisoned());
    assert!(pending.panic_payload_retained());
    assert_eq!(drops.load(Ordering::SeqCst), 0);
    assert_eq!(payload_drops.load(Ordering::SeqCst), 0);
    let pending = retained(pending.poll_close(control.deadline));
    assert_eq!(payload_drops.load(Ordering::SeqCst), 0);
    drop(pending);
    // Explicit fixture disposal only; this is not a product cleanup receipt.
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    assert_eq!(payload_drops.load(Ordering::SeqCst), 1);
}

#[test]
fn core_binding_rejects_non_running_record_and_changed_original_deadline() {
    let mut control = Control::new();
    let binding = CoreAttemptBinding::from_running(&control.running, &control).unwrap();
    let scope = binding.scope(&control).unwrap();
    assert_eq!(scope.identity(), &control.identity);
    assert_eq!(scope.deadline(), control.deadline);
    assert!(scope.observe_cooperative_cancellation().is_none());
    let mut queued = control.running.clone();
    queued.state = crate::domain::JobState::Queued;
    assert!(CoreAttemptBinding::from_running(&queued, &control).is_err());
    control.deadline += Duration::from_secs(1);
    assert!(binding.scope(&control).is_err());
    assert!(binding.gate(&control).is_err());
}

#[test]
fn cooperative_marker_remains_bound_to_one_core_admission() {
    let control = Control::new();
    control.cancel.store(true, Ordering::SeqCst);
    let binding = CoreAttemptBinding::from_running(&control.running, &control).unwrap();
    let other = CoreAttemptBinding::from_running(&control.running, &control).unwrap();
    let marker = binding
        .scope(&control)
        .unwrap()
        .observe_cooperative_cancellation()
        .unwrap();
    assert!(binding.cancellation_matches(&marker));
    assert!(!other.cancellation_matches(&marker));
}

struct Session {
    drops: Arc<AtomicUsize>,
    panic_run: bool,
    fail_cancelled: bool,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.drops.fetch_add(1, Ordering::SeqCst);
    }
}
impl OwnedAttemptSession for Session {
    type Candidate = u64;
    fn run(
        &mut self,
        _: &PreparedJobInput,
        _: &dyn crate::application::SourceBlobStore,
        _: &AttemptScope<'_>,
    ) -> SessionRun<u64> {
        assert!(!self.panic_run, "Synthetic original session run panic");
        if self.fail_cancelled {
            let mut error = ApiError::new(
                ErrorCode::Cancelled,
                "Original engine error, not cooperative marker",
            );
            error.request_id = "original-diagnostic-request".into();
            SessionRun::Failed(error)
        } else {
            SessionRun::Candidate(9)
        }
    }
    fn poll_close(&mut self, _: Instant) -> Result<OwnerObservation, ApiError> {
        Ok(exited(false, 0))
    }
}
struct Blobs;
impl crate::application::SourceBlobStore for Blobs {
    fn put_utf8(&self, _: &str) -> Result<SourceBlobRef, ApiError> {
        unreachable!()
    }
    fn read_utf8(&self, _: &SourceBlobRef) -> Result<String, ApiError> {
        unreachable!()
    }
}

#[test]
fn session_run_unwind_keeps_original_parent_owned_box_until_observed_close() {
    let control = Control::new();
    let binding = CoreAttemptBinding::from_running(&control.running, &control).unwrap();
    let drops = Arc::new(AtomicUsize::new(0));
    let execution = run_prepared(
        Box::new(Session {
            drops: Arc::clone(&drops),
            panic_run: true,
            fail_cancelled: false,
        }),
        &control.running.input,
        &Blobs,
        binding.scope(&control).unwrap(),
    );
    assert_eq!(drops.load(Ordering::SeqCst), 0);
    assert_eq!(
        execution.first_error.as_ref().unwrap().code,
        ErrorCode::Internal
    );
    assert!(execution.panic_payload.is_some());
    let mut result = settled(execution.retained.poll_close(control.deadline));
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    assert!(
        binding
            .gate(&control)
            .unwrap()
            .reserve(&mut result)
            .is_err()
    );
}

#[test]
fn cancelled_error_remains_failure_in_parent_owned_session_bridge() {
    let control = Control::new();
    control.cancel.store(true, Ordering::SeqCst);
    let binding = CoreAttemptBinding::from_running(&control.running, &control).unwrap();
    let execution = run_prepared(
        Box::new(Session {
            drops: Arc::new(AtomicUsize::new(0)),
            panic_run: false,
            fail_cancelled: true,
        }),
        &control.running.input,
        &Blobs,
        binding.scope(&control).unwrap(),
    );
    assert_eq!(
        execution.first_error.as_ref().unwrap().request_id,
        "original-diagnostic-request"
    );
    let mut result = settled(execution.retained.poll_close(control.deadline));
    assert!(result.candidate_ref().is_none());
    assert_eq!(
        result.diagnostic().first().unwrap().code(),
        ErrorCode::Cancelled
    );
    assert!(
        binding
            .gate(&control)
            .unwrap()
            .reserve(&mut result)
            .is_err()
    );
}

#[test]
fn parent_no_child_settlement_preserves_absent_exit_and_forbids_publication() {
    let control = Control::new();
    let (scope, gate) = fixture(&control);
    let (owner, drops, _) = owner(vec![Ok(OwnerObservation::NotStarted)]);
    let mut result = settled(scope.retain(owner, Ok(1)).poll_close(control.deadline));
    assert_eq!(result.kind(), SettlementKind::NotStarted);
    assert_eq!(result.observed_exit(), None);
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    assert!(gate.reserve(&mut result).is_err());
    assert_eq!(control.reservations.load(Ordering::SeqCst), 0);
}

#[test]
fn contradictory_no_child_report_retains_original_owner_until_actual_closure() {
    let control = Control::new();
    let (scope, gate) = fixture(&control);
    let (owner, drops, _) = owner(vec![
        Ok(OwnerObservation::Exited {
            exit_code: 0,
            family_empty: false,
            streams_eof: false,
            forced: false,
        }),
        Ok(OwnerObservation::NotStarted),
        Ok(exited(false, 0)),
    ]);
    let owner = retained(scope.retain(owner, Ok(1)).poll_close(control.deadline));
    let owner = retained(owner.poll_close(control.deadline));
    assert_eq!(drops.load(Ordering::SeqCst), 0);
    let mut result = settled(owner.poll_close(control.deadline));
    assert_eq!(
        result.diagnostic().first().unwrap().code(),
        ErrorCode::Internal
    );
    assert!(gate.reserve(&mut result).is_err());
}
