use super::{frame_capture::is_absolute_local_path, identifiers::valid_sha256};
use crate::{application::workspace_read::SubjectMask, domain::api_values::DecimalU64};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SegmentSubjectRequest {
    pub source_path: String,
    #[serde(default)]
    pub expected_source_sha256: Option<String>,
    pub output_mask_path: String,
    pub model: String,
    #[serde(default)]
    pub source_pts_us: Option<DecimalU64>,
    #[serde(default)]
    pub confirmed: bool,
}

fn normalize_comparison_path(path: &str) -> String {
    let slash_normalized: String = path
        .chars()
        .map(|ch| if ch == '\\' { '/' } else { ch })
        .collect();
    let bytes = slash_normalized.as_bytes();
    let (prefix, rest, lowercase) = if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && bytes[2] == b'/'
    {
        (&slash_normalized[..3], &slash_normalized[3..], true)
    } else if let Some(stripped) = slash_normalized.strip_prefix('/') {
        ("/", stripped, false)
    } else {
        ("", slash_normalized.as_str(), false)
    };

    let mut stack: Vec<&str> = Vec::new();
    for segment in rest.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                if !prefix.is_empty() || stack.last().is_some_and(|last| *last != "..") {
                    stack.pop();
                } else {
                    stack.push("..");
                }
            }
            _ => stack.push(segment),
        }
    }

    let mut out = String::with_capacity(prefix.len() + rest.len());
    out.push_str(prefix);
    out.push_str(&stack.join("/"));
    if lowercase {
        out.make_ascii_lowercase();
    }
    out
}

