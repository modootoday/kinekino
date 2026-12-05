//! Headless half of the player window: the Meari document, the user's actions read back
//! from source state as `Command`s, and view updates as props (no remount).
use crate::catalog::BROWSE_ROWS;
use crate::source::studio::{STUDIO_BUTTONS, STUDIO_JOB_ROWS, STUDIO_MODEL_ROWS};
use crate::source::{self, BUTTONS, Prop, View};
use kinekino_core::studio::{JobStatusFilter, StudioWorkspace};
use meari::application::source_modules::ModuleProgram;
use meari::domain::{Value as MeariValue, build::BuildPath, component_state::StateValue};
use meari_native::domain::{Viewport, widgets::Action};
use meari_native::infrastructure::document::InteractiveDocument;
use std::collections::BTreeMap;

/// `m:ss`, or `h:mm:ss` from one hour.
pub fn clock(seconds: f64) -> String {
    let s = if seconds.is_finite() && seconds > 0.0 {
        seconds as u64
    } else {
        0
    };
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

pub const VIEWPORT: Viewport = Viewport {
    width: 1280,
    height: 720,
    dark: true,
};
/// A fixed design-review document (examples only): its TSX exports `KinekinoPlayer`, and
/// its extra stylesheets and icons are added to the player's.
#[derive(Debug, Clone, Default)]
pub struct Mockup {
    pub tsx: String,
    pub styles: Vec<(&'static str, &'static str)>,
    pub icons: Vec<(&'static str, &'static [u8])>,
}

const ENTRY: &str = "player/player-window.tsx";

/// What the user asked for, in click order per control.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Open,
    Browse,
    Previous,
    PlayPause,
    Next,
    Mute,
    TogglePlaylist,
    ToggleFullscreen,
    /// Esc: leave fullscreen (nothing when windowed).
    ExitFullscreen,
    More,
    /// Open the right-click menu with its top-left corner here (document CSS px); a second
    /// one moves it.
    ContextMenu(f64, f64),
    /// Close the ⋮ and right-click menus (a press outside them).
    CloseMenu,
    Minimize,
    Maximize,
    Close,
    Item(usize),
    /// 작품 탐색: open the listed row.
    BrowseItem(usize),
    BrowseMore,
    BrowseBack,
    /// Search the open source for the typed text (검색 button or Enter in the field).
    BrowseSearch(String),
    /// Retry the current browse listing (or source list on root failure).
    BrowseRetry,
    /// Switch the browse rows between a list and a grid of tiles.
    BrowseLayout,
    /// Seek target as a 0–1 fraction of the duration.
    Seek(f64),
    /// Relative seek by this many seconds (negative goes back); clamped to `[0, duration]`.
    SeekBy(f64),
    /// Volume 0–100.
    Volume(f64),
    /// One `VOLUME_STEP` louder (up to 100); unmutes.
    VolumeUp,
    /// One `VOLUME_STEP` quieter (down to 0); a muted player stays muted.
    VolumeDown,
    /// One `SPEED_STEP` faster (up to `SPEED_MAX`).
    SpeedUp,
    /// One `SPEED_STEP` slower (down to `SPEED_MIN`).
    SpeedDown,
    /// Back to normal speed (1.0).
    SpeedReset,
    /// Switch to the engine's next audio track; a notice names the one now playing.
    CycleAudio,
    /// Switch to the engine's next subtitle track (or off after the last one).
    CycleSubtitle,
    /// Turn playing the next queue item at the end of the current one on or off.
    ToggleAutoNext,
    /// Remember the current position as the start of a span to skip (this item only).
    MarkSkipStart,
    /// Close the span to skip at the current position, after its marked start.
    MarkSkipEnd,
    /// Inside the marked span: seek to its end.
    SkipSegment,
    /// Forget the marked span and any open start for this item.
    ClearSkip,
    EnterStudio,
    ExitStudio,
    StudioNav(StudioWorkspace),
    StudioToggleInspector,
    StudioToggleQueueDrawer,
    StudioOverviewDetect,
    StudioQueueRefresh,
    StudioQueueFilter(JobStatusFilter),
    StudioQueueSelect(usize),
    StudioQueueCancel,
    StudioQueueRetry,
    StudioModelsRefresh,
    StudioModelsFilterTask(String),
    StudioModelsSearch(String),
    StudioModelsSelect(usize),
    StudioModelsVerify,
    StudioExportInspect(String),
    StudioExportBrowsePath,
    StudioExportPathChanged(String),
    StudioExportRun,
}

