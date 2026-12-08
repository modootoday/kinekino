use super::*;

#[test]
fn context_unicode_lengths_and_safe_error_correlation_are_shared() {
    let sdk = PlayerSdk::default();
    for id in ["가".repeat(128), "😀".repeat(128), "a\u{0301}".repeat(64)] {
        assert!(id.len() > 128);
        let mut request = Request::new("version");
        request.context.request_id = id.clone();
        request.context.idempotency_key = Some("키".repeat(128));
        assert!(request.validate().is_ok());
        let response = sdk.execute(request);
        assert!(response.ok);
        assert_eq!(response.request_id, id);
    }
    for id in [
        String::new(),
        "가".repeat(129),
        "\nTEST_SECRET_ID".into(),
        "TEST_SECRET_ID\n".into(),
        "\u{0085}TEST_SECRET_ID".into(),
    ] {
        let mut request = Request::new("version");
        request.context.request_id = id.clone();
        let response = sdk.execute(request);
        assert_eq!(response.request_id, "cli");
        assert_eq!(response.error.as_ref().unwrap().request_id, "cli");
        assert!(
            !serde_json::to_string(&response)
                .unwrap()
                .contains("TEST_SECRET_ID")
        );
    }
    let mut request = Request::new("version");
    request.context.request_id = "요청-상관".into();
    request.context.api_version = "invalid".into();
    let response = sdk.execute(request);
    assert_eq!(response.request_id, "요청-상관");
    assert_eq!(response.error.unwrap().request_id, "요청-상관");
    let mut request = Request::new("version");
    request.context.idempotency_key = Some("키".repeat(129));
    assert!(request.validate().is_err());
}

#[test]
fn schema_catalog_and_unicode_contract_come_from_shared_definitions() {
    let sdk = PlayerSdk::default();
    let mut request = Request::new("schema");
    request.payload = serde_json::json!({"command":"version"});
    let schema = sdk.execute(request).data.unwrap();
    let catalog = serde_json::to_value(ErrorCode::ALL).unwrap();
    assert_eq!(schema["error_codes"], catalog);
    let codes = schema["error_codes"].as_array().unwrap();
    for code in ["source_expired", "cancelled", "internal", "timeout"] {
        assert!(codes.contains(&serde_json::json!(code)));
    }
    assert_eq!(codes.len(), 12);
    assert_eq!(
        schema["request"]["properties"]["context"]["properties"]["request_id"]["maxLength"],
        128
    );
    assert_eq!(
        schema["request"]["properties"]["context"]["properties"]["request_id"]["not"]["pattern"],
        commands::REQUEST_ID_CONTROL_PATTERN
    );
}

