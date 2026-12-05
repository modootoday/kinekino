//! RED->GREEN adapter contract tests for PR 2-3 `kinekino_app::StudioBridge`
//! (`frame`, `snapshot`, `clip_projects`, `highlights`/`cards` proposals, `card_projects`, `job_batches`).
use kinekino_app::{StudioBridge, StudioRoots};
use kinekino_core::studio::{
    ClipCropRect, EditCardsProposalRequest, EditHighlightsRequest, ExportCardsJobRequest,
    ExportSnapshotRequest, RenderShortRequest, SaveCardProjectRequest, SaveClipProjectRequest,
    StudioPort,
};
use serde_json::json;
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
            "kk-studio-prod-bridge-{tag}-{}-{}",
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

pub(super) fn make_4x4_rgba_png() -> Vec<u8> {
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&4u32.to_be_bytes());
    ihdr.extend_from_slice(&4u32.to_be_bytes());
    ihdr.push(8);
    ihdr.push(6);
    ihdr.extend_from_slice(&[0, 0, 0]);
    let mut raw = Vec::with_capacity(68);
    for y in 0..4u8 {
        raw.push(0);
        for x in 0..4u8 {
            raw.extend_from_slice(&[x * 50, y * 50, 90, 255]);
        }
    }
    let (mut s1, mut s2) = (1u32, 0u32);
    for &b in &raw {
        s1 = (s1 + u32::from(b)) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    let mut zlib = vec![0x78, 0x01, 0x01];
    let len = raw.len() as u16;
    zlib.extend_from_slice(&len.to_le_bytes());
    zlib.extend_from_slice(&(!len).to_le_bytes());
    zlib.extend_from_slice(&raw);
    zlib.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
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

#[test]
fn studio_bridge_wires_snapshot_clip_highlights_cards_and_honest_unsupported() {
    let clip_root = TempDir::new("clip");
    let card_root = TempDir::new("card");
    let prop_root = TempDir::new("prop");
    let work_dir = TempDir::new("work");

    let host_args = vec![
        "--clip-project-root".into(),
        clip_root.path().to_string_lossy().into_owned(),
        "--card-project-root".into(),
        card_root.path().to_string_lossy().into_owned(),
        "--proposal-root".into(),
        prop_root.path().to_string_lossy().into_owned(),
    ];

    let caps_json = kinekino_host::execute_with_args(
        &host_args,
        json!({ "context": { "request_id": "caps", "api_version": "1" }, "command": "capabilities", "payload": {} }),
    );
    let preset = caps_json["data"]["clip_presets"]["presets"][0]["preset"].clone();
    let sha = "a".repeat(64);
    assert_eq!(
        kinekino_host::execute_with_args(
            &host_args,
            json!({
                "context": { "request_id": "mk-clip", "api_version": "1" },
                "command": "clip_projects.create",
                "payload": {
                    "document": {
                        "schema_version": "1",
                        "document_id": "clip-b1",
                        "revision": "1",
                        "sources": [{
                            "media_id": "m1",
                            "sha256": sha,
                            "duration_us": "60000000",
                            "width": 1920,
                            "height": 1080,
                            "clock": { "origin_pts": "0", "time_base_numerator": 1, "time_base_denominator": 1000, "observation_sha256": sha },
                            "tracks": [{ "stream_index": 0, "kind": "video", "codec_id": "h264" }]
                        }],
                        "segments": [{
                            "segment_id": "seg-1",
                            "media_id": "m1",
                            "range": { "start_us": "1000000", "end_us": "11000000" },
                            "video_stream_index": 0,
                            "crop_keys": [{ "source_us": "1000000", "crop": { "left": 200000, "top": 0, "width": 600000, "height": 1000000 }, "fit": "fill" }],
                            "audio": { "kind": "disabled" },
                            "subtitles": null,
                            "subject_ref": null
                        }],
                        "preset": preset,
                        "cut_mode": "exact_reencode"
                    }
                }
            }),
        )["ok"],
        true
    );

    assert_eq!(
        kinekino_host::execute_with_args(
            &host_args,
            json!({
                "context": { "request_id": "mk-card", "api_version": "1" },
                "command": "card_projects.create",
                "payload": {
                    "document": {
                        "schema_version": "1",
                        "document_id": "card-b1",
                        "revision": "1",
                        "source": {
                            "source_id": "src-c1",
                            "source_revision": "1",
                            "source_sha256": sha,
                            "cues": [{ "cue_id": "c0", "text": "원본 대사", "start_us": "2000000", "end_us": "5000000" }]
                        },
                        "layout": {
                            "canvas": { "width": 1080, "height": 1350, "template_id": "t1", "template_version": "1", "template_sha256": sha },
                            "cards": [{ "card_id": "card-1", "role": "cover", "text_kind": "manual", "content": { "front": "초기 앞면", "back": "초기 뒷면", "source_refs": ["c0"] }, "frame": null, "alt_text_draft": "대체 텍스트" }],
                            "caption_draft": "초기 캡션"
                        }
                    }
                }
            }),
        )["ok"],
        true
    );

    let cue_sha = sha256_hex(b"prop");
    for (pid, task, raw) in [
        (
            "hi-b1",
            "highlights",
            json!({ "task": "highlights", "highlights": [{ "title": "추천 제목", "source_refs": ["c0"] }] }),
        ),
        (
            "ca-b1",
            "cards",
            json!({ "task": "cards", "cards": [{ "front": "카드 앞", "back": "카드 뒤", "source_refs": ["c0"] }] }),
        ),
    ] {
        assert_eq!(
            kinekino_host::execute_with_args(
                &host_args,
                json!({
                    "context": { "request_id": "mk-prop", "api_version": "1" },
                    "command": "proposals.create",
                    "payload": {
                        "proposal_id": pid,
                        "source": {
                            "source_id": "src-p1",
                            "source_revision": "1",
                            "source_sha256": cue_sha,
                            "cues": [{ "cue_id": "c0", "text": "원본 대사", "start_us": "2000000", "end_us": "6000000" }]
                        },
                        "generated": { "task": task, "raw_text": raw.to_string() }
                    }
                }),
            )["ok"],
            true
        );
    }

    let bridge = StudioBridge::new(StudioRoots {
        clip_project_root: Some(clip_root.path().to_path_buf()),
        card_project_root: Some(card_root.path().to_path_buf()),
        proposal_root: Some(prop_root.path().to_path_buf()),
        ..Default::default()
    });

    let caps = bridge.capabilities();
    assert!(caps.snapshot_export);
    assert!(caps.clip_projects);
    assert!(caps.card_projects);
    assert!(!caps.highlight_recommend);
    assert!(!caps.job_batches);
    assert!(!caps.render_short_job);
    assert!(!caps.export_cards_job);

    // PNG inspect + snapshot crop export + collision.
    let src_png = work_dir.path().join("frame.png");
    let out_png = work_dir.path().join("crop.png");
    fs::write(&src_png, make_4x4_rgba_png()).unwrap();
    let png_info = bridge
        .inspect_png_source(src_png.to_str().unwrap())
        .unwrap();
    assert_eq!((png_info.width, png_info.height), (4, 4));
    let snap = bridge
        .export_snapshot(&ExportSnapshotRequest {
            source_path: png_info.path.clone(),
            expected_source_sha256: png_info.sha256.clone(),
            output_path: out_png.to_string_lossy().into_owned(),
            x: 1,
            y: 1,
            width: 2,
            height: 2,
        })
        .unwrap();
    assert!(!snap.metadata_preserved);
    assert_eq!(
        bridge
            .export_snapshot(&ExportSnapshotRequest {
                source_path: png_info.path,
                expected_source_sha256: png_info.sha256,
                output_path: out_png.to_string_lossy().into_owned(),
                x: 0,
                y: 0,
                width: 2,
                height: 2,
            })
            .unwrap_err()
            .code,
        "revision_conflict"
    );

    // Clip presets + clip project save CAS + render_short unsupported without job_endpoint.
    let presets = bridge.list_clip_presets().unwrap();
    assert!(
        presets
            .iter()
            .any(|p| p.preset_id == "clip.portrait-1080p30-aac")
    );
    let clip = bridge.inspect_clip_project("clip-b1", None).unwrap();
    assert_eq!(clip.publication_revision, 1);
    let clip2 = bridge
        .save_clip_project(&SaveClipProjectRequest {
            document_id: "clip-b1".into(),
            expected_publication_revision: 1,
            next_edit_revision: 2,
            start_us: 2_000_000,
            end_us: 12_000_000,
            crop: ClipCropRect::default(),
            preset_id: presets[0].preset_id.clone(),
        })
        .unwrap();
    assert_eq!(clip2.publication_revision, 2);
    assert_eq!(clip2.start_us, 2_000_000);
    assert_eq!(
        bridge
            .submit_render_short(&RenderShortRequest {
                document_id: "clip-b1".into(),
                publication_revision: 2,
                publication_sha256: clip2.publication_sha256,
                review_artifact_only: true,
                idempotency_key: "k1".into(),
            })
            .unwrap_err()
            .code,
        "unsupported"
    );

    // Highlights & Cards proposals.
    assert_eq!(bridge.list_highlight_proposals().unwrap().rows.len(), 1);
    let hi = bridge.inspect_highlight_proposal("hi-b1").unwrap();
    assert_eq!(hi.items[0].start_us, Some(2_000_000));
    let hi2 = bridge
        .edit_highlight_proposal(&EditHighlightsRequest {
            proposal_id: "hi-b1".into(),
            expected_revision: 1,
            highlights: vec![("수정된 하이라이트".into(), vec!["c0".into()])],
        })
        .unwrap();
    assert_eq!(hi2.draft_revision, 2);
    assert!(
        !bridge
            .accept_proposal("hi-b1", 1, 2)
            .unwrap()
            .automatic_application_enabled
    );

    assert_eq!(bridge.list_card_proposals().unwrap().rows.len(), 1);
    let mut ca = bridge.inspect_cards_proposal("ca-b1").unwrap();
    ca.items[0].front = "수정 앞면".into();
    let ca2 = bridge
        .edit_cards_proposal(&EditCardsProposalRequest {
            proposal_id: "ca-b1".into(),
            expected_revision: 1,
            cards: ca.items,
        })
        .unwrap();
    assert_eq!(ca2.draft_revision, 2);
    assert!(
        !bridge
            .accept_proposal("ca-b1", 1, 2)
            .unwrap()
            .automatic_application_enabled
    );

    // Card project CAS + export_cards unsupported without job_endpoint + batch unsupported.
    let mut card_proj = bridge.inspect_card_project("card-b1", None).unwrap();
    card_proj.cards[0].front = "저장 앞면".into();
    let card_proj2 = bridge
        .save_card_project(&SaveCardProjectRequest {
            document_id: "card-b1".into(),
            expected_publication_revision: 1,
            next_edit_revision: 2,
            cards: card_proj.cards,
            caption_draft: "새 캡션".into(),
        })
        .unwrap();
    assert_eq!(card_proj2.publication_revision, 2);
    assert_eq!(
        bridge
            .submit_export_cards(&ExportCardsJobRequest {
                document_id: "card-b1".into(),
                publication_revision: 2,
                publication_sha256: card_proj2.publication_sha256,
                frames: vec![],
                output_directory: work_dir
                    .path()
                    .join("bundle")
                    .to_string_lossy()
                    .into_owned(),
                review_artifact_only: true,
                idempotency_key: "k2".into(),
            })
            .unwrap_err()
            .code,
        "unsupported"
    );
    assert_eq!(
        bridge.inspect_job_batch("batch-1").unwrap_err().code,
        "unsupported"
    );
}
