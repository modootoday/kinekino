//! Owned-source non-blocking pipe and child endpoint contracts (ADR 0006).
use super::ownership::SourceCutoffs;
use std::{any::Any, io, sync::Arc};

/// Owned-source argv markers carrying inherited endpoint values and cutoffs.
pub const CONTROL_ARGUMENT: &str = "--owned-source-control=";
pub const DATA_ARGUMENT: &str = "--owned-source-data=";
pub const OPERATION_ARGUMENT: &str = "--owned-source-operation=";
pub const END_ARGUMENT: &str = "--owned-source-end=";

/// Opaque child-side endpoint of an owned source channel (inherited by exactly one child).
pub trait SourceChildEndpoint: Send {
    fn as_any(&self) -> &dyn Any;
}

/// Inherited source endpoints and the cutoffs passed to the child on its argv.
pub struct SourceChildren<'a> {
    pub control: &'a dyn SourceChildEndpoint,
    pub data: &'a dyn SourceChildEndpoint,
    pub cutoffs: SourceCutoffs,
}

/// Completion of one non-blocking pipe operation.
#[derive(Debug, Default)]
pub struct PipeCompletion {
    pub bytes: Vec<u8>,
    pub count: usize,
    pub eof: bool,
    pub cancelled: bool,
}

/// One in-flight non-blocking pipe operation (Windows overlapped I/O, POSIX non-blocking fd).
pub trait PipeOperation: Send {
    /// None while pending.
    fn poll(&mut self) -> Option<io::Result<PipeCompletion>>;
    fn cancel(&mut self) -> io::Result<()>;
    /// The OS no longer references this operation's buffers.
    fn reaped(&self) -> bool;
}

/// Parent- or child-side endpoint of an owned source lane.
pub trait SourcePipe: Send + Sync {
    fn connect(self: Arc<Self>) -> io::Result<Box<dyn PipeOperation>>;
    fn read(self: Arc<Self>, maximum: usize) -> io::Result<Box<dyn PipeOperation>>;
    fn write(self: Arc<Self>, bytes: &[u8]) -> io::Result<Box<dyn PipeOperation>>;
    /// Peer is the expected original endpoint (Windows: pipe client is this process).
    fn verify_peer(&self) -> io::Result<()>;
    fn is_inheritable(&self) -> io::Result<bool>;
    fn as_any(&self) -> &dyn Any;
}

pub struct SourcePipePair {
    pub parent: Arc<dyn SourcePipe>,
    pub child: Box<dyn SourceChildEndpoint>,
    /// Diagnostic name for fixtures (Windows pipe name; None for anonymous socket pairs).
    pub name: Option<String>,
    /// Parent endpoint still needs an asynchronous connect before use.
    pub needs_connect: bool,
}
