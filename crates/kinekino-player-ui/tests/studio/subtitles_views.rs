//! PR 2-2 RED->GREEN tests for `skip` (SEG), `subtitles` (`Speech`, `Ocr`, `Correction`, `Convert`),
//! `VideoTexture` target switching, and `Session::sync_studio_inputs`.
use crate::fake_port::{FakeStudioPort, FakeStudioState};
use crate::support::FakeEngine;
use kinekino_core::playback::{FakeSurface, SkipRange, SkipRangeStore};
use kinekino_core::port::error::PortResult;
use kinekino_core::studio::{StudioWorkspace, SubtitleFormatKind, SubtitleTab};
use kinekino_player_ui::{
    Command, Controller, STUDIO_SUBTITLES_VIDEO_ID, STUDIO_VIDEO_ID, Session, VideoTexture,
    activate, active_video_id, meari_props, path_of,
};
use meari_native::application::Renderer;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};

#[derive(Default, Clone)]
struct MemSkipStore(Arc<Mutex<BTreeMap<String, SkipRange>>>);

impl SkipRangeStore for MemSkipStore {
    fn get(&self, key: &str) -> PortResult<Option<SkipRange>> {
        Ok(self.0.lock().unwrap().get(key).copied())
    }
    fn put(&mut self, key: &str, range: SkipRange) -> PortResult<()> {
        self.0.lock().unwrap().insert(key.to_owned(), range);
        Ok(())
    }
    fn clear(&mut self, key: &str) -> PortResult<bool> {
        Ok(self.0.lock().unwrap().remove(key).is_some())
    }
}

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

fn dom_input_value(
    doc: &meari_native::infrastructure::document::InteractiveDocument,
    sel: &str,
) -> String {
    let base = &*doc.renderer.document;
    base.get_node(base.query_selector(sel).unwrap().unwrap())
        .unwrap()
        .element_data()
        .unwrap()
        .text_input_data()
        .unwrap()
        .editor
        .raw_text()
        .to_owned()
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
fn seg_skip_persists_real_range_previews_seeks_clears_and_has_no_fake_op_ed() {
    let skip_store = MemSkipStore::default();
    let media_dir = std::env::temp_dir().join(format!("kk-seg-skip-{}", std::process::id()));
    std::fs::create_dir_all(&media_dir).unwrap();
    let media_file = media_dir.join("ep01.mkv");
    std::fs::write(&media_file, b"video").unwrap();

    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    let mut c = Controller::new(FakeEngine::default())
        .with_skip_store(Box::new(skip_store.clone()))
        .with_studio(Box::new(FakeStudioPort(state)));
    c.open(&media_file);
    c.view.duration = 240.0;
    c.view.position = 40.0;
    c.apply(Command::EnterStudio);

    let (mut session, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();

    let panel_text = dom_text_by_id(&doc, "#studioOverviewPanel");
    for fake in ["23:40", "00:32", "22:05", "94%"] {
        assert!(!panel_text.contains(fake), "must not contain fake {fake}");
    }

    // Invalid end <= start must reject without mutating store.
    c.apply(Command::StudioSkipSetRange {
        start_text: "1:00".into(),
        end_text: "0:30".into(),
    });
    assert!(skip_store.0.lock().unwrap().is_empty());
    assert!(c.view.studio.overview.skip_notice.contains("뒤"));

    // Valid range persists to SkipRangeStore.
    c.apply(Command::StudioSkipSetRange {
        start_text: "0:32".into(),
        end_text: "1:58".into(),
    });
    assert_eq!(skip_store.0.lock().unwrap().len(), 1);

    // Preview seeks to (start - 3.0).max(0.0) = 29.000.
    c.apply(Command::StudioSkipPreview);
    assert!(
        c.engine
            .commands
            .iter()
            .any(|cmd| cmd == "seek 29.000 absolute"),
        "expected seek 29.000 absolute, got {:?}",
        c.engine.commands
    );

    // Inside range -> SkipSegment seeks to end (118.000).
    c.view.position = 40.0;
    c.apply(Command::SkipSegment);
    assert!(
        c.engine
            .commands
            .iter()
            .any(|cmd| cmd == "seek 118.000 absolute")
    );

    // ClearSkip removes from SkipRangeStore.
    c.apply(Command::ClearSkip);
    assert!(skip_store.0.lock().unwrap().is_empty());

    // detect_segments surfaces Unsupported.
    activate(&mut doc, "studioOverviewDetect").unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    settle_all(&mut c);
    assert!(c.view.studio.overview.detect_notice.contains("미지원"));

    let _ = std::fs::remove_dir_all(&media_dir);
}

#[test]
fn subtitles_speech_and_ocr_tabs_wire_from_transcript_and_surface_unsupported() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.view.has_media = true;
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Subtitles));
    c.apply(Command::StudioSubTab(SubtitleTab::Speech));

    let (mut session, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();

    let speech_text = dom_text_by_id(&doc, "#studioSpeechPanel");
    assert!(
        !speech_text.contains("오늘 밤에는 별이 정말 많내."),
        "no fake ASR cue"
    );
    assert!(is_disabled(&doc, "#studioSpeechTranscribe"));
    for toolbar_btn in [
        "#studioSpeechSplit",
        "#studioSpeechMerge",
        "#studioSpeechAdd",
        "#studioSpeechDelete",
        "#studioSpeechUndo",
        "#studioSpeechRedo",
    ] {
        assert!(
            is_disabled(&doc, toolbar_btn),
            "{toolbar_btn} must be disabled"
        );
    }

    // CycleSubtitle works when media open.
    activate(&mut doc, "studioSpeechCycleSub").unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    assert!(c.engine.commands.iter().any(|cmd| cmd == "cycle sid"));

    // Run from_transcript.
    c.apply(Command::StudioSpeechInputChanged("/tmp/tr.json".into()));
    c.apply(Command::StudioSpeechOutputChanged("/tmp/tr-out.srt".into()));
    c.apply(Command::StudioSpeechRun);
    settle_all(&mut c);
    assert_eq!(state.lock().unwrap().from_transcript_calls.len(), 1);

    // Switch to Ocr tab: 0 fake rows/scores, OCR start disabled, pixel-removal disclaimer present.
    c.apply(Command::StudioSubTab(SubtitleTab::Ocr));
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let ocr_text = dom_text_by_id(&doc, "#studioOcrPanel");
    for fake in ["96%", "88%", "71%", "호수 마을"] {
        assert!(!ocr_text.contains(fake), "must not contain fake {fake}");
    }
    assert!(
        ocr_text.contains("픽셀") && ocr_text.contains("제거"),
        "missing pixel-removal disclaimer: {ocr_text}"
    );
    assert!(is_disabled(&doc, "#studioOcrStart"));
}

