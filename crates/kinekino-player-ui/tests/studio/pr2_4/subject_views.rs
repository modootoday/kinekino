//! PR 2-4 RED->GREEN tests for `Subject` (`OBJ`) workspace.
use super::fixtures::{
    assert_panel_no_overflow, dom_text_by_id, is_disabled, set_doc_viewport, settle_all,
};
use crate::fake_port::{FakeStudioPort, FakeStudioState};
use crate::support::FakeEngine;
use blitz_dom::node::{ImageData, SpecialElementData};
use kinekino_core::studio::{
    MaskReviewStateDto, StudioWorkspace, SubjectStrokeTool, SubjectViewMode,
};
use kinekino_player_ui::{
    Command, Controller, STUDIO_SUBJECT_CANVAS_ID, Session, StudioPreviewTexture,
    StudioSubjectCommand, SubjectUiTool, activate, meari_props,
};
use meari_native::application::Renderer;
use std::sync::{Arc, Mutex};

#[test]
fn subject_excludes_mockup_fakes_supports_tools_undo_cancel_consent_and_raster_upload() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    {
        let mut st = state.lock().unwrap();
        st.caps.subject_segmentation = true;
        st.caps.subject_mask_refine = true;
    }
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Subject));

    let dir = std::env::temp_dir().join(format!("kk-subj-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src_png = dir.join("src.png");
    let mask_out = dir.join("mask_out.png");
    std::fs::write(&src_png, b"fake-png").unwrap();
    let _ = std::fs::remove_file(&mask_out);

    let (mut session, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();

    // 1. Zero mockup fake strings & disabled multi-frame tracking.
    let panel_text = dom_text_by_id(&doc, "#studioSubjectPanel");
    for fake in ["94%", "81%", "67%", "08:02 - 13:10", "머리카락 보정"] {
        assert!(
            !panel_text.contains(fake),
            "Subject panel must not contain mockup placeholder {fake}"
        );
    }
    assert!(is_disabled(&doc, "#studioSubjectTrackDisabled"));

    // 2. Missing consent (`confirmed == false`) emits NeedsConfirm notice without calling segment_subject.
    c.apply(Command::StudioSubject(
        StudioSubjectCommand::SrcPathChanged(src_png.to_string_lossy().into_owned()),
    ));
    c.apply(Command::StudioSubject(
        StudioSubjectCommand::MaskOutChanged(mask_out.to_string_lossy().into_owned()),
    ));
    c.apply(Command::StudioSubject(StudioSubjectCommand::RunSegment));
    settle_all(&mut c);
    assert_eq!(state.lock().unwrap().segment_calls.len(), 0);
    assert_eq!(c.view.studio.subject.notice_kind, "warning");
    assert!(c.view.studio.subject.notice.contains("동의"));

    // 3. Confirm consent & run segmentation -> Unreviewed badge, factual coverage, raster upload.
    activate(&mut doc, "studioSubjectConfirm").unwrap();
    for cmd in session.commands(&doc).unwrap() {
        c.apply(cmd);
    }
    assert!(c.view.studio.subject.confirmed);
    c.apply(Command::StudioSubject(StudioSubjectCommand::RunSegment));
    settle_all(&mut c);
    assert_eq!(state.lock().unwrap().segment_calls.len(), 1);
    assert_eq!(
        c.view.studio.subject.review_state,
        MaskReviewStateDto::Unreviewed
    );
    assert!((c.view.studio.subject.coverage - 0.25).abs() < 1e-6);

    doc.update_module_props(meari_props(&c.view)).unwrap();
    let mut preview_tex = StudioPreviewTexture::default();
    assert!(preview_tex.sync(&mut doc, &c.view).unwrap());
    {
        let dom = &*doc.renderer.document;
        let id = dom.get_element_by_id(STUDIO_SUBJECT_CANVAS_ID).unwrap();
        let node = dom.get_node(id).unwrap();
        assert!(matches!(
            node.element_data().unwrap().special_data,
            SpecialElementData::Image(ref img) if matches!(**img, ImageData::Raster(_))
        ));
    }

    let insp_text = dom_text_by_id(&doc, "#studioSubjectInspector");
    assert!(insp_text.contains("Unreviewed"));
    assert!(insp_text.contains("25.0%"));
    assert!(insp_text.contains("track-1"));

    // 4. Default Pointer tool click must NOT push a stroke or enable Undo/Clear (F4).
    assert_eq!(c.view.studio.subject.tool, SubjectUiTool::Pointer);
    c.apply(Command::StudioSubject(StudioSubjectCommand::CanvasClick {
        x: 12,
        y: 18,
    }));
    settle_all(&mut c);
    assert!(c.view.studio.subject.strokes.is_empty());
    assert_eq!(c.view.studio.subject.point_x_input, "12");
    assert_eq!(c.view.studio.subject.point_y_input, "18");
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert!(is_disabled(&doc, "#studioSubjectUndo"));
    assert!(is_disabled(&doc, "#studioSubjectClearStrokes"));

    // 4b. IncludePoint / BrushAdd / Eraser + Undo stack + view modes.
    c.apply(Command::StudioSubject(StudioSubjectCommand::SelectTool(
        SubjectUiTool::IncludePoint,
    )));
    c.apply(Command::StudioSubject(StudioSubjectCommand::CanvasClick {
        x: 40,
        y: 48,
    }));
    settle_all(&mut c);
    assert_eq!(c.view.studio.subject.strokes.len(), 1);
    assert_eq!(
        c.view.studio.subject.strokes[0].tool,
        SubjectStrokeTool::IncludePoint
    );
    let cov_after_add = c.view.studio.subject.coverage;
    assert!(cov_after_add > 0.25);

    c.apply(Command::StudioSubject(StudioSubjectCommand::SelectTool(
        SubjectUiTool::Eraser,
    )));
    c.apply(Command::StudioSubject(
        StudioSubjectCommand::BrushRadiusChanged("16".into()),
    ));
    c.apply(Command::StudioSubject(StudioSubjectCommand::CanvasClick {
        x: 42,
        y: 50,
    }));
    settle_all(&mut c);
    assert_eq!(c.view.studio.subject.strokes.len(), 2);

    c.apply(Command::StudioSubject(StudioSubjectCommand::UndoStroke));
    settle_all(&mut c);
    assert_eq!(c.view.studio.subject.strokes.len(), 1);

    c.apply(Command::StudioSubject(StudioSubjectCommand::ViewMode(
        SubjectViewMode::Mask,
    )));
    settle_all(&mut c);
    assert_eq!(c.view.studio.subject.view_mode, SubjectViewMode::Mask);

    // 5. Cancel in-flight slot drops stale reply.
    state.lock().unwrap().delay_segment_ms = 80;
    c.apply(Command::StudioSubject(StudioSubjectCommand::RunSegment));
    assert!(c.view.studio.busy);
    c.apply(Command::StudioSubject(StudioSubjectCommand::CancelSegment));
    std::thread::sleep(std::time::Duration::from_millis(120));
    c.poll();
    assert!(!c.view.studio.busy);
    assert!(c.view.studio.subject.notice.contains("취소"));

    // 5b. Repeated CaptureCurrentFrame at identical playhead uses unique sequence paths.
    let media_file = dir.join("clip.mp4");
    std::fs::write(&media_file, b"video").unwrap();
    c.open(&media_file);
    c.view.position = 4.5;
    c.apply(Command::StudioSubject(
        StudioSubjectCommand::CaptureCurrentFrame,
    ));
    settle_all(&mut c);
    c.apply(Command::StudioSubject(
        StudioSubjectCommand::CaptureCurrentFrame,
    ));
    settle_all(&mut c);
    {
        let st = state.lock().unwrap();
        assert_eq!(st.capture_calls.len(), 2);
        assert_ne!(
            st.capture_calls[0].output_path,
            st.capture_calls[1].output_path
        );
    }

    // 6. Responsive overflow check across 3 resolutions (including #studioSubjectTrackDisabled).
    for (w, h) in [(960, 540), (1280, 720), (1920, 1080)] {
        let (_, mut rdoc) = Session::mount(&c.view).unwrap();
        let rvp = set_doc_viewport(&mut rdoc, w, h);
        rdoc.update_module_props(meari_props(&c.view)).unwrap();
        rdoc.renderer.rasterize(&rvp).unwrap();
        assert_panel_no_overflow(&rdoc, "#studioSubjectPanel", &format!("Subject@{w}x{h}"));

        let base = &*rdoc.renderer.document;
        let btn_id = base
            .query_selector("#studioSubjectTrackDisabled")
            .unwrap()
            .unwrap();
        let btn_node = base.get_node(btn_id).unwrap();
        let parent_node = base.get_node(btn_node.parent.unwrap()).unwrap();
        let btn_l = *btn_node.final_layout();
        let parent_l = *parent_node.final_layout();
        assert!(
            btn_l.location.x + btn_l.size.width <= parent_l.size.width + 1.0,
            "Subject@{w}x{h}: #studioSubjectTrackDisabled overflows parent: btn_right={} > parent_w={}",
            btn_l.location.x + btn_l.size.width,
            parent_l.size.width
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn subject_surfaces_unsupported_when_mock_segmentation_disabled() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Subject));

    let (_, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert!(is_disabled(&doc, "#studioSubjectRun"));
    let text = dom_text_by_id(&doc, "#studioSubjectPanel");
    assert!(text.contains("미연결") || text.contains("--mock-inference"));
}
