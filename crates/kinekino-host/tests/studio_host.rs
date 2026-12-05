//! RED->GREEN contract tests for `kinekino_host::execute_with_args` against temp roots.
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);
impl TempDir {
    fn new(tag: &str) -> Self {
        let p = std::env::temp_dir().join(format!(
            "kk-studio-host-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[4 * i..4 * i + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }
    h.iter().map(|v| format!("{v:08x}")).collect()
}

fn req(command: &str, payload: Value) -> Value {
    json!({
        "context": { "request_id": "studio-host-test", "api_version": "1" },
        "command": command,
        "payload": payload
    })
}

fn setup_model_root(root: &Path) -> (String, String, String, u64) {
    let model_id = "whisper-tiny-test";
    let rev = "a".repeat(40);
    let weights = b"mock-gguf-weights-payload";
    let file_sha = sha256_hex(weights);
    let file_dir = root.join("artifacts").join(model_id).join(&rev);
    fs::create_dir_all(&file_dir).unwrap();
    fs::write(file_dir.join("model.gguf"), weights).unwrap();

    let catalog = json!({
        "schema_version": "model-catalog/1",
        "models": [{
            "schema_version": "model-manifest/1",
            "model_id": model_id,
            "task": "asr",
            "repo_id": "kinekino-test/whisper-tiny",
            "revision": rev,
            "files": [{
                "path": "model.gguf",
                "bytes": weights.len().to_string(),
                "sha256": file_sha
            }],
            "format": "gguf",
            "quantization": "Q8_0",
            "source_model": null,
            "conversion": null,
            "tokenizer_files": [],
            "config_files": [],
            "license": {
                "identifier": "MIT",
                "reference": "https://example.test/licenses/mit"
            },
            "supported_languages": ["ko", "en"],
            "runtime": "whisper.cpp",
            "min_runtime_version": "1.0.0",
            "declared_measured_memory": null,
            "evaluation_id": null
        }]
    });
    let catalog_bytes = serde_json::to_vec(&catalog).unwrap();
    let catalog_sha = sha256_hex(&catalog_bytes);
    fs::write(root.join("catalog.json"), catalog_bytes).unwrap();
    (model_id.into(), rev, catalog_sha, weights.len() as u64)
}

fn setup_job_root(root: &Path) -> String {
    let source_bytes = b"1\n00:00:00,000 --> 00:00:01,000\nhello\n";
    let source_sha = sha256_hex(source_bytes);
    let source_dir = root.join("job-sources");
    fs::create_dir_all(&source_dir).unwrap();
    fs::write(source_dir.join(format!("{source_sha}.utf8")), source_bytes).unwrap();

    let job_id = format!("job-{}", "b".repeat(32));
    let input_json = format!(
        "{{\"operation\":\"subtitles.convert\",\"parameters\":{{\"target_format\":\"vtt\"}},\"source\":{{\"sha256\":\"{source_sha}\",\"bytes\":\"{}\"}},\"execution_timeout_ms\":\"10000\"}}",
        source_bytes.len()
    );
    let input_sha = sha256_hex(input_json.as_bytes());
    let event_json = format!(
        "{{\"sequence\":\"1\",\"job\":{{\"schema_version\":\"1\",\"job_id\":\"{job_id}\",\"revision\":\"1\",\"attempt\":\"1\",\"input\":{input_json},\"input_sha256\":\"{input_sha}\",\"submission\":null,\"state\":\"queued\",\"cancel_requested\":false,\"publication_started\":false,\"output\":null,\"failure\":null}}}}"
    );
    let event_bytes = event_json.as_bytes();
    let event_sha = sha256_hex(event_bytes);
    let event_dir = root.join("job-events").join(format!("e-1-{job_id}"));
    fs::create_dir_all(&event_dir).unwrap();
    fs::write(event_dir.join(format!("{event_sha}.json")), event_bytes).unwrap();
    job_id
}

fn setup_project_root(root: &Path) -> String {
    let project_id = "proj-alpha";
    let media_path = root.join("alpha.mp4");
    fs::write(&media_path, b"video").unwrap();
    let args = vec!["--project-root".into(), root.to_string_lossy().into_owned()];
    let created = kinekino_host::execute_with_args(
        &args,
        req(
            "projects.create",
            json!({
                "project_id": project_id,
                "title": "Alpha Project",
                "content": {
                    "watching": {
                        "label": "Episode 1",
                        "source": {
                            "kind": "local_video",
                            "source_id": "src-a",
                            "path": media_path.to_string_lossy()
                        }
                    },
                    "proposals": []
                }
            }),
        ),
    );
    assert_eq!(created["ok"], true, "projects.create failed: {created}");
    project_id.into()
}

#[test]
fn execute_with_args_returns_unsupported_without_roots_and_reads_temp_fixtures() {
    for (cmd, payload) in [
        ("models.list", json!({})),
        ("jobs.list", json!({"cursor": null, "limit": 10})),
        (
            "projects.inspect",
            json!({"project_id": "proj-alpha", "revision": null}),
        ),
    ] {
        let resp = kinekino_host::execute_with_args(&[], req(cmd, payload));
        assert_eq!(resp["ok"], false, "{cmd} without roots must fail");
        assert_eq!(
            resp["error"]["code"], "unsupported",
            "{cmd} without roots must be unsupported: {resp}"
        );
    }

    let model_root = TempDir::new("models");
    let (model_id, revision, catalog_sha, bytes) = setup_model_root(model_root.path());
    let job_root = TempDir::new("jobs");
    let job_id = setup_job_root(job_root.path());
    let project_root = TempDir::new("projects");
    let project_id = setup_project_root(project_root.path());
    let export_dir = TempDir::new("export");

    let args = vec![
        "--model-root".into(),
        model_root.path().to_string_lossy().into_owned(),
        "--job-root".into(),
        job_root.path().to_string_lossy().into_owned(),
        "--project-root".into(),
        project_root.path().to_string_lossy().into_owned(),
    ];

    let list_models = kinekino_host::execute_with_args(&args, req("models.list", json!({})));
    assert_eq!(list_models["ok"], true, "{list_models}");
    assert_eq!(list_models["data"]["runtime_admitted"], false);
    assert_eq!(list_models["data"]["license_permission"], "not_verified");
    assert_eq!(
        list_models["data"]["data"]["models"][0]["model_id"],
        model_id
    );

    let verify = kinekino_host::execute_with_args(
        &args,
        req(
            "models.verify",
            json!({
                "model_id": model_id,
                "revision": revision,
                "catalog_sha256": catalog_sha,
                "maximum_bytes": bytes.to_string(),
            }),
        ),
    );
    assert_eq!(verify["ok"], true, "{verify}");
    assert_eq!(
        verify["data"]["data"]["integrity"],
        "matched_at_verification"
    );

    let list_jobs = kinekino_host::execute_with_args(
        &args,
        req("jobs.list", json!({"cursor": null, "limit": 20})),
    );
    assert_eq!(list_jobs["ok"], true, "{list_jobs}");
    assert_eq!(list_jobs["data"]["jobs"][0]["job_id"], job_id);

    let inspect_proj = kinekino_host::execute_with_args(
        &args,
        req(
            "projects.inspect",
            json!({"project_id": project_id, "revision": null}),
        ),
    );
    assert_eq!(inspect_proj["ok"], true, "{inspect_proj}");
    assert_eq!(inspect_proj["data"]["project"]["title"], "Alpha Project");

    let out_file = export_dir.path().join("alpha-export.json");
    let export_req = req(
        "projects.export",
        json!({
            "project_id": project_id,
            "revision": "1",
            "output_path": out_file.to_string_lossy(),
        }),
    );
    let exported = kinekino_host::execute_with_args(&args, export_req.clone());
    assert_eq!(exported["ok"], true, "{exported}");
    assert_eq!(exported["data"]["collision_policy"], "reject");
    assert_eq!(exported["data"]["overwrite"], false);
    assert!(out_file.is_file());

    let collision = kinekino_host::execute_with_args(&args, export_req);
    assert_eq!(
        collision["ok"], false,
        "second export to existing path must fail"
    );
    assert_eq!(collision["error"]["code"], "revision_conflict");
}