pub struct Session {
    items: usize,
    counts: BTreeMap<String, i64>,
    seek_at: String,
    volume_at: String,
    query_at: String,
    model_query_at: String,
    export_project_at: String,
    export_path_at: String,
    fixed: bool,
}

pub fn meari_props(view: &View) -> BTreeMap<String, MeariValue> {
    source::props(view)
        .into_iter()
        .map(|(k, v)| {
            let v = match v {
                Prop::Bool(b) => MeariValue::Bool(b),
                Prop::Text(s) => MeariValue::String(s),
            };
            (k, v)
        })
        .collect()
}

fn state(document: &InteractiveDocument) -> Result<BTreeMap<String, StateValue>, String> {
    let projection = document.module_projection()?;
    let mut values = BTreeMap::new();
    for commit in projection.instances.values() {
        values.extend(commit.values.clone());
    }
    Ok(values)
}

fn count(value: Option<&StateValue>) -> i64 {
    match value {
        Some(StateValue::Number(n)) => n.as_f64().map_or(0, |n| n as i64),
        _ => 0,
    }
}

fn text(value: Option<&StateValue>) -> String {
    match value {
        Some(StateValue::String(s)) => s.clone(),
        _ => String::new(),
    }
}

fn command(button: &str) -> Command {
    match button {
        "open" | "menuOpen" | "ctxOpen" | "browseOpenFile" => Command::Open,
        "browse" | "ctxBrowse" | "browseToSources" => Command::Browse,
        "previous" | "ctxPrevious" => Command::Previous,
        "playPause" | "ctxPlayPause" => Command::PlayPause,
        "next" | "ctxNext" => Command::Next,
        "ctxAutoNext" => Command::ToggleAutoNext,
        "ctxSpeedDown" => Command::SpeedDown,
        "ctxSpeedUp" => Command::SpeedUp,
        "ctxSpeedReset" => Command::SpeedReset,
        "ctxSeekBack5" => Command::SeekBy(-crate::SEEK_STEP_1),
        "ctxSeekFwd5" => Command::SeekBy(crate::SEEK_STEP_1),
        "ctxSeekBack30" => Command::SeekBy(-crate::SEEK_STEP_2),
        "ctxSeekFwd30" => Command::SeekBy(crate::SEEK_STEP_2),
        "ctxSubtitle" => Command::CycleSubtitle,
        "ctxAudio" => Command::CycleAudio,
        "ctxVolumeUp" => Command::VolumeUp,
        "ctxVolumeDown" => Command::VolumeDown,
        "mute" | "ctxMute" => Command::Mute,
        "ctxMarkSkipStart" => Command::MarkSkipStart,
        "ctxMarkSkipEnd" => Command::MarkSkipEnd,
        "skipSegment" | "ctxSkipSegment" => Command::SkipSegment,
        "clearSkip" | "ctxClearSkip" => Command::ClearSkip,
        "episodes" | "panelClose" | "menuEpisodes" => Command::TogglePlaylist,
        "fullscreen" | "menuFullscreen" | "ctxFullscreen" => Command::ToggleFullscreen,
        "more" => Command::More,
        "minimize" => Command::Minimize,
        "maximize" => Command::Maximize,
        "browseMore" => Command::BrowseMore,
        "browseBack" => Command::BrowseBack,
        "browseRetry" => Command::BrowseRetry,
        "browseLayout" => Command::BrowseLayout,
        "openStudio" | "studioEntry" => Command::EnterStudio,
        "studioNavVIEW" => Command::ExitStudio,
        "studioMin" => Command::Minimize,
        "studioMax" => Command::Maximize,
        "studioClose" => Command::Close,
        "studioInspectorToggle" | "studioInspectorClose" => Command::StudioToggleInspector,
        "studioQueueFooterToggle" => Command::StudioToggleQueueDrawer,
        "studioOverviewDetect" => Command::StudioOverviewDetect,
        "studioOverviewGoQueue" => Command::StudioNav(StudioWorkspace::Queue),
        "studioOverviewGoModels" => Command::StudioNav(StudioWorkspace::Models),
        "studioOverviewGoExport" => Command::StudioNav(StudioWorkspace::Export),
        "studioQueueRefresh" => Command::StudioQueueRefresh,
        "studioJobFilterAll" => Command::StudioQueueFilter(JobStatusFilter::All),
        "studioJobFilterRunning" => Command::StudioQueueFilter(JobStatusFilter::Running),
        "studioJobFilterNeedsInput" => Command::StudioQueueFilter(JobStatusFilter::NeedsInput),
        "studioJobFilterFailed" => Command::StudioQueueFilter(JobStatusFilter::Failed),
        "studioJobFilterCompleted" => Command::StudioQueueFilter(JobStatusFilter::Completed),
        "studioJobRetry" => Command::StudioQueueRetry,
        "studioJobCancel" => Command::StudioQueueCancel,
        "studioModelsRefresh" => Command::StudioModelsRefresh,
        "studioModelTaskAll" => Command::StudioModelsFilterTask("all".into()),
        "studioModelTaskAsr" => Command::StudioModelsFilterTask("asr".into()),
        "studioModelTaskOcr" => Command::StudioModelsFilterTask("ocr".into()),
        "studioModelTaskSubject" => Command::StudioModelsFilterTask("subject".into()),
        "studioModelTaskDepth" => Command::StudioModelsFilterTask("depth".into()),
        "studioModelVerify" => Command::StudioModelsVerify,
        "studioExportBrowse" => Command::StudioExportBrowsePath,
        "studioExportRun" => Command::StudioExportRun,
        other => {
            if let Some(id) = other.strip_prefix("studioNav")
                && let Some(ws) = StudioWorkspace::from_id(id)
            {
                return Command::StudioNav(ws);
            }
            Command::Close
        }
    }
}