#[test]
fn subtitles_correction_preserves_unreviewed_handles_cas_conflict_and_exports() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Subtitles));
    c.apply(Command::StudioSubTab(SubtitleTab::Correction));
    settle_all(&mut c);

    let (_, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();

    let corr_text = dom_text_by_id(&doc, "#studioCorrPanel");
    assert!(corr_text.contains("Unreviewed"));
    assert!(!corr_text.contains("맞춤법"));
    assert!(!corr_text.contains("띄어쓰기"));

    // Edit cue draft & trigger CAS revision_conflict -> draft text must NOT be lost!
    state.lock().unwrap().fail_edit_conflict = true;
    c.apply(Command::StudioCorrDraftChanged("사용자 편집 초안".into()));
    c.apply(Command::StudioCorrSaveDraft);
    settle_all(&mut c);
    assert!(
        c.view
            .studio
            .subtitles
            .correction
            .notice
            .contains("revision_conflict")
    );
    assert_eq!(
        c.view.studio.subtitles.correction.draft_input,
        "사용자 편집 초안"
    );

    // Clear conflict -> save succeeds (revision 1 -> 2), still Unreviewed.
    state.lock().unwrap().fail_edit_conflict = false;
    c.apply(Command::StudioCorrSaveDraft);
    settle_all(&mut c);
    assert_eq!(
        c.view
            .studio
            .subtitles
            .correction
            .detail
            .as_ref()
            .unwrap()
            .draft_revision,
        2
    );
    assert!(
        c.view
            .studio
            .subtitles
            .correction
            .detail
            .as_ref()
            .unwrap()
            .acceptance
            .is_none()
    );

    // Explicit accept -> AcceptanceReceipt with automatic_application_enabled: false.
    c.apply(Command::StudioCorrAccept);
    settle_all(&mut c);
    let acc = c
        .view
        .studio
        .subtitles
        .correction
        .detail
        .as_ref()
        .unwrap()
        .acceptance
        .as_ref()
        .unwrap();
    assert!(!acc.automatic_application_enabled);

    // Collision check blocks export; non-existing path exports cleanly.
    let existing = std::env::temp_dir().join(format!("kk-corr-exist-{}.srt", std::process::id()));
    std::fs::write(&existing, b"1\n").unwrap();
    c.apply(Command::StudioCorrExportPathChanged(
        existing.to_string_lossy().into_owned(),
    ));
    assert!(c.view.studio.subtitles.correction.export_collision);
    c.apply(Command::StudioCorrExportRun);
    assert_eq!(state.lock().unwrap().export_subtitles_calls.len(), 0);

    std::fs::remove_file(&existing).unwrap();
    c.apply(Command::StudioCorrExportPathChanged(
        existing.to_string_lossy().into_owned(),
    ));
    c.apply(Command::StudioCorrExportRun);
    settle_all(&mut c);
    assert_eq!(state.lock().unwrap().export_subtitles_calls.len(), 1);
}

