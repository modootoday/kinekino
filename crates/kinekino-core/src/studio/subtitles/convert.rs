//! Studio subtitle format conversion and transcript-to-subtitle DTOs (`Class::Contract`).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubtitleTab {
    #[default]
    Speech,
    Ocr,
    Correction,
    Convert,
}

impl SubtitleTab {
    pub const ALL: [Self; 4] = [Self::Speech, Self::Ocr, Self::Correction, Self::Convert];

    pub fn id(self) -> &'static str {
        match self {
            Self::Speech => "Speech",
            Self::Ocr => "Ocr",
            Self::Correction => "Correction",
            Self::Convert => "Convert",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Speech => "음성 인식",
            Self::Ocr => "화면 OCR",
            Self::Correction => "교정",
            Self::Convert => "변환",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubtitleFormatKind {
    #[default]
    Srt,
    Vtt,
    Ass,
}

impl SubtitleFormatKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Srt => "srt",
            Self::Vtt => "vtt",
            Self::Ass => "ass",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Srt => "SRT",
            Self::Vtt => "WebVTT",
            Self::Ass => "ASS",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeakerPolicyKind {
    #[default]
    Omit,
    Prefix,
}

impl SpeakerPolicyKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Omit => "omit",
            Self::Prefix => "prefix",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubtitleLossItem {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConvertSubtitlesRequest {
    pub input_path: String,
    pub output_path: String,
    pub input_format: SubtitleFormatKind,
    pub output_format: SubtitleFormatKind,
    pub speaker_policy: SpeakerPolicyKind,
    pub allow_loss: bool,
    pub range_in_us: Option<u64>,
    pub range_out_us: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConvertSubtitlesPreview {
    pub cue_count: usize,
    pub source_preview: String,
    pub target_preview: String,
    pub losses: Vec<SubtitleLossItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConvertSubtitlesReceipt {
    pub output_path: String,
    pub output_format: SubtitleFormatKind,
    pub cue_count: usize,
    pub output_bytes: u64,
    pub losses: Vec<SubtitleLossItem>,
    pub encoding: String,
    pub overwrite: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranscriptToSubtitlesRequest {
    pub input_path: String,
    pub output_path: String,
    pub output_format: SubtitleFormatKind,
    pub max_chars: usize,
    pub max_secs: f64,
    pub min_secs: f64,
    pub max_gap_secs: f64,
    pub allow_loss: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranscriptToSubtitlesReceipt {
    pub output_path: String,
    pub output_format: SubtitleFormatKind,
    pub cue_count: usize,
    pub source_chunks: usize,
    pub output_bytes: u64,
    pub losses: Vec<SubtitleLossItem>,
    pub encoding: String,
    pub overwrite: bool,
}
