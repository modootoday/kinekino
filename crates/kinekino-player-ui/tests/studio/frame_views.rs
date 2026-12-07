//! PR 2-3 RED->GREEN tests for `Snapshot` (`raw_frame`, `snapshot` pixel crop),
//! `frame-step`/`frame-back-step`, `STUDIO_SNAPSHOT_VIDEO_ID`, and mockup exclusions.
use crate::fake_port::{FakeStudioPort, FakeStudioState};
use crate::support::FakeEngine;
use kinekino_core::playback::FakeSurface;
use kinekino_core::studio::{SnapshotTab, StudioWorkspace};
use kinekino_player_ui::{
    Command, Controller, STUDIO_SNAPSHOT_VIDEO_ID, Session, StudioFrameCommand, VideoTexture,
    activate, active_video_id, meari_props,
};
use meari_native::application::Renderer;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

fn settle_all(c: &mut Controller<FakeEngine>) {
    for _ in 0..40 {
        c.poll();
        if !c.view.studio.busy {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn dom_text_by_id(
    doc: &meari_native::infrastructure::document::InteractiveDocument,
    sel: &str,
) -> String {
    let base = &*doc.renderer.document;
    base.get_node(base.query_selector(sel).unwrap().unwrap())
        .unwrap()
        .text_content()
}

fn is_disabled(
    doc: &meari_native::infrastructure::document::InteractiveDocument,
    sel: &str,
) -> bool {
    let base = &*doc.renderer.document;
    base.get_node(base.query_selector(sel).unwrap().unwrap())
        .unwrap()
        .attr(blitz_dom::local_name!("disabled"))
        .is_some()
}

#[test]
fn snapshot_raw_frame_and_crop_exclude_fake_mockup_values_and_switch_video_target() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    let media_dir = std::env::temp_dir().join(format!("kk-frame-ui-{}", std::process::id()));
    std::fs::create_dir_all(&media_dir).unwrap();
    let media_file = media_dir.join("ep01.mp4");
    std::fs::write(&media_file, b"video").unwrap();
    c.open(&media_file);
    c.view.position = 12.5;
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Snapshot));

    assert_eq!(active_video_id(&c.view), Some(STUDIO_SNAPSHOT_VIDEO_ID));

    let (mut session, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();

    let mut tex = VideoTexture::default();
    let mut surf = FakeSurface::default();
    surf.push([120, 40, 200, 255]);
    assert!(
        tex.upload_at(&mut doc, &mut surf, STUDIO_SNAPSHOT_VIDEO_ID)
            .unwrap()
    );
    assert_eq!(tex.last_target(), Some(STUDIO_SNAPSHOT_VIDEO_ID));

    let panel_text = dom_text_by_id(&doc, "#studioFramePanel");
    for fake in [
        "12:04.18",
        "17,386",
        "ep01_120418.png",
        "08:24.120",
        "별이 쏟아지는 밤",
        "Noto Sans KR Bold",
    ] {
        assert!(!panel_text.contains(fake), "must not contain fake {fake}");
    }
    assert!(is_disabled(&doc, "#studioFrameSubInclude"));
    assert!(is_disabled(&doc, "#studioSnapOverlayDisabled"));
    assert!(is_disabled(&doc, "#studioSnapJpgDisabled"));

    // Frame step commands dispatch to Engine.
    activate(&mut doc, "studioFrameStepFwd").unwrap();
    activate(&mut doc, "studioFrameStepBack").unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    assert!(c.engine.commands.iter().any(|cmd| cmd == "frame-step"));
    assert!(c.engine.commands.iter().any(|cmd| cmd == "frame-back-step"));

    // Capture frame -> receipt populates lock state -> send to crop prefills source + SHA256.
    let cap_out = media_dir.join("captured_01.png");
    let _ = std::fs::remove_file(&cap_out);
    c.apply(Command::StudioFrame(StudioFrameCommand::PtsChanged(
        "12500000".into(),
    )));
    c.apply(Command::StudioFrame(StudioFrameCommand::CaptureOutChanged(
        cap_out.to_string_lossy().into_owned(),
    )));
    c.apply(Command::StudioFrame(StudioFrameCommand::CaptureRun));
    settle_all(&mut c);
    assert!(c.view.studio.snapshot.raw.locked.is_some());

    c.apply(Command::StudioFrame(StudioFrameCommand::SendLockedToCrop));
    assert_eq!(c.view.studio.snapshot.tab, SnapshotTab::Crop);
    assert_eq!(active_video_id(&c.view), None);
    assert_eq!(
        c.view.studio.snapshot.crop.source_path,
        cap_out.to_string_lossy()
    );
    assert_eq!(c.view.studio.snapshot.crop.source_sha256, "f".repeat(64));

    // Snapshot export crop bounds & collision blocking.
    let snap_out = media_dir.join("cropped_01.png");
    let _ = std::fs::remove_file(&snap_out);
    c.apply(Command::StudioFrame(StudioFrameCommand::SnapOutChanged(
        snap_out.to_string_lossy().into_owned(),
    )));
    c.apply(Command::StudioFrame(StudioFrameCommand::CropXChanged(
        "100".into(),
    )));
    c.apply(Command::StudioFrame(StudioFrameCommand::CropYChanged(
        "100".into(),
    )));
    c.apply(Command::StudioFrame(StudioFrameCommand::CropWChanged(
        "640".into(),
    )));
    c.apply(Command::StudioFrame(StudioFrameCommand::CropHChanged(
        "360".into(),
    )));
    c.apply(Command::StudioFrame(StudioFrameCommand::ExportSnapRun));
    settle_all(&mut c);
    assert!(c.view.studio.snapshot.crop.receipt.is_some());
    assert_eq!(state.lock().unwrap().snapshot_calls.len(), 1);

    // Out-of-bounds crop blocks before calling port.
    c.apply(Command::StudioFrame(StudioFrameCommand::CropWChanged(
        "9999".into(),
    )));
    c.apply(Command::StudioFrame(StudioFrameCommand::ExportSnapRun));
    settle_all(&mut c);
    assert_eq!(state.lock().unwrap().snapshot_calls.len(), 1);
    assert_eq!(c.view.studio.snapshot.crop.notice_kind, "warning");

    // HDR Unsupported error surfaces cleanly.
    state.lock().unwrap().fail_capture_hdr = true;
    c.apply(Command::StudioFrame(StudioFrameCommand::Tab(
        SnapshotTab::RawFrame,
    )));
    c.apply(Command::StudioFrame(StudioFrameCommand::CaptureRun));
    settle_all(&mut c);
    assert_eq!(c.view.studio.snapshot.raw.notice_kind, "danger");
    assert!(c.view.studio.snapshot.raw.notice.contains("HDR"));

    let _ = std::fs::remove_dir_all(&media_dir);
}

fn set_doc_viewport(
    doc: &mut meari_native::infrastructure::document::InteractiveDocument,
    width: u32,
    height: u32,
) -> meari_native::domain::Viewport {
    let vp = meari_native::domain::Viewport {
        width,
        height,
        dark: true,
    };
    doc.viewport = vp.clone();
    let mut bvp = doc.renderer.document.get_viewport();
    bvp.window_size = (width, height);
    doc.renderer.document.set_viewport(bvp);
    vp
}

#[test]
fn snapshot_source_pick_resets_stale_sha_crop_inputs_avoid_overflow_and_buttons_gate_when_hidden() {
    use kinekino_player_ui::StudioFilePick;

    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Snapshot));
    c.apply(Command::StudioFrame(StudioFrameCommand::Tab(
        SnapshotTab::Crop,
    )));

    let dir = std::env::temp_dir().join(format!("kk-frame-r2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let good_png = dir.join("good.png");
    let bad_png = dir.join("bad.png");
    let out_png = dir.join("out.png");
    let _ = std::fs::remove_file(&out_png);

    // 1) Pick good.png -> SHA256 populated & #studioSnapExportRun enabled.
    c.apply(Command::StudioFrame(StudioFrameCommand::SnapOutChanged(
        out_png.to_string_lossy().into_owned(),
    )));
    assert!(c.studio_file_picked(StudioFilePick::SnapshotSourceIn, Some(&good_png)));
    settle_all(&mut c);
    assert_eq!(c.view.studio.snapshot.crop.source_sha256, "e".repeat(64));
    assert_eq!(c.view.studio.snapshot.crop.source_width, 1280);

    let (_, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert!(!is_disabled(&doc, "#studioSnapExportRun"));

    // 2) Pick bad.png when inspect_png_source fails -> stale SHA/dimensions/receipt MUST be cleared
    //    and #studioSnapExportRun MUST become disabled!
    state.lock().unwrap().fail_inspect_png = true;
    assert!(c.studio_file_picked(StudioFilePick::SnapshotSourceIn, Some(&bad_png)));
    settle_all(&mut c);
    assert!(
        c.view.studio.snapshot.crop.source_sha256.is_empty(),
        "stale source_sha256 must be cleared on SnapshotSourceIn failure"
    );
    assert_eq!(c.view.studio.snapshot.crop.source_width, 0);
    assert_eq!(c.view.studio.snapshot.crop.source_height, 0);
    assert_eq!(c.view.studio.snapshot.crop.source_bytes, 0);
    assert!(c.view.studio.snapshot.crop.receipt.is_none());
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert!(
        is_disabled(&doc, "#studioSnapExportRun"),
        "#studioSnapExportRun must be disabled after failed SnapshotSourceIn"
    );

    // 3) `#studioFrameCropPanel` `.kk-studio-num-input` must not overflow horizontally at 960x540 & 1280x720.
    for (w, h) in [(960, 540), (1280, 720)] {
        for insp in [false, true] {
            c.view.studio.inspector_open = insp;
            let (_, mut doc) = Session::mount(&c.view).unwrap();
            let vp = set_doc_viewport(&mut doc, w, h);
            doc.update_module_props(meari_props(&c.view)).unwrap();
            doc.renderer.rasterize(&vp).unwrap();

            let base = &*doc.renderer.document;
            let panel_id = base
                .query_selector("#studioFrameCropPanel")
                .unwrap()
                .unwrap();
            let panel_layout = *base.get_node(panel_id).unwrap().final_layout();
            assert!(
                panel_layout.scrollable_overflow_rect.right <= panel_layout.size.width + 1.0,
                "@{w}x{h} insp={insp}: #studioFrameCropPanel horizontal overflow: scroll_w={} > size_w={}",
                panel_layout.scrollable_overflow_rect.right,
                panel_layout.size.width
            );
            for input_sel in [
                "#studioSnapCropX",
                "#studioSnapCropY",
                "#studioSnapCropW",
                "#studioSnapCropH",
            ] {
                let input_id = base.query_selector(input_sel).unwrap().unwrap();
                let node = base.get_node(input_id).unwrap();
                let il = *node.final_layout();
                let row_layout = *base.get_node(node.parent.unwrap()).unwrap().final_layout();
                assert!(
                    row_layout.scrollable_overflow_rect.right <= row_layout.size.width + 1.0,
                    "@{w}x{h} insp={insp}: parent row of {input_sel} overflows horizontally: scroll_w={} > size_w={}",
                    row_layout.scrollable_overflow_rect.right,
                    row_layout.size.width
                );
                assert!(
                    il.size.width <= 88.0 + 1.0
                        && il.location.x + il.size.width <= row_layout.size.width + 1.0,
                    "@{w}x{h} insp={insp}: {input_sel} exceeds row width: il={:?} row_w={}",
                    il.size,
                    row_layout.size.width
                );
            }
        }
    }

    // 4) Hidden-tab disabled gating for Frame/Snap buttons.
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert!(is_disabled(&doc, "#studioFrameBrowseOut"));
    assert!(!is_disabled(&doc, "#studioSnapBrowseSrc"));
    assert!(!is_disabled(&doc, "#studioSnapInspectSrc"));
    assert!(!is_disabled(&doc, "#studioSnapBrowseOut"));

    c.apply(Command::StudioFrame(StudioFrameCommand::Tab(
        SnapshotTab::RawFrame,
    )));
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert!(!is_disabled(&doc, "#studioFrameBrowseOut"));
    assert!(is_disabled(&doc, "#studioSnapBrowseSrc"));
    assert!(is_disabled(&doc, "#studioSnapInspectSrc"));
    assert!(is_disabled(&doc, "#studioSnapBrowseOut"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn frame_inspector_reports_hdr_tonemap_capability_and_hdr_receipt_metadata() {
    use kinekino_core::studio::CapturedFrameReceipt;
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Snapshot));
    c.view.studio.inspector_open = true;

    let (_, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let insp_text = dom_text_by_id(&doc, "#studioFrameInspector");
    assert!(
        insp_text.contains("hdr: tone_map_to_sdr (Hable -> BT.709 SDR · overwrite: false)"),
        "{insp_text}"
    );

    c.view.studio.snapshot.raw.locked = Some(CapturedFrameReceipt {
        output_path: "/tmp/hdr.png".into(),
        requested_source_pts_us: 0,
        actual_source_pts_us: 0,
        width: 1920,
        height: 1080,
        output_bytes: 1024,
        output_sha256: Some("a".repeat(64)),
        color_space: Some("bt2020nc".into()),
        color_transfer: Some("smpte2084".into()),
        color_primaries: Some("bt2020".into()),
        hdr_detected: true,
        hdr_format: Some("pq_smpte2084".into()),
        tone_mapping_applied: true,
        tone_mapping_algorithm: Some("hable_bt709_sdr".into()),
        subtitle_mode: "separate_tracks_excluded_burn_in_preserved".into(),
        limitations: vec![],
    });
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let insp_hdr = dom_text_by_id(&doc, "#studioFrameInspector");
    assert!(
        insp_hdr.contains("bt2020nc / smpte2084 (HDR pq_smpte2084 -> hable_bt709_sdr)"),
        "{insp_hdr}"
    );

    c.view.studio.capabilities.frame_capture_hdr_tonemap = false;
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let insp_off = dom_text_by_id(&doc, "#studioFrameInspector");
    assert!(
        insp_off.contains("hdr: unsupported (SDR 전용 · overwrite: false)"),
        "{insp_off}"
    );
}
