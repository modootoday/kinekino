use super::*;

fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| (*v).into()).collect()
}

#[test]
fn normalizes_subcommands_and_schema() {
    assert_eq!(
        parse(&args(&["playback", "status"])).unwrap().command,
        "playback.status"
    );
    assert_eq!(
        parse(&args(&["schema", "playback", "status"]))
            .unwrap()
            .payload["command"],
        "playback.status"
    );
}

#[test]
fn user_review_root_requires_local_evidence_and_rejects_remote_or_duplicate_roots() {
    let local = [
        "capabilities",
        "--review-root",
        "C:/review",
        "--user-review-root",
        "C:/user-review",
    ];
    assert_eq!(parse(&args(&local)).unwrap().command, "capabilities");
    assert!(
        parse(&args(&[
            "capabilities",
            "--user-review-root",
            "C:/user-review"
        ]))
        .is_err()
    );
    let mut remote = args(&local);
    remote.extend(args(&["--endpoint", "explicit-host"]));
    assert!(parse(&remote).is_err());
    let mut duplicate = args(&local);
    duplicate.extend(args(&["--user-review-root", "C:/other"]));
    assert!(parse(&duplicate).is_err());
}

#[test]
fn rejects_unknown_duplicate_and_conflicting_flags() {
    for values in [
        vec!["version", "--unsafe"],
        vec!["version", "--json", "--human"],
        vec!["version", "--request-id", "a", "--request-id", "b"],
        vec!["version", "--timeout-ms", "0"],
    ] {
        assert!(parse(&args(&values)).is_err());
    }
}

#[test]
fn historical_configuration_is_not_a_request_context_or_remote_option() {
    assert!(parse(&args(&["capabilities", "--historical-package", "test"])).is_err());
    let root = std::env::temp_dir();
    let root = root.to_str().unwrap();
    let pin = "a".repeat(64);
    let mut local = args(&[
        "capabilities",
        "--proposal-root",
        root,
        "--historical-verifier",
        root,
        "--historical-verifier-sha256",
        &pin,
        "--historical-workspace",
        root,
        "--historical-package",
        "test",
    ]);
    assert_eq!(parse(&local).unwrap().command, "capabilities");
    local.extend(args(&["--endpoint", "explicit-endpoint"]));
    assert!(parse(&local).is_err());
}

