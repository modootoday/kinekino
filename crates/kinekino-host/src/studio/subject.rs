//! Host Studio wrappers for subject mask refinement and preview rendering.
use kinekino_player::{
    application::{api::ApiError, workspace_read::PixelPoint},
    infrastructure::segment_subject::refine::{
        self, MaskStroke, MaskStrokeTool, PreviewRaster, RefineMaskInput,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaskStrokeToolHost {
    Pointer,
    IncludePoint,
    ExcludePoint,
    BrushAdd,
    Eraser,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostPixelPoint {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostPixelBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskStrokeHost {
    pub tool: MaskStrokeToolHost,
    pub points: Vec<HostPixelPoint>,
    pub radius_px: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewRasterHost {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl From<PreviewRaster> for PreviewRasterHost {
    fn from(r: PreviewRaster) -> Self {
        Self {
            width: r.width,
            height: r.height,
            rgba: r.rgba,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RefineMaskHostInput {
    pub source_path: String,
    pub expected_source_sha256: Option<String>,
    pub base_mask_path: Option<String>,
    pub output_mask_path: Option<String>,
    pub strokes: Vec<MaskStrokeHost>,
    pub show_outline: bool,
}

#[derive(Debug, Clone)]
pub struct RefineMaskHostResult {
    pub source_path: String,
    pub source_sha256: String,
    pub width_px: u32,
    pub height_px: u32,
    pub coverage: f64,
    pub polygon_px: Option<Vec<HostPixelPoint>>,
    pub bounds_px: Option<HostPixelBounds>,
    pub output_mask_path: Option<String>,
    pub output_mask_sha256: Option<String>,
    pub output_mask_bytes: Option<u64>,
    pub review_state: String,
    pub preview_original: PreviewRasterHost,
    pub preview_mask: PreviewRasterHost,
    pub preview_composite: PreviewRasterHost,
}

pub fn refine_subject_mask(input: &RefineMaskHostInput) -> Result<RefineMaskHostResult, ApiError> {
    let strokes = input
        .strokes
        .iter()
        .map(|s| MaskStroke {
            tool: match s.tool {
                MaskStrokeToolHost::Pointer => MaskStrokeTool::Pointer,
                MaskStrokeToolHost::IncludePoint => MaskStrokeTool::IncludePoint,
                MaskStrokeToolHost::ExcludePoint => MaskStrokeTool::ExcludePoint,
                MaskStrokeToolHost::BrushAdd => MaskStrokeTool::BrushAdd,
                MaskStrokeToolHost::Eraser => MaskStrokeTool::Eraser,
            },
            points: s
                .points
                .iter()
                .map(|p| PixelPoint { x: p.x, y: p.y })
                .collect(),
            radius_px: s.radius_px,
        })
        .collect();
    let res = refine::refine_mask(&RefineMaskInput {
        source_path: input.source_path.clone(),
        expected_source_sha256: input.expected_source_sha256.clone(),
        base_mask_path: input.base_mask_path.clone(),
        output_mask_path: input.output_mask_path.clone(),
        strokes,
        show_outline: input.show_outline,
    })?;
    Ok(RefineMaskHostResult {
        source_path: res.source_path,
        source_sha256: res.source_sha256,
        width_px: res.width_px,
        height_px: res.height_px,
        coverage: res.coverage,
        polygon_px: res.polygon_px.map(|pts| {
            pts.into_iter()
                .map(|p| HostPixelPoint { x: p.x, y: p.y })
                .collect()
        }),
        bounds_px: res.bounds_px.map(|(x, y, width, height)| HostPixelBounds {
            x,
            y,
            width,
            height,
        }),
        output_mask_path: res.output_mask_path,
        output_mask_sha256: res.output_mask_sha256,
        output_mask_bytes: res.output_mask_bytes,
        review_state: "unreviewed".into(),
        preview_original: res.preview_original.into(),
        preview_mask: res.preview_mask.into(),
        preview_composite: res.preview_composite.into(),
    })
}

pub fn render_subject_previews_from_paths(
    source_path: &str,
    mask_path: &str,
    show_outline: bool,
) -> Result<(PreviewRasterHost, PreviewRasterHost, PreviewRasterHost), ApiError> {
    let (orig, mask, comp) =
        refine::render_subject_previews_from_paths(source_path, mask_path, show_outline)?;
    Ok((orig.into(), mask.into(), comp.into()))
}
