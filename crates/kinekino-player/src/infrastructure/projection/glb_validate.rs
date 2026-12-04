//! Zero-dependency structural GLB parser and round-trip invariant validator.
use super::{
    glb::{CHUNK_BIN, CHUNK_JSON, GLB_MAGIC, GLB_VERSION, GltfRoot},
    png_io::{check_png_stream, strict_png_decoder},
};
use kinekino_inference::DepthKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedGlb {
    pub total_bytes: usize,
    pub mesh_count: usize,
    pub total_vertices: usize,
    pub total_triangles: usize,
    pub camera_count: usize,
    pub material_count: usize,
    pub image_dimensions: Vec<(u32, u32)>,
}

pub fn parse_and_validate_glb(bytes: &[u8]) -> Result<ValidatedGlb, String> {
    if bytes.len() < 28 {
        return Err("GLB smaller than minimum header + chunks".into());
    }
    let magic = read_u32(bytes, 0)?;
    let version = read_u32(bytes, 4)?;
    let total_len = read_u32(bytes, 8)? as usize;
    if magic != GLB_MAGIC || version != GLB_VERSION || total_len != bytes.len() {
        return Err("invalid GLB header magic, version, or total length".into());
    }

    let json_len = read_u32(bytes, 12)? as usize;
    let json_type = read_u32(bytes, 16)?;
    if json_type != CHUNK_JSON || !json_len.is_multiple_of(4) || 20 + json_len + 8 > bytes.len() {
        return Err("invalid GLB JSON chunk header or alignment".into());
    }
    let json_slice = &bytes[20..20 + json_len];
    let bin_hdr = 20 + json_len;
    let bin_len = read_u32(bytes, bin_hdr)? as usize;
    let bin_type = read_u32(bytes, bin_hdr + 4)?;
    if bin_type != CHUNK_BIN || !bin_len.is_multiple_of(4) || bin_hdr + 8 + bin_len != bytes.len() {
        return Err("invalid GLB BIN chunk header, alignment, or trailing bytes".into());
    }
    let bin = &bytes[bin_hdr + 8..];

    let root: GltfRoot =
        serde_json::from_slice(json_slice).map_err(|e| format!("glTF JSON parse: {e}"))?;
    validate_root(&root, bin, bytes.len())
}

fn validate_root(root: &GltfRoot, bin: &[u8], total_bytes: usize) -> Result<ValidatedGlb, String> {
    if root.asset.version != "2.0" {
        return Err(format!("expected glTF 2.0, got {}", root.asset.version));
    }
    if root.buffers.len() != 1 || root.buffers[0].byte_length > bin.len() {
        return Err("glTF buffer byteLength mismatches BIN chunk".into());
    }
    for (idx, bv) in root.buffer_views.iter().enumerate() {
        let end = bv
            .byte_offset
            .checked_add(bv.byte_length)
            .ok_or("bufferView overflow")?;
        if bv.buffer != 0 || !bv.byte_offset.is_multiple_of(4) || end > bin.len() {
            return Err(format!("bufferView[{idx}] out of BIN bounds or unaligned"));
        }
    }
    validate_scene_graph(root)?;
    validate_cameras_and_materials(root)?;
    let image_dimensions = validate_images(root, bin)?;
    let (total_vertices, total_triangles) = validate_meshes(root, bin)?;
    Ok(ValidatedGlb {
        total_bytes,
        mesh_count: root.meshes.len(),
        total_vertices,
        total_triangles,
        camera_count: root.cameras.len(),
        material_count: root.materials.len(),
        image_dimensions,
    })
}

