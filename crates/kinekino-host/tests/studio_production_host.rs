//! RED->GREEN contract tests for PR 2-3 `kinekino_host` Studio mounting
//! (`--clip-project-root`, `--card-project-root`, `--proposal-root` highlights/cards,
//! `production.export_snapshot`, `production.capture_frame`, and `inspect_png_source`).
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
            "kk-studio-prod-host-{tag}-{}-{}",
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

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

fn png_chunk(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(payload);
    let mut crc_input = Vec::with_capacity(4 + payload.len());
    crc_input.extend_from_slice(kind);
    crc_input.extend_from_slice(payload);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
    out
}

/// Minimal valid 4x4 RGBA PNG (uncompressed deflate stored block, valid CRC/Adler32).
fn make_4x4_rgba_png() -> Vec<u8> {
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&4u32.to_be_bytes());
    ihdr.extend_from_slice(&4u32.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // RGBA
    ihdr.push(0);
    ihdr.push(0);
    ihdr.push(0);

    // 4 rows * (1 filter byte + 16 RGBA bytes) = 68 bytes
    let mut raw = Vec::with_capacity(68);
    for y in 0..4u8 {
        raw.push(0);
        for x in 0..4u8 {
            raw.extend_from_slice(&[x * 60, y * 60, 128, 255]);
        }
    }
    // Adler32
    let mut s1 = 1u32;
    let mut s2 = 0u32;
    for &b in &raw {
        s1 = (s1 + u32::from(b)) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    let adler = (s2 << 16) | s1;

    let mut zlib = Vec::new();
    zlib.push(0x78);
    zlib.push(0x01);
    zlib.push(0x01); // final stored block
    let len = raw.len() as u16;
    zlib.extend_from_slice(&len.to_le_bytes());
    zlib.extend_from_slice(&(!len).to_le_bytes());
    zlib.extend_from_slice(&raw);
    zlib.extend_from_slice(&adler.to_be_bytes());

    let mut png = Vec::new();
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    png.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    png.extend_from_slice(&png_chunk(b"IDAT", &zlib));
    png.extend_from_slice(&png_chunk(b"IEND", &[]));
    png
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

fn req(command: &str, expected_revision: Option<&str>, payload: Value) -> Value {
    json!({
        "context": {
            "request_id": "studio-prod-host-test",
            "api_version": "1",
            "expected_revision": expected_revision,
        },
        "command": command,
        "payload": payload
    })
}

fn sample_clip_doc(doc_id: &str, rev: &str, preset_pin: &Value) -> Value {
    let sha = "a".repeat(64);
    json!({
        "schema_version": "1",
        "document_id": doc_id,
        "revision": rev,
        "sources": [{
            "media_id": "media-1",
            "sha256": sha,
            "duration_us": "30000000",
            "width": 1920,
            "height": 1080,
            "clock": {
                "origin_pts": "0",
                "time_base_numerator": 1,
                "time_base_denominator": 1000,
                "observation_sha256": sha
            },
            "tracks": [
                { "stream_index": 0, "kind": "video", "codec_id": "h264" },
                { "stream_index": 1, "kind": "audio", "codec_id": "aac" }
            ]
        }],
        "segments": [{
            "segment_id": "seg-1",
            "media_id": "media-1",
            "range": { "start_us": "1000000", "end_us": "11000000" },
            "video_stream_index": 0,
            "crop_keys": [{
                "source_us": "1000000",
                "crop": { "left": 200000, "top": 0, "width": 600000, "height": 1000000 },
                "fit": "fill"
            }],
            "audio": { "kind": "selected", "stream_index": 1, "volume_percent": 100, "muted": false },
            "subtitles": null,
            "subject_ref": null
        }],
        "preset": preset_pin,
        "cut_mode": "exact_reencode"
    })
}

fn sample_card_doc(doc_id: &str, rev: &str, text_kind: &str, front: &str, back: &str) -> Value {
    let sha = "b".repeat(64);
    json!({
        "schema_version": "1",
        "document_id": doc_id,
        "revision": rev,
        "source": {
            "source_id": "src-card-1",
            "source_revision": "1",
            "source_sha256": sha,
            "cues": [
                { "cue_id": "c0", "text": "첫 번째 대사", "start_us": "1000000", "end_us": "3000000" }
            ]
        },
        "layout": {
            "canvas": {
                "width": 1080,
                "height": 1350,
                "template_id": "tmpl-default",
                "template_version": "1",
                "template_sha256": sha
            },
            "cards": [{
                "card_id": "card-1",
                "role": "cover",
                "text_kind": text_kind,
                "content": {
                    "front": front,
                    "back": back,
                    "source_refs": ["c0"]
                },
                "frame": null,
                "alt_text_draft": "카드 대체 텍스트"
            }],
            "caption_draft": "캡션 초안"
        }
    })
}

#[test]
fn unconfigured_roots_reject_clip_card_batch_and_direct_render_with_unsupported() {
    for (cmd, payload) in [
        (
            "clip_projects.inspect",
            json!({ "document_id": "clip-1", "publication_revision": null }),
        ),
        (
            "card_projects.inspect",
            json!({ "document_id": "card-1", "publication_revision": null }),
        ),
        ("job_batches.inspect", json!({ "batch_id": "batch-1" })),
        ("clip_sources.inspect", json!({ "media_id": "media-1" })),
    ] {
        let resp = kinekino_host::execute_with_args(&[], req(cmd, None, payload));
        assert_eq!(resp["ok"], false, "{cmd} must fail without roots");
        assert_eq!(resp["error"]["code"], "unsupported", "{cmd}: {resp}");
    }
}

#[test]
fn capabilities_and_snapshot_export_enforce_hdr_capability_sha_pin_and_no_overwrite() {
    let caps = kinekino_host::execute_with_args(&[], req("capabilities", None, json!({})));
    assert_eq!(caps["ok"], true);
    let expected_hdr = if caps["data"]["frame_capture"]["dependency"]["hdr_tone_mapping"] == true {
        "tone_map_to_sdr"
    } else {
        "unsupported"
    };
    assert_eq!(caps["data"]["frame_capture"]["hdr"], expected_hdr);
    assert_eq!(caps["data"]["frame_capture"]["overwrite"], false);
    assert_eq!(caps["data"]["snapshot_export"]["available"], true);
    assert_eq!(caps["data"]["snapshot_export"]["overwrite"], false);
    assert_eq!(caps["data"]["snapshot_export"]["metadata_preserved"], false);
    assert_eq!(caps["data"]["clip_presets"]["definitions_available"], true);

    let bad_src = kinekino_host::execute_with_args(
        &[],
        req(
            "production.capture_frame",
            None,
            json!({
                "source_path": "relative/video.mp4",
                "source_pts_us": "0",
                "output_path": "relative/out.png"
            }),
        ),
    );
    assert_eq!(bad_src["ok"], false);
    assert!(
        matches!(
            bad_src["error"]["code"].as_str(),
            Some("invalid_argument" | "unsupported")
        ),
        "{bad_src}"
    );

    let dir = TempDir::new("snap");
    let src_png = dir.path().join("src.png");
    let png_bytes = make_4x4_rgba_png();
    fs::write(&src_png, &png_bytes).unwrap();
    let expected_sha = sha256_hex(&png_bytes);

    let inspected = kinekino_host::inspect_png_source(src_png.to_str().unwrap()).unwrap();
    assert_eq!(inspected.sha256, expected_sha);
    assert_eq!((inspected.width, inspected.height), (4, 4));
    assert_eq!(inspected.bytes, png_bytes.len() as u64);

    let out_png = dir.path().join("crop.png");
    let wrong_sha = kinekino_host::execute_with_args(
        &[],
        req(
            "production.export_snapshot",
            None,
            json!({
                "source_path": src_png.to_string_lossy(),
                "expected_source_sha256": "0".repeat(64),
                "output_path": out_png.to_string_lossy(),
                "crop": { "x": 1, "y": 1, "width": 2, "height": 2 }
            }),
        ),
    );
    assert_eq!(wrong_sha["error"]["code"], "revision_conflict");

    let oob_crop = kinekino_host::execute_with_args(
        &[],
        req(
            "production.export_snapshot",
            None,
            json!({
                "source_path": src_png.to_string_lossy(),
                "expected_source_sha256": expected_sha,
                "output_path": out_png.to_string_lossy(),
                "crop": { "x": 3, "y": 1, "width": 2, "height": 2 }
            }),
        ),
    );
    assert_eq!(oob_crop["error"]["code"], "invalid_argument");

    let ok_crop = kinekino_host::execute_with_args(
        &[],
        req(
            "production.export_snapshot",
            None,
            json!({
                "source_path": src_png.to_string_lossy(),
                "expected_source_sha256": expected_sha,
                "output_path": out_png.to_string_lossy(),
                "crop": { "x": 1, "y": 1, "width": 2, "height": 2 }
            }),
        ),
    );
    assert_eq!(ok_crop["ok"], true, "{ok_crop}");
    assert_eq!(ok_crop["data"]["metadata_preserved"], false);
    assert_eq!(ok_crop["data"]["source_width"], 4);
    assert_eq!(ok_crop["data"]["source_height"], 4);
    let saved_bytes = fs::read(&out_png).unwrap();

    let collision = kinekino_host::execute_with_args(
        &[],
        req(
            "production.export_snapshot",
            None,
            json!({
                "source_path": src_png.to_string_lossy(),
                "expected_source_sha256": expected_sha,
                "output_path": out_png.to_string_lossy(),
                "crop": { "x": 0, "y": 0, "width": 2, "height": 2 }
            }),
        ),
    );
    assert_eq!(collision["error"]["code"], "revision_conflict");
    assert_eq!(fs::read(&out_png).unwrap(), saved_bytes);
}

#[test]
fn clip_project_card_project_and_proposals_lifecycle_with_cas() {
    let clip_root = TempDir::new("clips");
    let card_root = TempDir::new("cards");
    let prop_root = TempDir::new("props");
    let args = vec![
        "--clip-project-root".into(),
        clip_root.path().to_string_lossy().into_owned(),
        "--card-project-root".into(),
        card_root.path().to_string_lossy().into_owned(),
        "--proposal-root".into(),
        prop_root.path().to_string_lossy().into_owned(),
    ];

    let caps = kinekino_host::execute_with_args(&args, req("capabilities", None, json!({})));
    assert_eq!(caps["data"]["clip_projects"]["backend_available"], true);
    assert_eq!(caps["data"]["card_projects"]["backend_available"], true);
    assert_eq!(caps["data"]["job_batches"]["backend_available"], false);
    let preset = caps["data"]["clip_presets"]["presets"][0]["preset"].clone();

    // Clip project create -> stale CAS -> valid save_revision -> inspect.
    let doc1 = sample_clip_doc("clip-1", "1", &preset);
    let c_clip = kinekino_host::execute_with_args(
        &args,
        req("clip_projects.create", None, json!({ "document": doc1 })),
    );
    assert_eq!(c_clip["ok"], true, "{c_clip}");
    assert_eq!(c_clip["data"]["latest_publication_revision"], "1");

    let doc2 = sample_clip_doc("clip-1", "2", &preset);
    let stale_clip = kinekino_host::execute_with_args(
        &args,
        req(
            "clip_projects.save_revision",
            Some("99"),
            json!({ "document": doc2 }),
        ),
    );
    assert_eq!(stale_clip["error"]["code"], "revision_conflict");

    let saved_clip = kinekino_host::execute_with_args(
        &args,
        req(
            "clip_projects.save_revision",
            Some("1"),
            json!({ "document": doc2 }),
        ),
    );
    assert_eq!(saved_clip["ok"], true, "{saved_clip}");
    assert_eq!(saved_clip["data"]["latest_publication_revision"], "2");

    // Card project Quotation validation + CAS.
    let bad_quote = sample_card_doc("card-1", "1", "quotation", "제목", "원문과 다름");
    let bad_card = kinekino_host::execute_with_args(
        &args,
        req(
            "card_projects.create",
            None,
            json!({ "document": bad_quote }),
        ),
    );
    assert_eq!(bad_card["error"]["code"], "invalid_argument");

    let good_quote = sample_card_doc("card-1", "1", "quotation", "제목", "첫 번째 대사");
    let c_card = kinekino_host::execute_with_args(
        &args,
        req(
            "card_projects.create",
            None,
            json!({ "document": good_quote }),
        ),
    );
    assert_eq!(c_card["ok"], true, "{c_card}");
    let good_quote_2 = sample_card_doc("card-1", "2", "quotation", "제목 수정", "첫 번째 대사");
    let saved_card = kinekino_host::execute_with_args(
        &args,
        req(
            "card_projects.save_revision",
            Some("1"),
            json!({ "document": good_quote_2 }),
        ),
    );
    assert_eq!(saved_card["ok"], true, "{saved_card}");
    assert_eq!(saved_card["data"]["latest_publication_revision"], "2");

    // Proposals: highlights + cards tasks.
    let cue_sha = sha256_hex(b"cue-src");
    let seed_hi = kinekino_host::execute_with_args(
        &args,
        req(
            "proposals.create",
            None,
            json!({
                "proposal_id": "hi-1",
                "source": {
                    "source_id": "src-1",
                    "source_revision": "1",
                    "source_sha256": cue_sha,
                    "cues": [{ "cue_id": "c0", "text": "대사", "start_us": "1000000", "end_us": "5000000" }]
                },
                "generated": {
                    "task": "highlights",
                    "raw_text": json!({ "task": "highlights", "highlights": [{ "title": "하이라이트 1", "source_refs": ["c0"] }] }).to_string()
                }
            }),
        ),
    );
    assert_eq!(seed_hi["ok"], true, "{seed_hi}");

    let seed_ca = kinekino_host::execute_with_args(
        &args,
        req(
            "proposals.create",
            None,
            json!({
                "proposal_id": "ca-1",
                "source": {
                    "source_id": "src-1",
                    "source_revision": "1",
                    "source_sha256": cue_sha,
                    "cues": [{ "cue_id": "c0", "text": "대사", "start_us": "1000000", "end_us": "5000000" }]
                },
                "generated": {
                    "task": "cards",
                    "raw_text": json!({ "task": "cards", "cards": [{ "front": "앞면", "back": "뒷면", "source_refs": ["c0"] }] }).to_string()
                }
            }),
        ),
    );
    assert_eq!(seed_ca["ok"], true, "{seed_ca}");

    let hi_list = kinekino_host::execute_with_args(
        &args,
        req(
            "proposals.list",
            None,
            json!({ "task": "highlights", "limit": 10 }),
        ),
    );
    assert_eq!(hi_list["data"]["rows"].as_array().unwrap().len(), 1);
    assert_eq!(hi_list["data"]["rows"][0]["proposal_id"], "hi-1");

    let ca_list = kinekino_host::execute_with_args(
        &args,
        req(
            "proposals.list",
            None,
            json!({ "task": "cards", "limit": 10 }),
        ),
    );
    assert_eq!(ca_list["data"]["rows"].as_array().unwrap().len(), 1);
    assert_eq!(ca_list["data"]["rows"][0]["proposal_id"], "ca-1");

    let acc_hi = kinekino_host::execute_with_args(
        &args,
        req(
            "proposals.accept",
            Some("1"),
            json!({ "proposal_id": "hi-1", "target_source_revision": "1" }),
        ),
    );
    assert_eq!(acc_hi["ok"], true, "{acc_hi}");
    assert_eq!(acc_hi["data"]["automatic_application_enabled"], false);
}
