use kinekino_core::studio::*;

struct DefaultOnlyPort;

impl StudioPort for DefaultOnlyPort {
    fn capabilities(&self) -> StudioCapabilities {
        StudioCapabilities::default()
    }
    fn detect_segments(&self, _: Option<&str>) -> Result<DetectSegmentsOutcome, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn list_jobs(&self, _: usize) -> Result<JobListSnapshot, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn get_job(&self, _: &str) -> Result<JobDetail, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn cancel_job(&self, _: &str, _: u64) -> Result<JobDetail, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn retry_job(&self, _: &str, _: u64) -> Result<JobDetail, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn list_models(&self, _: Option<&str>) -> Result<ModelCatalogSnapshot, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn inspect_model(&self, _: &str, _: &str) -> Result<ModelDetail, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn verify_model(&self, _: &str, _: &str, _: &str, _: u64) -> Result<ModelDetail, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn inspect_project(
        &self,
        _: &str,
        _: Option<u64>,
    ) -> Result<ProjectExportSummary, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn export_project(
        &self,
        _: &ExportProjectRequest,
    ) -> Result<ExportProjectReceipt, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn preview_subtitle_convert(
        &self,
        _: &ConvertSubtitlesRequest,
    ) -> Result<ConvertSubtitlesPreview, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn convert_subtitles(
        &self,
        _: &ConvertSubtitlesRequest,
    ) -> Result<ConvertSubtitlesReceipt, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn subtitles_from_transcript(
        &self,
        _: &TranscriptToSubtitlesRequest,
    ) -> Result<TranscriptToSubtitlesReceipt, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn list_correction_proposals(&self) -> Result<CorrectionProposalList, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn inspect_proposal(&self, _: &str) -> Result<CorrectionProposalDetail, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn edit_proposal_cues(
        &self,
        _: &EditProposalCuesRequest,
    ) -> Result<CorrectionProposalDetail, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn accept_proposal(
        &self,
        _: &str,
        _: u64,
        _: u64,
    ) -> Result<ProposalAcceptanceSummary, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn export_accepted_subtitles(
        &self,
        _: &ExportAcceptedSubtitlesRequest,
    ) -> Result<ExportAcceptedSubtitlesReceipt, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
    fn read_subtitle_preview(&self, _: &str, _: usize) -> Result<String, StudioError> {
        Err(StudioError::unsupported("unconfigured"))
    }
}

#[test]
fn pr2_4_capabilities_and_port_defaults_are_unsupported_and_workspaces_enabled() {
    assert!(StudioWorkspace::Subject.is_implemented());
    assert!(StudioWorkspace::Asset2d.is_implemented());
    assert!(StudioWorkspace::Projection.is_implemented());
    assert!(!StudioWorkspace::Download.is_implemented());

    let port = DefaultOnlyPort;
    let caps = port.capabilities();
    assert!(!caps.subject_segmentation);
    assert!(!caps.subject_mask_refine);
    assert!(!caps.asset_projects);
    assert!(!caps.asset_build_direct);
    assert!(!caps.asset_build_job);
    assert!(!caps.asset2d_preview);
    assert!(!caps.projection_packaging);
    assert!(!caps.projection_mock_depth);
    assert!(!caps.projection_full_3d_research);

    assert_eq!(
        port.segment_subject(&SegmentSubjectRequestDto {
            source_path: "/tmp/src.png".into(),
            expected_source_sha256: None,
            output_mask_path: "/tmp/mask.png".into(),
            model: "mock/segment".into(),
            source_pts_us: None,
            confirmed: false,
        })
        .unwrap_err()
        .code,
        "unsupported"
    );
    assert_eq!(
        port.refine_subject_mask(&RefineSubjectMaskRequest {
            source_path: "/tmp/src.png".into(),
            expected_source_sha256: None,
            base_mask_path: None,
            output_mask_path: None,
            strokes: Vec::new(),
            view_mode: SubjectViewMode::Composite,
            show_outline: true,
        })
        .unwrap_err()
        .code,
        "unsupported"
    );
    assert_eq!(
        port.preview_asset2d(&PreviewAsset2dRequest {
            source_path: "/tmp/src.png".into(),
            mask_path: "/tmp/mask.png".into(),
            layers: Vec::new(),
            view_mode: Asset2dViewMode::Composite,
            verify_recomposition: true,
        })
        .unwrap_err()
        .code,
        "unsupported"
    );
    assert_eq!(
        port.inspect_asset_project("doc-1", None).unwrap_err().code,
        "unsupported"
    );
    assert_eq!(
        port.save_asset_project(&SaveAssetProjectRequest {
            document_id: "doc-1".into(),
            expected_publication_revision: 1,
            next_edit_revision: 2,
            layers: Vec::new(),
        })
        .unwrap_err()
        .code,
        "unsupported"
    );
    let build_req = BuildAssetsRequestDto {
        document_id: "doc-1".into(),
        publication_revision: 1,
        publication_sha256: "a".repeat(64),
        missing_frames: AssetMissingFramePolicyDto::Fail,
        review_artifact_only: true,
        outputs: AssetOutputSelectionDto::default(),
        acknowledge_unreviewed_masks: Some(true),
        idempotency_key: None,
    };
    assert_eq!(
        port.build_assets_direct(&build_req).unwrap_err().code,
        "unsupported"
    );
    assert_eq!(
        port.submit_build_assets_job(&build_req).unwrap_err().code,
        "unsupported"
    );
    assert_eq!(
        port.preview_projection(&PreviewProjectionRequest {
            source_rgb_path: "/tmp/rgb.png".into(),
            expected_source_rgb_sha256: None,
            source_mask_path: None,
            expected_source_mask_sha256: None,
            sub_mode: ProjectionSubModeDto::ProjectionPackage,
            view_mode: ProjectionViewModeDto::Projection,
            geometry_mode: ProjectionGeometryModeDto::ConstrainedDepthMesh,
            depth_source: ProjectionDepthSourceDto::ManualPlaneOnly,
            invert_depth: false,
            range_min: 0.0,
            range_max: 1.0,
            plane_count: 1,
            grid_step: 1,
            discontinuity_threshold: 0.15,
            metric_bounds_meters: None,
            camera: ProjectionCameraDto::default(),
            show_hole_hatch: true,
            alpha_mode: ProjectionAlphaModeDto::Blend,
            opacity: 1.0,
            full_3d: false,
            rigging: false,
        })
        .unwrap_err()
        .code,
        "unsupported"
    );
    assert_eq!(
        port.package_projection(&PackageProjectionRequestDto {
            source_rgb_path: "/tmp/rgb.png".into(),
            expected_source_rgb_sha256: None,
            source_mask_path: None,
            expected_source_mask_sha256: None,
            output_dir: "/tmp/out".into(),
            sub_mode: ProjectionSubModeDto::ProjectionPackage,
            geometry_mode: ProjectionGeometryModeDto::ConstrainedDepthMesh,
            depth_source: ProjectionDepthSourceDto::ManualPlaneOnly,
            invert_depth: false,
            range_min: 0.0,
            range_max: 1.0,
            plane_count: 1,
            grid_step: 1,
            discontinuity_threshold: 0.15,
            metric_bounds_meters: None,
            camera: ProjectionCameraDto::default(),
            alpha_mode: ProjectionAlphaModeDto::Blend,
            opacity: 1.0,
            source_pts_us: None,
            source_rotation_deg: 0,
            confirmed: false,
            full_3d: false,
            rigging: false,
            vertex_budget: None,
        })
        .unwrap_err()
        .code,
        "unsupported"
    );
}
