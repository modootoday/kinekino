//! Constrained depth mesh, multi-plane strata split, and non-hallucinating hole marking.
use crate::{
    application::api::{ApiError, ErrorCode},
    domain::projection::{
        DepthEditOptions, HoleReport, MAX_PROJECTION_VERTICES, ProjectionGeometryMode,
    },
};

#[derive(Debug, Clone)]
pub struct MeshPlane {
    pub plane_index: u32,
    pub name: String,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub texcoords: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub pos_min: [f32; 3],
    pub pos_max: [f32; 3],
}

#[derive(Debug, Clone)]
pub struct PreparedProjectionMesh {
    pub planes: Vec<MeshPlane>,
    pub hole_mask_gray8: Vec<u8>,
    pub holes: HoleReport,
    pub total_vertices: u32,
    pub total_triangles: u32,
}

pub struct MeshBuildInput<'a> {
    pub width_px: u32,
    pub height_px: u32,
    pub normalized_depth: &'a [f32],
    pub mask_alpha: Option<&'a [u8]>,
    pub edit: &'a DepthEditOptions,
    pub geometry_mode: ProjectionGeometryMode,
    pub vertex_budget: u32,
    pub metric_bounds_meters: Option<[f64; 2]>,
}

pub fn build_projection_mesh(
    input: &MeshBuildInput<'_>,
) -> Result<PreparedProjectionMesh, ApiError> {
    if let Some([min_m, max_m]) = input.metric_bounds_meters
        && (!min_m.is_finite()
            || !max_m.is_finite()
            || min_m <= 0.0
            || min_m > max_m
            || !(min_m as f32).is_finite()
            || !(max_m as f32).is_finite()
            || (min_m as f32) <= 0.0)
    {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Metric depth bounds must be finite positive f32-representable values with min_meters <= max_meters",
        ));
    }
    let total_px = (input.width_px as usize) * (input.height_px as usize);
    if input.width_px == 0
        || input.height_px == 0
        || input.normalized_depth.len() != total_px
        || input.mask_alpha.is_some_and(|mask| mask.len() != total_px)
    {
        return Err(ApiError::new(
            ErrorCode::InvalidArgument,
            "Depth or mask dimensions differ from source RGB frame",
        ));
    }

    let depth: Vec<f32> = input
        .normalized_depth
        .iter()
        .map(|&raw| {
            let d = if input.edit.invert_depth {
                1.0 - raw
            } else {
                raw
            };
            d.clamp(input.edit.range_min as f32, input.edit.range_max as f32)
        })
        .collect();

    let (hole_mask_gray8, hole_pixel_count) = mark_holes(
        input.width_px as usize,
        input.height_px as usize,
        &depth,
        input.mask_alpha,
        input.edit.discontinuity_threshold as f32,
    );

    let (planes, omitted) = match input.geometry_mode {
        ProjectionGeometryMode::LayeredPlanes => build_layered_planes(input, &depth)?,
        ProjectionGeometryMode::ConstrainedDepthMesh => build_depth_mesh(input, &depth)?,
    };

    if planes.is_empty() {
        return Err(ApiError::new(
            ErrorCode::NeedsInput,
            "No contiguous projection geometry remained after discontinuity filtering",
        ));
    }

    let total_vertices: u32 = planes.iter().map(|p| p.positions.len() as u32).sum();
    let total_triangles: u32 = planes.iter().map(|p| (p.indices.len() / 3) as u32).sum();
    let limit = input.vertex_budget.min(MAX_PROJECTION_VERTICES);
    if total_vertices > limit {
        return Err(ApiError::new(
            ErrorCode::ResourceExhausted,
            "Projection mesh vertex count exceeds budget",
        ));
    }

    let hole_fraction = hole_pixel_count as f64 / (total_px as f64);
    Ok(PreparedProjectionMesh {
        planes,
        hole_mask_gray8,
        holes: HoleReport {
            hole_pixel_count,
            hole_fraction,
            discontinuity_triangles_omitted: omitted,
            origin: "unobserved_discontinuity_or_occlusion".into(),
            generated_fill: false,
        },
        total_vertices,
        total_triangles,
    })
}

fn mark_holes(
    w: usize,
    h: usize,
    depth: &[f32],
    mask: Option<&[u8]>,
    thresh: f32,
) -> (Vec<u8>, u64) {
    let mut holes = vec![0u8; w * h];
    let mut count = 0u64;
    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let d = depth[idx];
            let fg = mask.is_some_and(|m| m[idx] > 0);
            let mut is_hole = false;
            for (nx, ny) in [
                (x > 0).then(|| (x - 1, y)),
                (x + 1 < w).then(|| (x + 1, y)),
                (y > 0).then(|| (x, y - 1)),
                (y + 1 < h).then(|| (x, y + 1)),
            ]
            .into_iter()
            .flatten()
            {
                let n_idx = ny * w + nx;
                if (d - depth[n_idx]).abs() > thresh {
                    is_hole = true;
                    break;
                }
                if !fg && mask.is_some_and(|m| m[n_idx] > 0) {
                    is_hole = true;
                    break;
                }
            }
            if is_hole {
                holes[idx] = 255;
                count += 1;
            }
        }
    }
    (holes, count)
}

