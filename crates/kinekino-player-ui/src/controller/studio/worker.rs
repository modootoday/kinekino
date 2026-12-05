//! Async Studio worker off the UI thread with monotonic generation tokens per slot.
use kinekino_core::studio::*;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StudioSlot {
    OverviewDetect,
    QueueList,
    QueueDetail,
    QueueMutate,
    ModelsList,
    ModelsDetail,
    ExportInspect,
    ExportRun,
}

pub enum StudioReply {
    DetectSegments(Result<DetectSegmentsOutcome, StudioError>),
    JobList(Result<JobListSnapshot, StudioError>),
    JobDetail(Result<JobDetail, StudioError>),
    JobMutated(Result<JobDetail, StudioError>),
    ModelList(Result<ModelCatalogSnapshot, StudioError>),
    ModelDetail(Result<ModelDetail, StudioError>),
    ProjectSummary(Result<ProjectExportSummary, StudioError>),
    ProjectExported(Result<ExportProjectReceipt, StudioError>),
}

struct Envelope {
    slot: StudioSlot,
    generation: u64,
    reply: StudioReply,
}

pub struct StudioWorker {
    port: Arc<dyn StudioPort>,
    tx: Sender<Envelope>,
    rx: Receiver<Envelope>,
    seq: u64,
    latest: BTreeMap<StudioSlot, u64>,
    in_flight: BTreeMap<StudioSlot, u64>,
}

impl StudioWorker {
    pub fn new(port: Box<dyn StudioPort>) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            port: Arc::from(port),
            tx,
            rx,
            seq: 0,
            latest: BTreeMap::new(),
            in_flight: BTreeMap::new(),
        }
    }

    pub fn capabilities_sync(&self) -> StudioCapabilities {
        self.port.capabilities()
    }

    pub fn dispatch(
        &mut self,
        slot: StudioSlot,
        call: impl FnOnce(&dyn StudioPort) -> StudioReply + Send + 'static,
    ) {
        self.seq += 1;
        let generation = self.seq;
        self.latest.insert(slot, generation);
        self.in_flight.insert(slot, generation);
        let port = Arc::clone(&self.port);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let reply = call(port.as_ref());
            let _ = tx.send(Envelope {
                slot,
                generation,
                reply,
            });
        });
    }

    pub fn drain(&mut self) -> Vec<StudioReply> {
        let mut out = Vec::new();
        while let Ok(env) = self.rx.try_recv() {
            if self.latest.get(&env.slot) == Some(&env.generation) {
                self.in_flight.remove(&env.slot);
                out.push(env.reply);
            }
        }
        out
    }

    pub fn is_busy(&self) -> bool {
        !self.in_flight.is_empty()
    }
}
