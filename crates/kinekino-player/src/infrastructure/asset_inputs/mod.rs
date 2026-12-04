//! Fixed host catalogs only. Requests select immutable pins, never arbitrary paths.
mod png_samples;
#[cfg(test)]
mod tests;
use crate::{
    application::{
        api::{ApiError, ErrorCode},
        asset_generation::*,
        review_source::MutationControl,
    },
    domain::{asset_generation::*, frame_capture::MAX_FRAME_PNG_BYTES},
    infrastructure::{immutable_storage_paths as paths, snapshot_export},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixedAssetImage {
    pub pin: AssetImagePin,
    pub path: PathBuf,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixedObservedFrame {
    pub pin: AssetImagePin,
    pub path: PathBuf,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixedAssetMask {
    pub pin: AssetMaskPin,
    pub path: PathBuf,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixedAssetReview {
    pub record: AssetBlobPin,
    pub mask: AssetMaskPin,
    pub usable: bool,
}
pub struct FixedAssetInputs {
    images: BTreeMap<String, FixedAssetImage>,
    observed_frames: BTreeMap<String, FixedObservedFrame>,
    masks: BTreeMap<String, FixedAssetMask>,
    reviews: BTreeMap<String, FixedAssetReview>,
}
pub struct NativeAssetImage {
    original_png: Vec<u8>,
    pin: AssetImagePin,
    rgba: Vec<u8>,
    _guards: Vec<File>,
}
pub struct NativeAssetMask {
    original_png: Vec<u8>,
    pin: AssetMaskPin,
    coverage: Vec<u8>,
    _guards: Vec<File>,
}
pub struct NativeAssetReview {
    record: AssetBlobPin,
    mask: AssetMaskPin,
    usable: bool,
}
impl AssetImageLease for NativeAssetImage {
    fn original_png(&self) -> Option<&[u8]> {
        Some(&self.original_png)
    }
    fn pin(&self) -> &AssetImagePin {
        &self.pin
    }
    fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}
impl AssetMaskLease for NativeAssetMask {
    fn original_png(&self) -> Option<&[u8]> {
        Some(&self.original_png)
    }
    fn pin(&self) -> &AssetMaskPin {
        &self.pin
    }
    fn coverage(&self) -> &[u8] {
        &self.coverage
    }
}
impl AssetReviewLease for NativeAssetReview {
    fn record(&self) -> &AssetBlobPin {
        &self.record
    }
    fn mask(&self) -> &AssetMaskPin {
        &self.mask
    }
    fn usable(&self) -> bool {
        self.usable
    }
}
fn changed() -> ApiError {
    ApiError::new(
        ErrorCode::SourceExpired,
        "Fixed asset input differs from its original pin",
    )
}
fn unsupported(message: &str) -> ApiError {
    ApiError::new(ErrorCode::Unsupported, message)
}
fn read_original(
    path: &Path,
    pin: &AssetBlobPin,
    control: &dyn MutationControl,
) -> Result<(Vec<u8>, Vec<File>), ApiError> {
    control.checkpoint()?;
    let parent = path.parent().ok_or_else(changed)?;
    let (_, mut guards) = paths::root(parent)?;
    let mut file = paths::file(path)?;
    if file
        .metadata()
        .map_err(kinekino_core::file_publication::io_error)?
        .len()
        > MAX_FRAME_PNG_BYTES
    {
        return Err(ApiError::new(
            ErrorCode::ResourceExhausted,
            "Asset PNG byte limit exceeded",
        ));
    }
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 65536];
    loop {
        control.checkpoint()?;
        let count = file
            .read(&mut chunk)
            .map_err(kinekino_core::file_publication::io_error)?;
        if count == 0 {
            break;
        }
        if bytes.len() as u64 + count as u64 > MAX_FRAME_PNG_BYTES {
            return Err(ApiError::new(
                ErrorCode::ResourceExhausted,
                "Asset PNG byte limit exceeded",
            ));
        }
        bytes.extend_from_slice(&chunk[..count]);
    }
    if kinekino_media_contracts::hex_lower(Sha256::digest(&bytes)) != pin.sha256 {
        return Err(changed());
    }
    control.checkpoint()?;
    guards.push(file);
    Ok((bytes, guards))
}
fn validate_observed_frames(
    images: &BTreeMap<String, FixedAssetImage>,
    observed_frames: &BTreeMap<String, FixedObservedFrame>,
) -> Result<(), ApiError> {
    if images.len() + observed_frames.len() > 4096 {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Asset image/observed frame catalog counts exceed limit",
        ));
    }
    for (id, frame) in observed_frames {
        frame
            .pin
            .validate()
            .map_err(|message| ApiError::new(ErrorCode::InvalidArgument, message))?;
        if id != &frame.pin.blob.artifact_id
            || !matches!(frame.pin.origin, AssetFrameOrigin::ObservedVideo { .. })
            || !frame.path.is_absolute()
        {
            return Err(changed());
        }
    }
    Ok(())
}
fn validate_reviews(
    masks: &BTreeMap<String, FixedAssetMask>,
    reviews: &BTreeMap<String, FixedAssetReview>,
) -> Result<(), ApiError> {
    if reviews.len() > 4096 {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Asset review catalog count exceeded",
        ));
    }
    for (id, review) in reviews {
        review
            .record
            .validate()
            .map_err(|message| ApiError::new(ErrorCode::InvalidArgument, message))?;
        review
            .mask
            .validate()
            .map_err(|message| ApiError::new(ErrorCode::InvalidArgument, message))?;
        if id != &review.record.artifact_id
            || masks
                .get(&review.mask.blob.artifact_id)
                .is_none_or(|mask| mask.pin != review.mask)
        {
            return Err(changed());
        }
    }
    Ok(())
}
impl FixedAssetInputs {
    pub fn new(
        images: BTreeMap<String, FixedAssetImage>,
        masks: BTreeMap<String, FixedAssetMask>,
    ) -> Result<Self, ApiError> {
        Self::open_catalog(images, BTreeMap::new(), masks, BTreeMap::new())
    }
    pub fn open_catalog(
        images: BTreeMap<String, FixedAssetImage>,
        observed_frames: BTreeMap<String, FixedObservedFrame>,
        masks: BTreeMap<String, FixedAssetMask>,
        reviews: BTreeMap<String, FixedAssetReview>,
    ) -> Result<Self, ApiError> {
        if (images.is_empty() && observed_frames.is_empty())
            || images.len() + observed_frames.len() > 4096
            || masks.len() > 4096
        {
            return Err(ApiError::new(
                ErrorCode::InvalidArgument,
                "Asset catalog counts must be bounded and images nonempty",
            ));
        }
        for (id, image) in &images {
            image
                .pin
                .validate()
                .map_err(|message| ApiError::new(ErrorCode::InvalidArgument, message))?;
            if id != &image.pin.blob.artifact_id || !image.path.is_absolute() {
                return Err(changed());
            }
        }
        validate_observed_frames(&images, &observed_frames)?;
        for (id, mask) in &masks {
            mask.pin
                .validate()
                .map_err(|message| ApiError::new(ErrorCode::InvalidArgument, message))?;
            let source_matches = images
                .get(&mask.pin.source.blob.artifact_id)
                .is_some_and(|image| image.pin == mask.pin.source)
                || observed_frames
                    .get(&mask.pin.source.blob.artifact_id)
                    .is_some_and(|frame| frame.pin == mask.pin.source);
            if id != &mask.pin.blob.artifact_id || !mask.path.is_absolute() || !source_matches {
                return Err(changed());
            }
        }
        validate_reviews(&masks, &reviews)?;
        Ok(Self {
            images,
            observed_frames,
            masks,
            reviews,
        })
    }
    pub fn with_observed_frames(
        mut self,
        observed_frames: BTreeMap<String, FixedObservedFrame>,
    ) -> Result<Self, ApiError> {
        validate_observed_frames(&self.images, &observed_frames)?;
        self.observed_frames = observed_frames;
        Ok(self)
    }
    pub fn with_reviews(
        mut self,
        reviews: BTreeMap<String, FixedAssetReview>,
    ) -> Result<Self, ApiError> {
        validate_reviews(&self.masks, &reviews)?;
        self.reviews = reviews;
        Ok(self)
    }
}
impl AssetInputAdmission for FixedAssetInputs {
    type Image = NativeAssetImage;
    type Mask = NativeAssetMask;
    type Review = NativeAssetReview;
    fn open_image(
        &self,
        pin: &AssetImagePin,
        control: &dyn MutationControl,
    ) -> Result<Self::Image, ApiError> {
        let (entry_pin, entry_path) = match &pin.origin {
            AssetFrameOrigin::StaticPng => {
                let entry = self
                    .images
                    .get(&pin.blob.artifact_id)
                    .filter(|entry| entry.pin == *pin)
                    .ok_or_else(changed)?;
                (&entry.pin, &entry.path)
            }
            AssetFrameOrigin::ObservedVideo { .. } => {
                if self.observed_frames.is_empty() {
                    return Err(unsupported(
                        "Observed video assets require an original frame-observation resolver",
                    ));
                }
                match self.observed_frames.get(&pin.blob.artifact_id) {
                    Some(entry) if entry.pin == *pin => (&entry.pin, &entry.path),
                    Some(_) => return Err(changed()),
                    None if self.images.contains_key(&pin.blob.artifact_id) => {
                        return Err(unsupported(
                            "Observed video assets require an original frame-observation resolver",
                        ));
                    }
                    None => return Err(changed()),
                }
            }
        };
        let (bytes, guards) = read_original(entry_path, &pin.blob, control)?;
        let rgba = png_samples::image(&bytes, pin.width, pin.height, control)?;
        Ok(NativeAssetImage {
            original_png: bytes,
            pin: entry_pin.clone(),
            rgba,
            _guards: guards,
        })
    }
    fn open_mask(
        &self,
        pin: &AssetMaskPin,
        control: &dyn MutationControl,
    ) -> Result<Self::Mask, ApiError> {
        let entry = self
            .masks
            .get(&pin.blob.artifact_id)
            .filter(|entry| entry.pin == *pin)
            .ok_or_else(changed)?;
        let (bytes, guards) = read_original(&entry.path, &pin.blob, control)?;
        let coverage = png_samples::mask(
            &bytes,
            pin.source.width,
            pin.source.height,
            pin.encoding,
            control,
        )?;
        Ok(NativeAssetMask {
            original_png: bytes,
            pin: entry.pin.clone(),
            coverage,
            _guards: guards,
        })
    }
    fn open_review(
        &self,
        record: &AssetBlobPin,
        mask: &AssetMaskPin,
        control: &dyn MutationControl,
    ) -> Result<Self::Review, ApiError> {
        control.checkpoint()?;
        if self.reviews.is_empty() {
            return Err(unsupported(
                "Authenticated mask review resolver is not configured; reviewed JSON is not admission",
            ));
        }
        let entry = self
            .reviews
            .get(&record.artifact_id)
            .filter(|entry| entry.record == *record && entry.mask == *mask)
            .ok_or_else(changed)?;
        Ok(NativeAssetReview {
            record: entry.record.clone(),
            mask: entry.mask.clone(),
            usable: entry.usable,
        })
    }
}