fn sample_axis(len: u32, step: u32) -> Vec<u32> {
    if len <= 1 {
        return vec![0];
    }
    let mut pts: Vec<u32> = (0..len).step_by(step as usize).collect();
    if *pts.last().unwrap_or(&0) != len - 1 {
        pts.push(len - 1);
    }
    pts
}

fn depth_to_z(d: f32, metric_bounds_meters: Option<[f64; 2]>) -> f32 {
    match metric_bounds_meters {
        Some([min_m, max_m]) => {
            let z = (-max_m + f64::from(d) * (max_m - min_m)) as f32;
            z.clamp(-(max_m as f32), -(min_m as f32))
        }
        None => (-1.0 + f64::from(d) * 0.5) as f32,
    }
}

fn build_layered_planes(
    input: &MeshBuildInput<'_>,
    depth: &[f32],
) -> Result<(Vec<MeshPlane>, u64), ApiError> {
    let n_planes = input.edit.plane_count;
    let limit = input.vertex_budget.min(MAX_PROJECTION_VERTICES);
    if n_planes.saturating_mul(4) > limit {
        return Err(ApiError::new(
            ErrorCode::ResourceExhausted,
            "Layered planes vertex count exceeds budget",
        ));
    }
    let aspect = (input.width_px as f32) / (input.height_px.max(1) as f32);
    let half_w = 0.5 * aspect;
    let half_h = 0.5_f32;
    let min_d = input.edit.range_min as f32;
    let span = (input.edit.range_max - input.edit.range_min).max(1e-6) as f32;

    let mut active = vec![false; n_planes as usize];
    for &d in depth {
        let idx = (((d - min_d) / span) * (n_planes as f32))
            .floor()
            .clamp(0.0, (n_planes - 1) as f32) as usize;
        active[idx] = true;
    }

    let mut planes = Vec::new();
    for k in 0..n_planes {
        if !active[k as usize] && !(k == 0 && active.iter().all(|a| !a)) {
            continue;
        }
        let frac = (f32::from(k as u16) + 0.5) / (n_planes as f32);
        let z = depth_to_z(min_d + frac * span, input.metric_bounds_meters);
        let positions = vec![
            [-half_w, half_h, z],
            [half_w, half_h, z],
            [-half_w, -half_h, z],
            [half_w, -half_h, z],
        ];
        let normals = vec![[0.0, 0.0, 1.0]; 4];
        let texcoords = vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]];
        let indices = vec![0, 2, 1, 1, 2, 3];
        planes.push(MeshPlane {
            plane_index: k,
            name: format!("layer_plane_{k}"),
            pos_min: [-half_w, -half_h, z],
            pos_max: [half_w, half_h, z],
            positions,
            normals,
            texcoords,
            indices,
        });
    }
    Ok((planes, 0))
}

struct SampledGrid {
    cols: usize,
    rows: usize,
    pos: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    depth: Vec<f32>,
    fg: Vec<bool>,
}

fn sample_depth_grid(
    input: &MeshBuildInput<'_>,
    depth: &[f32],
    xs: &[u32],
    ys: &[u32],
) -> SampledGrid {
    let (cols, rows) = (xs.len(), ys.len());
    let w = input.width_px as usize;
    let denom_x = (input.width_px - 1) as f32;
    let denom_y = (input.height_px - 1) as f32;
    let aspect = (input.width_px as f32) / (input.height_px as f32);
    let (half_w, half_h) = (0.5 * aspect, 0.5_f32);

    let mut pos = Vec::with_capacity(cols * rows);
    let mut uv = Vec::with_capacity(cols * rows);
    let mut grid_d = Vec::with_capacity(cols * rows);
    let mut fg = Vec::with_capacity(cols * rows);
    for &py in ys {
        let v = (py as f32) / denom_y;
        let y_pos = (0.5 - v) * 2.0 * half_h;
        for &px in xs {
            let u = (px as f32) / denom_x;
            let x_pos = (u - 0.5) * 2.0 * half_w;
            let idx = (py as usize) * w + (px as usize);
            let d = depth[idx];
            pos.push([x_pos, y_pos, depth_to_z(d, input.metric_bounds_meters)]);
            uv.push([u, v]);
            grid_d.push(d);
            fg.push(input.mask_alpha.is_some_and(|m| m[idx] > 0));
        }
    }
    SampledGrid {
        cols,
        rows,
        pos,
        uv,
        depth: grid_d,
        fg,
    }
}

