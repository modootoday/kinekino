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