/// Proposal storage opens off Windows; the historical evidence verifier (a pinned
/// external process) stays Windows-only there and is refused, not silently ignored.
#[cfg(not(windows))]
#[test]
fn proposal_root_opens_but_the_historical_verifier_is_refused_off_windows() {
    kinekino_platform::install();
    let base = std::env::temp_dir().join(format!("kk-proposal-root-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let root = base.canonicalize().unwrap();
    let root = root.to_str().unwrap();
    let capabilities = || Request::new("capabilities");
    let plain = execute_local(
        &args(&["capabilities", "--proposal-root", root]),
        capabilities(),
    );
    assert!(plain.ok, "{:?}", plain.error);
    let pin = "a".repeat(64);
    let verified = execute_local(
        &args(&[
            "capabilities",
            "--proposal-root",
            root,
            "--historical-verifier",
            root,
            "--historical-verifier-sha256",
            &pin,
            "--historical-workspace",
            root,
            "--historical-package",
            "test",
        ]),
        capabilities(),
    );
    let error = verified.error.expect("refused");
    assert_eq!(error.code, ErrorCode::Unsupported, "{}", error.message);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn host_failure_wrapper_preserves_response_and_adds_only_original_transport_view() {
    use kinekino_player::infrastructure::local_host::{LocalHostShutdownStatus, WorkerJoin};
    let mut error = ApiError::new(ErrorCode::PermissionDenied, "original ready failure");
    error.details = serde_json::json!({"original":true});
    let response = Response::failure("test-host".into(), error);
    let original = serde_json::to_value(&response).unwrap();
    let wrapper = HostFailure {
        response,
        local_host_shutdown: Some(crate::host_shutdown::LocalHostShutdownView::from(
            LocalHostShutdownStatus {
                pipe: WorkerJoin::Joined,
                sdk: WorkerJoin::Joined,
                dispatch: None,
            },
        )),
    };
    let mut wire = serde_json::to_value(wrapper).unwrap();
    let joined = wire
        .as_object_mut()
        .unwrap()
        .remove("local_host_shutdown")
        .unwrap();
    assert_eq!(wire, original);
    assert_eq!(
        joined,
        serde_json::json!({"pipe":"joined","sdk":"joined","dispatch":null,"dispatch_poisoned":true})
    );
    let setup = HostFailure {
        response: Response::failure(
            "test-host".into(),
            ApiError::new(ErrorCode::InvalidArgument, "setup"),
        ),
        local_host_shutdown: None,
    };
    assert!(
        serde_json::to_value(setup)
            .unwrap()
            .get("local_host_shutdown")
            .is_none()
    );
}

#[test]
fn broken_serialization_diagnostic_preserves_original_failure_and_exit_code() {
    struct Broken {
        attempts: usize,
        offered: Vec<u8>,
    }
    impl Write for Broken {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.attempts += 1;
            self.offered.extend_from_slice(bytes);
            Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "fixture stderr failure",
            ))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut error = ApiError::new(ErrorCode::PermissionDenied, "original failure");
    error.retryable = true;
    error.details = serde_json::json!({"original":true});
    error.remediation = "keep original remediation".into();
    let failure = HostFailure {
        response: Response::failure("original-host".into(), error),
        local_host_shutdown: None,
    };
    let expected = serde_json::to_value(&failure.response.error).unwrap();
    let exit_code = failure.response.error.as_ref().unwrap().exit_code();
    let mut broken = Broken {
        attempts: 0,
        offered: Vec::new(),
    };
    report_host_serialization_failure(&mut broken, &"serialization fixture", &failure);
    assert!(broken.attempts > 0);
    assert_eq!(
        serde_json::to_value(&failure.response.error).unwrap(),
        expected
    );
    assert_eq!(
        failure.response.error.as_ref().unwrap().exit_code(),
        exit_code
    );
    assert_eq!(exit_code, 6);
    let offered = String::from_utf8(broken.offered).unwrap();
    assert!(!offered.contains("stopped"));
    assert!(!offered.contains("host_lifetime_ended"));
}

mod export_output_tests {
    use super::*;
    use kinekino_player::application::{local_host, skip_segments::host};

    #[test]
    fn compact_and_pretty_fallback_use_reported_failure_exit_and_exactly_one_newline() {
        let response = Response {
            api_version: "1",
            request_id: "😀".repeat(128),
            ok: true,
            data: Some(
                serde_json::json!({"large":"x".repeat(local_host::response_limit(host::EXPORT_LIST))}),
            ),
            error: None,
        };
        for human in [false, true] {
            let mut output = Vec::new();
            let code = write_export_response(&mut output, host::EXPORT_LIST, &response, human);
            assert_eq!(output.last(), Some(&b'\n'));
            assert!(
                output.len() + 4
                    <= kinekino_player::application::playback_session::v1::NATIVE_EXPORT_WIRE_BYTES
            );
            let value: serde_json::Value =
                serde_json::from_slice(&output[..output.len() - 1]).unwrap();
            let error: ApiError = serde_json::from_value(value["error"].clone()).unwrap();
            assert_eq!(error.code, ErrorCode::ResourceExhausted);
            assert_eq!(code, error.exit_code());
            assert!(!value["ok"].as_bool().unwrap());
            if !human {
                assert_eq!(output.iter().filter(|byte| **byte == b'\n').count(), 1);
            }
        }
    }

    #[test]
    fn broken_output_stops_after_one_failure_without_second_response_or_retry() {
        struct Broken(usize);
        impl Write for Broken {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                self.0 += 1;
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let response = Response::failure(
            "original".into(),
            ApiError::new(ErrorCode::Unsupported, "original unavailable"),
        );
        let mut output = Broken(0);
        assert_eq!(
            write_export_response(&mut output, host::EXPORT_PEEK, &response, false),
            1
        );
        assert_eq!(output.0, 1);
        assert_eq!(response.error.unwrap().code, ErrorCode::Unsupported);
    }
}
