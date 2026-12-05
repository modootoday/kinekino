//! Local PNG subject segmentation adapter backed by `MockBackend` (PR 1-1 explicit SDK/test path).
pub mod refine;
use crate::{
    application::{
        api::{ApiError, ErrorCode},
        segment_subject::{SubjectSegmentationPort, map_segment_error},
        workspace_read::{AssetReference, MaskReviewState, PixelPoint, SubjectMask},
    },
    domain::{
        api_values::DecimalU64,
        frame_capture::MAX_FRAME_PNG_BYTES,
        segment_subject::{SegmentSubjectReceipt, SegmentSubjectRequest},
    },
    infrastructure::{content_digest, snapshot_export},
};
use kinekino_inference::{
    Consent, ConsentScope, CostGuard,
    executor::{AiJob, SegmentFrame, segment_frame},
    mock::MockBackend,
    settings::Budget,
};
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
};

#[derive(Debug, Clone, Default)]
pub struct MockSubjectSegmentation;

impl SubjectSegmentationPort for MockSubjectSegmentation {
    fn segment(&self, request: &SegmentSubjectRequest) -> Result<SegmentSubjectReceipt, ApiError> {
        request
            .validate()
            .map_err(|message| ApiError::new(ErrorCode::InvalidArgument, message))?;
        let (bytes, source_sha256) = read_verified_source_png(request)?;
        ensure_new_output_path(&request.output_mask_path)?;
        let (width_px, height_px) =
            snapshot_export::inspect_static_png_with_pixel_bytes(&bytes, 8)?;
        let source_pts_us = request.source_pts_us.unwrap_or(DecimalU64(0));

        let mut backend = MockBackend::default();
        let mut guard = CostGuard::new(Budget::default());
        let mut consent = Consent::default();
        consent.grant(ConsentScope::Project, "local-segment", "segment-subject");
        let job = AiJob {
            project: "local-segment",
            job: "segment-subject",
            month: "local",
            model: &request.model,
            confirmed: request.confirmed,
        };
        let frame = SegmentFrame {
            png: &bytes,
            width_px,
            height_px,
            source_pts_us: source_pts_us.0,
        };
        let outcome = segment_frame(&mut backend, &mut guard, &consent, &job, &frame, &|| false)
            .map_err(map_segment_error)?;

        let (output_mask_bytes, output_mask_sha256) =
            content_digest::sha256(&mut Cursor::new(&outcome.mask_png), MAX_FRAME_PNG_BYTES)?;
        kinekino_core::file_publication::publish(&request.output_mask_path, &outcome.mask_png)?;

        let provenance = outcome.spend.provenance.first();
        let polygon_px = outcome.polygon_px.map(|pts| {
            pts.into_iter()
                .map(|p| PixelPoint { x: p.x, y: p.y })
                .collect()
        });
        let subject = SubjectMask {
            track_id: "subject-001".into(),
            polygon_px,
            alpha_asset: Some(AssetReference {
                asset_id: output_mask_sha256.clone(),
                path: request.output_mask_path.clone(),
            }),
            review_state: MaskReviewState::Unreviewed,
        };
        Ok(SegmentSubjectReceipt {
            source_path: request.source_path.clone(),
            source_sha256,
            output_mask_path: request.output_mask_path.clone(),
            output_mask_sha256,
            output_mask_bytes,
            width_px: outcome.width_px,
            height_px: outcome.height_px,
            source_pts_us,
            coverage: outcome.coverage,
            subject,
            backend: provenance.map_or_else(|| "mock".into(), |p| p.backend.clone()),
            model: provenance.map_or_else(|| request.model.clone(), |p| p.model.clone()),
            cost_estimate_usd: outcome.spend.cost_usd,
        })
    }
}

fn read_verified_source_png(
    request: &SegmentSubjectRequest,
) -> Result<(Vec<u8>, String), ApiError> {
    let source_meta = Path::new(&request.source_path)
        .symlink_metadata()
        .map_err(kinekino_core::file_publication::io_error)?;
    if source_meta.file_type().is_symlink() {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Symlink PNG sources are unsupported",
        ));
    }
    let source = Path::new(&request.source_path)
        .canonicalize()
        .map_err(kinekino_core::file_publication::io_error)?;
    if source.to_string_lossy().starts_with(r"\\?\UNC\") {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Network PNG sources are unsupported",
        ));
    }
    let file = File::open(source).map_err(kinekino_core::file_publication::io_error)?;
    if !file
        .metadata()
        .map_err(kinekino_core::file_publication::io_error)?
        .is_file()
    {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Source must be a regular PNG file",
        ));
    }
    let mut bytes = Vec::new();
    file.take(MAX_FRAME_PNG_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(kinekino_core::file_publication::io_error)?;
    if bytes.len() as u64 > MAX_FRAME_PNG_BYTES {
        return Err(ApiError::new(
            ErrorCode::ResourceExhausted,
            "Source PNG exceeds frame byte budget",
        ));
    }
    let (_, source_sha256) = content_digest::sha256(&mut Cursor::new(&bytes), MAX_FRAME_PNG_BYTES)?;
    if let Some(expected) = &request.expected_source_sha256
        && &source_sha256 != expected
    {
        return Err(ApiError::new(
            ErrorCode::RevisionConflict,
            "Source PNG no longer matches expected_source_sha256",
        ));
    }
    Ok((bytes, source_sha256))
}

fn ensure_new_output_path(output_mask_path: &str) -> Result<(), ApiError> {
    if Path::new(output_mask_path).symlink_metadata().is_ok() {
        return Err(ApiError::new(
            ErrorCode::RevisionConflict,
            "Output mask already exists; choose a new path",
        ));
    }
    let parent = Path::new(output_mask_path)
        .parent()
        .ok_or_else(|| {
            ApiError::new(
                ErrorCode::InvalidArgument,
                "Output must name a new PNG file",
            )
        })?
        .canonicalize()
        .map_err(kinekino_core::file_publication::io_error)?;
    if parent.to_string_lossy().starts_with(r"\\?\UNC\") {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Network PNG outputs are unsupported",
        ));
    }
    Ok(())
}
