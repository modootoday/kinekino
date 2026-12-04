//! `production.package_projection` remote-input, invalid-camera, and research-gate refusal via `kinekino --input -`.
use serde_json::{Value, json};
use std::{
    io::{ErrorKind, Write},
    net::TcpListener,
    path::PathBuf,
    process::{Command, Stdio},
};

struct Fixture {
    dir: PathBuf,
    output_dir: PathBuf,
}

impl Fixture {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("kk-proj-remote-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self {
            output_dir: dir.join("out"),
            dir,
        }
    }

    fn payload(&self, source_rgb: Value) -> Value {
        json!({
            "source_rgb_path": source_rgb,
            "output_dir": &self.output_dir,
            "sub_mode": "projection_package",
            "depth_source": {
                "kind": "mock_estimate_depth",
                "model": "mock/depth",
                "depth_kind": "relative"
            }
        })
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

struct Sentinel(TcpListener);

impl Sentinel {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        Self(listener)
    }

    fn authority(&self) -> String {
        self.0.local_addr().unwrap().to_string()
    }

    fn assert_untouched(&self) {
        match self.0.accept() {
            Err(error) if error.kind() == ErrorKind::WouldBlock => {}
            other => panic!("package_projection contacted remote sentinel: {other:?}"),
        }
    }
}

fn call(request: &Value) -> (Option<i32>, Value) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_kinekino"))
        .args(["--input", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(request.to_string().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    (
        output.status.code(),
        serde_json::from_slice(&output.stdout).unwrap(),
    )
}

fn package(payload: Value) -> (Option<i32>, Value) {
    let req = json!({
        "command": "production.package_projection",
        "context": {"request_id": "proj-remote", "api_version": "1"},
        "payload": payload
    });
    call(&req)
}

#[test]
fn remote_urls_unc_relative_and_non_png_paths_refused_exit_2_without_network() {
    let fixture = Fixture::new("sources");
    let sentinel = Sentinel::new();
    let host = sentinel.authority();
    let local = fixture.dir.join("frame.png");
    let bad_paths = [
        format!("http://{host}/frame.png"),
        format!("https://{host}/frame.png"),
        format!("file://{}", local.display()),
        "data:image/png;base64,iVBORw0KGgo=.png".to_owned(),
        r"\\server\share\frame.png".to_owned(),
        "//server/share/a.png".to_owned(),
        "//127.0.0.1/share/a.png".to_owned(),
        "//?/UNC/localhost/share/a.png".to_owned(),
        "relative.png".to_owned(),
        fixture.dir.join("frame.jpg").to_string_lossy().into_owned(),
    ];
    for source in bad_paths {
        let (code, response) = package(fixture.payload(json!(source)));
        assert_eq!(code, Some(2), "{source}: {response}");
        assert_eq!(response["error"]["code"], "invalid_argument", "{source}");
        assert!(!fixture.output_dir.exists(), "{source}");
    }
    sentinel.assert_untouched();
}

#[test]
fn invalid_camera_metric_on_relative_and_research_gate_rejected() {
    let fixture = Fixture::new("gates");
    let local_src = fixture.dir.join("rgb.png");
    std::fs::write(&local_src, b"\x89PNG\r\n\x1a\n").unwrap();

    // Empty payload -> exit 2
    let (code, resp) = package(json!({}));
    assert_eq!(code, Some(2), "{resp}");
    assert_eq!(resp["error"]["code"], "invalid_argument");

    // near <= 0 -> exit 2
    let mut bad_near = fixture.payload(json!(local_src));
    bad_near["camera"] = json!({"znear": 0.0, "zfar": 100.0});
    let (code, resp) = package(bad_near);
    assert_eq!(code, Some(2), "{resp}");
    assert_eq!(resp["error"]["code"], "invalid_argument");

    // near >= far -> exit 2
    let mut bad_far = fixture.payload(json!(local_src));
    bad_far["camera"] = json!({"znear": 50.0, "zfar": 10.0});
    let (code, resp) = package(bad_far);
    assert_eq!(code, Some(2), "{resp}");
    assert_eq!(resp["error"]["code"], "invalid_argument");

    // metric bounds attached to relative depth -> exit 2
    let mut rel_metric = fixture.payload(json!(local_src));
    rel_metric["depth_edit"] = json!({"metric_bounds_meters": [0.5, 5.0]});
    let (code, resp) = package(rel_metric);
    assert_eq!(code, Some(2), "{resp}");
    assert_eq!(resp["error"]["code"], "invalid_argument");

    // full_3d / rigging -> exit 3 (unsupported)
    let mut full3d = fixture.payload(json!(local_src));
    full3d["full_3d"] = json!(true);
    let (code, resp) = package(full3d);
    assert_eq!(code, Some(3), "{resp}");
    assert_eq!(resp["error"]["code"], "unsupported");

    let mut rigging = fixture.payload(json!(local_src));
    rigging["rigging"] = json!(true);
    let (code, resp) = package(rigging);
    assert_eq!(code, Some(3), "{resp}");
    assert_eq!(resp["error"]["code"], "unsupported");

    assert!(!fixture.output_dir.exists());
}