fn validate_scene_graph(root: &GltfRoot) -> Result<(), String> {
    if root.scenes.is_empty() || root.scene >= root.scenes.len() {
        return Err("glTF scene index out of bounds".into());
    }
    if root.nodes.is_empty() {
        return Err("glTF must define at least one node".into());
    }
    for (s_idx, scene) in root.scenes.iter().enumerate() {
        if scene.nodes.is_empty() {
            return Err(format!("glTF scene[{s_idx}] has no nodes"));
        }
        for &node_idx in &scene.nodes {
            if node_idx >= root.nodes.len() {
                return Err(format!(
                    "glTF scene[{s_idx}] references missing node {node_idx}"
                ));
            }
        }
    }
    for (n_idx, node) in root.nodes.iter().enumerate() {
        if let Some(cam) = node.camera
            && cam >= root.cameras.len()
        {
            return Err(format!(
                "glTF node[{n_idx}] references missing camera {cam}"
            ));
        }
        if let Some(mesh) = node.mesh
            && mesh >= root.meshes.len()
        {
            return Err(format!("glTF node[{n_idx}] references missing mesh {mesh}"));
        }
        if let Some(t) = node.translation
            && !t.iter().all(|v| v.is_finite())
        {
            return Err(format!("glTF node[{n_idx}] translation not finite"));
        }
        if let Some(r) = node.rotation
            && (!r.iter().all(|v| v.is_finite()) || r.iter().map(|v| v * v).sum::<f64>() <= 1e-12)
        {
            return Err(format!("glTF node[{n_idx}] rotation invalid"));
        }
    }
    let proj = &root.asset.extras.kinekino_projection;
    if proj.units.depth_kind != proj.depth.kind {
        return Err("projection units.depth_kind mismatches depth.kind".into());
    }
    match proj.depth.kind {
        DepthKind::Relative => {
            if proj.units.geometry_unit != "normalized_scene_units"
                || proj.depth.metric_bounds_meters.is_some()
            {
                return Err(
                    "relative projection must use normalized_scene_units without metric bounds"
                        .into(),
                );
            }
        }
        DepthKind::Metric => {
            let bounds = proj
                .depth
                .metric_bounds_meters
                .ok_or("metric projection requires non-null metric_bounds_meters")?;
            if proj.units.geometry_unit != "meters"
                || !bounds[0].is_finite()
                || !bounds[1].is_finite()
                || bounds[0] <= 0.0
                || bounds[0] > bounds[1]
                || !(bounds[0] as f32).is_finite()
                || !(bounds[1] as f32).is_finite()
                || (bounds[0] as f32) <= 0.0
            {
                return Err(
                    "metric projection requires units.geometry_unit=meters and valid bounds".into(),
                );
            }
        }
    }
    Ok(())
}

fn validate_cameras_and_materials(root: &GltfRoot) -> Result<(), String> {
    if root.cameras.is_empty()
        || root.materials.is_empty()
        || root.textures.is_empty()
        || root.samplers.is_empty()
    {
        return Err("glTF must define camera, material, texture, and sampler".into());
    }
    for (t_idx, tex) in root.textures.iter().enumerate() {
        if tex.source >= root.images.len() {
            return Err(format!(
                "glTF texture[{t_idx}] references missing image {}",
                tex.source
            ));
        }
        if tex.sampler >= root.samplers.len() {
            return Err(format!(
                "glTF texture[{t_idx}] references missing sampler {}",
                tex.sampler
            ));
        }
    }
    for cam in &root.cameras {
        let p = &cam.perspective;
        if cam.kind != "perspective"
            || !p.yfov.is_finite()
            || !p.aspect_ratio.is_finite()
            || !p.znear.is_finite()
            || !p.zfar.is_finite()
            || p.yfov <= 0.0
            || p.aspect_ratio <= 0.0
            || p.znear <= 0.0
            || p.znear >= p.zfar
        {
            return Err("invalid perspective camera parameters".into());
        }
    }
    for mat in &root.materials {
        if !matches!(mat.alpha_mode.as_str(), "OPAQUE" | "MASK" | "BLEND") {
            return Err(format!("invalid material alphaMode {}", mat.alpha_mode));
        }
        let bct = &mat.pbr_metallic_roughness.base_color_texture;
        if bct.index >= root.textures.len() || bct.tex_coord != 0 {
            return Err("material references missing texture or unsupported texCoord".into());
        }
    }
    Ok(())
}

