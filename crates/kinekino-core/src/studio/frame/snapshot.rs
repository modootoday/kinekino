//! Studio frame capture and snapshot crop DTOs (`Class::Contract`).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotTab {
    #[default]
    RawFrame,
    Crop,
}

impl SnapshotTab {
    pub const ALL: [Self; 2] = [Self::RawFrame, Self::Crop];

    pub fn id(self) -> &'static str {
        match self {
            Self::RawFrame => "Raw",
            Self::Crop => "Crop",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::RawFrame => "원본 프레임",
            Self::Crop => "크롭 내보내기",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureFrameRequest {
    pub source_path: String,
    pub source_pts_us: u64,
    pub output_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapturedFrameReceipt {
    pub output_path: String,
    pub requested_source_pts_us: u64,
    pub actual_source_pts_us: u64,
    pub width: u32,
    pub height: u32,
    pub output_bytes: u64,
    pub output_sha256: Option<String>,
    pub color_space: Option<String>,
    pub color_transfer: Option<String>,
    #[serde(default)]
    pub color_primaries: Option<String>,
    #[serde(default)]
    pub hdr_detected: bool,
    #[serde(default)]
    pub hdr_format: Option<String>,
    #[serde(default)]
    pub tone_mapping_applied: bool,
    #[serde(default)]
    pub tone_mapping_algorithm: Option<String>,
    pub subtitle_mode: String,
    pub limitations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PngSourceInfo {
    pub path: String,
    pub sha256: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportSnapshotRequest {
    pub source_path: String,
    pub expected_source_sha256: String,
    pub output_path: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportSnapshotReceipt {
    pub output_path: String,
    pub source_sha256: String,
    pub output_sha256: String,
    pub source_width: u32,
    pub source_height: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub output_bytes: u64,
    pub metadata_preserved: bool,
}
