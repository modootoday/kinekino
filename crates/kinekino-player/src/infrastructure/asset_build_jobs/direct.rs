//! Direct synchronous `production.build_assets` adapter backed by pinned host catalogs.
use super::*;
use crate::infrastructure::native_immutable_publication;

#[derive(Clone)]
pub struct DirectAssetBuilder {
    config: Arc<AssetBuildHostConfig>,
    projects: Arc<AssetProjectFiles>,
    inputs: Arc<FixedAssetInputs>,
    artifact_root: PathBuf,
    _producer_guards: Arc<Vec<std::fs::File>>,
    _host_guards: Arc<Vec<std::fs::File>>,
}

impl DirectAssetBuilder {
    pub fn from_host(host: &OpenedAssetBuildHost) -> Self {
        Self {
            config: host.config.clone(),
            projects: host.project_files.clone(),
            inputs: host.inputs.clone(),
            artifact_root: host.config.artifact_root.clone(),
            _producer_guards: host.producer_guards.clone(),
            _host_guards: host.host_guards.clone(),
        }
    }
}

impl AssetBuildPort for DirectAssetBuilder {
    fn build(
        &self,
        request: &BuildAssetsRequest,
        control: &dyn MutationControl,
    ) -> Result<AssetBuildReceipt, ApiError> {
        request.validate()?;
        control.checkpoint()?;
        let bundle_req = request.as_bundle_request();
        let captured = capture(self.projects.as_ref(), &bundle_req, control)?;
        for unit in &captured.plan().units {
            control.checkpoint()?;
            let selected = captured
                .publication()
                .document
                .frame_request(&unit.frame_id, &unit.layer_id)
                .map_err(|_| error(ErrorCode::SourceExpired, "Captured asset selection changed"))?;
            if matches!(
                selected.review,
                AssetMaskReview::UnreviewedAcknowledged { .. }
            ) && request.acknowledge_unreviewed_masks == Some(false)
            {
                return Err(error(
                    ErrorCode::NeedsInput,
                    "Explicit unreviewed mask acknowledgement is required",
                ));
            }
            validate_unit_catalog(&self.config, &selected)?;
        }
        let mut builder = AssetBundleOutputBuilder::new(&captured);
        for index in 0..captured.plan().units.len() {
            control.checkpoint()?;
            builder.push(
                captured
                    .render_frame(index, self.inputs.as_ref(), &RustAssetRaster, control)?
                    .encode(&RustAssetLayerEncoder, control)?,
                control,
            )?;
        }
        let prepared = builder.finish(&RustAssetRaster, control)?;
        let short_sha = &request.project.publication_sha256[..12];
        let artifact_id = format!(
            "asset-{}-r{}-{}",
            request.project.document_id, request.project.publication_revision.0, short_sha
        );
        let out_dir = self.artifact_root.join(&artifact_id);
        std::fs::create_dir(&out_dir).map_err(kinekino_core::file_publication::io_error)?;
        let mut emitted_files = Vec::new();
        for file in prepared.files() {
            control.checkpoint()?;
            let emit = if file.descriptor.name == "manifest.json" {
                request.outputs.manifest_json
            } else if file.descriptor.name.ends_with(".mask.png") {
                request.outputs.mask_png
            } else if file.descriptor.name.ends_with(".png") {
                request.outputs.rgba_png
            } else {
                false
            };
            if emit {
                let _ = native_immutable_publication::publish_retained(
                    &out_dir,
                    &file.descriptor.name,
                    file.contents,
                )?;
                emitted_files.push(file.descriptor.clone());
            }
        }
        Ok(AssetBuildReceipt {
            schema_version: "asset-build-receipt/1".into(),
            artifact_id,
            output_dir: out_dir.to_string_lossy().into_owned(),
            manifest_sha256: request
                .outputs
                .manifest_json
                .then(|| prepared.manifest_file().sha256.clone()),
            emitted_files,
            manifest: prepared.manifest().clone(),
            outputs: request.outputs,
            quality_approved: false,
            colorimetry_verified: false,
        })
    }
}
