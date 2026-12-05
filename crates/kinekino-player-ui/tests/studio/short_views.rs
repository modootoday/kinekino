//! PR 2-3 RED->GREEN tests for `Short` (`Manual`, `Recommend`, `Batch`),
//! `STUDIO_SHORT_VIDEO_ID`, CAS conflict preservation, and mockup exclusions.
use crate::fake_port::{FakeStudioPort, FakeStudioState};
use crate::support::FakeEngine;
use kinekino_core::studio::{ShortTab, StudioWorkspace};
use kinekino_player_ui::{
    Command, Controller, STUDIO_SHORT_VIDEO_ID, Session, StudioShortCommand, active_video_id,
    meari_props,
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
fn short_manual_recommend_and_batch_enforce_contracts_and_strip_fake_scores() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.view.has_media = true;
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Short));
    settle_all(&mut c);

    assert_eq!(active_video_id(&c.view), Some(STUDIO_SHORT_VIDEO_ID));
    assert!(
        c.view
            .studio
            .short
            .presets
            .iter()
            .any(|p| p.preset_id == "clip.portrait-1080p30-aac")
    );

    let (_, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();

    let panel_text = dom_text_by_id(&doc, "#studioShortPanel");
    for fake in [
        "03:10 / 23:40",
        "오늘 밤에는…",
        "피사체 1",
        "대사 밀도 높음",
        "약 12분",
        "회차 폴더 / shorts",
        "점수 80 이상",
    ] {
        assert!(!panel_text.contains(fake), "must not contain fake {fake}");
    }
    assert!(is_disabled(&doc, "#studioShortTrackDisabled"));
    assert!(is_disabled(&doc, "#studioShortRecRegenDisabled"));
    assert!(is_disabled(&doc, "#studioShortRenderRun"));
    assert!(is_disabled(&doc, "#studioShortBatchSubmit"));

    // Inspect and save ClipProject with CAS revision bump.
    c.apply(Command::StudioShort(StudioShortCommand::ProjIdChanged(
        "clip-01".into(),
    )));
    c.apply(Command::StudioShort(StudioShortCommand::InspectProject));
    settle_all(&mut c);
    assert_eq!(
        c.view
            .studio
            .short
            .manual
            .project
            .as_ref()
            .unwrap()
            .publication_revision,
        1
    );
    c.apply(Command::StudioShort(StudioShortCommand::StartChanged(
        "2000000".into(),
    )));
    c.apply(Command::StudioShort(StudioShortCommand::EndChanged(
        "12000000".into(),
    )));
    c.apply(Command::StudioShort(StudioShortCommand::SaveProject));
    settle_all(&mut c);
    assert_eq!(
        c.view
            .studio
            .short
            .manual
            .project
            .as_ref()
            .unwrap()
            .publication_revision,
        2
    );

    // Switch to Recommend -> video target remains STUDIO_SHORT_VIDEO_ID, loads highlights.
    c.apply(Command::StudioShort(StudioShortCommand::Tab(
        ShortTab::Recommend,
    )));
    settle_all(&mut c);
    assert_eq!(active_video_id(&c.view), Some(STUDIO_SHORT_VIDEO_ID));
    let rec = &c.view.studio.short.recommend;
    assert_eq!(rec.rows.len(), 1);
    assert!(rec.detail.as_ref().unwrap().acceptance.is_none());

    // CAS revision_conflict preserves user's highlight title input!
    state.lock().unwrap().fail_edit_conflict = true;
    c.apply(Command::StudioShort(StudioShortCommand::RecTitleChanged(
        "보존할 수정 제목".into(),
    )));
    c.apply(Command::StudioShort(StudioShortCommand::RecSaveDraft));
    settle_all(&mut c);
    assert_eq!(
        c.view.studio.short.recommend.title_input,
        "보존할 수정 제목"
    );
    assert_eq!(c.view.studio.short.recommend.notice_kind, "warning");

    // Clear conflict -> save -> explicit accept keeps automatic_application_enabled = false.
    state.lock().unwrap().fail_edit_conflict = false;
    c.apply(Command::StudioShort(StudioShortCommand::RecSaveDraft));
    settle_all(&mut c);
    c.apply(Command::StudioShort(StudioShortCommand::RecAccept));
    settle_all(&mut c);
    let acc = c
        .view
        .studio
        .short
        .recommend
        .detail
        .as_ref()
        .unwrap()
        .acceptance
        .as_ref()
        .unwrap();
    assert!(!acc.automatic_application_enabled);

    // Apply candidate cue range into Manual ClipEditor inputs.
    c.apply(Command::StudioShort(StudioShortCommand::RecApplyToManual));
    assert_eq!(c.view.studio.short.tab, ShortTab::Manual);
    assert_eq!(c.view.studio.short.manual.start_input, "5000000");
    assert_eq!(c.view.studio.short.manual.end_input, "25000000");

    // Batch tab -> active_video_id is None, gated when job_batches == false.
    c.apply(Command::StudioShort(StudioShortCommand::Tab(
        ShortTab::Batch,
    )));
    assert_eq!(active_video_id(&c.view), None);
}
