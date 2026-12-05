//! FakeStudioPort behavior tests for Studio `overview`, `queue`, `models`, `export` + worker generation race.
use crate::fake_port::{FakeStudioPort, FakeStudioState};
use crate::support::FakeEngine;
use kinekino_core::studio::StudioWorkspace;
use kinekino_player_ui::{Command, Controller, Session, activate, meari_props};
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

#[test]
fn overview_uses_real_skip_range_and_surfaces_unsupported_detect() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    let mut c = Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state)));
    c.view.has_media = true;
    c.view.duration = 120.0;
    c.view.position = 10.0;
    c.apply(Command::MarkSkipStart);
    c.view.position = 25.0;
    c.apply(Command::MarkSkipEnd);
    c.apply(Command::EnterStudio);

    let (mut session, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();

    let text = doc
        .renderer
        .document
        .get_node(
            doc.renderer
                .document
                .query_selector("#studioOverviewPanel")
                .unwrap()
                .unwrap(),
        )
        .unwrap()
        .text_content();
    assert!(!text.contains("23:42"), "no fake 23:42 duration");
    assert!(!text.contains("00:32"), "no fake 00:32 OP");
    assert!(!text.contains("22:05"), "no fake 22:05 ED");
    assert!(
        text.contains("0:10") && text.contains("0:25"),
        "real skip range shown: {text}"
    );

    activate(&mut doc, "studioOverviewDetect").unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    settle_all(&mut c);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let notice = doc
        .renderer
        .document
        .get_node(
            doc.renderer
                .document
                .query_selector("#studioOverviewNotice")
                .unwrap()
                .unwrap(),
        )
        .unwrap()
        .text_content();
    assert!(
        notice.contains("미지원"),
        "detect_segments must surface real Unsupported notice: {notice}"
    );
}

#[test]
fn queue_renders_real_states_cas_actions_and_drops_stale_worker_generation() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    state.lock().unwrap().delay_list_jobs_ms = 60;
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Queue));
    // Trigger second refresh immediately before first slow reply finishes -> first reply must be dropped as stale.
    c.apply(Command::StudioQueueRefresh);
    settle_all(&mut c);

    let (mut session, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();

    let base = &*doc.renderer.document;
    let row0 = base
        .get_node(base.query_selector("#studioJobRow0").unwrap().unwrap())
        .unwrap()
        .text_content();
    assert!(row0.contains("확인 필요"));
    assert!(row0.contains("—"), "unknown progress must show —");

    // NeedsInput job selected -> warning notice (not danger).
    let diag_class = base
        .get_node(
            base.query_selector("#studioJobDiagnostic")
                .unwrap()
                .unwrap(),
        )
        .unwrap()
        .attr(blitz_dom::local_name!("class"))
        .unwrap();
    assert!(
        diag_class.contains("aw-notice-warning"),
        "NeedsInput must use warning class: {diag_class}"
    );

    // Retry sends expected_revision=3.
    activate(&mut doc, "studioJobRetry").unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    settle_all(&mut c);
    assert_eq!(
        state.lock().unwrap().retry_calls,
        vec![(format!("job-{}", "1".repeat(32)), 3)]
    );

    // Select Failed row -> danger notice.
    c.apply(Command::StudioQueueSelect(1));
    settle_all(&mut c);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let diag_class = doc
        .renderer
        .document
        .get_node(
            doc.renderer
                .document
                .query_selector("#studioJobDiagnostic")
                .unwrap()
                .unwrap(),
        )
        .unwrap()
        .attr(blitz_dom::local_name!("class"))
        .unwrap();
    assert!(
        diag_class.contains("aw-notice-danger"),
        "Failed must use danger class: {diag_class}"
    );

    // Select Running row -> Cancel sends expected_attempt=1.
    c.apply(Command::StudioQueueSelect(2));
    settle_all(&mut c);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    activate(&mut doc, "studioJobCancel").unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    settle_all(&mut c);
    assert_eq!(
        state.lock().unwrap().cancel_calls,
        vec![(format!("job-{}", "3".repeat(32)), 1)]
    );
}

