//! Local CLI `--asset-build-config` validation and `PlayerSdk` direct `build_assets` wiring.
use kinekino_player::{
    application::{
        api::{ApiError, ErrorCode, PlayerSdk},
        frame_capture::FrameCapturePort,
        model_review::ReviewStore,
        playback_control::PlaybackControlPort,
        playback_status::PlaybackStatusPort,
        subtitles::storage::SubtitleStorage,
    },
    domain::{frame_capture::is_absolute_local_path, identifiers::valid_sha256},
    infrastructure::asset_build_jobs::{DirectAssetBuilder, OpenedAssetBuildHost},
};
use std::{collections::BTreeMap, path::Path};

fn invalid(message: &str) -> ApiError {
    ApiError::new(ErrorCode::InvalidArgument, message)
}

pub(super) fn validate_options(options: &BTreeMap<&str, &str>) -> Result<(), ApiError> {
    let has_cfg = options.contains_key("--asset-build-config");
    let has_sha = options.contains_key("--asset-build-config-sha256");
    if has_cfg != has_sha {
        return Err(invalid(
            "Asset build configuration requires both --asset-build-config and --asset-build-config-sha256",
        ));
    }
    if let Some(path) = options.get("--asset-build-config") {
        if options.contains_key("--asset-project-root") || options.contains_key("--endpoint") {
            return Err(invalid(
                "Asset build configuration cannot be combined with --asset-project-root or --endpoint",
            ));
        }
        if !is_absolute_local_path(path) {
            return Err(invalid(
                "Asset build config must be an absolute local path without UNC or URL schemes",
            ));
        }
        let sha = options
            .get("--asset-build-config-sha256")
            .copied()
            .unwrap_or("");
        if !valid_sha256(sha) {
            return Err(invalid("Pinned asset build config SHA256 required"));
        }
    }
    Ok(())
}

pub(super) fn configure<
    S: SubtitleStorage,
    D: FrameCapturePort,
    P: PlaybackStatusPort,
    C: PlaybackControlPort,
    R: ReviewStore,
>(
    args: &[String],
    client: PlayerSdk<S, D, P, C, R>,
) -> Result<PlayerSdk<S, D, P, C, R>, ApiError> {
    let Some(path) = args
        .windows(2)
        .find(|pair| pair[0] == "--asset-build-config")
        .map(|pair| pair[1].as_str())
    else {
        return Ok(client);
    };
    let sha = args
        .windows(2)
        .find(|pair| pair[0] == "--asset-build-config-sha256")
        .map(|pair| pair[1].as_str())
        .unwrap_or("");
    let host = OpenedAssetBuildHost::open(Path::new(path), sha)?;
    let direct = DirectAssetBuilder::from_host(&host);
    Ok(client
        .with_shared_asset_project_store(host.projects)
        .with_asset_artifact_inspector(host.artifacts)
        .with_asset_source_archives(host.sources)
        .with_asset_build(direct))
}
