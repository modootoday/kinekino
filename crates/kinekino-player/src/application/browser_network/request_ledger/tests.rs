use super::*;
use crate::application::browser_network::decode;
use serde_json::json;

#[test]
fn original_stream_retains_sanitized_credential_observation() {
    let (scopes, mut ledger) = media_stream_fixture(false);
    let extra = decode("Network.requestWillBeSentExtraInfo", &json!({"requestId":"media","headers":{"Authorization":"secret-marker"},"associatedCookies":[]}).to_string()).unwrap();
    ledger.observe(&scopes, &extra).unwrap();
    let admission = ledger.admit_stream(&scopes, "media").unwrap();
    assert_eq!(
        admission.headers().credentials,
        super::super::CredentialObservation::Present
    );
    assert!(
        !serde_json::to_string(ledger.records())
            .unwrap()
            .contains("secret-marker")
    );
    ledger.check_stream(&scopes, &admission).unwrap();
}

#[test]
fn conflicting_current_response_invalidates_lease_but_exact_duplicate_does_not() {
    let (scopes, mut ledger) = media_stream_fixture(true);
    let admission = ledger.admit_stream(&scopes, "media").unwrap();
    let mut repeated = decode("Network.responseReceived", &json!({"requestId":"media","frameId":"child","loaderId":"child-loader","type":"XHR","response":{"url":"https://media.example.test/media/fixture.mp4","status":200,"mimeType":"video/mp4"}}).to_string()).unwrap();
    assert!(!ledger.observe(&scopes, &repeated).unwrap());
    ledger.check_stream(&scopes, &admission).unwrap();
    let NetworkEvent::Response { response, .. } = &mut repeated else {
        panic!("response fixture required");
    };
    response.status = 403;
    assert!(ledger.observe(&scopes, &repeated).unwrap());
    assert_eq!(
        ledger.check_stream(&scopes, &admission).unwrap_err().code,
        ErrorCode::SourceExpired
    );
    assert!(ledger.admit_stream(&scopes, "media").is_err());
}

