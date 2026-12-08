mod asset_artifacts;
mod asset_projects;
mod asset_sources;
mod build_assets;
pub mod capabilities;
mod capture_mutation;
mod card_projects;
pub mod client;
mod clip_projects;
pub mod commands;
mod dispatch;
mod endpoints;
pub mod errors;
pub mod events;
mod package_projection;
mod production;
pub mod queries;
pub(crate) mod schema;
mod schemas;
mod sdk;
mod segment_subject;
#[cfg(test)]
mod tests;

pub use client::{
    ApplicationClient, ApplicationClientHandle, AssetClient, CardClient, ClipClient, EpisodeClient,
    EpisodeTransitionClient, JobBatchClient, JobClient, PlaybackClient, ProjectClient,
    ProposalClient, ReviewClient, SkipSegmentsClient,
};
pub use commands::{Request, RequestContext};
pub use errors::{ApiError, ErrorCode};
pub use sdk::{PlayerSdk, Response};

use endpoints::{
    audio_handoff, catalog, episode_transition, job_batches, jobs, native_session, projects,
};
use production::{clip_sources, export_cards, render_short, snapshot_export};
use schemas::{
    catalog_raw_schema, catalog_response_schema, episode_resolution_schema,
    episode_transition_schema, job_schema, native_response_schema, project_schema,
};

pub const API_VERSION: &str = "1";