fn validate_images(root: &GltfRoot, bin: &[u8]) -> Result<Vec<(u32, u32)>, String> {
    if root.images.is_empty() {
        return Err("glTF must embed at least one texture image".into());
    }
    let expected_w = root
        .asset
        .extras
        .kinekino_projection
        .source_transforms
        .width_px;
    let expected_h = root
        .asset
        .extras
        .kinekino_projection
        .source_transforms
        .height_px;
    let mut dims = Vec::with_capacity(root.images.len());
    for img in &root.images {
        if img.mime_type != "image/png" {
            return Err("embedded image must be image/png".into());
        }
        let bv = root
            .buffer_views
            .get(img.buffer_view)
            .ok_or("image bufferView missing")?;
        let slice = &bin[bv.byte_offset..bv.byte_offset + bv.byte_length];
        check_png_stream(slice).map_err(|e| format!("embedded PNG stream invalid: {e}"))?;
        let mut reader = strict_png_decoder(slice)
            .read_info()
            .map_err(|e| format!("embedded PNG header invalid: {e}"))?;
        if reader.info().animation_control.is_some() {
            return Err("embedded PNG must not be animated".into());
        }
        if reader.info().color_type != png::ColorType::Rgba
            || reader.info().bit_depth != png::BitDepth::Eight
        {
            return Err("embedded image must be 8-bit RGBA PNG".into());
        }
        let (w, h) = (reader.info().width, reader.info().height);
        if (w, h) != (expected_w, expected_h) {
            return Err(format!(
                "embedded image dimensions {w}x{h} do not match source_transforms {expected_w}x{expected_h}"
            ));
        }
        let size = reader
            .output_buffer_size()
            .ok_or("embedded PNG buffer overflow")?;
        let mut decoded = vec![0u8; size];
        reader
            .next_frame(&mut decoded)
            .map_err(|e| format!("embedded PNG frame invalid: {e}"))?;
        reader
            .finish()
            .map_err(|e| format!("embedded PNG stream invalid: {e}"))?;
        dims.push((w, h));
    }
    Ok(dims)
}

fn validate_meshes(root: &GltfRoot, bin: &[u8]) -> Result<(usize, usize), String> {
    if root.meshes.is_empty() {
        return Err("glTF must contain at least one mesh".into());
    }
    let proj = &root.asset.extras.kinekino_projection;
    let z_bounds = match (proj.depth.kind, proj.depth.metric_bounds_meters) {
        (DepthKind::Metric, Some([min_m, max_m])) => {
            let z_min = -(max_m as f32);
            let z_max = -(min_m as f32);
            if !z_min.is_finite() || !z_max.is_finite() || z_max >= 0.0 {
                return Err("metric_bounds_meters outside finite negative f32 range".into());
            }
            Some((z_min, z_max))
        }
        _ => None,
    };
    let mut total_verts = 0usize;
    let mut total_tris = 0usize;
    for (m_idx, mesh) in root.meshes.iter().enumerate() {
        if mesh.primitives.is_empty() {
            return Err(format!(
                "glTF mesh[{m_idx}] must contain at least one primitive"
            ));
        }
        for prim in &mesh.primitives {
            if !matches!(prim.mode, None | Some(4)) {
                return Err("glTF primitive mode must be TRIANGLES (4)".into());
            }
            if prim.material >= root.materials.len() {
                return Err("primitive references missing material".into());
            }
            let pos = validate_positions(root, bin, prim.attributes.position)?;
            if let Some((z_min, z_max)) = z_bounds {
                for p in &pos {
                    if !p[2].is_finite() || p[2] >= 0.0 || p[2] < z_min || p[2] > z_max {
                        return Err("metric vertex Z outside metric_bounds_meters range".into());
                    }
                }
            }
            let norms = read_vec3(root, bin, prim.attributes.normal, "NORMAL")?;
            let uvs = read_vec2(root, bin, prim.attributes.texcoord_0, "TEXCOORD_0")?;
            if norms.len() != pos.len() || uvs.len() != pos.len() {
                return Err("vertex attribute counts mismatch".into());
            }
            for n in &norms {
                let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                if (len - 1.0).abs() > 1e-3 || n[2] <= 0.0 {
                    return Err("vertex normal not unit length or not +Z oriented".into());
                }
            }
            for uv in &uvs {
                if uv[0] < -1e-5 || uv[0] > 1.0 + 1e-5 || uv[1] < -1e-5 || uv[1] > 1.0 + 1e-5 {
                    return Err("TEXCOORD_0 outside [0, 1]".into());
                }
            }
            let indices = read_indices(root, bin, prim.indices)?;
            if indices.is_empty() || !indices.len().is_multiple_of(3) {
                return Err("triangle index count must be non-zero multiple of 3".into());
            }
            for tri in indices.as_chunks::<3>().0 {
                let (a, b, c) = (
                    *pos.get(tri[0] as usize).ok_or("index out of range")?,
                    *pos.get(tri[1] as usize).ok_or("index out of range")?,
                    *pos.get(tri[2] as usize).ok_or("index out of range")?,
                );
                if degenerate_triangle(a, b, c) {
                    return Err("degenerate zero-area triangle in mesh".into());
                }
            }
            total_verts += pos.len();
            total_tris += indices.len() / 3;
        }
    }
    if total_tris == 0 {
        return Err("glTF must contain at least one triangle".into());
    }
    Ok((total_verts, total_tris))
}

