//! PR 2-2 Iter 2 regression tests for Correction revision sync, loss banner DOM, and revert-all save.
use crate::fake_port::{FakeStudioPort, FakeStudioState};
use crate::support::FakeEngine;
use kinekino_core::studio::{CorrectionCueItem, StudioWorkspace, SubtitleTab};
use kinekino_player_ui::{Command, Controller, Session, meari_props};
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

fn has_hidden_attr(
    doc: &meari_native::infrastructure::document::InteractiveDocument,
    sel: &str,
) -> bool {
    let base = &*doc.renderer.document;
    base.get_node(base.query_selector(sel).unwrap().unwrap())
        .unwrap()
        .attr(blitz_dom::local_name!("hidden"))
        .is_some()
}

#[test]
fn subtitles_correction_accept_updates_draft_revision_for_subsequent_save() {
    let state = Arc::new(Mutex::new(FakeStudioState::default()));
    let mut c = Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state)));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Subtitles));
    c.apply(Command::StudioSubTab(SubtitleTab::Correction));
    settle_all(&mut c);

    let rev = |ctl: &Controller<FakeEngine>| {
        ctl.view
            .studio
            .subtitles
            .correction
            .detail
            .as_ref()
            .unwrap()
            .draft_revision
    };
    assert_eq!(rev(&c), 1);
    c.apply(Command::StudioCorrAccept);
    settle_all(&mut c);

    assert_eq!(
        rev(&c),
        2,
        "accept must update detail.draft_revision to output_revision"
    );
    assert_eq!(c.view.studio.subtitles.correction.rows[0].draft_revision, 2);

    c.apply(Command::StudioCorrDraftChanged("수락 후 추가 교정".into()));
    c.apply(Command::StudioCorrSaveDraft);
    settle_all(&mut c);
    assert!(
        !c.view
            .studio
            .subtitles
            .correction
            .notice
            .contains("revision_conflict"),
        "post-accept save must not fail with revision_conflict: {}",
        c.view.studio.subtitles.correction.notice
    );
    assert_eq!(rev(&c), 3);
}

#[test]
fn subtitles_correction_export_needs_input_losses_render_in_dom_and_reset_on_path_change() {
    let mut st = FakeStudioState::default();
    st.proposals[0].items[0].start_us = Some(1_000_500);
    let mut prop2 = st.proposals[0].clone();
    prop2.proposal_id = "corr-fake-2".into();
    st.proposals.push(prop2);
    let state = Arc::new(Mutex::new(st));
    let mut c = Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state)));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Subtitles));
    c.apply(Command::StudioSubTab(SubtitleTab::Correction));
    settle_all(&mut c);

    c.apply(Command::StudioCorrAccept);
    settle_all(&mut c);
    let out = std::env::temp_dir().join(format!("kk-corr-loss-{}.srt", std::process::id()));
    let _ = std::fs::remove_file(&out);
    c.apply(Command::StudioCorrExportPathChanged(
        out.to_string_lossy().into_owned(),
    ));
    c.apply(Command::StudioCorrExportRun);
    settle_all(&mut c);
    assert!(
        !c.view.studio.subtitles.correction.export_losses.is_empty(),
        "expected sub-ms export losses"
    );

    let (_, mut doc) = Session::mount(&c.view).unwrap();
    doc.update_module_props(meari_props(&c.view)).unwrap();
    let vp = doc.viewport.clone();
    doc.renderer.rasterize(&vp).unwrap();
    assert!(
        !has_hidden_attr(&doc, "#studioCorrLossNotice"),
        "#studioCorrLossNotice must be visible when export_losses is non-empty"
    );
    let loss_dom = dom_text_by_id(&doc, "#studioCorrPanel");
    assert!(
        loss_dom.contains("timestamp_precision_reduced"),
        "Correction DOM must render export_losses code: {loss_dom}"
    );

    c.apply(Command::StudioCorrToggleAllowLoss);
    assert!(c.view.studio.subtitles.correction.export_allow_loss);
    c.apply(Command::StudioCorrExportPathChanged(
        out.with_file_name("kk-corr-loss-other.srt")
            .to_string_lossy()
            .into_owned(),
    ));
    assert!(!c.view.studio.subtitles.correction.export_allow_loss);
    assert!(c.view.studio.subtitles.correction.export_losses.is_empty());

    c.apply(Command::StudioCorrToggleAllowLoss);
    c.apply(Command::StudioCorrSelectRow(1));
    settle_all(&mut c);
    assert!(!c.view.studio.subtitles.correction.export_allow_loss);
}

#[test]
fn subtitles_correction_revert_all_cues_saves_cleanly_and_preserves_selected_item() {
    let mut st = FakeStudioState::default();
    st.proposals[0].items = vec![
        CorrectionCueItem {
            cue_id: "c0".into(),
            start_us: Some(1_000_000),
            end_us: Some(2_000_000),
            source_text: "첫 줄 원문".into(),
            edited_text: "첫 줄 원문".into(),
            is_document_ref: false,
        },
        CorrectionCueItem {
            cue_id: "c1".into(),
            start_us: Some(2_000_000),
            end_us: Some(3_000_000),
            source_text: "둘째 줄 원문".into(),
            edited_text: "둘째 줄 교정".into(),
            is_document_ref: false,
        },
    ];
    let state = Arc::new(Mutex::new(st));
    let mut c = Controller::new(FakeEngine::default()).with_studio(Box::new(FakeStudioPort(state)));
    c.apply(Command::EnterStudio);
    c.apply(Command::StudioNav(StudioWorkspace::Subtitles));
    c.apply(Command::StudioSubTab(SubtitleTab::Correction));
    settle_all(&mut c);

    c.apply(Command::StudioCorrSelectItem(1));
    assert_eq!(c.view.studio.subtitles.correction.selected_item, Some(1));
    c.apply(Command::StudioCorrRevertItem);
    assert_eq!(
        c.view.studio.subtitles.correction.draft_input,
        "둘째 줄 원문"
    );
    c.apply(Command::StudioCorrSaveDraft);
    settle_all(&mut c);

    assert!(
        !c.view
            .studio
            .subtitles
            .correction
            .notice
            .contains("invalid_argument"),
        "revert-all save must succeed: {}",
        c.view.studio.subtitles.correction.notice
    );
    let corr = &c.view.studio.subtitles.correction;
    assert_eq!(corr.selected_item, Some(1), "selected_item must stay on c1");
    assert_eq!(
        corr.detail.as_ref().unwrap().items[1].edited_text,
        "둘째 줄 원문"
    );
}
