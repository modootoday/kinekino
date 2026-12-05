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
fn short_recommend_cards_avoid_grid_collapse_and_num_inputs_avoid_overflow() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Short));
    settle_all(&mut c);

    // 1) Short Recommend candidate item children must stay non-collapsed across 3 resolutions
    //    with inspector both open and closed, and fill the card without dead right-side columns.
    c.apply(Command::StudioShort(StudioShortCommand::Tab(
        ShortTab::Recommend,
    )));
    settle_all(&mut c);

    for (w, h) in [(960, 540), (1280, 720), (1920, 1080)] {
        for insp in [false, true] {
            c.view.studio.inspector_open = insp;
            let (_, mut doc) = Session::mount(&c.view).unwrap();
            let vp = set_doc_viewport(&mut doc, w, h);
            doc.update_module_props(meari_props(&c.view)).unwrap();
            doc.renderer.rasterize(&vp).unwrap();

            let base = &*doc.renderer.document;
            let item_id = base
                .query_selector("#studioShortRecItem0")
                .unwrap()
                .unwrap();
            let item = base.get_node(item_id).unwrap();
            let item_layout = *item.final_layout();
            assert!(
                item_layout.size.width > 200.0 && item_layout.size.height > 0.0,
                "@{w}x{h} insp={insp}: item0 collapsed: {:?}",
                item_layout.size
            );
            assert_eq!(item.children.len(), 3, "expected 3 children in rec item");

            let badge = *base.get_node(item.children[0]).unwrap().final_layout();
            let details = *base.get_node(item.children[1]).unwrap().final_layout();
            let evidence = *base.get_node(item.children[2]).unwrap().final_layout();
            assert!(
                badge.size.width >= 24.0 && badge.size.height > 0.0,
                "@{w}x{h} insp={insp}: badge collapsed: {:?}",
                badge.size
            );
            assert!(
                details.size.width >= 80.0 && details.size.height > 0.0,
                "@{w}x{h} insp={insp}: details collapsed: {:?}",
                details.size
            );
            assert!(
                evidence.size.width >= 80.0 && evidence.size.height > 0.0,
                "@{w}x{h} insp={insp}: evidence collapsed to {:?}",
                evidence.size
            );
            let right_edge = evidence.location.x + evidence.size.width;
            assert!(
                right_edge >= item_layout.size.width - 32.0,
                "@{w}x{h} insp={insp}: dead right space (right_edge={right_edge}, item_width={})",
                item_layout.size.width
            );
            for child_id in &base.get_node(item.children[1]).unwrap().children {
                let child_layout = *base.get_node(*child_id).unwrap().final_layout();
                assert!(
                    child_layout.size.width > 0.0 && child_layout.size.height > 0.0,
                    "@{w}x{h} insp={insp}: details child collapsed: {:?}",
                    child_layout.size
                );
            }
        }
    }

    // 2) Short Manual `.kk-studio-num-input` must not overflow horizontally at 960x540 or 1280x720.
    c.apply(Command::StudioShort(StudioShortCommand::Tab(
        ShortTab::Manual,
    )));
    for (w, h) in [(960, 540), (1280, 720)] {
        for insp in [false, true] {
            c.view.studio.inspector_open = insp;
            let (_, mut doc) = Session::mount(&c.view).unwrap();
            let vp = set_doc_viewport(&mut doc, w, h);
            doc.update_module_props(meari_props(&c.view)).unwrap();
            doc.renderer.rasterize(&vp).unwrap();

            let base = &*doc.renderer.document;
            let panel_id = base
                .query_selector("#studioShortManualPanel")
                .unwrap()
                .unwrap();
            let panel_layout = *base.get_node(panel_id).unwrap().final_layout();
            assert!(
                panel_layout.scrollable_overflow_rect.right <= panel_layout.size.width + 1.0,
                "@{w}x{h} insp={insp}: #studioShortManualPanel horizontal overflow: scroll_w={} > size_w={}",
                panel_layout.scrollable_overflow_rect.right,
                panel_layout.size.width
            );
            for input_sel in [
                "#studioShortStartInput",
                "#studioShortEndInput",
                "#studioShortCropX",
                "#studioShortCropY",
                "#studioShortCropW",
                "#studioShortCropH",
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

    // 3) Hidden-tab disabled gating on studioShortReviewOnly & studioShortRecRefresh,
    //    and --aw-border-control on .kk-studio-panel .aw-clip-recommendation.
    c.apply(Command::StudioShort(StudioShortCommand::Tab(
        ShortTab::Batch,
    )));
    let (_, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert!(is_disabled(&doc, "#studioShortReviewOnly"));
    assert!(is_disabled(&doc, "#studioShortRecRefresh"));

    c.apply(Command::StudioShort(StudioShortCommand::Tab(
        ShortTab::Manual,
    )));
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert!(!is_disabled(&doc, "#studioShortReviewOnly"));
    assert!(is_disabled(&doc, "#studioShortRecRefresh"));

    c.apply(Command::StudioShort(StudioShortCommand::Tab(
        ShortTab::Recommend,
    )));
    doc.update_module_props(meari_props(&c.view)).unwrap();
    assert!(is_disabled(&doc, "#studioShortReviewOnly"));
    assert!(!is_disabled(&doc, "#studioShortRecRefresh"));

    let styles = kinekino_player_ui::prepare_styles().unwrap();
    let rec_rule = styles
        .css
        .lines()
        .find(|l| l.contains(".kk-studio-panel .aw-clip-recommendation"))
        .expect(".kk-studio-panel .aw-clip-recommendation rule in studio_views.css");
    assert!(
        rec_rule.contains("var(--aw-border-control)"),
        "clickable Studio rec card must use --aw-border-control: {rec_rule}"
    );
}