fn validate_positions(
    root: &GltfRoot,
    bin: &[u8],
    acc_idx: usize,
) -> Result<Vec<[f32; 3]>, String> {
    let acc = root
        .accessors
        .get(acc_idx)
        .ok_or("POSITION accessor missing")?;
    let pos = read_vec3(root, bin, acc_idx, "POSITION")?;
    if pos.is_empty() {
        return Err("POSITION accessor empty".into());
    }
    let min = acc.min.as_ref().ok_or("POSITION missing min")?;
    let max = acc.max.as_ref().ok_or("POSITION missing max")?;
    if min.len() != 3 || max.len() != 3 {
        return Err("POSITION min/max length != 3".into());
    }
    let mut calc_min = [f32::INFINITY; 3];
    let mut calc_max = [f32::NEG_INFINITY; 3];
    for p in &pos {
        for axis in 0..3 {
            calc_min[axis] = calc_min[axis].min(p[axis]);
            calc_max[axis] = calc_max[axis].max(p[axis]);
        }
    }
    for axis in 0..3 {
        if (f64::from(calc_min[axis]) - min[axis]).abs() > 1e-4
            || (f64::from(calc_max[axis]) - max[axis]).abs() > 1e-4
        {
            return Err("POSITION accessor min/max mismatches decoded BIN vertices".into());
        }
    }
    Ok(pos)
}

fn accessor_slice<'a>(
    root: &GltfRoot,
    bin: &'a [u8],
    idx: usize,
    expected_type: &str,
    expected_comp: u32,
    stride: usize,
) -> Result<(usize, &'a [u8]), String> {
    let acc = root.accessors.get(idx).ok_or("accessor missing")?;
    if acc.accessor_type != expected_type || acc.component_type != expected_comp {
        return Err(format!("accessor {idx} type/component mismatch"));
    }
    let bv = root
        .buffer_views
        .get(acc.buffer_view)
        .ok_or("accessor bufferView missing")?;
    let needed = acc
        .count
        .checked_mul(stride)
        .and_then(|n| n.checked_add(acc.byte_offset))
        .ok_or("accessor byte overflow")?;
    if needed > bv.byte_length {
        return Err("accessor exceeds bufferView".into());
    }
    let start = bv.byte_offset + acc.byte_offset;
    Ok((acc.count, &bin[start..start + acc.count * stride]))
}

fn read_vec3(
    root: &GltfRoot,
    bin: &[u8],
    idx: usize,
    label: &str,
) -> Result<Vec<[f32; 3]>, String> {
    let (count, raw) = accessor_slice(root, bin, idx, "VEC3", 5126, 12)?;
    let mut out = Vec::with_capacity(count);
    for chunk in raw.as_chunks::<12>().0 {
        let v = [
            f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]),
            f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]),
            f32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]),
        ];
        if !v.iter().all(|f| f.is_finite()) {
            return Err(format!("non-finite float in {label}"));
        }
        out.push(v);
    }
    Ok(out)
}

fn read_vec2(
    root: &GltfRoot,
    bin: &[u8],
    idx: usize,
    label: &str,
) -> Result<Vec<[f32; 2]>, String> {
    let (count, raw) = accessor_slice(root, bin, idx, "VEC2", 5126, 8)?;
    let mut out = Vec::with_capacity(count);
    for chunk in raw.as_chunks::<8>().0 {
        let v = [
            f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]),
            f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]),
        ];
        if !v.iter().all(|f| f.is_finite()) {
            return Err(format!("non-finite float in {label}"));
        }
        out.push(v);
    }
    Ok(out)
}

fn read_indices(root: &GltfRoot, bin: &[u8], idx: usize) -> Result<Vec<u32>, String> {
    let (count, raw) = accessor_slice(root, bin, idx, "SCALAR", 5125, 4)?;
    let mut out = Vec::with_capacity(count);
    for &chunk in raw.as_chunks::<4>().0 {
        out.push(u32::from_le_bytes(chunk));
    }
    Ok(out)
}

fn degenerate_triangle(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> bool {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let cx = ab[1] * ac[2] - ab[2] * ac[1];
    let cy = ab[2] * ac[0] - ab[0] * ac[2];
    let cz = ab[0] * ac[1] - ab[1] * ac[0];
    (cx * cx + cy * cy + cz * cz) <= 1e-14
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or("unexpected EOF reading u32")?;
    Ok(u32::from_le_bytes(slice.try_into().unwrap()))
}
