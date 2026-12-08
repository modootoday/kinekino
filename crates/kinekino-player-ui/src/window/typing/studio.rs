//! Studio mode focus synchronization, hidden-panel clear/restore, and key routing.
use super::{KeyInput, Shared, effective_code, focus_id, focused_id, node_hidden_or_disabled};
use crate::controller::Engine;
use crate::session::Command;
use crate::source::View;
use kinekino_core::studio::{ProjectionTab, ShortTab, SnapshotTab, StudioWorkspace, SubtitleTab};
use meari_native::infrastructure::document::InteractiveDocument;
use winit::keyboard::{KeyCode, ModifiersState};

#[derive(Default)]
pub(super) struct StudioFocusState {
    open: bool,
    workspace: StudioWorkspace,
    subtitles_tab: SubtitleTab,
    snapshot_tab: SnapshotTab,
    short_tab: ShortTab,
    projection_tab: ProjectionTab,
    inspector_open: bool,
    prior_viewing: Option<String>,
}

fn nav_id(ws: StudioWorkspace) -> String {
    format!("studioNav{}", ws.id())
}

pub(super) fn sync_studio_focus(
    doc: &mut InteractiveDocument,
    view: &View,
    state: &mut StudioFocusState,
) {
    let st = &view.studio;
    if st.open && !state.open {
        state.prior_viewing = focused_id(doc);
        if !focus_id(doc, &nav_id(st.workspace)) {
            let _ = focus_id(doc, "studioNavVIEW");
        }
    } else if !st.open && state.open {
        let restored = state
            .prior_viewing
            .take()
            .is_some_and(|id| focus_id(doc, &id));
        if !restored {
            let fallback = if view.has_media {
                "studioEntry"
            } else {
                "openStudio"
            };
            if !focus_id(doc, fallback) {
                doc.renderer.document.clear_focus();
            }
        }
    } else if st.open
        && (st.workspace != state.workspace
            || st.subtitles.tab != state.subtitles_tab
            || st.snapshot.tab != state.snapshot_tab
            || st.short.tab != state.short_tab
            || st.projection.tab != state.projection_tab
            || st.inspector_open != state.inspector_open)
        && let Some(fid) = doc.renderer.document.get_focussed_node_id()
        && node_hidden_or_disabled(&doc.renderer.document, fid)
    {
        let fallback = if st.workspace == StudioWorkspace::Subtitles
            && st.subtitles.tab != state.subtitles_tab
        {
            format!("studioSubTab{}", st.subtitles.tab.id())
        } else if st.workspace == StudioWorkspace::Snapshot && st.snapshot.tab != state.snapshot_tab
        {
            match st.snapshot.tab {
                SnapshotTab::RawFrame => "studioFrameTabRaw".into(),
                SnapshotTab::Crop => "studioFrameTabCrop".into(),
            }
        } else if st.workspace == StudioWorkspace::Short && st.short.tab != state.short_tab {
            match st.short.tab {
                ShortTab::Manual => "studioShortTabManual".into(),
                ShortTab::Recommend => "studioShortTabRecommend".into(),
                ShortTab::Batch => "studioShortTabBatch".into(),
            }
        } else if st.workspace == StudioWorkspace::Projection
            && st.projection.tab != state.projection_tab
        {
            match st.projection.tab {
                ProjectionTab::Create => "studioProjTabCreate".into(),
                ProjectionTab::Package => "studioProjTabPackage".into(),
            }
        } else {
            nav_id(st.workspace)
        };
        if !focus_id(doc, &fallback) && !focus_id(doc, &nav_id(st.workspace)) {
            doc.renderer.document.clear_focus();
        }
    }
    state.open = st.open;
    state.workspace = st.workspace;
    state.subtitles_tab = st.subtitles.tab;
    state.snapshot_tab = st.snapshot.tab;
    state.short_tab = st.short.tab;
    state.projection_tab = st.projection.tab;
    state.inspector_open = st.inspector_open;
}

impl<E: Engine> Shared<E> {
    pub(super) fn studio_key(&mut self, _mods: ModifiersState, key: KeyInput<'_>) -> bool {
        let code = effective_code(key);
        if !key.pressed {
            return false;
        }
        if self.typing() {
            if !self.focus.ime_composing
                && code == Some(KeyCode::Enter)
                && self.handle.try_with(focused_id).ok().flatten().as_deref()
                    == Some("studioExportProject")
            {
                self.collect();
                let id = self.session.export_project().to_owned();
                self.run(Command::StudioExportInspect(id));
            }
            return false;
        }
        if code == Some(KeyCode::Escape) {
            if self.controller.view.studio.inspector_open {
                self.run(Command::StudioToggleInspector);
            } else {
                self.run(Command::ExitStudio);
            }
            return true;
        }
        false
    }
}