#[test]
fn models_show_pinned_revision_verify_and_disable_install_remove() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Models));
    settle_all(&mut c);

    let (mut session, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();

    let base = &*doc.renderer.document;
    let panel_text = base
        .get_node(base.query_selector("#studioModelsPanel").unwrap().unwrap())
        .unwrap()
        .text_content();
    assert!(!panel_text.contains("Q4 (권장)"), "no fake Q4 quantization");
    assert!(!panel_text.contains("1.5 GB"), "no fake 1.5 GB");
    assert!(panel_text.contains("kinekino-test/asr-tiny"));
    assert!(panel_text.contains(&"a".repeat(40)));
    assert!(panel_text.contains("not_verified"));

    for disabled_id in ["#studioModelInstall", "#studioModelRemove"] {
        let node = base
            .get_node(base.query_selector(disabled_id).unwrap().unwrap())
            .unwrap();
        assert!(
            node.attr(blitz_dom::local_name!("disabled")).is_some(),
            "{disabled_id} must stay disabled"
        );
    }

    activate(&mut doc, "studioModelVerify").unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    settle_all(&mut c);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let verify_text = doc
        .renderer
        .document
        .get_node(
            doc.renderer
                .document
                .query_selector("#studioModelsPanel")
                .unwrap()
                .unwrap(),
        )
        .unwrap()
        .text_content();
    assert!(
        verify_text.contains("matched_at_verification"),
        "verify outcome must update: {verify_text}"
    );
}

#[test]
fn export_warns_on_existing_collision_keeps_overwrite_disabled_and_exports_receipt() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Export));
    c.apply(Command::StudioExportInspect("proj-01".into()));
    settle_all(&mut c);

    let existing = std::env::temp_dir().join(format!(
        "kk-studio-export-existing-{}.json",
        std::process::id()
    ));
    std::fs::write(&existing, b"{}").unwrap();
    c.apply(Command::StudioExportPathChanged(
        existing.to_string_lossy().into_owned(),
    ));

    let (mut session, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();

    let base = &*doc.renderer.document;
    let export_text = base
        .get_node(base.query_selector("#studioExportPanel").unwrap().unwrap())
        .unwrap()
        .text_content();
    assert!(!export_text.contains("00:30"), "no fake 00:30 duration");
    assert!(
        !export_text.contains("short-01 (1).mp4"),
        "no fake short-01 (1).mp4"
    );
    assert!(
        export_text.contains("이미 존재") || export_text.contains("충돌"),
        "must warn on collision: {export_text}"
    );

    let overwrite = base
        .get_node(
            base.query_selector("#studioExportOverwrite")
                .unwrap()
                .unwrap(),
        )
        .unwrap();
    assert!(
        overwrite.attr(blitz_dom::local_name!("disabled")).is_some(),
        "overwrite must stay disabled"
    );
    let run_btn = base
        .get_node(base.query_selector("#studioExportRun").unwrap().unwrap())
        .unwrap();
    assert!(
        run_btn.attr(blitz_dom::local_name!("disabled")).is_some(),
        "export run must be disabled on collision"
    );

    std::fs::remove_file(&existing).unwrap();
    c.apply(Command::StudioExportPathChanged(
        existing.to_string_lossy().into_owned(),
    ));
    doc.update_module_props(meari_props(&c.view)).unwrap();

    activate(&mut doc, "studioExportRun").unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    settle_all(&mut c);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let receipt_text = doc
        .renderer
        .document
        .get_node(
            doc.renderer
                .document
                .query_selector("#studioExportPanel")
                .unwrap()
                .unwrap(),
        )
        .unwrap()
        .text_content();
    assert!(
        receipt_text.contains(&"7".repeat(64)),
        "export receipt sha256 must appear: {receipt_text}"
    );
    assert_eq!(state.lock().unwrap().export_calls.len(), 1);
}

