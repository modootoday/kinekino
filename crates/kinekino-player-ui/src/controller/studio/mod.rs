//! Studio controller state machine: navigation, worker replies, and real workspaces.
mod asset2d;
mod cards;
mod export;
mod frame;
mod models;
mod overview;
mod projection;
mod queue;
mod short;
mod subject;
mod subtitles;
mod worker;

use crate::controller::{Controller, Effect, Engine};
use crate::session::Command;
use kinekino_core::playback::SkipRange;
use kinekino_core::studio::{StudioCapabilities, StudioPort, StudioWorkspace};
use std::path::Path;
use worker::{StudioReply, StudioWorker};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioFilePick {
    ExportOutput,
    SpeechTranscriptIn,
    SpeechSubtitleOut,
    CorrectionExportOut,
    ConvertInput,
    ConvertOutput,
    FrameCaptureOut,
    SnapshotSourceIn,
    SnapshotOut,
    CardsFrameIn,
    CardsReviewPngOut,
    SubjectSourceIn,
    SubjectMaskOut,
    Asset2dSourceIn,
    Asset2dMaskIn,
    ProjRgbIn,
    ProjMaskIn,
    ProjDepthIn,
    ProjOutDir,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioFilePickRequest {
    pub purpose: StudioFilePick,
    pub default_dir: Option<String>,
    pub default_name: String,
    pub save: bool,
}

#[derive(Default)]
pub struct StudioState {
    pub(super) worker: Option<StudioWorker>,
    pub(super) capabilities: StudioCapabilities,
    pub(super) queue: queue::QueueState,
    pub(super) models: models::ModelsState,
    pub(super) last_skip_range: Option<SkipRange>,
}

impl<E: Engine> Controller<E> {
    /// Connects the OS-neutral Studio SDK/Jobs port composed in `kinekino-app`.
    pub fn with_studio(mut self, port: Box<dyn StudioPort>) -> Self {
        let worker = StudioWorker::new(port);
        let caps = worker.capabilities_sync();
        self.view.studio.capabilities = caps.clone();
        self.studio.capabilities = caps;
        self.studio.worker = Some(worker);
        self
    }

    /// Handles the OS file-save picker reply for Studio Export (legacy alias).
    pub fn export_picked(&mut self, path: Option<&Path>) -> bool {
        export::picked(self, path)
    }

    /// Handles OS file picker replies for Studio views.
    pub fn studio_file_picked(&mut self, purpose: StudioFilePick, path: Option<&Path>) -> bool {
        match purpose {
            StudioFilePick::ExportOutput => export::picked(self, path),
            other => {
                let Some(p) = path else {
                    return false;
                };
                subtitles::file_picked(self, other, path)
                    || subject::file_picked(self, other, p)
                    || frame::file_picked(self, other, p)
                    || cards::file_picked(self, other, p)
                    || asset2d::file_picked(self, other, p)
                    || projection::file_picked(self, other, p)
            }
        }
    }

    pub(super) fn apply_studio(&mut self, command: &Command) -> Option<Option<Effect>> {
        if let Some(res) = subtitles::apply(self, command) {
            return Some(res);
        }
        match command {
            Command::StudioFrame(cmd) => Some(frame::apply(self, cmd)),
            Command::StudioShort(cmd) => {
                short::apply(self, cmd);
                Some(None)
            }
            Command::StudioCards(cmd) => Some(cards::apply(self, cmd)),
            Command::StudioSubject(cmd) => Some(subject::apply(self, cmd)),
            Command::StudioAsset2d(cmd) => Some(asset2d::apply(self, cmd)),
            Command::StudioProjection(cmd) => Some(projection::apply(self, cmd)),
            Command::EnterStudio => {
                self.view.studio.open = true;
                self.view.studio.inspector_open = true;
                self.view.menu_open = false;
                self.view.context_menu = None;
                overview::sync_overview_skip(self);
                subtitles::sync_live_cue(self);
                Some(None)
            }
            Command::ExitStudio => {
                self.view.studio.open = false;
                self.view.studio.queue_footer_open = false;
                Some(None)
            }
            Command::StudioNav(ws) => {
                self.view.studio.workspace = *ws;
                match ws {
                    StudioWorkspace::Overview => overview::sync_overview_skip(self),
                    StudioWorkspace::Subtitles => subtitles::on_open(self),
                    StudioWorkspace::Subject => subject::on_open(self),
                    StudioWorkspace::Short => short::on_open(self),
                    StudioWorkspace::Cards => cards::on_open(self),
                    StudioWorkspace::Queue if !self.view.studio.queue.loaded => {
                        queue::refresh(self)
                    }
                    StudioWorkspace::Models if !self.view.studio.models.loaded => {
                        models::refresh(self)
                    }
                    _ => {}
                }
                Some(None)
            }
            Command::StudioToggleInspector => {
                self.view.studio.inspector_open = !self.view.studio.inspector_open;
                Some(None)
            }
            Command::StudioToggleQueueDrawer => {
                self.view.studio.queue_footer_open = !self.view.studio.queue_footer_open;
                Some(None)
            }
            Command::StudioOverviewDetect => {
                overview::detect_segments(self);
                Some(None)
            }
            Command::StudioSkipStartChanged(s) => {
                self.view.studio.overview.skip_start_input = s.clone();
                Some(None)
            }
            Command::StudioSkipEndChanged(s) => {
                self.view.studio.overview.skip_end_input = s.clone();
                Some(None)
            }
            Command::StudioSkipSetRange {
                start_text,
                end_text,
            } => {
                self.set_skip_range_text(start_text, end_text);
                overview::sync_overview_skip(self);
                Some(None)
            }
            Command::StudioSkipSaveInput => {
                let s = self.view.studio.overview.skip_start_input.clone();
                let e = self.view.studio.overview.skip_end_input.clone();
                self.set_skip_range_text(&s, &e);
                overview::sync_overview_skip(self);
                Some(None)
            }
            Command::StudioSkipPreview => {
                self.preview_skip();
                overview::sync_overview_skip(self);
                Some(None)
            }
            Command::StudioSkipJumpStart => {
                self.jump_skip_edge(false);
                overview::sync_overview_skip(self);
                Some(None)
            }
            Command::StudioSkipJumpEnd => {
                self.jump_skip_edge(true);
                overview::sync_overview_skip(self);
                Some(None)
            }
            Command::StudioQueueRefresh => {
                queue::refresh(self);
                Some(None)
            }
            Command::StudioQueueFilter(f) => {
                queue::set_filter(self, *f);
                Some(None)
            }
            Command::StudioQueueSelect(idx) => {
                queue::select(self, *idx);
                Some(None)
            }
            Command::StudioQueueCancel => {
                queue::cancel(self);
                Some(None)
            }
            Command::StudioQueueRetry => {
                queue::retry(self);
                Some(None)
            }
            Command::StudioModelsRefresh => {
                models::refresh(self);
                Some(None)
            }
            Command::StudioModelsFilterTask(task) => {
                models::filter_task(self, task.clone());
                Some(None)
            }
            Command::StudioModelsSearch(q) => {
                models::search(self, q.clone());
                Some(None)
            }
            Command::StudioModelsSelect(idx) => {
                models::select(self, *idx);
                Some(None)
            }
            Command::StudioModelsVerify => {
                models::verify(self);
                Some(None)
            }
            Command::StudioExportInspect(id) => {
                export::inspect(self, id.clone());
                Some(None)
            }
            Command::StudioExportBrowsePath => Some(Some(export::browse(self))),
            Command::StudioExportPathChanged(path) => {
                export::set_path(self, path.clone());
                Some(None)
            }
            Command::StudioExportRun => {
                export::run(self);
                Some(None)
            }
            _ => None,
        }
    }

    pub(super) fn poll_studio(&mut self) -> bool {
        let before = (
            self.view.studio.overview.skip_summary.clone(),
            self.view.studio.overview.skip_clock.clone(),
            self.view.studio.subtitles.live_cue.clone(),
        );
        if self.view.studio.open {
            overview::sync_overview_skip(self);
            subtitles::sync_live_cue(self);
        }
        let skip_changed = before
            != (
                self.view.studio.overview.skip_summary.clone(),
                self.view.studio.overview.skip_clock.clone(),
                self.view.studio.subtitles.live_cue.clone(),
            );
        let Some(worker) = self.studio.worker.as_mut() else {
            return skip_changed;
        };
        let replies = worker.drain();
        let had_replies = !replies.is_empty();
        for reply in replies {
            let Some(reply) = subtitles::handle_reply(self, reply) else {
                continue;
            };
            let Some(reply) = short::handle_reply(self, reply) else {
                continue;
            };
            let Some(reply) = cards::handle_reply(self, reply) else {
                continue;
            };
            let Some(reply) = subject::handle_reply(self, reply) else {
                continue;
            };
            let Some(reply) = asset2d::handle_reply(self, reply) else {
                continue;
            };
            let Some(reply) = projection::handle_reply(self, reply) else {
                continue;
            };
            match reply {
                StudioReply::DetectSegments(res) => overview::handle_reply(self, res),
                StudioReply::JobList(res) => queue::handle_list(self, res),
                StudioReply::JobDetail(res) => queue::handle_detail(self, res),
                StudioReply::JobMutated(res) => queue::handle_mutated(self, res),
                StudioReply::ModelList(res) => models::handle_list(self, res),
                StudioReply::ModelDetail(res) => models::handle_detail(self, res),
                StudioReply::ProjectSummary(res) => export::handle_summary(self, res),
                StudioReply::ProjectExported(res) => export::handle_exported(self, res),
                StudioReply::FrameCaptured(res) => frame::handle_captured(self, res),
                StudioReply::FramePngInspected(res) => frame::handle_png_inspected(self, res),
                StudioReply::SnapshotExported(res) => frame::handle_snapshot_exported(self, res),
                _ => {}
            }
        }
        let busy = self
            .studio
            .worker
            .as_ref()
            .is_some_and(StudioWorker::is_busy);
        let busy_changed = std::mem::replace(&mut self.view.studio.busy, busy) != busy;
        skip_changed || had_replies || busy_changed
    }
}