fn media_stream_fixture(with_headers: bool) -> (DocumentScopes, RequestLedger) {
    let (scopes, mut ledger) = fixture();
    let request = decode("Network.requestWillBeSent", &json!({"requestId":"media","frameId":"child","loaderId":"child-loader","documentURL":"https://media.example.test/video/0123456789abcdef0123456789abcdef","type":"XHR","request":{"url":"https://media.example.test/media/fixture.mp4","method":"GET","headers":{}}}).to_string()).unwrap();
    ledger.observe(&scopes, &request).unwrap();
    if with_headers {
        ledger
            .observe(
                &scopes,
                &NetworkEvent::RequestExtraInfo {
                    request_id: "media".into(),
                    referer: crate::domain::request_referer::RequestReferer::Absent,
                    credentials: super::super::CredentialObservation::Unknown,
                },
            )
            .unwrap();
    }
    let response = decode("Network.responseReceived", &json!({"requestId":"media","frameId":"child","loaderId":"child-loader","type":"XHR","response":{"url":"https://media.example.test/media/fixture.mp4","status":200,"mimeType":"video/mp4"}}).to_string()).unwrap();
    ledger.observe(&scopes, &response).unwrap();
    (scopes, ledger)
}
#[test]
fn stream_metadata_admits_before_finish_without_expanding_body_budget() {
    let (scopes, mut ledger) = media_stream_fixture(true);
    let admission = ledger.admit_stream(&scopes, "media").unwrap();
    ledger.check_stream(&scopes, &admission).unwrap();
    assert!(ledger.take_body(&scopes).is_none());
    ledger
        .observe(
            &scopes,
            &decode(
                "Network.loadingFinished",
                r#"{"requestId":"media","encodedDataLength":4194304}"#,
            )
            .unwrap(),
        )
        .unwrap();
    ledger.check_stream(&scopes, &admission).unwrap();
    assert!(ledger.take_body(&scopes).is_none());
    assert_eq!(MAX_RESPONSE_BYTES, 2 * 1024 * 1024);
}
#[test]
fn stream_admission_requires_observed_headers_and_cannot_be_reissued() {
    let (scopes, mut ledger) = media_stream_fixture(false);
    assert_eq!(
        ledger.admit_stream(&scopes, "media").err().unwrap().code,
        ErrorCode::SourceExpired
    );
    ledger
        .observe(
            &scopes,
            &NetworkEvent::RequestExtraInfo {
                request_id: "media".into(),
                referer: crate::domain::request_referer::RequestReferer::Absent,
                credentials: super::super::CredentialObservation::Unknown,
            },
        )
        .unwrap();
    let admission = ledger.admit_stream(&scopes, "media").unwrap();
    assert_eq!(
        ledger.admit_stream(&scopes, "media").err().unwrap().code,
        ErrorCode::RevisionConflict
    );
    ledger.check_stream(&scopes, &admission).unwrap();
}
#[test]
fn reload_and_close_invalidate_original_stream_without_url_rebinding() {
    let (mut scopes, mut ledger) = media_stream_fixture(true);
    let admission = ledger.admit_stream(&scopes, "media").unwrap();
    scopes.observe(&decode("Page.frameNavigated", r#"{"frame":{"id":"root","loaderId":"new-wrapper","url":"https://frame.example.test/tv-show.php?v=fixture"}}"#).unwrap()).unwrap();
    assert_eq!(
        ledger.check_stream(&scopes, &admission).unwrap_err().code,
        ErrorCode::SourceExpired
    );
    ledger.close();
    assert_eq!(
        ledger.check_stream(&scopes, &admission).unwrap_err().code,
        ErrorCode::SourceExpired
    );
}
#[test]
fn ambiguous_extra_headers_invalidate_an_issued_stream() {
    let (scopes, mut ledger) = media_stream_fixture(true);
    let admission = ledger.admit_stream(&scopes, "media").unwrap();
    ledger
        .observe(
            &scopes,
            &NetworkEvent::RequestExtraInfo {
                request_id: "media".into(),
                referer: crate::domain::request_referer::RequestReferer::Absent,
                credentials: super::super::CredentialObservation::Unknown,
            },
        )
        .unwrap();
    assert_eq!(
        ledger.check_stream(&scopes, &admission).unwrap_err().code,
        ErrorCode::SourceExpired
    );
}

fn fixture() -> (DocumentScopes, RequestLedger) {
    let mut scopes = DocumentScopes::new("https://catalog.example.test/e/fixture").unwrap();
    for value in [
        json!({"frame":{"id":"root","loaderId":"episode","url":"https://catalog.example.test/e/fixture"}}),
        json!({"frame":{"id":"root","loaderId":"wrapper","url":"https://frame.example.test/tv-show.php?v=fixture"}}),
        json!({"frame":{"id":"child","parentId":"root","loaderId":"child-loader","url":"https://media.example.test/video/0123456789abcdef0123456789abcdef"}}),
    ] {
        scopes
            .observe(&decode("Page.frameNavigated", &value.to_string()).unwrap())
            .unwrap();
    }
    (scopes, RequestLedger::default())
}
fn request() -> NetworkEvent {
    decode("Network.requestWillBeSent", &json!({"requestId":"request","frameId":"child","loaderId":"child-loader","documentURL":"https://media.example.test/video/0123456789abcdef0123456789abcdef","type":"Script","request":{"url":"https://media.example.test/player/assets/scripts.php?v=fixture","method":"GET","headers":{}}}).to_string()).unwrap()
}
fn complete(scopes: &DocumentScopes, ledger: &mut RequestLedger) {
    ledger.observe(scopes, &decode("Network.responseReceived", &json!({"requestId":"request","frameId":"child","loaderId":"child-loader","type":"Script","response":{"url":"https://media.example.test/player/assets/scripts.php?v=fixture","status":200,"mimeType":"application/javascript"}}).to_string()).unwrap()).unwrap();
    ledger
        .observe(
            scopes,
            &decode(
                "Network.loadingFinished",
                r#"{"requestId":"request","encodedDataLength":12}"#,
            )
            .unwrap(),
        )
        .unwrap();
}
#[test]
fn capture_requires_matching_response_and_finished_and_is_consumed_once() {
    let (scopes, mut ledger) = fixture();
    ledger.observe(&scopes, &request()).unwrap();
    assert!(ledger.take_body(&scopes).is_none());
    complete(&scopes, &mut ledger);
    let capture = ledger.take_body(&scopes).unwrap();
    assert!(ledger.take_body(&scopes).is_none());
    assert!(
        ledger
            .accept_body(&scopes, &capture, b"fixture body")
            .unwrap()
            .is_some()
    );
    assert!(
        ledger
            .accept_body(&scopes, &capture, b"fixture body")
            .unwrap()
            .is_none()
    );
}
#[test]
fn root_reload_and_close_reject_late_body_without_url_rebinding() {
    let (mut scopes, mut ledger) = fixture();
    ledger.observe(&scopes, &request()).unwrap();
    complete(&scopes, &mut ledger);
    let capture = ledger.take_body(&scopes).unwrap();
    scopes.observe(&decode("Page.frameNavigated", r#"{"frame":{"id":"root","loaderId":"new-wrapper","url":"https://frame.example.test/tv-show.php?v=fixture"}}"#).unwrap()).unwrap();
    assert!(
        ledger
            .accept_body(&scopes, &capture, b"late")
            .unwrap()
            .is_none()
    );
    ledger.close();
    assert!(!ledger.observe(&scopes, &request()).unwrap());
}
#[test]
fn equal_url_with_a_different_request_id_does_not_complete_the_request() {
    let (scopes, mut ledger) = fixture();
    ledger.observe(&scopes, &request()).unwrap();
    let response = decode("Network.responseReceived", &json!({"requestId":"other-request","frameId":"child","loaderId":"child-loader","type":"Script","response":{"url":"https://media.example.test/player/assets/scripts.php?v=fixture","status":200,"mimeType":"application/javascript"}}).to_string()).unwrap();
    assert!(!ledger.observe(&scopes, &response).unwrap());
    assert!(ledger.take_body(&scopes).is_none());
}
#[test]
fn observed_redirect_retires_the_old_attempt_and_rejects_its_late_response() {
    let (scopes, mut ledger) = fixture();
    ledger.observe(&scopes, &request()).unwrap();
    let old_url = "https://media.example.test/player/assets/scripts.php?v=fixture";
    let new_url = "https://media.example.test/player/assets/scripts.php?v=redirect-fixture";
    let redirected = decode("Network.requestWillBeSent", &json!({"requestId":"request","frameId":"child","loaderId":"child-loader","documentURL":"https://media.example.test/video/0123456789abcdef0123456789abcdef","type":"Script","request":{"url":new_url,"method":"GET","headers":{}},"redirectResponse":{"url":old_url,"status":302,"mimeType":"text/html"}}).to_string()).unwrap();
    ledger.observe(&scopes, &redirected).unwrap();
    assert_eq!(ledger.records.len(), 2);
    assert!(ledger.records[0].retired);
    let late = decode("Network.responseReceived", &json!({"requestId":"request","frameId":"child","loaderId":"child-loader","type":"Script","response":{"url":old_url,"status":302,"mimeType":"text/html"}}).to_string()).unwrap();
    assert!(!ledger.observe(&scopes, &late).unwrap());
    let response = decode("Network.responseReceived", &json!({"requestId":"request","frameId":"child","loaderId":"child-loader","type":"Script","response":{"url":new_url,"status":200,"mimeType":"application/javascript"}}).to_string()).unwrap();
    ledger.observe(&scopes, &response).unwrap();
    ledger
        .observe(
            &scopes,
            &decode(
                "Network.loadingFinished",
                r#"{"requestId":"request","encodedDataLength":12}"#,
            )
            .unwrap(),
        )
        .unwrap();
    let capture = ledger.take_body(&scopes).unwrap();
    assert_eq!(capture.attempt, 2);
    assert_eq!(capture.response().url, new_url);
}
