//! PR 2-2 Studio host contract tests for subtitle conversion, range export,
//! transcript conversion, correction proposals, and unsupported endpoints.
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
            "kk-studio-sub-host-{tag}-{}-{}",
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
        "context": { "request_id": "studio-host-sub-test", "api_version": "1" },
        "command": command,
        "payload": payload
    })
}

#[test]
fn subtitles_convert_preview_loss_gate_and_no_overwrite() {
    let dir = TempDir::new("sub-convert");
    let ass_path = dir.path().join("sample.ass");
    let srt_path = dir.path().join("sample.srt");
    let ass_content = "[Script Info]\nTitle: Test\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize\nStyle: Default,Arial,20\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:03.00,Default,SpeakerA,0,0,0,,{\\an8}Hello\n";
    fs::write(&ass_path, ass_content).unwrap();

    let preview = kinekino_host::preview_subtitle_convert(
        &ass_path.to_string_lossy(),
        "ass",
        "srt",
        "omit",
        None,
    )
    .expect("preview_subtitle_convert must succeed");
    assert!(
        !srt_path.exists(),
        "dry-run preview must create 0 files on disk"
    );
    assert_eq!(preview.cue_count, 1);
    assert!(
        preview
            .losses
            .iter()
            .any(|l| l.code == "position_style_removed")
            && preview.losses.iter().any(|l| l.code == "markup_removed"),
        "expected real ASS->SRT losses, got: {:?}",
        preview.losses
    );
    assert!(preview.target_preview.contains("Hello"));

    let blocked = kinekino_host::execute_with_args(
        &[],
        req(
            "subtitles.convert",
            json!({
                "input_path": ass_path.to_string_lossy(),
                "output_path": srt_path.to_string_lossy(),
                "input_format": "ass",
                "output_format": "srt",
                "speaker_policy": "omit",
                "allow_loss": false,
            }),
        ),
    );
    assert_eq!(blocked["ok"], false, "{blocked}");
    assert_eq!(blocked["error"]["code"], "needs_input");
    assert!(
        !blocked["error"]["details"]["losses"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(!srt_path.exists());

    let ok = kinekino_host::execute_with_args(
        &[],
        req(
            "subtitles.convert",
            json!({
                "input_path": ass_path.to_string_lossy(),
                "output_path": srt_path.to_string_lossy(),
                "input_format": "ass",
                "output_format": "srt",
                "speaker_policy": "omit",
                "allow_loss": true,
            }),
        ),
    );
    assert_eq!(ok["ok"], true, "{ok}");
    assert_eq!(ok["data"]["overwrite"], false);
    assert!(srt_path.is_file());
    let written = fs::read_to_string(&srt_path).unwrap();

    let collision = kinekino_host::execute_with_args(
        &[],
        req(
            "subtitles.convert",
            json!({
                "input_path": ass_path.to_string_lossy(),
                "output_path": srt_path.to_string_lossy(),
                "input_format": "ass",
                "output_format": "srt",
                "speaker_policy": "omit",
                "allow_loss": true,
            }),
        ),
    );
    assert_eq!(collision["ok"], false, "{collision}");
    assert_eq!(collision["error"]["code"], "revision_conflict");
    assert_eq!(fs::read_to_string(&srt_path).unwrap(), written);
}

#[test]
fn subtitles_export_range_from_transcript_and_unsupported_commands() {
    let dir = TempDir::new("sub-range");
    let src = dir.path().join("in.srt");
    let ranged = dir.path().join("range.vtt");
    fs::write(
        &src,
        "1\n00:00:01,000 --> 00:00:02,500\nFirst\n\n2\n00:00:03,000 --> 00:00:05,000\nSecond\n",
    )
    .unwrap();

    let range_ok = kinekino_host::execute_with_args(
        &[],
        req(
            "subtitles.export_range",
            json!({
                "input_path": src.to_string_lossy(),
                "output_path": ranged.to_string_lossy(),
                "input_format": "srt",
                "output_format": "vtt",
                "range": { "in_us": "2800000", "out_us": "5000000" },
                "allow_loss": true,
                "speaker_policy": "omit"
            }),
        ),
    );
    assert_eq!(range_ok["ok"], true, "{range_ok}");
    assert_eq!(range_ok["data"]["cue_count"], 1);
    let vtt = fs::read_to_string(&ranged).unwrap();
    assert!(
        vtt.contains("00:00:00.200 --> 00:00:02.200"),
        "rebased cue: {vtt}"
    );

    let collapsed = kinekino_host::execute_with_args(
        &[],
        req(
            "subtitles.export_range",
            json!({
                "input_path": src.to_string_lossy(),
                "output_path": dir.path().join("bad.vtt").to_string_lossy(),
                "input_format": "srt",
                "output_format": "vtt",
                "range": { "in_us": "3000000", "out_us": "3000000" },
                "allow_loss": true,
            }),
        ),
    );
    assert_eq!(collapsed["ok"], false);
    assert_eq!(collapsed["error"]["code"], "invalid_argument");

    let transcript = dir.path().join("t.json");
    let out_srt = dir.path().join("from-t.srt");
    fs::write(
        &transcript,
        r#"{"chunks":[{"start":0.0,"end":0.6,"text":"Hello"},{"start":0.6,"end":1.2,"text":"world"}]}"#,
    )
    .unwrap();
    let tr_ok = kinekino_host::execute_with_args(
        &[],
        req(
            "subtitles.from_transcript",
            json!({
                "input_path": transcript.to_string_lossy(),
                "output_path": out_srt.to_string_lossy(),
                "output_format": "srt",
                "allow_loss": false
            }),
        ),
    );
    assert_eq!(tr_ok["ok"], true, "{tr_ok}");
    assert_eq!(tr_ok["data"]["overwrite"], false);
    assert!(out_srt.is_file());

    for cmd in [
        "subtitles.transcribe",
        "subtitles.diarize",
        "segments.detect",
    ] {
        let resp = kinekino_host::execute_with_args(&[], req(cmd, json!({})));
        assert_eq!(resp["ok"], false, "{cmd} must fail");
        assert_eq!(resp["error"]["code"], "unsupported", "{cmd}: {resp}");
    }
    let ocr = kinekino_host::execute_with_args(&[], req("subtitles.ocr", json!({})));
    assert_eq!(ocr["ok"], false);
    assert_eq!(ocr["error"]["code"], "invalid_argument", "{ocr}");
}

#[test]
fn proposals_correction_cas_accept_and_export_subtitles() {
    let no_root = kinekino_host::execute_with_args(
        &[],
        req("proposals.list", json!({ "task": "correction" })),
    );
    assert_eq!(no_root["ok"], false);
    assert_eq!(no_root["error"]["code"], "unsupported");

    let prop_root = TempDir::new("proposals");
    let export_dir = TempDir::new("prop-export");
    let args = vec![
        "--proposal-root".into(),
        prop_root.path().to_string_lossy().into_owned(),
    ];
    let source_text = "원문 테스트";
    let source_sha = sha256_hex(source_text.as_bytes());
    let created = kinekino_host::execute_with_args(
        &args,
        req(
            "proposals.create",
            json!({
                "proposal_id": "corr-01",
                "source": {
                    "source_id": "src-01",
                    "source_revision": "1",
                    "source_sha256": source_sha,
                    "cues": [
                        { "cue_id": "cue-0", "text": source_text, "start_us": "1000000", "end_us": "3000000" }
                    ]
                },
                "generated": {
                    "task": "correction",
                    "raw_text": serde_json::json!({
                        "task": "correction",
                        "edits": [{ "cue_id": "cue-0", "text": "교정 제안" }]
                    }).to_string()
                }
            }),
        ),
    );
    assert_eq!(created["ok"], true, "{created}");

    let list = kinekino_host::execute_with_args(
        &args,
        req("proposals.list", json!({ "task": "correction" })),
    );
    assert_eq!(list["ok"], true, "{list}");
    assert_eq!(list["data"]["rows"][0]["proposal_id"], "corr-01");

    let inspected = kinekino_host::execute_with_args(
        &args,
        req("proposals.inspect", json!({ "proposal_id": "corr-01" })),
    );
    assert_eq!(inspected["ok"], true, "{inspected}");
    assert!(
        inspected["data"]["acceptance"].is_null(),
        "Unreviewed must have null acceptance"
    );

    let stale = kinekino_host::execute_with_args(
        &args,
        json!({
            "context": { "request_id": "stale", "api_version": "1", "expected_revision": "99" },
            "command": "subtitles.edit_cues",
            "payload": { "proposal_id": "corr-01", "edits": [{ "cue_id": "cue-0", "text": "충돌" }] }
        }),
    );
    assert_eq!(stale["ok"], false);
    assert_eq!(stale["error"]["code"], "revision_conflict");

    let edited = kinekino_host::execute_with_args(
        &args,
        json!({
            "context": { "request_id": "edit-1", "api_version": "1", "expected_revision": "1" },
            "command": "subtitles.edit_cues",
            "payload": { "proposal_id": "corr-01", "edits": [{ "cue_id": "cue-0", "text": "직접 교정" }] }
        }),
    );
    assert_eq!(edited["ok"], true, "{edited}");
    assert_eq!(edited["data"]["draft_revision"], "2");

    let accepted = kinekino_host::execute_with_args(
        &args,
        json!({
            "context": { "request_id": "acc-1", "api_version": "1", "expected_revision": "2" },
            "command": "proposals.accept",
            "payload": { "proposal_id": "corr-01", "target_source_revision": "1" }
        }),
    );
    assert_eq!(accepted["ok"], true, "{accepted}");
    assert_eq!(accepted["data"]["automatic_application_enabled"], false);

    let target_resp = kinekino_host::execute_with_args(
        &args,
        req(
            "proposals.inspect_output_review_target",
            json!({ "proposal_id": "corr-01" }),
        ),
    );
    assert_eq!(target_resp["ok"], true, "{target_resp}");
    let out_srt = export_dir.path().join("accepted.srt");
    let exported = kinekino_host::execute_with_args(
        &args,
        req(
            "proposals.export_subtitles",
            json!({
                "target": target_resp["data"]["target"],
                "output_path": out_srt.to_string_lossy(),
                "output_format": "srt",
                "allow_loss": false
            }),
        ),
    );
    assert_eq!(exported["ok"], true, "{exported}");
    assert_eq!(exported["data"]["overwrite"], false);
    assert!(fs::read_to_string(&out_srt).unwrap().contains("직접 교정"));

    let collision = kinekino_host::execute_with_args(
        &args,
        req(
            "proposals.export_subtitles",
            json!({
                "target": target_resp["data"]["target"],
                "output_path": out_srt.to_string_lossy(),
                "output_format": "srt",
                "allow_loss": false
            }),
        ),
    );
    assert_eq!(collision["ok"], false);
    assert_eq!(collision["error"]["code"], "revision_conflict");
}