#[test]
fn subtitles_convert_dry_preview_resets_allow_loss_blocks_collision_and_switches_video_target() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.view.has_media = true;
    c.apply(Command::EnterStudio);
    assert_eq!(active_video_id(&c.view), Some(STUDIO_VIDEO_ID));

    let (_, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();

    let mut tex = VideoTexture::default();
    let mut surface = FakeSurface::default();
    assert!(
        tex.upload_at(&mut doc, &mut surface, STUDIO_VIDEO_ID)
            .unwrap()
    );

    // Switch to Subtitles -> active_video_id switches to #studioSubtitlesVideo and upload_at uploads even when frame_ready is false!
    c.apply(Command::StudioNav(StudioWorkspace::Subtitles));
    c.apply(Command::StudioSubTab(SubtitleTab::Convert));
    assert_eq!(active_video_id(&c.view), Some(STUDIO_SUBTITLES_VIDEO_ID));
    doc.update_module_props(meari_props(&c.view)).unwrap();
    doc.renderer.rasterize(&vp).unwrap();
    use kinekino_core::playback::VideoSurface;
    assert!(!surface.frame_ready().unwrap());
    assert!(
        tex.upload_at(&mut doc, &mut surface, STUDIO_SUBTITLES_VIDEO_ID)
            .unwrap(),
        "VideoTexture must upload on target switch even when paused"
    );

    // Dry preview + allow_loss reset on option change + collision block.
    c.apply(Command::StudioConvInputChanged("/tmp/in.ass".into()));
    c.apply(Command::StudioConvPreview);
    settle_all(&mut c);
    assert!(c.view.studio.subtitles.convert.preview.is_some());

    c.apply(Command::StudioConvToggleAllowLoss);
    assert!(c.view.studio.subtitles.convert.allow_loss);
    c.apply(Command::StudioConvOutputFormat(SubtitleFormatKind::Vtt));
    assert!(
        !c.view.studio.subtitles.convert.allow_loss,
        "changing output format must reset allow_loss to false"
    );

    let existing = std::env::temp_dir().join(format!("kk-conv-exist-{}.vtt", std::process::id()));
    std::fs::write(&existing, b"WEBVTT\n").unwrap();
    c.apply(Command::StudioConvOutputChanged(
        existing.to_string_lossy().into_owned(),
    ));
    assert!(c.view.studio.subtitles.convert.collision);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert!(is_disabled(&doc, "#studioConvRun"));
    let _ = std::fs::remove_file(&existing);
}

#[test]
fn session_sync_studio_inputs_updates_dom_without_clobbering_user_typing() {
    let mut c = Controller::new(FakeEngine::default());
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Subtitles));
    c.apply(Command::StudioSubTab(SubtitleTab::Convert));

    let (mut session, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();

    // External file pick updates DOM <input> cleanly.
    let picked = std::env::temp_dir().join("kk-picked-conv-in.srt");
    assert!(c.studio_file_picked(
        kinekino_player_ui::StudioFilePick::ConvertInput,
        Some(&picked),
    ));
    session.sync_studio_inputs(&mut doc, &c.view);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert_eq!(
        dom_input_value(&doc, "#studioConvInputPath"),
        picked.to_string_lossy()
    );

    // User typing updates controller & DOM without clobbering.
    let typed = std::env::temp_dir()
        .join("kk-typed-conv-in.srt")
        .to_string_lossy()
        .into_owned();
    let input_path = path_of(&doc, "studioConvInputPath").unwrap();
    doc.set_input_value(&input_path, &typed).unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    assert_eq!(c.view.studio.subtitles.convert.input_path, typed);
    session.sync_studio_inputs(&mut doc, &c.view);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert_eq!(dom_input_value(&doc, "#studioConvInputPath"), typed);
}

#[test]
fn subtitles_convert_enables_ass_input_when_capability_admitted() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Subtitles));
    c.apply(Command::StudioSubTab(SubtitleTab::Convert));

    let (_, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert!(
        !is_disabled(&doc, "#studioConvInAss"),
        "#studioConvInAss must be enabled when FakeStudioState default advertises ASS input"
    );

    c.apply(Command::StudioConvInputFormat(SubtitleFormatKind::Ass));
    assert_eq!(
        c.view.studio.subtitles.convert.input_format,
        SubtitleFormatKind::Ass
    );
}
