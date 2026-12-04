//! `production.segment_subject` remote-input refusal through `kinekino --input -`.
//! Subject segmentation only reads absolute local PNG paths; remote URLs, UNC paths,
//! and relative paths are refused with exit 2 (`invalid_argument`) without any connection.
use serde_json::{Value, json};
use std::{
    io::{ErrorKind, Write},
    net::TcpListener,
    path::PathBuf,
    process::{Command, Stdio},
};

struct Fixture {
    dir: PathBuf,
    output: PathBuf,
}

impl Fixture {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("kk-segment-remote-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self {
            output: dir.join("mask.png"),
            dir,
        }
    }

    fn payload(&self, source: Value) -> Value {
        json!({
            "source_path": source,
            "output_mask_path": &self.output,
            "model": "mock/segment"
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
            other => panic!("segment_subject contacted remote sentinel: {other:?}"),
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

fn segment(payload: Value) -> (Option<i32>, Value) {
    let req = json!({
        "command": "production.segment_subject",
        "context": {"request_id": "segment-remote", "api_version": "1"},
        "payload": payload
    });
    call(&req)
}

#[test]
fn remote_urls_unc_and_relative_paths_are_refused_with_exit_2_without_connecting() {
    let fixture = Fixture::new("sources");
    let sentinel = Sentinel::new();
    let host = sentinel.authority();
    let local = fixture.dir.join("frame.png");
    let sources = [
        format!("http://{host}/frame.png"),
        format!("https://{host}/frame.png"),
        format!("file://{}", local.display()),
        "data:image/png;base64,iVBORw0KGgo=.png".to_owned(),
        r"\\server\share\frame.png".to_owned(),
        "//server/share/a.png".to_owned(),
        "//127.0.0.1/share/a.png".to_owned(),
        "//?/UNC/localhost/share/a.png".to_owned(),
        "//./NUL.png".to_owned(),
        r"/\server\share\a.png".to_owned(),
        r"\server\share\a.png".to_owned(),
        "relative.png".to_owned(),
        "".to_owned(),
    ];
    for source in sources {
        let (code, response) = segment(fixture.payload(json!(source)));
        assert_eq!(code, Some(2), "{source}: {response}");
        assert_eq!(response["ok"], false, "{source}: {response}");
        assert_eq!(
            response["error"]["code"], "invalid_argument",
            "{source}: {response}"
        );
        assert!(!fixture.output.exists(), "{source}");
    }
    sentinel.assert_untouched();
}

#[test]
fn remote_and_relative_output_mask_paths_are_refused_with_exit_2() {
    let fixture = Fixture::new("outputs");
    let sentinel = Sentinel::new();
    let host = sentinel.authority();
    let local_src = fixture.dir.join("frame.png");
    std::fs::write(&local_src, b"\x89PNG\r\n\x1a\n").unwrap();
    for output in [
        format!("http://{host}/mask.png"),
        format!("https://{host}/mask.png"),
        format!("file://{}", fixture.dir.join("mask.png").display()),
        "data:image/png;base64,AAAA.png".to_owned(),
        r"\\server\share\mask.png".to_owned(),
        "//server/share/mask.png".to_owned(),
        "//127.0.0.1/share/mask.png".to_owned(),
        "//?/UNC/localhost/share/mask.png".to_owned(),
        "//./NUL.png".to_owned(),
        r"/\server\share\mask.png".to_owned(),
        r"\server\share\mask.png".to_owned(),
        "relative_mask.png".to_owned(),
    ] {
        let mut payload = fixture.payload(json!(local_src));
        payload["output_mask_path"] = json!(output);
        let (code, response) = segment(payload);
        assert_eq!(code, Some(2), "{output}: {response}");
        assert_eq!(
            response["error"]["code"], "invalid_argument",
            "{output}: {response}"
        );
    }
    assert!(!fixture.output.exists());
    sentinel.assert_untouched();
}

#[test]
fn separator_and_case_equivalent_same_paths_are_refused_with_exit_2() {
    for (src, out) in [
        (r"C:\tmp\a.png", "C:/tmp/a.png"),
        (r"C:\tmp\a.png", r"C:\tmp\A.PNG"),
        (r"C:\tmp\a.png", r"C:\tmp\.\a.png"),
        (r"C:\tmp\a.png", r"C:\tmp\sub\..\a.png"),
        ("/tmp/a.png", "/tmp/sub/../a.png"),
    ] {
        let (code, response) = segment(json!({
            "source_path": src,
            "output_mask_path": out,
            "model": "mock/segment"
        }));
        assert_eq!(code, Some(2), "{src} vs {out}: {response}");
        assert_eq!(
            response["error"]["code"], "invalid_argument",
            "{src} vs {out}: {response}"
        );
    }
}
