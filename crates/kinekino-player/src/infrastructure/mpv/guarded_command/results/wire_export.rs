use super::super::scope::{ConnectionFence, HostScope};
#[cfg(feature = "validation-export-delivery-loss")]
use super::ValidationCounters;
use super::{GrantKey, Registry, WireSubmitInput, missing, poisoned};
use crate::application::api::{ApiError, ErrorCode};
use std::sync::{Arc, Weak};

impl Registry {
    pub(in super::super) fn admit_wire_v1(
        &self,
        host: &Arc<HostScope>,
        key: &GrantKey,
        link: &ConnectionFence,
        input: WireSubmitInput,
        send: impl FnOnce(super::super::queue::SubmitInput) -> Result<(), ApiError>,
    ) -> Result<crate::application::playback_session::v1::ExportedGuardedSeekV1, ApiError> {
        #[cfg(feature = "validation-export-delivery-loss")]
        if let Ok(mut rows) = self.0.lock() {
            let counts = &mut rows.validation;
            ValidationCounters::increment(&mut counts.attempts, &mut counts.overflowed);
        }
        if !Weak::ptr_eq(&key.host, &Arc::downgrade(host))
            || !Arc::ptr_eq(&self.0, &host.registry.0)
        {
            return Err(ApiError::new(
                ErrorCode::RevisionConflict,
                "Foreign original wire issuer",
            ));
        }
        let scope = host.issuer_scope()?;
        let (standalone, routed, lease) = match input.read_owner {
            Some(owner) => {
                let issuer = owner
                    .issuer()
                    .downcast_ref::<Weak<HostScope>>()
                    .ok_or_else(|| {
                        ApiError::new(
                            ErrorCode::RevisionConflict,
                            "Invalid original wire read owner",
                        )
                    })?;
                if !Weak::ptr_eq(issuer, &key.host) {
                    return Err(ApiError::new(
                        ErrorCode::RevisionConflict,
                        "Foreign original wire read owner",
                    ));
                }
                let lease = owner.hold_for_admission()?;
                (None, Some(owner), Some(lease))
            }
            None => (Some(host.prepare_export_owner()?), None, None),
        };
        let preparation = super::super::exports::ExportPreparation::Wire(Box::new(
            super::super::exports::WirePreparation {
                export: input.export,
                scope,
                target: input.target,
            },
        ));
        let output = self.admit_prepared(key, link, Some(preparation), standalone, routed, send)?;
        drop(lease);
        Ok(output.wire.expect("wire result prepared before enqueue"))
    }
    pub(in crate::infrastructure::mpv) fn exported_references(
        &self,
        provenance: crate::application::playback_session::NativeResultProvenance,
    ) -> Result<Vec<crate::application::playback_session::NativeResultReference>, ApiError> {
        let rows = self.0.lock().map_err(|_| poisoned())?;
        Ok(rows
            .rows
            .values()
            .filter_map(|row| row.export.as_ref())
            .filter(|record| record.provenance() == provenance)
            .map(super::super::exports::ExportRecord::reference)
            .collect())
    }
    #[cfg(test)]
    pub(in crate::infrastructure::mpv) fn resolve_export(
        &self,
        reference: &crate::application::playback_session::NativeResultReference,
    ) -> Result<crate::application::playback_session::NativeSeekTicket, ApiError> {
        let record = {
            let rows = self.0.lock().map_err(|_| poisoned())?;
            rows.rows
                .values()
                .filter_map(|row| row.export.as_ref())
                .find(|record| record.matches(reference))
                .cloned()
                .ok_or_else(missing)?
        };
        record.require_read()?;
        Ok(record.reference().ticket)
    }
    pub(in crate::infrastructure::mpv) fn read_export(
        &self,
        reference: &crate::application::playback_session::NativeResultReference,
        consume: bool,
    ) -> Result<crate::application::playback_session::GuardedSeekResult, ApiError> {
        let record = {
            let rows = self.0.lock().map_err(|_| poisoned())?;
            rows.rows
                .values()
                .filter_map(|row| row.export.as_ref())
                .find(|record| record.matches(reference))
                .cloned()
                .ok_or_else(missing)?
        };
        record.read(consume)
    }
    pub(in super::super) fn list_wire_v1(
        &self,
        scope: crate::application::playback_session::v1::NativeIssuerScopeV1,
        origin: &crate::application::playback_session::v1::NativeExportOriginV1,
    ) -> Result<crate::application::playback_session::v1::NativeExportListV1, ApiError> {
        let items = {
            let rows = self.0.lock().map_err(|_| poisoned())?;
            rows.rows
                .iter()
                .filter_map(|(id, row)| {
                    row.export
                        .as_ref()
                        .filter(|record| record.wire_origin_matches(origin))
                        .map(|record| record.wire_item(scope, *id, row.state))
                })
                .collect::<Result<Vec<_>, _>>()?
        };
        crate::application::playback_session::v1::NativeExportListV1::new(scope, items)
    }
    pub(in super::super) fn read_wire_v1(
        &self,
        reference: crate::application::playback_session::v1::NativeResultRefV1,
        origin: &crate::application::playback_session::v1::NativeExportOriginV1,
        consume: bool,
    ) -> Result<crate::application::playback_session::v1::NativeExportResultV1, ApiError> {
        let id = reference.original_row().get();
        let record = {
            let rows = self.0.lock().map_err(|_| poisoned())?;
            let record = rows
                .rows
                .get(&id)
                .and_then(|row| row.export.as_ref())
                .filter(|record| record.has_wire())
                .ok_or_else(missing)?;
            if !record.wire_origin_matches(origin) {
                return Err(ApiError::new(
                    ErrorCode::RevisionConflict,
                    "Original export origin differs",
                ));
            }
            record.clone()
        };
        // Original row ids are never reused and saved origin is immutable. Owner
        // validation and any last strong owner drop run outside the row lock.
        let observed = record.read(false)?;
        if consume && !observed.state().is_terminal() {
            return Err(ApiError::new(
                ErrorCode::NeedsInput,
                "Pending native result cannot be consumed",
            ));
        }
        let item = record.wire_item(reference.scope(), id, observed.state())?;
        let output = super::super::exports::project_wire_result(item, &observed)?;
        if consume {
            record.read(true)?;
        }
        Ok(output)
    }
}
