//! Direct synchronous `production.build_assets` adapter backed by pinned host catalogs.
use super::*;
use crate::infrastructure::native_immutable_publication;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_STAGE: AtomicU64 = AtomicU64::new(0);

struct StageDirGuard(Option<PathBuf>);

impl StageDirGuard {
    fn disarm(&mut self) {
        self.0 = None;
    }
}

impl Drop for StageDirGuard {
    fn drop(&mut self) {
        if let Some(dir) = self.0.take() {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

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
        let captured = capture(self.projects.as_ref(), request, control)?;
        for unit in &captured.plan().units {
            control.checkpoint()?;
            let selected = captured
                .publication()
                .document
                .frame_request(&unit.frame_id, &unit.layer_id)
                .map_err(|_| error(ErrorCode::SourceExpired, "Captured asset selection changed"))?;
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
        if std::fs::symlink_metadata(&out_dir).is_ok() {
            return Err(error(
                ErrorCode::RevisionConflict,
                "Output already exists; choose a new path",
            ));
        }
        let stage_dir = self.artifact_root.join(format!(
            ".asset-direct-{}-{}",
            std::process::id(),
            NEXT_STAGE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&stage_dir).map_err(kinekino_core::file_publication::io_error)?;
        let mut stage_guard = StageDirGuard(Some(stage_dir.clone()));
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
                    &stage_dir,
                    &file.descriptor.name,
                    file.contents,
                )?;
                emitted_files.push(file.descriptor.clone());
            }
        }
        control.checkpoint()?;
        if std::fs::symlink_metadata(&out_dir).is_ok() {
            return Err(error(
                ErrorCode::RevisionConflict,
                "Output already exists; choose a new path",
            ));
        }
        std::fs::rename(&stage_dir, &out_dir).map_err(|err| {
            if err.kind() == std::io::ErrorKind::DirectoryNotEmpty {
                error(
                    ErrorCode::RevisionConflict,
                    "Output already exists; choose a new path",
                )
            } else {
                kinekino_core::file_publication::io_error(err)
            }
        })?;
        stage_guard.disarm();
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
