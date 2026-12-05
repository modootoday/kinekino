//! Studio controller state machine: navigation, worker replies, and 4 real workspaces.
mod export;
mod models;
mod overview;
mod queue;
mod worker;

use crate::controller::{Controller, Effect, Engine};
use crate::session::Command;
use kinekino_core::studio::{StudioCapabilities, StudioPort, StudioWorkspace};
use std::path::Path;
use worker::{StudioReply, StudioWorker};

#[derive(Default)]
pub struct StudioState {
    pub(super) worker: Option<StudioWorker>,
    pub(super) capabilities: StudioCapabilities,
    pub(super) queue: queue::QueueState,
    pub(super) models: models::ModelsState,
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

    /// Handles the OS file-save picker reply for Studio Export.
    pub fn export_picked(&mut self, path: Option<&Path>) -> bool {
        export::picked(self, path)
    }

    pub(super) fn apply_studio(&mut self, command: &Command) -> Option<Option<Effect>> {
        match command {
            Command::EnterStudio => {
                self.view.studio.open = true;
                self.view.studio.inspector_open = true;
                self.view.menu_open = false;
                self.view.context_menu = None;
                overview::sync_overview_skip(self);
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
        let before_skip = self.view.studio.overview.skip_summary.clone();
        if self.view.studio.open {
            overview::sync_overview_skip(self);
        }
        let skip_changed = before_skip != self.view.studio.overview.skip_summary;
        let Some(worker) = self.studio.worker.as_mut() else {
            return skip_changed;
        };
        let replies = worker.drain();
        let had_replies = !replies.is_empty();
        for reply in replies {
            match reply {
                StudioReply::DetectSegments(res) => overview::handle_reply(self, res),
                StudioReply::JobList(res) => queue::handle_list(self, res),
                StudioReply::JobDetail(res) => queue::handle_detail(self, res),
                StudioReply::JobMutated(res) => queue::handle_mutated(self, res),
                StudioReply::ModelList(res) => models::handle_list(self, res),
                StudioReply::ModelDetail(res) => models::handle_detail(self, res),
                StudioReply::ProjectSummary(res) => export::handle_summary(self, res),
                StudioReply::ProjectExported(res) => export::handle_exported(self, res),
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
