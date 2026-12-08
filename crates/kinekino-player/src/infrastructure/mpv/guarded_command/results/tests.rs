mod export_tests {
    use super::super::super::{barrier::Sample, scope::ConnectionFence};
    use super::super::*;
    use crate::application::playback_session::{
        NativeResultProvenance, PreparedNativeResultExport,
    };
    use std::{cell::RefCell, time::Duration};

    fn prepared() -> PreparedNativeResultExport {
        PreparedNativeResultExport {
            provenance: NativeResultProvenance {
                registry_generation: "generation-31".into(),
                session: "session-2".into(),
                pass: 3,
                segment: "segment-4".into(),
                expected_revision: 5,
            },
        }
    }
    fn grant(host: &Arc<HostScope>, link: &Arc<ConnectionFence>) -> GrantKey {
        let identity = Identity {
            engine: 7,
            resolution: [3; 32],
            connection: 1,
            lifecycle: 2,
            entry: Some(9),
        };
        let (key, _) = host
            .registry
            .reserve_observation(
                host,
                link,
                identity,
                link.generation(),
                Instant::now() + Duration::from_secs(30),
            )
            .unwrap();
        host.registry
            .complete_observation(
                &key,
                link,
                Sample {
                    entry: 9,
                    position: 3.0,
                    duration: 60.0,
                    paused: false,
                    idle: false,
                },
            )
            .unwrap();
        key
    }
    fn admitted(
        host: &Arc<HostScope>,
        link: &Arc<ConnectionFence>,
    ) -> (
        crate::application::playback_session::ExportedGuardedSeekSubmission,
        Ticket,
    ) {
        let key = grant(host, link);
        let captured = RefCell::new(None);
        let output = host
            .registry
            .admit_exported_observation(&key, link, prepared(), |packet| {
                *captured.borrow_mut() = Some(packet.ticket);
                Ok(())
            })
            .unwrap();
        (output, captured.into_inner().unwrap())
    }
    #[test]
    fn original_row_and_caller_keep_one_cell_and_recovery_after_lost_reply() {
        let host = HostScope::testing();
        let link = host.connect(7).unwrap();
        let (output, ticket) = admitted(&host, &link);
        assert_eq!(ticket.id, 1);
        let recovered = host
            .registry
            .exported_references(prepared().provenance)
            .unwrap();
        assert_eq!(recovered.len(), 1);
        assert!(
            recovered[0]
                .ticket
                .shares_read_cell(&output.submission.ticket)
        );
        output
            .submission
            .ticket
            .bind_read_context(Arc::new(19_u64))
            .unwrap();
        assert!(recovered[0].ticket.read_context().is_some());
        assert_eq!(
            host.registry
                .resolve_export(&recovered[0])
                .unwrap_err()
                .code,
            ErrorCode::Unsupported
        );
        host.registry.invalidate_observations(true).unwrap();
        drop(output);
        assert_eq!(
            host.registry
                .exported_references(prepared().provenance)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(host.registry.0.lock().unwrap().grants.len(), 0);
    }
    #[test]
    fn failed_send_releases_original_grant_and_tentative_export_row() {
        let host = HostScope::testing();
        let link = host.connect(7).unwrap();
        let key = grant(&host, &link);
        let error = host
            .registry
            .admit_exported_observation(&key, &link, prepared(), |_| {
                Err(ApiError::new(
                    ErrorCode::EngineFailed,
                    "original send failure",
                ))
            })
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::EngineFailed);
        let rows = host.registry.0.lock().unwrap();
        assert!(rows.rows.is_empty());
        assert!(rows.grants.is_empty());
    }
    #[test]
    fn full64_pending_consume_and_terminal_once_use_only_original_slots() {
        let host = HostScope::testing();
        let link = host.connect(7).unwrap();
        let mut tickets = Vec::new();
        for _ in 0..CAPACITY {
            tickets.push(admitted(&host, &link));
        }
        assert_eq!(host.registry.0.lock().unwrap().rows.len(), CAPACITY);
        let identity = tickets[0].1.identity.clone();
        assert_eq!(
            host.registry
                .reserve_observation(
                    &host,
                    &link,
                    identity,
                    link.generation(),
                    Instant::now() + Duration::from_secs(30)
                )
                .err()
                .unwrap()
                .code,
            ErrorCode::ResourceExhausted
        );
        let ticket = &tickets[0].1;
        assert_eq!(
            host.registry.read(ticket, true).unwrap_err().code,
            ErrorCode::NeedsInput
        );
        assert_eq!(
            host.registry
                .exported_references(prepared().provenance)
                .unwrap()
                .len(),
            CAPACITY
        );
        host.registry
            .transition(ticket, GuardedSeekState::RejectedBeforeWrite, None)
            .unwrap();
        host.registry.read(ticket, true).unwrap();
        assert_eq!(
            host.registry.read(ticket, true).unwrap_err().code,
            ErrorCode::NotFound
        );
        assert_eq!(
            host.registry
                .exported_references(prepared().provenance)
                .unwrap()
                .len(),
            CAPACITY - 1
        );
        assert_eq!(
            host.registry
                .resolve_export(&tickets[0].0.reference)
                .unwrap_err()
                .code,
            ErrorCode::NotFound
        );
    }
    #[test]
    fn weak_original_capability_does_not_keep_registry_or_host_alive() {
        let host = HostScope::testing();
        let link = host.connect(7).unwrap();
        let (output, ticket) = admitted(&host, &link);
        let owner = Arc::downgrade(&host.registry.0);
        let weak_host = Arc::downgrade(&host);
        let foreign = Registry::default();
        assert_eq!(
            foreign.resolve_export(&output.reference).unwrap_err().code,
            ErrorCode::NotFound
        );
        drop(link);
        drop(host);
        assert!(owner.upgrade().is_none());
        assert!(weak_host.upgrade().is_none());
        assert_eq!(
            ticket.check_host().unwrap_err().code,
            ErrorCode::SourceExpired
        );
        assert!(
            output
                .reference
                .ticket
                .shares_read_cell(&output.submission.ticket)
        );
    }
    #[test]
    fn bounded_export_error_preserves_hash_length_and_utf8() {
        let original = Failure::text(FailureStage::Acknowledgement, &"한".repeat(4000));
        let failure = bound_export_failure(true, original.clone());
        assert!(failure.prefix.len() <= super::super::super::exports::EXPORT_FAILURE_PREFIX_BYTES);
        assert_eq!(failure.sha256, original.sha256);
        assert_eq!(failure.original_bytes, 12000);
        assert!(failure.truncated);
        assert_eq!(
            bound_export_failure(false, original.clone()).prefix,
            original.prefix
        );
    }
}
#[cfg(feature = "validation-export-delivery-loss")]
mod validation_counter_tests {
    use super::super::*;
    #[test]
    fn overflow_is_unknown_and_never_wraps_to_zero() {
        let mut counts = ValidationCounters {
            attempts: u64::MAX,
            enqueued: 0,
            overflowed: false,
        };
        ValidationCounters::increment(&mut counts.attempts, &mut counts.overflowed);
        assert_eq!(counts.attempts, u64::MAX);
        assert_eq!(
            counts.snapshot().unwrap_err().code,
            ErrorCode::ResourceExhausted
        );
    }
    #[test]
    fn poisoned_registry_counters_are_not_reported_as_zero() {
        let registry = Registry::default();
        let original = registry.clone();
        assert!(
            std::thread::spawn(move || {
                let _held = original.0.lock().unwrap();
                panic!("synthetic counter poison");
            })
            .join()
            .is_err()
        );
        assert!(registry.validation_export_counts().is_err());
    }
}
