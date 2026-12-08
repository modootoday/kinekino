use super::super::{barrier::Sample, issuer::ObservationReply, scope::ConnectionFence};
use super::{
    CAPACITY, CLOSED, Failure, FrozenObservation, GrantKey, Identity, LIVE, ObservationGrant,
    Registry, STALE, missing, poisoned,
};
use crate::application::{
    api::{ApiError, ErrorCode},
    native_playback::NativePlayback,
    playback_session::GuardedSeekState,
};
use std::sync::{
    Arc, Weak,
    atomic::{AtomicU8, Ordering},
};
use std::time::Instant;

impl Registry {
    #[cfg(feature = "validation-export-delivery-loss")]
    pub(in crate::infrastructure::mpv) fn validation_export_counts(
        &self,
    ) -> Result<(u64, u64), ApiError> {
        self.0.lock().map_err(|_| poisoned())?.validation.snapshot()
    }
    #[cfg(test)]
    pub(in super::super) fn set_deadline_for_test(
        &self,
        ticket: &super::Ticket,
        deadline: Instant,
    ) {
        self.0
            .lock()
            .unwrap()
            .rows
            .get_mut(&ticket.id)
            .unwrap()
            .deadline = Some(deadline);
    }
    #[cfg(test)]
    pub(in crate::infrastructure::mpv) fn with_row_lock_for_test<T>(
        &self,
        body: impl FnOnce() -> T,
    ) -> T {
        let _rows = self.0.lock().unwrap();
        body()
    }
    #[cfg(test)]
    pub(in super::super) fn exhaust_nonce_for_test(&self) {
        self.0.lock().unwrap().next = u64::MAX;
    }
    #[cfg(test)]
    pub(in super::super) fn exhaust_revision_for_test(&self) {
        self.0.lock().unwrap().revision = u64::MAX;
    }
    pub fn reserve_observation(
        &self,
        host: &Arc<super::HostScope>,
        link: &Arc<ConnectionFence>,
        identity: Identity,
        generation: u64,
        deadline: Instant,
    ) -> Result<(GrantKey, Arc<ObservationReply>), ApiError> {
        host.require_enabled()?;
        link.validate(generation)?;
        if !Weak::ptr_eq(&link.host, &Arc::downgrade(host))
            || !Arc::ptr_eq(&self.0, &host.registry.0)
        {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Foreign logical host scope",
            ));
        }
        if identity.engine != link.instance {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Observation does not belong to this connection",
            ));
        }
        let mut rows = self.0.lock().map_err(|_| poisoned())?;
        if rows.exhausted {
            return Err(ApiError::new(
                ErrorCode::ResourceExhausted,
                "Native sample revision exhausted",
            ));
        }
        if rows.rows.len() + rows.grants.len() >= CAPACITY {
            return Err(ApiError::new(
                ErrorCode::ResourceExhausted,
                "Native observation/result slots full",
            ));
        }
        let id = rows.next.checked_add(1).ok_or_else(|| {
            ApiError::new(
                ErrorCode::ResourceExhausted,
                "Native claim identifiers exhausted",
            )
        })?;
        rows.next = id;
        let key = GrantKey {
            owner: Arc::downgrade(&self.0),
            host: Arc::downgrade(host),
            id,
            state: Arc::new(AtomicU8::new(LIVE)),
        };
        let reply = ObservationReply::new();
        rows.grants.insert(
            id,
            ObservationGrant {
                key: key.clone(),
                identity,
                generation,
                deadline,
                reply: reply.clone(),
                frozen: None,
            },
        );
        Ok((key, reply))
    }
    pub(super) fn validate_key(&self, key: &GrantKey) -> Result<(), ApiError> {
        if key.host.upgrade().is_none() {
            return Err(super::super::issuer::expired());
        }
        if !Weak::ptr_eq(&key.owner, &Arc::downgrade(&self.0)) {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Foreign observation issuer",
            ));
        }
        if let Some(error) = key.error() {
            return Err(error);
        }
        Ok(())
    }
    pub fn complete_observation(
        &self,
        key: &GrantKey,
        link: &ConnectionFence,
        sample: Sample,
    ) -> Result<FrozenObservation, ApiError> {
        self.validate_key(key)?;
        if !Weak::ptr_eq(&key.host, &link.host) {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Foreign original connection scope",
            ));
        }
        let mut rows = self.0.lock().map_err(|_| poisoned())?;
        let revision = rows.revision;
        if rows.exhausted {
            return Err(ApiError::new(
                ErrorCode::ResourceExhausted,
                "Native sample revision exhausted",
            ));
        }
        let grant = rows.grants.get_mut(&key.id).ok_or_else(missing)?;
        link.validate(grant.generation)?;
        if Instant::now() >= grant.deadline {
            key.expire();
            return Err(ApiError::new(
                ErrorCode::NeedsInput,
                "Observation deadline elapsed",
            ));
        }
        if grant.frozen.is_some() {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Observation already completed",
            ));
        }
        if grant
            .identity
            .entry
            .is_some_and(|entry| entry != sample.entry)
        {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Observation entry changed",
            ));
        }
        let playback =
            crate::application::playback_status::project_native_status(&NativePlayback {
                connected: true,
                time: Some(sample.position),
                duration: Some(sample.duration),
                paused: sample.paused,
                pause_observed: true,
                idle: sample.idle,
                idle_observed: true,
                ..Default::default()
            });
        if playback.position_us.is_none() || playback.duration_us.is_none() {
            return Err(ApiError::new(
                ErrorCode::NeedsInput,
                "Native sample is outside the shared status range",
            ));
        }
        let mut identity = grant.identity.clone();
        identity.entry = Some(sample.entry);
        let frozen = FrozenObservation {
            identity,
            generation: grant.generation,
            deadline: grant.deadline,
            playback,
            revision,
        };
        grant.frozen = Some(frozen.clone());
        Ok(frozen)
    }
    pub fn invalidate_observations(&self, all: bool) -> Result<(), ApiError> {
        let mut rows = self.0.lock().map_err(|_| poisoned())?;
        let Some(revision) = rows.revision.checked_add(1) else {
            rows.exhausted = true;
            return Err(ApiError::new(
                ErrorCode::ResourceExhausted,
                "Native sample revision exhausted",
            ));
        };
        rows.revision = revision;
        for grant in rows
            .grants
            .values()
            .filter(|grant| all || grant.frozen.is_some())
        {
            let _ =
                grant
                    .key
                    .state
                    .compare_exchange(LIVE, STALE, Ordering::AcqRel, Ordering::Acquire);
        }
        Ok(())
    }
    pub fn reap_observations(&self, now: Instant) -> Result<(), ApiError> {
        let mut rows = self.0.lock().map_err(|_| poisoned())?;
        let expired: Vec<_> = rows
            .grants
            .iter()
            .filter(|(_, grant)| grant.key.error().is_some() || now >= grant.deadline)
            .map(|(id, _)| *id)
            .collect();
        for id in expired {
            if let Some(grant) = rows.grants.remove(&id) {
                grant.key.expire();
                let error = grant
                    .key
                    .error()
                    .unwrap_or_else(|| ApiError::new(ErrorCode::Cancelled, "Observation ended"));
                grant.reply.finish(Err(error))?;
            }
        }
        Ok(())
    }
    pub fn reject_observation(&self, key: &GrantKey, error: ApiError) -> Result<(), ApiError> {
        let mut rows = self.0.lock().map_err(|_| poisoned())?;
        if let Some(grant) = rows.grants.remove(&key.id) {
            grant.key.abandon();
            grant.reply.finish(Err(error))?;
        }
        Ok(())
    }
    pub fn pending_deadline(&self) -> Result<Option<Instant>, ApiError> {
        let rows = self.0.lock().map_err(|_| poisoned())?;
        Ok(rows
            .rows
            .values()
            .filter(|row| !row.state.is_terminal())
            .filter_map(|row| row.deadline)
            .chain(rows.grants.values().map(|grant| grant.deadline))
            .min())
    }
    pub fn close_connection(&self, instance: u64, failure: Failure) -> Result<(), ApiError> {
        self.close_matching(Some(instance), failure)
    }
    pub fn close(&self, failure: Failure) -> Result<(), ApiError> {
        self.close_matching(None, failure)
    }
    fn close_matching(&self, instance: Option<u64>, failure: Failure) -> Result<(), ApiError> {
        let mut rows = self.0.lock().map_err(|_| poisoned())?;
        for row in rows.rows.values_mut().filter(|row| {
            !row.state.is_terminal()
                && instance.is_none_or(|instance| row.identity.engine == instance)
        }) {
            row.state = if row.committed {
                GuardedSeekState::OutcomeUnobserved
            } else {
                GuardedSeekState::RejectedBeforeWrite
            };
            row.failure = Some(super::bound_export_failure(
                row.export.is_some(),
                failure.clone(),
            ));
            if !row.committed {
                row.failure.as_mut().expect("failure just stored").code = ErrorCode::Cancelled;
            }
        }
        let grants: Vec<_> = rows
            .grants
            .iter()
            .filter(|(_, grant)| instance.is_none_or(|instance| grant.identity.engine == instance))
            .map(|(id, _)| *id)
            .collect();
        for id in grants {
            if let Some(grant) = rows.grants.remove(&id) {
                let _ = grant.key.state.compare_exchange(
                    LIVE,
                    CLOSED,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                );
                grant
                    .reply
                    .finish(Err(grant.key.error().unwrap_or_else(|| {
                        ApiError::new(ErrorCode::Cancelled, "Native observation closed")
                    })))?;
            }
        }
        Ok(())
    }
}