fn build_depth_mesh(
    input: &MeshBuildInput<'_>,
    depth: &[f32],
) -> Result<(Vec<MeshPlane>, u64), ApiError> {
    if input.width_px < 2 || input.height_px < 2 {
        return build_layered_planes(input, depth);
    }
    let xs = sample_axis(input.width_px, input.edit.grid_step);
    let ys = sample_axis(input.height_px, input.edit.grid_step);
    let est_verts = (xs.len() as u64).saturating_mul(ys.len() as u64);
    let limit = u64::from(input.vertex_budget.min(MAX_PROJECTION_VERTICES));
    if est_verts > limit {
        return Err(ApiError::new(
            ErrorCode::ResourceExhausted,
            "Sampled projection grid exceeds vertex budget",
        ));
    }

    let grid = sample_depth_grid(input, depth, &xs, &ys);
    let n_planes = input.edit.plane_count;
    let mut strata_tris: Vec<Vec<[usize; 3]>> = vec![Vec::new(); n_planes as usize];
    let thresh = input.edit.discontinuity_threshold as f32;
    let min_d = input.edit.range_min as f32;
    let span = (input.edit.range_max - input.edit.range_min).max(1e-6) as f32;
    let mut omitted = 0u64;

    for gy in 0..(grid.rows - 1) {
        for gx in 0..(grid.cols - 1) {
            let i00 = gy * grid.cols + gx;
            let (i10, i01, i11) = (i00 + 1, i00 + grid.cols, i00 + grid.cols + 1);
            let ds = [
                grid.depth[i00],
                grid.depth[i10],
                grid.depth[i01],
                grid.depth[i11],
            ];
            let d_min = ds.into_iter().fold(f32::INFINITY, f32::min);
            let d_max = ds.into_iter().fold(f32::NEG_INFINITY, f32::max);
            let fg_cross = input.mask_alpha.is_some()
                && !(grid.fg[i00] == grid.fg[i10]
                    && grid.fg[i00] == grid.fg[i01]
                    && grid.fg[i00] == grid.fg[i11]);
            if d_max - d_min > thresh || fg_cross {
                omitted += 2;
                continue;
            }
            let mean = 0.25 * (ds[0] + ds[1] + ds[2] + ds[3]);
            let stratum = (((mean - min_d) / span) * (n_planes as f32))
                .floor()
                .clamp(0.0, (n_planes - 1) as f32) as usize;
            strata_tris[stratum].push([i00, i01, i10]);
            strata_tris[stratum].push([i10, i01, i11]);
        }
    }

    let planes = strata_tris
        .into_iter()
        .enumerate()
        .filter(|(_, tris)| !tris.is_empty())
        .map(|(k, tris)| compact_plane(k as u32, &tris, &grid.pos, &grid.uv))
        .collect();
    Ok((planes, omitted))
}

fn compact_plane(
    plane_index: u32,
    tris: &[[usize; 3]],
    grid_pos: &[[f32; 3]],
    grid_uv: &[[f32; 2]],
) -> MeshPlane {
    let mut remap = vec![u32::MAX; grid_pos.len()];
    let mut positions = Vec::new();
    let mut texcoords = Vec::new();
    let mut indices = Vec::with_capacity(tris.len() * 3);

    for tri in tris {
        for &g in tri {
            if remap[g] == u32::MAX {
                let local = positions.len() as u32;
                remap[g] = local;
                positions.push(grid_pos[g]);
                texcoords.push(grid_uv[g]);
            }
            indices.push(remap[g]);
        }
    }

    let mut normals = vec![[0.0_f32; 3]; positions.len()];
    for tri in indices.as_chunks::<3>().0 {
        let (a, b, c) = (
            positions[tri[0] as usize],
            positions[tri[1] as usize],
            positions[tri[2] as usize],
        );
        let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            ab[1] * ac[2] - ab[2] * ac[1],
            ab[2] * ac[0] - ab[0] * ac[2],
            ab[0] * ac[1] - ab[1] * ac[0],
        ];
        for &vi in tri {
            normals[vi as usize][0] += n[0];
            normals[vi as usize][1] += n[1];
            normals[vi as usize][2] += n[2];
        }
    }
    for n in &mut normals {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len > 1e-12 {
            n[0] /= len;
            n[1] /= len;
            n[2] /= len;
            if n[2] <= 0.0 {
                *n = [0.0, 0.0, 1.0];
            }
        } else {
            *n = [0.0, 0.0, 1.0];
        }
    }

    let mut pos_min = [f32::INFINITY; 3];
    let mut pos_max = [f32::NEG_INFINITY; 3];
    for p in &positions {
        for axis in 0..3 {
            pos_min[axis] = pos_min[axis].min(p[axis]);
            pos_max[axis] = pos_max[axis].max(p[axis]);
        }
    }

    MeshPlane {
        plane_index,
        name: format!("projection_plane_{plane_index}"),
        positions,
        normals,
        texcoords,
        indices,
        pos_min,
        pos_max,
    }
}
