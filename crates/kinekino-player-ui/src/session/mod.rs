//! Headless half of the player window: the Meari document, the user's actions read back
//! from source state as `Command`s, and view updates as props (no remount).
mod studio;
pub use studio::{
    StudioAsset2dCommand, StudioCardsCommand, StudioFrameCommand, StudioProjectionCommand,
    StudioShortCommand, StudioSubjectCommand,
};

use crate::catalog::BROWSE_ROWS;
use crate::source::{self, BUTTONS, Prop, View};
use kinekino_core::studio::{
    JobStatusFilter, SpeakerPolicyKind, StudioWorkspace, SubtitleFormatKind, SubtitleTab,
};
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

pub fn resolve_viewport(width: Option<u32>, height: Option<u32>) -> Result<Viewport, String> {
    let viewport = Viewport {
        width: width.unwrap_or(VIEWPORT.width),
        height: height.unwrap_or(VIEWPORT.height),
        dark: VIEWPORT.dark,
    };
    viewport.validate()?;
    Ok(viewport)
}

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
    ExitFullscreen,
    More,
    ContextMenu(f64, f64),
    CloseMenu,
    Minimize,
    Maximize,
    Close,
    Item(usize),
    BrowseItem(usize),
    BrowseMore,
    BrowseBack,
    BrowseSearch(String),
    BrowseRetry,
    BrowseLayout,
    Seek(f64),
    SeekBy(f64),
    Volume(f64),
    VolumeUp,
    VolumeDown,
    SpeedUp,
    SpeedDown,
    SpeedReset,
    CycleAudio,
    CycleSubtitle,
    ToggleAutoNext,
    MarkSkipStart,
    MarkSkipEnd,
    SkipSegment,
    ClearSkip,
    EnterStudio,
    ExitStudio,
    StudioNav(StudioWorkspace),
    StudioToggleInspector,
    StudioToggleQueueDrawer,
    StudioOverviewDetect,
    StudioSkipStartChanged(String),
    StudioSkipEndChanged(String),
    StudioSkipSetRange {
        start_text: String,
        end_text: String,
    },
    StudioSkipSaveInput,
    StudioSkipPreview,
    StudioSkipJumpStart,
    StudioSkipJumpEnd,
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
    StudioSubTab(SubtitleTab),
    StudioSpeechInputChanged(String),
    StudioSpeechBrowseIn,
    StudioSpeechOutputChanged(String),
    StudioSpeechBrowseOut,
    StudioSpeechFormat(SubtitleFormatKind),
    StudioSpeechMaxCharsChanged(String),
    StudioSpeechMinSecsChanged(String),
    StudioSpeechMaxSecsChanged(String),
    StudioSpeechToggleAllowLoss,
    StudioSpeechRun,
    StudioSpeechTranscribe,
    StudioCorrRefresh,
    StudioCorrSelectRow(usize),
    StudioCorrSelectItem(usize),
    StudioCorrDraftChanged(String),
    StudioCorrSaveDraft,
    StudioCorrRevertItem,
    StudioCorrAccept,
    StudioCorrExportPathChanged(String),
    StudioCorrBrowseExport,
    StudioCorrExportFormat(SubtitleFormatKind),
    StudioCorrToggleAllowLoss,
    StudioCorrExportRun,
    StudioConvInputChanged(String),
    StudioConvBrowseIn,
    StudioConvOutputChanged(String),
    StudioConvBrowseOut,
    StudioConvInputFormat(SubtitleFormatKind),
    StudioConvOutputFormat(SubtitleFormatKind),
    StudioConvSpeakerPolicy(SpeakerPolicyKind),
    StudioConvRangeInChanged(String),
    StudioConvRangeOutChanged(String),
    StudioConvToggleAllowLoss,
    StudioConvPreview,
    StudioConvRun,
    StudioFrame(StudioFrameCommand),
    StudioShort(StudioShortCommand),
    StudioCards(StudioCardsCommand),
    StudioSubject(StudioSubjectCommand),
    StudioAsset2d(StudioAsset2dCommand),
    StudioProjection(StudioProjectionCommand),
}

pub struct Session {
    items: usize,
    counts: BTreeMap<String, i64>,
    seek_at: String,
    volume_at: String,
    query_at: String,
    studio: studio::StudioSession,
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

pub(super) fn state(
    document: &InteractiveDocument,
) -> Result<BTreeMap<String, StateValue>, String> {
    let projection = document.module_projection()?;
    let mut values = BTreeMap::new();
    for commit in projection.instances.values() {
        values.extend(commit.values.clone());
    }
    Ok(values)
}

pub(super) fn count(value: Option<&StateValue>) -> i64 {
    match value {
        Some(StateValue::Number(n)) => n.as_f64().map_or(0, |n| n as i64),
        _ => 0,
    }
}

pub(super) fn text(value: Option<&StateValue>) -> String {
    match value {
        Some(StateValue::String(s)) => s.clone(),
        _ => String::new(),
    }
}

fn viewing_command(button: &str) -> Option<Command> {
    Some(match button {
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
        _ => return None,
    })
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
        Self::mount_with_viewport(view, mockup, VIEWPORT)
    }

    /// Like `mount_with`, with an explicit validated viewport.
    pub fn mount_with_viewport(
        view: &View,
        mockup: Option<&Mockup>,
        viewport: Viewport,
    ) -> Result<(Self, InteractiveDocument), String> {
        viewport.validate()?;
        let tsx = mockup.map_or_else(|| source::build(&view.playlist), |m| m.tsx.clone());
        let entry = BuildPath::try_from(ENTRY.to_owned())?;
        let graph = meari::parse_module_graph(&entry, &BTreeMap::from([(entry.clone(), tsx)]))
            .map_err(|e| format!("{e:?}"))?;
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
            viewport,
            styles.assets,
        )?;
        let session = Self {
            items: view.playlist.len(),
            counts: BTreeMap::new(),
            seek_at: String::new(),
            volume_at: String::new(),
            query_at: String::new(),
            studio: studio::StudioSession::from_view(view),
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
            .map(|b| (*b).to_owned())
            .chain((0..self.items).map(|i| format!("ep{i}")))
            .chain((0..BROWSE_ROWS).map(|i| format!("br{i}")));
        for id in ids {
            let now = count(state.get(&format!("{id}Count")));
            let seen = self.counts.insert(id.clone(), now).unwrap_or_default();
            for _ in seen..now {
                let index = |p: &str| id.strip_prefix(p).and_then(|i| i.parse().ok());
                out.push(match (index("ep"), index("br")) {
                    (Some(i), _) => Command::Item(i),
                    (_, Some(i)) => Command::BrowseItem(i),
                    _ if id == "browseSearch" => Command::BrowseSearch(text(state.get("queryAt"))),
                    _ => viewing_command(&id).unwrap_or(Command::Close),
                });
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
        self.studio.collect(&state, document, &mut out);
        Ok(out)
    }

    /// Clears stale dirty DOM input state when `Controller` updates any controlled Studio input externally.
    pub fn sync_studio_inputs(&mut self, document: &mut InteractiveDocument, view: &View) {
        self.studio.sync_inputs(document, view);
    }

    /// Alias kept for existing PR 2-1 callers/tests.
    pub fn sync_export_path(&mut self, document: &mut InteractiveDocument, view: &View) {
        self.sync_studio_inputs(document, view);
    }

    /// The text typed in the search field (Enter searches it).
    pub fn query(&self) -> &str {
        &self.query_at
    }

    /// The project ID typed in the Studio Export input.
    pub fn export_project(&self) -> &str {
        self.studio.export_project()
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