#[test]
fn unavailable_commands_preserve_malformed_request_validation() {
    let mut observations = Vec::new();
    let mut failures = Vec::new();
    for command in capabilities::COMMANDS
        .iter()
        .filter(|c| !matches!(**c, "version" | "capabilities" | "schema"))
    {
        let response = PlayerSdk::new(crate::application::subtitles::storage::UnavailableStorage)
            .execute(Request::new(*command));
        // Valid typed requests are covered by sdk_capability_parity and snapshot_export_api_cli.
        let expected = match *command {
            "proposals.inspect_output_review_target"
            | "proposals.record_output_decision"
            | "proposals.output_decisions"
            // Export preflight strictly decodes shape before host availability.
            | "segments.skip_export"
            | "segments.export_list"
            | "segments.export_peek"
            | "segments.export_consume"
            | "production.export_snapshot"
            | "production.render_short"
            | "production.export_cards"
            | "production.segment_subject"
            | "production.build_assets"
            | "production.package_projection"
            | crate::application::proposals::subtitle_export::COMMAND
            | crate::application::proposals::card_export::COMMAND
            // Project/asset/review-media commands also decode strict shape before backend availability.
            | "asset_artifacts.inspect"
            | "asset_projects.create"
            | "asset_projects.inspect"
            | "asset_projects.save_revision"
            | "clip_projects.create"
            | "clip_projects.inspect"
            | "clip_projects.save_revision"
            | "clip_sources.inspect"
            | "card_projects.create"
            | "card_projects.inspect"
            | "card_projects.save_revision"
            | "reviews.media.prepare"
            | "reviews.media.inspect" => ErrorCode::InvalidArgument,
            _ => ErrorCode::Unsupported,
        };
        let actual = response.error.as_ref().map(|error| error.code);
        let data_none = response.data.is_none();
        let observation = format!(
            "{command}: expected={expected:?}, actual={actual:?}, ok={}, data_none={data_none}",
            response.ok
        );
        if response.ok || !data_none || actual != Some(expected) {
            failures.push(observation.clone());
        }
        observations.push(observation);
    }
    println!("unavailable dispatch matrix:\n{}", observations.join("\n"));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn discovery_is_shared_serializable_and_version_checked() {
    let request = Request::new("version");
    let decoded = serde_json::from_value(serde_json::to_value(&request).unwrap()).unwrap();
    let first = serde_json::to_value(
        PlayerSdk::new(crate::application::subtitles::storage::UnavailableStorage)
            .execute(request.clone()),
    )
    .unwrap();
    assert_eq!(
        first,
        serde_json::to_value(
            PlayerSdk::new(crate::application::subtitles::storage::UnavailableStorage)
                .execute(decoded)
        )
        .unwrap()
    );
    assert_eq!(first["data"]["product"]["gui_executable"], "player.exe");
    let mut invalid = request;
    invalid.context.api_version = "2".into();
    assert_eq!(
        PlayerSdk::new(crate::application::subtitles::storage::UnavailableStorage)
            .execute(invalid)
            .error
            .unwrap()
            .code,
        ErrorCode::InvalidArgument
    );
}

#[test]
fn schema_and_unknown_payload_are_validated() {
    let mut request = Request::new("schema");
    request.payload = serde_json::json!({"command":"version"});
    assert!(
        PlayerSdk::new(crate::application::subtitles::storage::UnavailableStorage)
            .execute(request)
            .ok
    );
    let mut request = Request::new("version");
    request.payload = serde_json::json!({"token":"secret"});
    let result = serde_json::to_string(
        &PlayerSdk::new(crate::application::subtitles::storage::UnavailableStorage)
            .execute(request),
    )
    .unwrap();
    assert!(!result.contains("secret"));
    assert!(result.contains("invalid_argument"));
}

mod export_registration_tests {
    use super::*;
    use crate::{
        application::{playback_session::v1, skip_segments::host},
        domain::api_values::DecimalU64,
    };
    #[test]
    fn global_commands_schema_capabilities_and_typed_client_share_unsupported_export_names() {
        let sdk = PlayerSdk::default();
        let capabilities = sdk.execute(Request::new("capabilities")).data.unwrap();
        assert_eq!(capabilities["skip_exports"]["available"], false);
        let mut describe = Request::new("schema");
        describe.payload = serde_json::json!({"command":"schema"});
        let global = sdk.execute(describe).data.unwrap();
        let names = &global["request"]["properties"]["payload"]["properties"]["command"]["enum"];
        for command in host::EXPORT_COMMANDS {
            assert_eq!(
                capabilities::COMMANDS
                    .iter()
                    .filter(|name| *name == command)
                    .count(),
                1
            );
            assert!(
                capabilities["commands"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|row| row["command"] == *command && row["status"] == "unsupported")
            );
            assert!(names.as_array().unwrap().iter().any(|name| name == command));
            let mut request = Request::new("schema");
            request.payload = serde_json::json!({"command":command});
            assert_eq!(sdk.execute(request).data.unwrap()["status"], "unsupported");
        }
        let input = host::ListSkipExports {
            issuer_scope: "nsi1.abcdefabcdefabcdefabcdefabcdefab".parse().unwrap(),
            origin: host::SkipExportOrigin {
                session: host::SessionRef {
                    skip_session_id: "skip-original-1".into(),
                    binding: crate::application::skip_segments::SkipBinding {
                        engine_instance_id: DecimalU64(7),
                        resolution_artifact_id: "f".repeat(64),
                    },
                },
                pass_id: DecimalU64(1),
                request_revision: DecimalU64(2),
                segment_id: "op".into(),
            },
        };
        assert_eq!(
            sdk.list_skip_exports(RequestContext::default(), input)
                .unwrap_err()
                .code,
            ErrorCode::Unsupported
        );
        assert_eq!(
            capabilities["skip_exports"]["json_bytes"],
            v1::NATIVE_EXPORT_JSON_BYTES
        );
    }
    #[test]
    fn default_unavailable_reuses_shape_then_context_then_availability_without_fallback() {
        let sdk = PlayerSdk::default();
        let mut request = Request::new(host::EXPORT_LIST);
        request.context.expected_revision = Some("1".into());
        request.payload = serde_json::json!({"issuer_scope":"noncanonical"});
        assert_eq!(
            sdk.execute(request.clone()).error.unwrap().code,
            ErrorCode::InvalidArgument
        );
        request.payload = serde_json::json!({"issuer_scope":"nsi1.abcdefabcdefabcdefabcdefabcdefab","origin":{"session":{"skip_session_id":"skip-original-1","binding":{"engine_instance_id":"7","resolution_artifact_id":"f".repeat(64)}},"pass_id":"1","request_revision":"2","segment_id":"op"}});
        assert!(
            sdk.execute(request.clone())
                .error
                .unwrap()
                .message
                .contains("expected_revision")
        );
        request.context.expected_revision = None;
        assert!(
            sdk.execute(request)
                .error
                .unwrap()
                .message
                .contains("unavailable")
        );
    }
}

#[test]
fn render_short_and_export_cards_preflight_and_schemas_match_job_contracts() {
    use crate::{
        application::{
            card_bundle::{CardBundleRequest, SavedCardProjectPin},
            clip_render::{ClipRenderRequest, SavedClipProjectPin},
        },
        domain::api_values::DecimalU64,
    };
    let sdk = PlayerSdk::default();

    let mut short_schema_req = Request::new("schema");
    short_schema_req.payload = serde_json::json!({"command":"production.render_short"});
    let short_schema = sdk.execute(short_schema_req).data.unwrap();
    assert_eq!(short_schema["status"], "unsupported");
    assert_eq!(
        short_schema["request"]["properties"]["payload"],
        ClipRenderRequest::schema()
    );

    let mut cards_schema_req = Request::new("schema");
    cards_schema_req.payload = serde_json::json!({"command":"production.export_cards"});
    let cards_schema = sdk.execute(cards_schema_req).data.unwrap();
    assert_eq!(cards_schema["status"], "unsupported");
    assert_eq!(
        cards_schema["request"]["properties"]["payload"],
        CardBundleRequest::schema()
    );

    let mut bad_short = Request::new("production.render_short");
    bad_short.payload = serde_json::json!({});
    assert_eq!(
        sdk.execute(bad_short).error.unwrap().code,
        ErrorCode::InvalidArgument
    );

    let mut bad_cards = Request::new("production.export_cards");
    bad_cards.payload = serde_json::json!({});
    assert_eq!(
        sdk.execute(bad_cards).error.unwrap().code,
        ErrorCode::InvalidArgument
    );

    let mut valid_short = Request::new("production.render_short");
    valid_short.payload = serde_json::to_value(ClipRenderRequest {
        project: SavedClipProjectPin {
            document_id: "clip-1".into(),
            publication_revision: DecimalU64(1),
            publication_sha256: "a".repeat(64),
        },
        review_artifact_only: true,
    })
    .unwrap();
    assert_eq!(
        sdk.execute(valid_short).error.unwrap().code,
        ErrorCode::Unsupported
    );

    let mut valid_cards = Request::new("production.export_cards");
    valid_cards.payload = serde_json::to_value(CardBundleRequest {
        project: SavedCardProjectPin {
            document_id: "cards-1".into(),
            publication_revision: DecimalU64(1),
            publication_sha256: "b".repeat(64),
        },
        frames: Vec::new(),
        output_directory: std::env::temp_dir()
            .join("cards")
            .to_string_lossy()
            .into_owned(),
        review_artifact_only: true,
    })
    .unwrap();
    assert_eq!(
        sdk.execute(valid_cards).error.unwrap().code,
        ErrorCode::Unsupported
    );
}

#[test]
fn schema_for_non_capture_commands_does_not_probe_frame_capability() {
    use crate::application::frame_capture::{
        CapturedFrame, FrameCaptureCapability, FrameCapturePort,
    };
    use crate::domain::frame_capture::CaptureFrame;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    struct CountingFrameCapture(Arc<AtomicUsize>);
    impl FrameCapturePort for CountingFrameCapture {
        fn capability(&self) -> FrameCaptureCapability {
            self.0.fetch_add(1, Ordering::SeqCst);
            FrameCaptureCapability {
                adapter: "counting".into(),
                hdr_mode: "unsupported".into(),
                ..Default::default()
            }
        }
        fn capture(&self, _: &CaptureFrame, _: u64) -> Result<CapturedFrame, ApiError> {
            Err(ApiError::new(ErrorCode::Unsupported, "unused"))
        }
    }

    let calls = Arc::new(AtomicUsize::new(0));
    let sdk = PlayerSdk::default().with_frame_capture(CountingFrameCapture(calls.clone()));

    for command in ["version", "subtitles.convert", "proposals.list"] {
        let mut req = Request::new("schema");
        req.payload = serde_json::json!({ "command": command });
        let resp = sdk.execute(req);
        assert!(resp.ok, "{command}: {:?}", resp.error);
        assert_eq!(
            calls.load(Ordering::SeqCst),
            0,
            "schema for {command} unexpectedly probed frame capability"
        );
    }

    let mut capture_req = Request::new("schema");
    capture_req.payload = serde_json::json!({ "command": "production.capture_frame" });
    let capture_resp = sdk.execute(capture_req);
    assert!(capture_resp.ok, "{:?}", capture_resp.error);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}