impl Session {
    /// Mounts the window for `view` (episode rows fixed until the next mount).
    pub fn mount(view: &View) -> Result<(Self, InteractiveDocument), String> {
        Self::mount_with(view, None)
    }

    /// Like `mount`, or the fixed `mockup` document when given.
    pub fn mount_with(
        view: &View,
        mockup: Option<&Mockup>,
    ) -> Result<(Self, InteractiveDocument), String> {
        let tsx = mockup.map_or_else(|| source::build(&view.playlist), |m| m.tsx.clone());
        let entry = BuildPath::try_from(ENTRY.to_owned())?;
        let graph = meari::parse_module_graph(&entry, &BTreeMap::from([(entry.clone(), tsx)]))
            .map_err(|e| format!("{e:?}"))?;
        // A mockup declares no props: it is a fixed picture.
        let props = if mockup.is_some() {
            BTreeMap::new()
        } else {
            meari_props(view)
        };
        let program = ModuleProgram::mount(graph, props, "kinekino-player".into(), 1)
            .map_err(|e| format!("{e:?}"))?;
        let styles = match mockup {
            Some(m) => crate::styles::prepare_extra(&m.styles, &m.icons)?,
            None => crate::styles::prepare()?,
        };
        let document = InteractiveDocument::from_module_program_with_assets(
            program,
            &styles.css,
            VIEWPORT,
            styles.assets,
        )?;
        let session = Self {
            items: view.playlist.len(),
            counts: BTreeMap::new(),
            seek_at: String::new(),
            volume_at: String::new(),
            query_at: String::new(),
            model_query_at: String::new(),
            export_project_at: String::new(),
            export_path_at: view.studio.export.output_path.clone(),
            fixed: mockup.is_some(),
        };
        Ok((session, document))
    }

    /// Props for `view` under this mount (none for a fixed mockup).
    pub fn props(&self, view: &View) -> BTreeMap<String, MeariValue> {
        if self.fixed {
            BTreeMap::new()
        } else {
            meari_props(view)
        }
    }

    /// Whether `view` still fits this mount (same episode rows); otherwise remount.
    pub fn fits(&self, view: &View) -> bool {
        view.playlist.len() == self.items
    }