#[test]
fn queue_readonly_gates_mutations_and_revision_conflict_keeps_row_intact() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    state.lock().unwrap().caps.jobs_execution = false;
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Queue));
    settle_all(&mut c);

    let (_, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let base = &*doc.renderer.document;
    assert!(
        base.get_node(base.query_selector("#studioJobRetry").unwrap().unwrap())
            .unwrap()
            .attr(blitz_dom::local_name!("disabled"))
            .is_some(),
        "retry must be disabled when jobs_execution=false"
    );
    assert!(
        base.get_node(base.query_selector("#studioJobCancel").unwrap().unwrap())
            .unwrap()
            .attr(blitz_dom::local_name!("disabled"))
            .is_some(),
        "cancel must be disabled when jobs_execution=false"
    );

    // Enable execution and simulate CAS RevisionConflict on retry.
    state.lock().unwrap().caps.jobs_execution = true;
    state.lock().unwrap().fail_retry_conflict = true;
    c.apply(Command::StudioQueueRefresh);
    settle_all(&mut c);
    c.apply(Command::StudioQueueRetry);
    settle_all(&mut c);
    assert!(
        c.view.studio.queue.notice.contains("revision_conflict"),
        "expected revision_conflict notice, got: {}",
        c.view.studio.queue.notice
    );
    assert!(
        c.view.studio.queue.selected_detail.is_some(),
        "selected row detail must remain intact after conflict"
    );
}

#[test]
fn video_texture_targets_studio_video_only_on_stage_workspaces() {
    use kinekino_core::playback::FakeSurface;
    use kinekino_player_ui::{STUDIO_VIDEO_ID, VIDEO_ID, VideoTexture, active_video_id};

    let mut c = Controller::new(FakeEngine::default());
    c.view.has_media = true;
    assert_eq!(active_video_id(&c.view), Some(VIDEO_ID));

    c.apply(Command::EnterStudio);
    assert_eq!(active_video_id(&c.view), Some(STUDIO_VIDEO_ID));

    let (_, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();
    let mut tex = VideoTexture::default();
    let mut surface = FakeSurface::default();
    let uploaded = tex
        .upload_at(&mut doc, &mut surface, STUDIO_VIDEO_ID)
        .unwrap();
    assert!(
        uploaded,
        "#studioVideo must receive frame upload on Overview"
    );

    c.apply(Command::StudioNav(StudioWorkspace::Queue));
    assert_eq!(active_video_id(&c.view), None);
    c.apply(Command::StudioNav(StudioWorkspace::Models));
    assert_eq!(active_video_id(&c.view), None);
    c.apply(Command::StudioNav(StudioWorkspace::Export));
    assert_eq!(active_video_id(&c.view), None);
}

#[test]
fn export_picked_syncs_dom_input_and_subsequent_typing_updates_without_clobbering() {
    use kinekino_player_ui::path_of;

    let mut c = Controller::new(FakeEngine::default());
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Export));
    let (mut session, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();

    let picked = std::env::temp_dir().join("kk-picked-export-sync.json");
    assert!(c.export_picked(Some(&picked)));
    doc.update_module_props(meari_props(&c.view)).unwrap();

    let dom_text = |doc: &meari_native::infrastructure::document::InteractiveDocument| {
        let base = &*doc.renderer.document;
        let id = base.query_selector("#studioExportPath").unwrap().unwrap();
        base.get_node(id)
            .unwrap()
            .element_data()
            .unwrap()
            .text_input_data()
            .unwrap()
            .editor
            .raw_text()
            .to_owned()
    };
    assert_eq!(
        dom_text(&doc),
        picked.to_string_lossy(),
        "#studioExportPath DOM <input> must reflect export_picked path"
    );

    // Subsequent typing updates controller & DOM without clobbering back to picked path.
    let typed = std::env::temp_dir()
        .join("kk-typed-export-after-pick.json")
        .to_string_lossy()
        .into_owned();
    let input_path = path_of(&doc, "studioExportPath").unwrap();
    doc.set_input_value(&input_path, &typed).unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    assert_eq!(c.view.studio.export.output_path, typed);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert_eq!(dom_text(&doc), typed);

    // Re-picking after typing + Session sync updates DOM cleanly; re-typing still fires.
    let picked2 = std::env::temp_dir().join("kk-picked-export-sync-2.json");
    assert!(c.export_picked(Some(&picked2)));
    session.sync_export_path(&mut doc, &c.view);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert_eq!(dom_text(&doc), picked2.to_string_lossy());

    doc.set_input_value(&input_path, &typed).unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    assert_eq!(c.view.studio.export.output_path, typed);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert_eq!(dom_text(&doc), typed);
}