impl SegmentSubjectRequest {
    pub fn validate(&self) -> Result<(), &'static str> {
        for path in [&self.source_path, &self.output_mask_path] {
            if !is_absolute_local_path(path) || !path.to_ascii_lowercase().ends_with(".png") {
                return Err("Source and output mask must be absolute local .png paths");
            }
        }
        if normalize_comparison_path(&self.source_path)
            == normalize_comparison_path(&self.output_mask_path)
        {
            return Err("Output mask must be a distinct new .png path");
        }
        if self.model.trim().is_empty() || self.model.chars().any(char::is_whitespace) {
            return Err("Model identifier must be non-empty without whitespace");
        }
        if let Some(sha) = &self.expected_source_sha256
            && !valid_sha256(sha)
        {
            return Err("Expected source SHA256 must be canonical lowercase hexadecimal");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SegmentSubjectReceipt {
    pub source_path: String,
    pub source_sha256: String,
    pub output_mask_path: String,
    pub output_mask_sha256: String,
    pub output_mask_bytes: u64,
    pub width_px: u32,
    pub height_px: u32,
    pub source_pts_us: DecimalU64,
    /// Factual fraction of pixels with foreground alpha > 0 in `0.0..=1.0`, never confidence.
    pub coverage: f64,
    pub subject: SubjectMask,
    pub backend: String,
    pub model: String,
    pub cost_estimate_usd: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_remote_unc_relative_same_path_and_bad_model_or_sha() {
        let base = std::env::temp_dir();
        let valid = SegmentSubjectRequest {
            source_path: base.join("src.png").to_string_lossy().into(),
            expected_source_sha256: Some("a".repeat(64)),
            output_mask_path: base.join("mask.png").to_string_lossy().into(),
            model: "mock/segment".into(),
            source_pts_us: Some(DecimalU64(0)),
            confirmed: false,
        };
        assert!(valid.validate().is_ok());

        for bad_src in [
            "http://example.invalid/a.png",
            "https://example.invalid/a.png",
            "file:///a.png",
            "data:image/png;base64,AAAA.png",
            r"\\server\share\a.png",
            "//server/share/a.png",
            "//127.0.0.1/share/a.png",
            "//?/UNC/localhost/share/a.png",
            "//./NUL.png",
            r"/\server\share\a.png",
            r"\/server/share/a.png",
            r"\server\share\a.png",
            "relative.png",
            &base.join("a.jpg").to_string_lossy(),
        ] {
            let mut req = valid.clone();
            req.source_path = bad_src.into();
            assert!(req.validate().is_err(), "accepted {bad_src}");
        }

        let mut same = valid.clone();
        same.output_mask_path = same.source_path.clone();
        assert!(same.validate().is_err());

        assert_eq!(
            normalize_comparison_path(r"C:\tmp\a.png"),
            normalize_comparison_path("C:/tmp/a.png")
        );
        assert_eq!(
            normalize_comparison_path(r"C:\tmp\a.png"),
            normalize_comparison_path(r"C:\tmp\A.PNG")
        );
        assert_eq!(
            normalize_comparison_path(r"C:\tmp\a.png"),
            normalize_comparison_path(r"C:\tmp\.\a.png")
        );
        assert_eq!(
            normalize_comparison_path(r"C:\tmp\a.png"),
            normalize_comparison_path(r"C:\tmp\sub\..\a.png")
        );
        assert_eq!(
            normalize_comparison_path(r"C:\..\a.png"),
            normalize_comparison_path(r"C:\a.png")
        );
        assert_eq!(
            normalize_comparison_path("/tmp/a.png"),
            normalize_comparison_path("/tmp/sub/../a.png")
        );
        assert_eq!(
            normalize_comparison_path("/../a.png"),
            normalize_comparison_path("/a.png")
        );
        assert_ne!(
            normalize_comparison_path("/tmp/a.png"),
            normalize_comparison_path("/tmp/A.PNG")
        );
        assert_ne!(
            normalize_comparison_path("/tmp/a.png"),
            normalize_comparison_path("/tmp/sub/../A.PNG")
        );

        let mut dot_local = valid.clone();
        dot_local.output_mask_path = base.join(".").join("src.png").to_string_lossy().into();
        assert_eq!(
            dot_local.validate().unwrap_err(),
            "Output mask must be a distinct new .png path"
        );

        let mut dotdot_local = valid.clone();
        dotdot_local.output_mask_path = base
            .join("sub")
            .join("..")
            .join("src.png")
            .to_string_lossy()
            .into();
        assert_eq!(
            dotdot_local.validate().unwrap_err(),
            "Output mask must be a distinct new .png path"
        );

        if is_absolute_local_path(r"C:\tmp\a.png") {
            let mut sep_variant = valid.clone();
            sep_variant.source_path = r"C:\tmp\a.png".into();
            sep_variant.output_mask_path = "C:/tmp/a.png".into();
            assert_eq!(
                sep_variant.validate().unwrap_err(),
                "Output mask must be a distinct new .png path"
            );

            let mut case_variant = valid.clone();
            case_variant.source_path = r"C:\tmp\a.png".into();
            case_variant.output_mask_path = r"C:\tmp\A.PNG".into();
            assert_eq!(
                case_variant.validate().unwrap_err(),
                "Output mask must be a distinct new .png path"
            );

            let mut dot_variant = valid.clone();
            dot_variant.source_path = r"C:\tmp\a.png".into();
            dot_variant.output_mask_path = r"C:\tmp\.\a.png".into();
            assert_eq!(
                dot_variant.validate().unwrap_err(),
                "Output mask must be a distinct new .png path"
            );

            let mut dotdot_variant = valid.clone();
            dotdot_variant.source_path = r"C:\tmp\a.png".into();
            dotdot_variant.output_mask_path = r"C:\tmp\sub\..\a.png".into();
            assert_eq!(
                dotdot_variant.validate().unwrap_err(),
                "Output mask must be a distinct new .png path"
            );
        }

        if is_absolute_local_path("/tmp/a.png") {
            let mut posix_dotdot = valid.clone();
            posix_dotdot.source_path = "/tmp/a.png".into();
            posix_dotdot.output_mask_path = "/tmp/sub/../a.png".into();
            assert_eq!(
                posix_dotdot.validate().unwrap_err(),
                "Output mask must be a distinct new .png path"
            );
        }

        for bad_model in ["", "   ", "mock model"] {
            let mut req = valid.clone();
            req.model = bad_model.into();
            assert!(req.validate().is_err());
        }

        let mut bad_sha = valid;
        bad_sha.expected_source_sha256 = Some("A".repeat(64));
        assert!(bad_sha.validate().is_err());
    }
}
