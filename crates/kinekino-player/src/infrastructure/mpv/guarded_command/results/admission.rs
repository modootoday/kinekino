use super::super::scope::{ConnectionFence, HostScope};
#[cfg(test)]
use super::CAPACITY;
#[cfg(test)]
use super::Identity;
#[cfg(feature = "validation-export-delivery-loss")]
use super::ValidationCounters;
use super::{
    AdmissionOutput, CONSUMED, Failure, FailureStage, GrantKey, Registry, Snapshot, Ticket,
    bound_export_failure, missing, poisoned,
};
use crate::application::{
    api::{ApiError, ErrorCode},
    playback_control::ControlReceipt,
    playback_session::GuardedSeekState,
};
use std::sync::{Arc, Weak, atomic::Ordering};
use std::time::Instant;

impl Registry {
    pub fn admit_observation(
        &self,
        key: &GrantKey,
        link: &ConnectionFence,
        send: impl FnOnce(super::super::queue::SubmitInput) -> Result<(), ApiError>,
    ) -> Result<crate::application::playback_session::GuardedSeekSubmission, ApiError> {
        self.admit_prepared(key, link, None, None, None, send)
            .map(|output| output.submission)
    }
    #[cfg(test)]
    pub(in super::super) fn admit_exported_observation(
        &self,
        key: &GrantKey,
        link: &ConnectionFence,
        export: crate::application::playback_session::PreparedNativeResultExport,
        send: impl FnOnce(super::super::queue::SubmitInput) -> Result<(), ApiError>,
    ) -> Result<crate::application::playback_session::ExportedGuardedSeekSubmission, ApiError> {
        let output = self.admit_prepared(
            key,
            link,
            Some(super::super::exports::ExportPreparation::Legacy(export)),
            None,
            None,
            send,
        )?;
        Ok(
            crate::application::playback_session::ExportedGuardedSeekSubmission {
                submission: output.submission,
                reference: output
                    .reference
                    .expect("export was prepared before admission"),
            },
        )
    }
    pub(in super::super) fn admit_standalone_export(
        &self,
        key: &GrantKey,
        link: &ConnectionFence,
        export: crate::application::playback_session::PreparedNativeResultExport,
        owner: super::super::scope::StandaloneExportOwner,
        send: impl FnOnce(super::super::queue::SubmitInput) -> Result<(), ApiError>,
    ) -> Result<crate::application::playback_session::ExportedGuardedSeekSubmission, ApiError> {
        if !Weak::ptr_eq(&owner.host, &key.host) {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Foreign standalone export owner",
            ));
        }
        // Keep the original scope outside the row-lock lifetime. Dropping its
        // final strong owner may close the registry and must never run under it.
        let host = owner
            .host
            .upgrade()
            .ok_or_else(super::super::issuer::expired)?;
        host.require_standalone_export()?;
        let output = self.admit_prepared(
            key,
            link,
            Some(super::super::exports::ExportPreparation::Legacy(export)),
            Some(owner),
            None,
            send,
        )?;
        Ok(
            crate::application::playback_session::ExportedGuardedSeekSubmission {
                submission: output.submission,
                reference: output
                    .reference
                    .expect("standalone export prepared before enqueue"),
            },
        )
    }
    pub(in super::super) fn admit_routed_export(
        &self,
        key: &GrantKey,
        link: &ConnectionFence,
        export: crate::application::playback_session::PreparedNativeResultExport,
        owner: crate::application::playback_session::PreparedNativeExportReadOwner,
        send: impl FnOnce(super::super::queue::SubmitInput) -> Result<(), ApiError>,
    ) -> Result<crate::application::playback_session::ExportedGuardedSeekSubmission, ApiError> {
        let issuer = owner
            .issuer()
            .downcast_ref::<Weak<HostScope>>()
            .ok_or_else(|| {
                ApiError::new(ErrorCode::RevisionConflict, "Invalid routed export issuer")
            })?;
        if !Weak::ptr_eq(issuer, &key.host) {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Foreign routed export issuer",
            ));
        }
        let _read_owners = owner.hold_for_admission()?;
        let output = self.admit_prepared(
            key,
            link,
            Some(super::super::exports::ExportPreparation::Legacy(export)),
            None,
            Some(owner),
            send,
        )?;
        Ok(
            crate::application::playback_session::ExportedGuardedSeekSubmission {
                submission: output.submission,
                reference: output
                    .reference
                    .expect("routed export prepared before enqueue"),
            },
        )
    }
    pub(super) fn admit_prepared(
        &self,
        key: &GrantKey,
        link: &ConnectionFence,
        export: Option<super::super::exports::ExportPreparation>,
        owner: Option<super::super::scope::StandaloneExportOwner>,
        routed_owner: Option<crate::application::playback_session::PreparedNativeExportReadOwner>,
        send: impl FnOnce(super::super::queue::SubmitInput) -> Result<(), ApiError>,
    ) -> Result<AdmissionOutput, ApiError> {
        self.validate_key(key)?;
        if !Weak::ptr_eq(&key.host, &link.host) {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Foreign original connection scope",
            ));
        }
        let mut rows = self.0.lock().map_err(|_| poisoned())?;
        if rows.exhausted {
            return Err(ApiError::new(
                ErrorCode::ResourceExhausted,
                "Native sample revision exhausted",
            ));
        }
        let grant = rows.grants.get(&key.id).ok_or_else(missing)?;
        let frozen = grant
            .frozen
            .as_ref()
            .ok_or_else(|| {
                ApiError::new(ErrorCode::NeedsInput, "Native observation is not complete")
            })?
            .clone();
        if rows.revision != frozen.revision {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Native sample changed before queue admission",
            ));
        }
        if Instant::now() >= frozen.deadline {
            key.expire();
            return Err(ApiError::new(
                ErrorCode::NeedsInput,
                "Native observation expired before submission",
            ));
        }
        if frozen.identity.engine != link.instance {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Observation belongs to another connection",
            ));
        }
        link.validate(frozen.generation)?;
        let ticket = Ticket {
            owner: Arc::downgrade(&self.0),
            host: Some(key.host.clone()),
            id: key.id,
            identity: frozen.identity.clone(),
        };
        let submission = ticket.submission(ControlReceipt::enqueued(frozen.identity.engine))?;
        let prepared = export
            .map(|prepared| {
                super::super::exports::PreparedExport::new(
                    prepared,
                    &submission,
                    key.id,
                    owner,
                    routed_owner,
                )
            })
            .transpose()?;
        let (export, position_us, wire) = match prepared {
            Some(prepared) => (Some(prepared.record), prepared.position_us, prepared.wire),
            None => (None, 0, None),
        };
        let reference = export
            .as_ref()
            .map(super::super::exports::ExportRecord::reference);
        let packet = super::super::queue::SubmitInput {
            ticket: ticket.clone(),
            identity: frozen.identity.clone(),
            generation: frozen.generation,
            position_us,
            deadline: frozen.deadline,
        };
        // Allocate the same command row before enqueue, while the original row lock
        // prevents workers/readers from observing this tentative conversion.
        rows.rows.insert(
            key.id,
            Snapshot {
                export,
                sample_revision: Some(frozen.revision),
                fence_generation: Some(frozen.generation),
                deadline: Some(frozen.deadline),
                identity: frozen.identity.clone(),
                state: GuardedSeekState::Queued,
                committed: false,
                failure: None,
            },
        );
        if let Err(error) = send(packet) {
            rows.rows.remove(&key.id);
            rows.grants.remove(&key.id);
            key.abandon();
            return Err(error);
        }
        rows.grants.remove(&key.id);
        key.state.store(CONSUMED, Ordering::Release);
        #[cfg(feature = "validation-export-delivery-loss")]
        if wire.is_some() {
            let counts = &mut rows.validation;
            ValidationCounters::increment(&mut counts.enqueued, &mut counts.overflowed);
        }
        Ok(AdmissionOutput {
            submission,
            reference,
            wire,
        })
    }
    pub fn commit(
        &self,
        ticket: &Ticket,
        fence: &Arc<super::super::fence::Fence>,
        generation: u64,
    ) -> Result<super::super::fence::WritePermit, ApiError> {
        self.validate(ticket)?;
        let mut rows = self.0.lock().map_err(|_| poisoned())?;
        if rows.exhausted {
            return Err(ApiError::new(
                ErrorCode::ResourceExhausted,
                "Native sample revision exhausted",
            ));
        }
        let revision = rows.revision;
        let row = rows.rows.get_mut(&ticket.id).ok_or_else(missing)?;
        if row
            .sample_revision
            .is_some_and(|original| original != revision)
        {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Native sample changed before write commit",
            ));
        }
        if row.state != GuardedSeekState::Queued {
            return Err(ApiError::new(
                ErrorCode::Cancelled,
                "Native request is no longer pending admission",
            ));
        }
        if row
            .fence_generation
            .is_some_and(|original| original != generation)
        {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Command changed its original fence generation",
            ));
        }
        // close first closes the same fence, then takes this lock. A winning CAS
        // is therefore recorded before close can classify this original row.
        // The dequeue timestamp may precede a wait for this row lock. Use the
        // current clock at the final admission boundary, not the caller's now.
        if row
            .deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            let error = ApiError::new(
                ErrorCode::NeedsInput,
                "Original sample deadline elapsed before write commit",
            );
            row.state = GuardedSeekState::RejectedBeforeWrite;
            row.failure = Some(Failure::api(FailureStage::BeforeWrite, &error));
            return Err(error);
        }
        let permit = fence.commit(generation)?;
        row.committed = true;
        row.state = GuardedSeekState::WriteCommitted;
        Ok(permit)
    }
    #[cfg(test)]
    pub fn reserve(&self, identity: Identity) -> Result<Ticket, ApiError> {
        self.reserve_deadline(identity, None)
    }
    #[cfg(test)]
    pub fn reserve_deadline(
        &self,
        identity: Identity,
        deadline: Option<Instant>,
    ) -> Result<Ticket, ApiError> {
        let mut rows = self.0.lock().map_err(|_| poisoned())?;
        if rows.rows.len() + rows.grants.len() >= CAPACITY {
            return Err(ApiError::new(
                ErrorCode::ResourceExhausted,
                "Native result slots full",
            ));
        }
        let id = rows.next.checked_add(1).ok_or_else(|| {
            ApiError::new(
                ErrorCode::ResourceExhausted,
                "Native result identifiers exhausted",
            )
        })?;
        rows.next = id;
        rows.rows.insert(
            id,
            Snapshot {
                export: None,
                sample_revision: None,
                fence_generation: None,
                deadline,
                identity: identity.clone(),
                state: GuardedSeekState::Queued,
                committed: false,
                failure: None,
            },
        );
        Ok(Ticket {
            host: None,
            owner: Arc::downgrade(&self.0),
            id,
            identity,
        })
    }
    fn validate(&self, ticket: &Ticket) -> Result<(), ApiError> {
        ticket.check_host()?;
        if ticket.owner.strong_count() == 0 {
            return Err(ApiError::new(
                ErrorCode::SourceExpired,
                "Original native result host expired",
            ));
        }
        if !Weak::ptr_eq(&ticket.owner, &Arc::downgrade(&self.0)) {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Foreign native result issuer",
            ));
        }
        Ok(())
    }
    pub fn read(&self, ticket: &Ticket, consume: bool) -> Result<Snapshot, ApiError> {
        self.validate(ticket)?;
        let mut rows = self.0.lock().map_err(|_| poisoned())?;
        let row = rows.rows.get(&ticket.id).ok_or_else(missing)?;
        if row.identity != ticket.identity {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Native result identity changed",
            ));
        }
        if consume && !row.state.is_terminal() {
            return Err(ApiError::new(
                ErrorCode::NeedsInput,
                "Pending native result cannot be consumed",
            ));
        }
        if consume {
            rows.rows.remove(&ticket.id).ok_or_else(missing)
        } else {
            Ok(row.clone())
        }
    }
    pub fn rollback(&self, ticket: &Ticket) -> Result<(), ApiError> {
        self.validate(ticket)?;
        let mut rows = self.0.lock().map_err(|_| poisoned())?;
        if rows
            .rows
            .get(&ticket.id)
            .is_some_and(|row| row.state == GuardedSeekState::Queued)
        {
            rows.rows.remove(&ticket.id);
            Ok(())
        } else {
            Err(missing())
        }
    }
    pub fn transition(
        &self,
        ticket: &Ticket,
        state: GuardedSeekState,
        failure: Option<Failure>,
    ) -> Result<bool, ApiError> {
        self.validate(ticket)?;
        let mut rows = self.0.lock().map_err(|_| poisoned())?;
        let Some(row) = rows.rows.get_mut(&ticket.id) else {
            return Ok(false);
        };
        if row.state.is_terminal() {
            return Ok(false);
        }
        let valid = matches!(
            (row.state, state),
            (
                GuardedSeekState::Queued,
                GuardedSeekState::WriteCommitted | GuardedSeekState::RejectedBeforeWrite
            ) | (
                GuardedSeekState::WriteCommitted,
                GuardedSeekState::WrittenAwaitingAck
                    | GuardedSeekState::OutcomeUnobserved
                    | GuardedSeekState::Failed
            ) | (
                GuardedSeekState::WrittenAwaitingAck,
                GuardedSeekState::CommandAccepted
                    | GuardedSeekState::Failed
                    | GuardedSeekState::OutcomeUnobserved
            )
        );
        if !valid {
            return Err(ApiError::new(
                ErrorCode::Internal,
                "Invalid native result transition",
            ));
        }
        row.committed |= state == GuardedSeekState::WriteCommitted;
        row.state = state;
        row.failure = failure.map(|failure| bound_export_failure(row.export.is_some(), failure));
        Ok(true)
    }
}
