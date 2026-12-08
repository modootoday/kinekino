use super::{
    API_VERSION, ApiError, ApplicationClient, ErrorCode, PlayerSdk, Request, Response,
    asset_artifacts, asset_projects, asset_sources, build_assets, capture_mutation, card_projects,
    catalog, clip_projects, clip_sources, episode_transition, episode_transition_schema,
    export_cards, job_batches, job_schema, jobs, native_session, package_projection,
    project_schema, projects, queries, render_short, schema, segment_subject, snapshot_export,
};
use crate::application::frame_capture::FrameCapturePort;
use crate::application::model_review::ReviewStore;
use crate::application::playback_control::PlaybackControlPort;
use crate::application::playback_status::PlaybackStatusPort;
use crate::application::subtitles::storage::SubtitleStorage;

impl<
    S: SubtitleStorage,
    D: FrameCapturePort,
    P: PlaybackStatusPort,
    C: PlaybackControlPort,
    R: ReviewStore,
> PlayerSdk<S, D, P, C, R>
{
    pub fn execute(&self, request: Request) -> Response {
        self.execute_inner(request, None, None)
    }
    pub fn execute_controlled(
        &self,
        request: Request,
        control: &dyn crate::application::review_source::MutationControl,
    ) -> Response {
        self.execute_inner(request, Some(control), None)
    }
    fn execute_inner(
        &self,
        request: Request,
        control: Option<&dyn crate::application::review_source::MutationControl>,
        recovery: Option<&dyn crate::application::sdk_execution::ReceiptRecoveryControl>,
    ) -> Response {
        let result = request.validate().and_then(|()| {
            if crate::application::review_source::media_api::is_command(&request.command) {
                return crate::application::review_source::media_api::execute(self.review_source.as_ref().and_then(|api| api.media_preparation()), &request, control);
            }
            if request.command == "schema" && request.payload["command"].as_str().is_some_and(crate::application::review_source::media_api::is_command) {
                let port = self.review_source.as_ref().and_then(|api| api.media_preparation());
                return crate::application::review_source::media_api::schema(&request.payload, port.is_some(), port.is_some_and(|port| port.writable()));
            }
            if crate::application::review_playback::api::is_command(&request.command) {
                return crate::application::review_playback::api::execute(self.review_playback.as_deref().ok_or_else(|| ApiError::new(ErrorCode::Unsupported,"Review playback runtime is not configured"))?, &request);
            }
            if request.command == "schema" && request.payload["command"].as_str().is_some_and(crate::application::review_playback::api::is_command) {
                return crate::application::review_playback::schema::describe(&request.payload,self.review_playback.is_some(),self.review_playback.as_ref().is_some_and(|sessions| sessions.controls_available()));
            }
            if crate::application::review_source::api::is_command(&request.command) {
                return self.review_source.as_ref().ok_or_else(|| ApiError::new(ErrorCode::Unsupported, "Review source adapter unavailable"))?.execute(&request);
            }
            if request.command == "schema" && request.payload["command"].as_str().is_some_and(crate::application::review_source::api::is_command) {
                return crate::application::review_source::schema::describe(&request.payload,self.review_source.is_some(),self.review_source.as_ref().is_some_and(|api| api.writable()),self.review_source.as_ref().is_some_and(|api| api.timeline_verification_available()));
            }
            if request.command==crate::application::proposals::card_export::COMMAND{
                return crate::application::proposals::card_export::execute_request(&request,self.proposal_store.as_ref(),self.card_export.as_deref());
            }
            if request.command=="schema" && request.payload["command"]==crate::application::proposals::card_export::COMMAND{
                return crate::application::proposals::card_export::schema::describe(&request,self.card_export.is_some()&&self.proposal_store.available());
            }
            if crate::application::skip_segments::host::is_command(&request.command) {
                return self.skip_host.execute(&request);
            }
            if request.command == "schema" && request.payload["command"].as_str().is_some_and(crate::application::skip_segments::host::is_command) {
                return crate::application::skip_segments::host::schema::describe_with_export(&request.payload,self.skip_host.capability(),self.skip_host.export_capability());
            }
            if request.command == snapshot_export::COMMAND {
                return snapshot_export::execute(&request, self.snapshot_export.as_deref());
            }
            if request.command == "schema" && request.payload["command"] == snapshot_export::COMMAND {
                return snapshot_export::schema(&request, self.snapshot_export.is_some());
            }
            if request.command == segment_subject::COMMAND {
                return segment_subject::execute(&request, self.subject_segmentation.as_deref());
            }
            if request.command == "schema" && request.payload["command"] == segment_subject::COMMAND {
                return segment_subject::schema(&request, self.subject_segmentation.is_some());
            }
            if request.command == build_assets::COMMAND {
                return build_assets::execute(&request, self.asset_build.as_deref(), control);
            }
            if request.command == "schema" && request.payload["command"] == build_assets::COMMAND {
                return build_assets::schema(&request, self.asset_build.is_some());
            }
            if request.command == package_projection::COMMAND {
                return package_projection::execute(&request, self.projection_packaging.as_deref());
            }
            if request.command == "schema" && request.payload["command"] == package_projection::COMMAND {
                return package_projection::schema(&request, self.projection_packaging.is_some());
            }
            if request.command == render_short::COMMAND {
                return render_short::execute(&request);
            }
            if request.command == "schema" && request.payload["command"] == render_short::COMMAND {
                return render_short::schema(&request);
            }
            if request.command == export_cards::COMMAND {
                return export_cards::execute(&request);
            }
            if request.command == "schema" && request.payload["command"] == export_cards::COMMAND {
                return export_cards::schema(&request);
            }
            if episode_transition::is_command(&request.command) {
                let transitions = self.episode_transitions.as_ref().ok_or_else(|| {
                    ApiError::new(ErrorCode::Unsupported, "Explicit combined playback host unavailable")
                })?;
                return episode_transition::execute(&request, transitions);
            }
            if request.command == "schema" && request.payload["command"] == crate::application::proposals::source_context::COMMAND {
                return crate::application::proposals::source_context::describe(&request.payload, self.proposal_store.available() && self.proposal_store.source_context_available());
            }
            if request.command == "schema"
                && request.payload["command"].as_str().is_some_and(episode_transition::is_command)
            {
                if request.payload.as_object().is_none_or(|payload| payload.len() != 1) {
                    return Err(ApiError::new(ErrorCode::InvalidArgument, "Invalid transition schema payload"));
                }
                return episode_transition_schema::schema(
                    request.payload["command"].as_str().unwrap(),
                    self.episode_transitions.is_some(),
                );
            }
            if let Some(sessions) = self.episode_playback.as_ref() {
                if native_session::is_command(&request.command)
                    && (request.command != "production.capture_frame" || request.payload.get("engine_instance_id").is_some()) {
                    return native_session::execute(&request, sessions);
                }
                if request.command == "schema"
                    && request.payload["command"]
                        .as_str()
                        .is_some_and(|name| native_session::available(name, sessions))
                {
                    if request.payload.as_object().is_none_or(|p| p.len() != 1) {
                        return Err(ApiError::new(
                            ErrorCode::InvalidArgument,
                            "Invalid native schema payload",
                        ));
                    }
                    let command = request.payload["command"].as_str().unwrap();
                    let mut native = native_session::schema(command);
                    if command == "production.capture_frame" && self.frame_capture.capability().available {
                        let local = schema::schema(&request.payload, self.storage.available(), true, self.playback_status.available(), self.playback_control.available(), self.review_store.available())?;
                        native["request"] = serde_json::json!({"oneOf":[native["request"],local["request"]]});
                        native["response"]["properties"]["data"] = serde_json::json!({"anyOf":[native["response"]["properties"]["data"],local["response"]["properties"]["data"]]});
                    }
                    return Ok(native);
                }
            }
            if request.command == crate::application::proposals::cue_edit::COMMAND {
                return crate::application::proposals::cue_edit::execute(&request, self.proposal_store.as_ref());
            }
            if request.command == "schema" && request.payload["command"] == crate::application::proposals::cue_edit::COMMAND {
                return crate::application::proposals::cue_edit::describe(&request.payload, self.proposal_store.available());
            }
            if crate::application::speaker_annotations::is_command(&request.command) {
                return crate::application::speaker_annotations::execute_controlled(self.speaker_annotations.as_deref(), &request, control);
            }
            if request.command == "schema" && request.payload["command"].as_str().is_some_and(crate::application::speaker_annotations::is_command) {
                return crate::application::speaker_annotations::schema(&request.payload,self.speaker_annotations.is_some());
            }
            if crate::application::model_catalog::is_command(&request.command) {
                return crate::application::model_catalog::execute_controlled(self.model_catalog.as_deref(), &request, control);
            }
            if request.command == "schema" && request.payload["command"].as_str().is_some_and(crate::application::model_catalog::is_command) {
                return crate::application::model_catalog::schema(&request.payload, self.model_catalog.is_some(), self.model_catalog.as_ref().is_some_and(|port| port.verification_available()));
            }
            if catalog::is_command(&request.command) {
                return catalog::execute(&request, self.catalog.as_ref());
            }
            if request.command == "schema"
                && request.payload["command"]
                    .as_str()
                    .is_some_and(catalog::is_command)
            {
                return catalog::schema(&request.payload, self.catalog.as_ref());
            }
            if jobs::is_command(&request.command) {
                // Original per-job API remains independent of batch orchestration.
                return jobs::execute(&request, self.jobs.as_ref());
            }
            if job_batches::is_command(&request.command) {
                return job_batches::execute(&request, self.job_batches.as_deref());
            }
            if request.command == "schema" && request.payload["command"].as_str().is_some_and(job_batches::is_command) {
                return job_batches::describe(&request.payload, self.job_batches.is_some(), self.jobs.capability());
            }
            if request.command == "schema"
                && request.payload["command"]
                    .as_str()
                    .is_some_and(jobs::is_command)
            {
                return job_schema::describe(&request.payload, self.jobs.capability());
            }
            if capture_mutation::is_command(&request.command) {
                return capture_mutation::execute(&request, self.project_store.as_ref(), self.proposal_store.as_ref());
            }
            if request.command == "schema" && request.payload["command"].as_str().is_some_and(capture_mutation::is_command) {
                return capture_mutation::describe(&request.payload, capture_mutation::available(self.project_store.as_ref(), self.proposal_store.as_ref()));
            }
            if projects::is_command(&request.command) {
                return projects::execute(
                    &request,
                    self.project_store.as_ref(),
                    self.proposal_store.as_ref(),
                    self.project_export.as_deref(),
                );
            }
            if card_projects::is_command(&request.command) {
                return card_projects::execute(&request, self.card_project_store.as_deref());
            }
            if request.command=="schema" && request.payload["command"].as_str().is_some_and(asset_sources::is_command){return asset_sources::describe(&request.payload,self.asset_source_archives.is_some());}
            if asset_sources::is_command(&request.command) {return asset_sources::execute(&request,self.asset_source_archives.as_deref());}
            if request.command == "asset_artifacts.inspect" { return asset_artifacts::execute(&request,self.asset_artifact_inspector.as_deref()); }
            if request.command == "schema" && request.payload["command"] == "asset_artifacts.inspect" { if request.payload.as_object().is_none_or(|o|o.len()!=1) {return Err(ApiError::new(ErrorCode::InvalidArgument,"Schema accepts only command"));} return Ok(asset_artifacts::describe(self.asset_artifact_inspector.is_some())); }
            if asset_projects::is_command(&request.command) {
                return asset_projects::execute(&request, self.asset_project_store.as_deref());
            }
            if clip_projects::is_command(&request.command) {
                return clip_projects::execute(&request, self.clip_project_store.as_deref());
            }
            if clip_sources::is_command(&request.command) {
                return clip_sources::execute(&request, self.clip_source_inspector.as_deref());
            }
            if request.command == "schema" && request.payload["command"].as_str().is_some_and(clip_sources::is_command) {
                return clip_sources::describe(&request.payload, self.clip_source_inspector.is_some());
            }
            if request.command == "schema" && request.payload["command"].as_str().is_some_and(asset_projects::is_command) {
                return asset_projects::describe(&request.payload, self.asset_project_store.is_some(), self.asset_build.is_some());
            }
            if request.command == "schema" && request.payload["command"].as_str().is_some_and(clip_projects::is_command) {
                return clip_projects::describe(&request.payload, self.clip_project_store.is_some());
            }
            if request.command == "schema" && request.payload["command"].as_str().is_some_and(card_projects::is_command) {
                return card_projects::describe(&request.payload, self.card_project_store.is_some());
            }
            if request.command == "schema"
                && request.payload["command"]
                    .as_str()
                    .is_some_and(projects::is_command)
            {
                let export = request.payload["command"] != projects::EXPORT || self.project_export.is_some();
                return project_schema::describe(&request.payload, self.project_store.available() && export);
            }
            if request.command == crate::application::proposals::subtitle_export::COMMAND {
                return crate::application::proposals::subtitle_export::execute_request(&request, self.proposal_store.as_ref(), &self.storage);
            }
            if request.command == "schema" && request.payload["command"] == crate::application::proposals::subtitle_export::COMMAND {
                return crate::application::proposals::subtitle_export::schema::describe(&request.payload, self.proposal_store.available() && self.storage.available());
            }
            if crate::application::proposals::output_review::is_command(&request.command) {
                return crate::application::proposals::output_review::execute(&request, self.proposal_store.as_ref());
            }
            if request.command == "schema" && request.payload["command"].as_str().is_some_and(crate::application::proposals::output_review::is_command) {
                return crate::application::proposals::output_review::schema::describe(&request.payload, self.proposal_store.available() && self.proposal_store.output_review_available());
            }
            if crate::application::proposals::is_command(&request.command) {
                return crate::application::proposals::execute(
                    &request,
                    self.proposal_store.as_ref(),
                );
            }
            if request.command == "schema"
                && request.payload["command"]
                    .as_str()
                    .is_some_and(crate::application::proposals::is_command)
            {
                return crate::application::proposals::schema::describe_with_list(
                    &request.payload,
                    self.proposal_store.available() && (request.payload["command"] != "proposals.import_historical" || self.proposal_store.historical_reader().is_some()),
                    self.proposal_store.available() && self.proposal_store.list_available(),
                );
            }
            queries::execute_with_reviews_recoverable(
                &request,
                &self.storage,
                &self.frame_capture,
                &self.playback_status,
                &self.playback_control,
                &self.review_store,
                crate::application::frame_capture::FrameExecutionContext { control, recovery },
            )
            .and_then(|mut value| {
                if request.command == "capabilities" {
                    crate::application::review_playback::schema::capabilities(&mut value,self.review_playback.as_deref());
                    crate::application::review_source::schema::capabilities(&mut value,self.review_source.is_some(),self.review_source.as_ref().is_some_and(|api| api.writable()),self.review_source.as_ref().and_then(|api| api.storage_limits()),self.review_source.as_ref().is_some_and(|api| api.timeline_verification_available()));
                    let port = self.review_source.as_ref().and_then(|api| api.media_preparation());
                    crate::application::review_source::media_api::capabilities(&mut value, port.is_some(), port.is_some_and(|port| port.writable()));
                    crate::application::proposals::card_export::schema::capabilities(&mut value,self.card_export.is_some()&&self.proposal_store.available());
                    crate::application::skip_segments::host::schema::capabilities_with_export(&mut value,self.skip_host.capability(),self.skip_host.export_capability());
                    snapshot_export::capabilities(&mut value, self.snapshot_export.is_some());
                    segment_subject::capabilities(&mut value, self.subject_segmentation.is_some());
                    build_assets::capabilities(&mut value, self.asset_build.is_some());
                    package_projection::capabilities(&mut value, self.projection_packaging.is_some());
                    episode_transition::capabilities(&mut value, self.episode_transitions.is_some());
                    if let Some(sessions) = &self.episode_playback {
                        native_session::capabilities(&mut value, sessions.capture_frame_available(), sessions.options_available());
                    }
                    catalog::capabilities(&mut value, self.catalog.as_ref());
                    crate::application::model_catalog::capabilities(&mut value, self.model_catalog.is_some(), self.model_catalog.as_ref().is_some_and(|port| port.verification_available()));
                    crate::application::speaker_annotations::capabilities(&mut value,self.speaker_annotations.is_some());
                    crate::application::proposals::cue_edit::capabilities(&mut value,self.proposal_store.available());
                    job_schema::capabilities(&mut value, self.jobs.capability());
                    job_batches::capabilities(&mut value, self.job_batches.is_some());
                    project_schema::capabilities(&mut value, self.project_store.available(), self.project_export.is_some());
                    card_projects::capabilities(&mut value, self.card_project_store.is_some());
                    asset_sources::capabilities(&mut value,self.asset_source_archives.is_some());
                    asset_projects::capabilities(&mut value, self.asset_project_store.is_some(), self.asset_build.is_some());
                    asset_artifacts::capabilities(&mut value, self.asset_artifact_inspector.is_some());
                    clip_projects::capabilities(&mut value, self.clip_project_store.is_some());
                    clip_sources::capabilities(&mut value, self.clip_source_inspector.is_some());
                    let presets=match self.clip_presets.as_deref(){Some(port)=>port.inspect_presets()?,None=>crate::application::clip_render::presets::ClipPresetCatalogPort::inspect_presets(&crate::application::clip_render::presets::BuiltinClipPresets)?};
                    value["clip_presets"]=serde_json::to_value(presets).map_err(|_|ApiError::new(ErrorCode::Internal,"Invalid clip preset catalog"))?;
                    let templates = match self.card_templates.as_deref() {
                        Some(port) => port.inspect_templates()?,
                        None => crate::application::card_bundle::CardTemplateCatalog::unavailable(),
                    };
                    value["card_templates"] = serde_json::to_value(templates).map_err(|_| ApiError::new(ErrorCode::Internal,"Invalid card template catalog"))?;
                    capture_mutation::capabilities(&mut value, capture_mutation::available(self.project_store.as_ref(), self.proposal_store.as_ref()));
                    crate::application::proposals::schema::capabilities_with_list(
                        &mut value,
                        self.proposal_store.available(),
                        self.proposal_store.historical_reader().is_some(),
                        self.proposal_store.list_available(),
                    );
                    crate::application::proposals::source_context::capabilities(&mut value, self.proposal_store.available() && self.proposal_store.source_context_available());
                    crate::application::proposals::output_review::schema::capabilities(&mut value,self.proposal_store.available() && self.proposal_store.output_review_available());
                    crate::application::proposals::subtitle_export::schema::capabilities(&mut value, self.proposal_store.available() && self.storage.available());
                }
                Ok(value)
            })
        });
        match result {
            Ok(data) => Response {
                api_version: API_VERSION,
                request_id: request.context.request_id,
                ok: true,
                data: Some(data),
                error: None,
            },
            Err(error) => Response::failure(request.context.request_id, error),
        }
    }
}

impl<
    S: SubtitleStorage + Send + Sync,
    D: FrameCapturePort + Send + Sync,
    P: PlaybackStatusPort,
    C: PlaybackControlPort,
    R: ReviewStore,
> ApplicationClient for PlayerSdk<S, D, P, C, R>
{
    fn execute_recoverable(
        &self,
        request: Request,
        control: &(dyn crate::application::review_source::MutationControl + Sync),
        recovery: &dyn crate::application::sdk_execution::ReceiptRecoveryControl,
    ) -> Response {
        self.execute_inner(request, Some(control), Some(recovery))
    }
    fn execute(&self, request: Request) -> Response {
        PlayerSdk::execute(self, request)
    }
    fn execute_controlled(
        &self,
        request: Request,
        control: &(dyn crate::application::review_source::MutationControl + Sync),
    ) -> Response {
        PlayerSdk::execute_controlled(self, request, control)
    }
}
