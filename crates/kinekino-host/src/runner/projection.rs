//! Pure PNG command dispatch that avoids FFmpeg/FFprobe discovery.
use kinekino_player::application::api::{PlayerSdk, Request, Response};

pub(super) fn try_execute_pure_png(request: &Request) -> Option<Response> {
    let is_pure_png = matches!(
        request.command.as_str(),
        "production.export_snapshot"
            | "production.segment_subject"
            | "production.package_projection"
    ) || request.command == "schema"
        && matches!(
            request.payload["command"].as_str(),
            Some(
                "production.export_snapshot"
                    | "production.segment_subject"
                    | "production.package_projection"
            )
        );
    if !is_pure_png {
        return None;
    }
    let client = PlayerSdk::default()
        .with_snapshot_export(kinekino_player::infrastructure::snapshot_export::PngSnapshotExport);
    Some(client.execute(request.clone()))
}
