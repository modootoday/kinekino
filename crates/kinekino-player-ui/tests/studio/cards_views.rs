//! PR 2-3 RED->GREEN tests for `Cards` workspace (`CardDocument` deck, `Cards` proposals,
//! `card_review_png` gating, `Unreviewed` & `overwrite: false`, and mockup exclusions).
use crate::fake_port::{FakeStudioPort, FakeStudioState};
use crate::support::FakeEngine;
use kinekino_core::studio::{JobBatchAction, StudioWorkspace};
use kinekino_player_ui::{
    Command, Controller, Session, StudioCardsCommand, StudioShortCommand, active_video_id,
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
fn cards_workspace_strips_fake_deck_enforces_cas_undo_and_gates_review_png() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.view.has_media = true;
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Cards));
    settle_all(&mut c);

    assert_eq!(active_video_id(&c.view), None);

    let (_, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();

    let panel_text = dom_text_by_id(&doc, "#studioCardsPanel");
    for fake in ["별빛 여행", "한 장면에 담긴 이야기", "2 / 4"] {
        assert!(!panel_text.contains(fake), "must not contain fake {fake}");
    }
    // card_review_png is false by default -> export PNG disabled.
    assert!(is_disabled(&doc, "#studioCardsExportPng"));
    assert!(is_disabled(&doc, "#studioCardsExportBundle"));

    // CAS revision conflict on Cards proposal edit preserves front/back inputs.
    state.lock().unwrap().fail_edit_conflict = true;
    c.apply(Command::StudioCards(StudioCardsCommand::FrontChanged(
        "충돌 시 보존할 앞면".into(),
    )));
    c.apply(Command::StudioCards(StudioCardsCommand::SaveProposal));
    settle_all(&mut c);
    assert_eq!(c.view.studio.cards.front_input, "충돌 시 보존할 앞면");
    assert_eq!(c.view.studio.cards.notice_kind, "warning");

    // Clear conflict -> save -> accept keeps automatic_application_enabled = false.
    state.lock().unwrap().fail_edit_conflict = false;
    c.apply(Command::StudioCards(StudioCardsCommand::SaveProposal));
    settle_all(&mut c);
    c.apply(Command::StudioCards(StudioCardsCommand::AcceptProposal));
    settle_all(&mut c);
    assert!(
        !c.view
            .studio
            .cards
            .proposal_detail
            .as_ref()
            .unwrap()
            .acceptance
            .as_ref()
            .unwrap()
            .automatic_application_enabled
    );

    // Card deck Add / Duplicate / Delete / Undo.
    let before = c.view.studio.cards.deck.len();
    c.apply(Command::StudioCards(StudioCardsCommand::AddCard));
    assert_eq!(c.view.studio.cards.deck.len(), before + 1);
    c.apply(Command::StudioCards(StudioCardsCommand::DuplicateCard));
    assert_eq!(c.view.studio.cards.deck.len(), before + 2);
    c.apply(Command::StudioCards(StudioCardsCommand::DeleteCard));
    assert_eq!(c.view.studio.cards.deck.len(), before + 1);
    c.apply(Command::StudioCards(StudioCardsCommand::UndoCard));
    assert_eq!(c.view.studio.cards.deck.len(), before + 2);

    // Enable card_review_png in FakeStudioPort -> require review_artifact_only before export.
    state.lock().unwrap().caps.card_review_png = true;
    let mut c2 =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c2.apply(Command::EnterStudio);
    c2.apply(Command::StudioNav(StudioWorkspace::Cards));
    settle_all(&mut c2);

    let dir = std::env::temp_dir().join(format!("kk-cards-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let frame_png = dir.join("frame.png");
    let out_png = dir.join("review.png");
    let _ = std::fs::remove_file(&out_png);
    c2.apply(Command::StudioCards(StudioCardsCommand::FramePathChanged(
        frame_png.to_string_lossy().into_owned(),
    )));
    c2.apply(Command::StudioCards(StudioCardsCommand::InspectFrame));
    settle_all(&mut c2);
    c2.apply(Command::StudioCards(StudioCardsCommand::OutPathChanged(
        out_png.to_string_lossy().into_owned(),
    )));
    // Without review_artifact_only -> blocked cleanly.
    c2.apply(Command::StudioCards(StudioCardsCommand::ExportReviewPng));
    assert_eq!(state.lock().unwrap().card_review_calls.len(), 0);
    assert_eq!(c2.view.studio.cards.notice_kind, "warning");

    // Acknowledge review_artifact_only -> exports review PNG with quality_approved == false.
    c2.apply(Command::StudioCards(StudioCardsCommand::ToggleReviewOnly));
    c2.apply(Command::StudioCards(StudioCardsCommand::ExportReviewPng));
    settle_all(&mut c2);
    let receipt = c2.view.studio.cards.review_receipt.as_ref().unwrap();
    assert_eq!(receipt.state, "review_artifact");
    assert!(!receipt.quality_approved);
    assert!(!receipt.overwrite);

    // Also verify enabled job_batches CAS mutation path on Short Batch.
    state.lock().unwrap().caps.job_batches = true;
    let mut c3 =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state)));
    c3.apply(Command::EnterStudio);
    c3.apply(Command::StudioNav(StudioWorkspace::Short));
    c3.apply(Command::StudioShort(StudioShortCommand::BatchIdChanged(
        "batch-01".into(),
    )));
    c3.apply(Command::StudioShort(StudioShortCommand::BatchInspect));
    settle_all(&mut c3);
    assert_eq!(
        c3.view
            .studio
            .short
            .batch
            .snapshot
            .as_ref()
            .unwrap()
            .revision,
        1
    );
    c3.apply(Command::StudioShort(StudioShortCommand::BatchMutate(
        JobBatchAction::Submit,
    )));
    settle_all(&mut c3);
    assert_eq!(
        c3.view
            .studio
            .short
            .batch
            .snapshot
            .as_ref()
            .unwrap()
            .revision,
        2
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cards_export_bundle_maps_pinned_frames_handles_text_only_and_gates_hidden_buttons() {
    use kinekino_core::studio::CardDraftItem;

    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    {
        let mut st = state.lock().unwrap();
        st.caps.export_cards_job = true;
        // Two cards sharing the same pinned frame artifact_id "frame-art-1".
        st.card_projects[0].cards = vec![
            CardDraftItem {
                index: 0,
                card_id: "card-1".into(),
                role: "cover".into(),
                text_kind: "summary".into(),
                front: "표지".into(),
                back: "본문".into(),
                source_refs: vec!["c0".into()],
                time_range_label: "0:01 - 0:03".into(),
                alt_text_draft: "대체".into(),
                frame_artifact_id: Some("frame-art-1".into()),
                frame_png_sha256: Some("e".repeat(64)),
            },
            CardDraftItem {
                index: 1,
                card_id: "card-2".into(),
                role: "closing".into(),
                text_kind: "summary".into(),
                front: "마무리".into(),
                back: "본문2".into(),
                source_refs: vec!["c0".into()],
                time_range_label: "0:01 - 0:03".into(),
                alt_text_draft: "대체2".into(),
                frame_artifact_id: Some("frame-art-1".into()),
                frame_png_sha256: Some("e".repeat(64)),
            },
        ];
    }

    let dir = std::env::temp_dir().join(format!("kk-cards-r2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let frame_png = dir.join("pinned.png");
    let frame_path_str = frame_png.to_string_lossy().into_owned();
    let out_dir = dir.join("bundle-out");

    // 1) Hidden-tab disabled gating for Cards buttons.
    let mut c =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c.apply(Command::EnterStudio);
    let (_, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    for sel in [
        "#studioCardsPropRefresh",
        "#studioCardsBrowseFrame",
        "#studioCardsInspectFrame",
        "#studioCardsBrowseOut",
        "#studioCardsReviewOnly",
    ] {
        assert!(
            is_disabled(&doc, sel),
            "{sel} must be disabled when Cards hidden"
        );
    }

    // Activate Cards -> buttons enabled.
    c.apply(Command::StudioNav(StudioWorkspace::Cards));
    settle_all(&mut c);
    doc.update_module_props(meari_props(&c.view)).unwrap();
    for sel in [
        "#studioCardsPropRefresh",
        "#studioCardsBrowseFrame",
        "#studioCardsInspectFrame",
        "#studioCardsBrowseOut",
        "#studioCardsReviewOnly",
    ] {
        assert!(
            !is_disabled(&doc, sel),
            "{sel} must be enabled when Cards active"
        );
    }

    // 2) Load project requiring frame-art-1 WITHOUT frame_path_input -> must fail cleanly.
    c.apply(Command::StudioCards(StudioCardsCommand::ProjIdChanged(
        "card-proj-01".into(),
    )));
    c.apply(Command::StudioCards(StudioCardsCommand::InspectProject));
    settle_all(&mut c);
    c.apply(Command::StudioCards(StudioCardsCommand::OutPathChanged(
        out_dir.to_string_lossy().into_owned(),
    )));
    c.apply(Command::StudioCards(StudioCardsCommand::ToggleReviewOnly));
    c.apply(Command::StudioCards(StudioCardsCommand::ExportBundleJob));
    settle_all(&mut c);
    assert!(
        state.lock().unwrap().export_cards_calls.is_empty(),
        "missing required frame PNG path must block ExportBundleJob cleanly"
    );
    assert_eq!(c.view.studio.cards.notice_kind, "warning");

    // 3) Inspect frame.png -> ExportBundleJob passes real (artifact_id="frame-art-1", path, sha256)
    //    and deduplicates shared artifact_id across both cards.
    c.apply(Command::StudioCards(StudioCardsCommand::FramePathChanged(
        frame_path_str.clone(),
    )));
    c.apply(Command::StudioCards(StudioCardsCommand::InspectFrame));
    settle_all(&mut c);
    c.apply(Command::StudioCards(StudioCardsCommand::ExportBundleJob));
    settle_all(&mut c);
    {
        let st = state.lock().unwrap();
        assert_eq!(st.export_cards_calls.len(), 1);
        let frames = &st.export_cards_calls[0].frames;
        assert_eq!(frames.len(), 1, "shared artifact_id must be deduplicated");
        assert_eq!(frames[0].artifact_id, "frame-art-1");
        assert_eq!(frames[0].path, frame_path_str);
        assert_eq!(frames[0].png_sha256, "e".repeat(64));
    }

    // 4) Text-only template (`frame_required: false`) with frame_path_input still populated
    //    must emit empty frames so backend never sees unused PNG selections.
    {
        let mut st = state.lock().unwrap();
        st.export_cards_calls.clear();
        st.card_templates[0].frame_required = false;
        for card in &mut st.card_projects[0].cards {
            card.frame_artifact_id = None;
            card.frame_png_sha256 = None;
        }
    }
    let mut c_text =
        Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state.clone())));
    c_text.apply(Command::EnterStudio);
    c_text.apply(Command::StudioNav(StudioWorkspace::Cards));
    settle_all(&mut c_text);
    c_text.apply(Command::StudioCards(StudioCardsCommand::ProjIdChanged(
        "card-proj-01".into(),
    )));
    c_text.apply(Command::StudioCards(StudioCardsCommand::InspectProject));
    settle_all(&mut c_text);
    c_text.apply(Command::StudioCards(StudioCardsCommand::FramePathChanged(
        frame_path_str,
    )));
    c_text.apply(Command::StudioCards(StudioCardsCommand::InspectFrame));
    settle_all(&mut c_text);
    c_text.apply(Command::StudioCards(StudioCardsCommand::OutPathChanged(
        out_dir.to_string_lossy().into_owned(),
    )));
    c_text.apply(Command::StudioCards(StudioCardsCommand::ToggleReviewOnly));
    c_text.apply(Command::StudioCards(StudioCardsCommand::ExportBundleJob));
    settle_all(&mut c_text);
    {
        let st = state.lock().unwrap();
        assert_eq!(st.export_cards_calls.len(), 1);
        assert!(
            st.export_cards_calls[0].frames.is_empty(),
            "!frame_required must not send unused PNG selections: {:?}",
            st.export_cards_calls[0].frames
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}