    /// Controls used since the last call.
    pub fn commands(&mut self, document: &InteractiveDocument) -> Result<Vec<Command>, String> {
        let state = state(document)?;
        let mut out = Vec::new();
        let ids = BUTTONS
            .iter()
            .chain(STUDIO_BUTTONS.iter())
            .map(|b| (*b).to_owned())
            .chain((0..self.items).map(|i| format!("ep{i}")))
            .chain((0..BROWSE_ROWS).map(|i| format!("br{i}")))
            .chain((0..STUDIO_JOB_ROWS).map(|i| format!("studioJobRow{i}")))
            .chain((0..STUDIO_MODEL_ROWS).map(|i| format!("studioModelRow{i}")));
        for id in ids {
            let now = count(state.get(&format!("{id}Count")));
            let seen = self.counts.insert(id.clone(), now).unwrap_or_default();
            for _ in seen..now {
                let index = |p: &str| id.strip_prefix(p).and_then(|i| i.parse().ok());
                out.push(
                    match (
                        index("ep"),
                        index("br"),
                        index("studioJobRow"),
                        index("studioModelRow"),
                    ) {
                        (Some(i), _, _, _) => Command::Item(i),
                        (_, Some(i), _, _) => Command::BrowseItem(i),
                        (_, _, Some(i), _) => Command::StudioQueueSelect(i),
                        (_, _, _, Some(i)) => Command::StudioModelsSelect(i),
                        _ if id == "browseSearch" => {
                            Command::BrowseSearch(text(state.get("queryAt")))
                        }
                        _ if id == "studioExportInspect" => {
                            Command::StudioExportInspect(text(state.get("studioExportProjectAt")))
                        }
                        _ => command(&id),
                    },
                );
            }
        }
        let seek = text(state.get("seekAt"));
        if seek != self.seek_at {
            if let Ok(v) = seek.parse::<f64>() {
                out.push(Command::Seek((v / 1000.0).clamp(0.0, 1.0)));
            }
            self.seek_at = seek;
        }
        let volume = text(state.get("volumeAt"));
        if volume != self.volume_at {
            if let Ok(v) = volume.parse::<f64>() {
                out.push(Command::Volume(v.clamp(0.0, 100.0)));
            }
            self.volume_at = volume;
        }
        self.query_at = text(state.get("queryAt"));
        let model_q = text(state.get("studioModelQueryAt"));
        if model_q != self.model_query_at {
            self.model_query_at = model_q.clone();
            out.push(Command::StudioModelsSearch(model_q));
        }
        self.export_project_at = text(state.get("studioExportProjectAt"));
        if let Ok(path) = path_of(document, "studioExportPath")
            && let Some(exp_path) = document.input_values.get(&path)
            && exp_path != &self.export_path_at
        {
            self.export_path_at = exp_path.clone();
            out.push(Command::StudioExportPathChanged(
                self.export_path_at.clone(),
            ));
        }
        Ok(out)
    }

    /// Clears stale dirty DOM input state when `Controller` updates the export path externally.
    pub fn sync_export_path(&mut self, document: &mut InteractiveDocument, view: &View) {
        if self.export_path_at != view.studio.export.output_path {
            if let Ok(path) = path_of(document, "studioExportPath") {
                document.input_values.remove(&path);
            }
            self.export_path_at = view.studio.export.output_path.clone();
        }
    }

    /// The text typed in the search field (Enter searches it).
    pub fn query(&self) -> &str {
        &self.query_at
    }

    /// The project ID typed in the Studio Export input.
    pub fn export_project(&self) -> &str {
        &self.export_project_at
    }
}

pub fn path_of(document: &InteractiveDocument, id: &str) -> Result<String, String> {
    document
        .elements()
        .iter()
        .find(|e| e.id == id)
        .map(|e| e.path.clone())
        .ok_or_else(|| format!("player element {id} missing"))
}

/// Activates a control the way a click does (tests, smoke runs, keyboard shortcuts).
pub fn activate(document: &mut InteractiveDocument, id: &str) -> Result<(), String> {
    let path = path_of(document, id)?;
    document.dispatch(Action::Activate { path }).map(|_| ())
}
