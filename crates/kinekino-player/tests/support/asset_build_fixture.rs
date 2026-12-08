use kinekino_player::{
    application::{
        api::Request,
        asset_bundle::{
            AssetOutputSelection, BuildAssetsRequest, MissingAssetFramePolicy, SavedAssetProjectPin,
        },
        asset_projects,
    },
    domain::{api_values::DecimalU64, asset_generation::*, clip_document::SourceClock},
    infrastructure::{
        asset_build_jobs::AssetBuildHostConfig,
        asset_inputs::{FixedAssetMask, FixedAssetReview, FixedObservedFrame},
        asset_projects::AssetProjectFiles,
        content_digest,
    },
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub const COMMAND: &str = "production.build_assets";

pub struct Fixture {
    pub root: PathBuf,
    pub config_path: PathBuf,
    pub config_sha256: String,
    pub pin: SavedAssetProjectPin,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    content_digest::sha256(&mut Cursor::new(bytes), 512 * 1024 * 1024)
        .unwrap()
        .1
}

pub fn encode_png(w: u32, h: u32, rgba: bool, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(if rgba {
        png::ColorType::Rgba
    } else {
        png::ColorType::Grayscale
    });
    enc.set_depth(png::BitDepth::Eight);
    if rgba {
        enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    }
    let mut writer = enc.write_header().unwrap();
    writer.write_image_data(data).unwrap();
    writer.finish().unwrap();
    out
}

fn clock() -> SourceClock {
    SourceClock {
        origin_pts: "0".into(),
        time_base_numerator: 1,
        time_base_denominator: 90000,
        observation_sha256: "c".repeat(64),
    }
}

fn video_pos(pts: &str) -> AssetVideoPosition {
    AssetVideoPosition {
        source_sha256: "b".repeat(64),
        stream_index: 0,
        pts: pts.into(),
        clock: clock(),
        rotation_degrees: 0,
    }
}

fn obs_pin(id: &str, pts: &str, sha: &str, width: u32, height: u32) -> AssetImagePin {
    AssetImagePin {
        blob: AssetBlobPin {
            artifact_id: id.into(),
            revision: DecimalU64(1),
            sha256: sha.into(),
        },
        width,
        height,
        origin: AssetFrameOrigin::ObservedVideo {
            source_sha256: "b".repeat(64),
            stream_index: 0,
            pts: pts.into(),
            clock: clock(),
            rotation_degrees: 0,
        },
        declared_color: AssetColor::Srgb,
    }
}

fn mask_pin(id: &str, source: &AssetImagePin, sha: &str) -> AssetMaskPin {
    AssetMaskPin {
        blob: AssetBlobPin {
            artifact_id: id.into(),
            revision: DecimalU64(1),
            sha256: sha.into(),
        },
        source: source.clone(),
        encoding: AssetMaskEncoding::Gray8Coverage,
        origin: AssetMaskOrigin::ImportedUnverified,
    }
}

fn make_layer(layer_id: &str, kind: LayerKind, transform: AssetTransform) -> AssetLayer {
    let layer_locked = false;
    AssetLayer {
        layer_id: layer_id.into(),
        kind,
        visible: true,
        locked: layer_locked,
        transform,
    }
}

fn temp_root(tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "kk-build-assets-{tag}-{}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

impl Fixture {
    pub fn new(tag: &str, producer_path: &Path) -> Self {
        let root = temp_root(tag);
        let (projects, artifacts, inputs_dir) = (
            root.join("projects"),
            root.join("artifacts"),
            root.join("inputs"),
        );
        for d in [&projects, &artifacts, &inputs_dir] {
            fs::create_dir_all(d).unwrap();
        }
        let mut rgba = vec![0_u8; 4 * 4 * 4];
        let mut mask = vec![0_u8; 4 * 4];
        for y in 0..4_u32 {
            for x in 0..4_u32 {
                let idx = (y * 4 + x) as usize;
                rgba[idx * 4..idx * 4 + 4].copy_from_slice(&[
                    (40 + x * 40) as u8,
                    (30 + y * 40) as u8,
                    200,
                    255,
                ]);
                mask[idx] = if (1..3).contains(&x) && (1..3).contains(&y) {
                    255
                } else {
                    0
                };
            }
        }
        let img1_bytes = encode_png(4, 4, true, &rgba);
        let mask1_bytes = encode_png(4, 4, false, &mask);
        let (img1_path, mask1_path) = (inputs_dir.join("frame1.png"), inputs_dir.join("mask1.png"));
        fs::write(&img1_path, &img1_bytes).unwrap();
        fs::write(&mask1_path, &mask1_bytes).unwrap();
        let (img_sha, mask_sha) = (sha256_bytes(&img1_bytes), sha256_bytes(&mask1_bytes));
        let img1 = obs_pin("img-1", "1000", &img_sha, 4, 4);
        let img3 = obs_pin("img-3", "3000", &img_sha, 4, 4);
        let mask1 = mask_pin("mask-1", &img1, &mask_sha);
        let mask3 = mask_pin("mask-3", &img3, &mask_sha);
        let review1 = AssetBlobPin {
            artifact_id: "review-1".into(),
            revision: DecimalU64(1),
            sha256: "d".repeat(64),
        };
        let fg_transform = AssetTransform {
            trim: true,
            mask_threshold: 0,
            feather_radius: 1,
            scale: PixelScale {
                numerator: 1,
                denominator: 1,
            },
            pivot: NormalizedPivot::from_preset(PivotPreset::Center).unwrap(),
            alpha_mode: AlphaMode::Straight,
            color: AssetColor::Srgb,
        };
        let bg_transform = AssetTransform {
            alpha_mode: AlphaMode::Premultiplied,
            ..fg_transform
        };
        let doc = AssetDocument {
            schema_version: "asset-project/1".into(),
            document_id: "seq-doc".into(),
            revision: DecimalU64(1),
            sources: BTreeMap::from([
                (
                    "f1".into(),
                    AssetFrameSlot {
                        position: AssetFramePosition::Video {
                            expected: video_pos("1000"),
                        },
                        selected_image: Some(img1.clone()),
                    },
                ),
                (
                    "f2".into(),
                    AssetFrameSlot {
                        position: AssetFramePosition::Video {
                            expected: video_pos("2000"),
                        },
                        selected_image: None,
                    },
                ),
                (
                    "f3".into(),
                    AssetFrameSlot {
                        position: AssetFramePosition::Video {
                            expected: video_pos("3000"),
                        },
                        selected_image: Some(img3.clone()),
                    },
                ),
            ]),
            order_basis: AssetOrderBasis::SourceVideoClock,
            frames: vec![
                AssetFrameEntry::Available {
                    frame_id: "f1".into(),
                    input: Box::new(AssetFrameInput {
                        image: img1.clone(),
                        mask: mask1.clone(),
                        review: AssetMaskReview::Reference {
                            record: review1.clone(),
                        },
                    }),
                },
                AssetFrameEntry::Missing {
                    frame_id: "f2".into(),
                    reason: "dropped video frame".into(),
                },
                AssetFrameEntry::Available {
                    frame_id: "f3".into(),
                    input: Box::new(AssetFrameInput {
                        image: img3.clone(),
                        mask: mask3.clone(),
                        review: AssetMaskReview::UnreviewedAcknowledged {
                            mask: mask3.blob.clone(),
                        },
                    }),
                },
            ],
            layers: vec![
                make_layer("fg", LayerKind::Foreground, fg_transform),
                make_layer("bg", LayerKind::Background, bg_transform),
            ],
        };
        let store = AssetProjectFiles::open(&projects).unwrap();
        let saved = asset_projects::create(&store, &doc).unwrap();
        let producer_sha256 = sha256_bytes(&fs::read(producer_path).unwrap());
        let config = json!({
            "schema_version": "asset-build-host/1",
            "build": AssetBuildHostConfig {
                producer_sha256,
                project_root: projects,
                artifact_root: artifacts,
                images: BTreeMap::new(),
                observed_frames: BTreeMap::from([
                    ("img-1".into(), FixedObservedFrame { pin: img1, path: img1_path.clone() }),
                    ("img-3".into(), FixedObservedFrame { pin: img3, path: img1_path }),
                ]),
                masks: BTreeMap::from([
                    ("mask-1".into(), FixedAssetMask { pin: mask1.clone(), path: mask1_path.clone() }),
                    ("mask-3".into(), FixedAssetMask { pin: mask3, path: mask1_path }),
                ]),
                reviews: BTreeMap::from([
                    ("review-1".into(), FixedAssetReview { record: review1, mask: mask1, usable: true }),
                ]),
            }
        });
        let config_bytes = serde_json::to_vec_pretty(&config).unwrap();
        let config_sha256 = sha256_bytes(&config_bytes);
        let config_path = root.join("asset-host.json");
        fs::write(&config_path, config_bytes).unwrap();
        Self {
            root,
            config_path,
            config_sha256,
            pin: SavedAssetProjectPin {
                document_id: "seq-doc".into(),
                publication_revision: DecimalU64(1),
                publication_sha256: saved.publication_sha256,
            },
        }
    }

    pub fn new_2x_checkerboard(tag: &str, producer_path: &Path, trim: bool) -> Self {
        let root = temp_root(tag);
        let (projects, artifacts, inputs_dir) = (
            root.join("projects"),
            root.join("artifacts"),
            root.join("inputs"),
        );
        for d in [&projects, &artifacts, &inputs_dir] {
            fs::create_dir_all(d).unwrap();
        }
        let (w, h) = (16_u32, 16_u32);
        let mut rgba = vec![0_u8; (w * h * 4) as usize];
        let mut mask = vec![0_u8; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) as usize;
                let px = if (x + y) % 2 == 0 {
                    [255_u8, 255, 255, 255]
                } else {
                    [0_u8, 0, 0, 255]
                };
                rgba[idx * 4..idx * 4 + 4].copy_from_slice(&px);
                mask[idx] = if (4..12).contains(&x) && (4..12).contains(&y) {
                    255
                } else {
                    0
                };
            }
        }
        let img_bytes = encode_png(w, h, true, &rgba);
        let mask_bytes = encode_png(w, h, false, &mask);
        let (img_path, mask_path) = (inputs_dir.join("cb.png"), inputs_dir.join("cb_mask.png"));
        fs::write(&img_path, &img_bytes).unwrap();
        fs::write(&mask_path, &mask_bytes).unwrap();
        let (img_sha, mask_sha) = (sha256_bytes(&img_bytes), sha256_bytes(&mask_bytes));
        let img_pin = obs_pin("img-cb", "1000", &img_sha, w, h);
        let m_pin = mask_pin("mask-cb", &img_pin, &mask_sha);
        let fg_transform = AssetTransform {
            trim,
            mask_threshold: 0,
            feather_radius: 0,
            scale: PixelScale {
                numerator: 2,
                denominator: 1,
            },
            pivot: NormalizedPivot::from_preset(PivotPreset::Center).unwrap(),
            alpha_mode: AlphaMode::Straight,
            color: AssetColor::Srgb,
        };
        let bg_transform = AssetTransform {
            alpha_mode: AlphaMode::Premultiplied,
            ..fg_transform
        };
        let doc = AssetDocument {
            schema_version: "asset-project/1".into(),
            document_id: "cb-2x-doc".into(),
            revision: DecimalU64(1),
            sources: BTreeMap::from([(
                "f1".into(),
                AssetFrameSlot {
                    position: AssetFramePosition::Video {
                        expected: video_pos("1000"),
                    },
                    selected_image: Some(img_pin.clone()),
                },
            )]),
            order_basis: AssetOrderBasis::SourceVideoClock,
            frames: vec![AssetFrameEntry::Available {
                frame_id: "f1".into(),
                input: Box::new(AssetFrameInput {
                    image: img_pin.clone(),
                    mask: m_pin.clone(),
                    review: AssetMaskReview::UnreviewedAcknowledged {
                        mask: m_pin.blob.clone(),
                    },
                }),
            }],
            layers: vec![
                make_layer("fg", LayerKind::Foreground, fg_transform),
                make_layer("bg", LayerKind::Background, bg_transform),
            ],
        };
        let store = AssetProjectFiles::open(&projects).unwrap();
        let saved = asset_projects::create(&store, &doc).unwrap();
        let producer_sha256 = sha256_bytes(&fs::read(producer_path).unwrap());
        let config = json!({
            "schema_version": "asset-build-host/1",
            "build": AssetBuildHostConfig {
                producer_sha256,
                project_root: projects,
                artifact_root: artifacts,
                images: BTreeMap::new(),
                observed_frames: BTreeMap::from([(
                    "img-cb".into(),
                    FixedObservedFrame { pin: img_pin, path: img_path },
                )]),
                masks: BTreeMap::from([(
                    "mask-cb".into(),
                    FixedAssetMask { pin: m_pin, path: mask_path },
                )]),
                reviews: BTreeMap::new(),
            }
        });
        let config_bytes = serde_json::to_vec_pretty(&config).unwrap();
        let config_sha256 = sha256_bytes(&config_bytes);
        let config_path = root.join("asset-host.json");
        fs::write(&config_path, config_bytes).unwrap();
        Self {
            root,
            config_path,
            config_sha256,
            pin: SavedAssetProjectPin {
                document_id: "cb-2x-doc".into(),
                publication_revision: DecimalU64(1),
                publication_sha256: saved.publication_sha256,
            },
        }
    }

    pub fn request_dto(&self) -> BuildAssetsRequest {
        BuildAssetsRequest {
            project: self.pin.clone(),
            missing_frames: MissingAssetFramePolicy::PreserveGap,
            review_artifact_only: true,
            outputs: AssetOutputSelection::default(),
            acknowledge_unreviewed_masks: None,
        }
    }

    pub fn wire_request(&self) -> Request {
        let mut req = Request::new(COMMAND);
        req.context.request_id = "build-assets-req".into();
        req.payload = serde_json::to_value(self.request_dto()).unwrap();
        req
    }
}
