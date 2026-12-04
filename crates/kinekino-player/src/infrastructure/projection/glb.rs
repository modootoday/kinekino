//! Zero-dependency deterministic glTF 2.0 binary (GLB) serializer.
use crate::{
    application::{
        api::{ApiError, ErrorCode},
        projection::mesh::{MeshPlane, PreparedProjectionMesh},
    },
    domain::projection::ProjectionSpec,
};
use serde::{Deserialize, Serialize};

pub const GLB_MAGIC: u32 = 0x4654_6C67; // "glTF"
pub const GLB_VERSION: u32 = 2;
pub const CHUNK_JSON: u32 = 0x4E4F_534A; // "JSON"
pub const CHUNK_BIN: u32 = 0x004E_4942; // "BIN\0"

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GltfRoot {
    pub asset: GltfAsset,
    pub scene: usize,
    pub scenes: Vec<GltfScene>,
    pub nodes: Vec<GltfNode>,
    pub cameras: Vec<GltfCamera>,
    pub buffers: Vec<GltfBuffer>,
    pub buffer_views: Vec<GltfBufferView>,
    pub accessors: Vec<GltfAccessor>,
    pub samplers: Vec<GltfSampler>,
    pub images: Vec<GltfImage>,
    pub textures: Vec<GltfTexture>,
    pub materials: Vec<GltfMaterial>,
    pub meshes: Vec<GltfMesh>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GltfAsset {
    pub version: String,
    pub generator: String,
    pub extras: GltfExtras,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GltfExtras {
    pub kinekino_projection: ProjectionSpec,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GltfScene {
    pub name: String,
    pub nodes: Vec<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GltfNode {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camera: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mesh: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation: Option<[f64; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<[f64; 4]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GltfCamera {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub perspective: GltfPerspective,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GltfPerspective {
    pub aspect_ratio: f64,
    pub yfov: f64,
    pub znear: f64,
    pub zfar: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GltfBuffer {
    pub byte_length: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GltfBufferView {
    pub buffer: usize,
    pub byte_offset: usize,
    pub byte_length: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GltfAccessor {
    pub buffer_view: usize,
    pub byte_offset: usize,
    pub component_type: u32,
    pub count: usize,
    #[serde(rename = "type")]
    pub accessor_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<Vec<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<Vec<f64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GltfSampler {
    pub mag_filter: u32,
    pub min_filter: u32,
    pub wrap_s: u32,
    pub wrap_t: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GltfImage {
    pub buffer_view: usize,
    pub mime_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GltfTexture {
    pub sampler: usize,
    pub source: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GltfTextureInfo {
    pub index: usize,
    #[serde(rename = "texCoord")]
    pub tex_coord: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GltfPbr {
    pub base_color_texture: GltfTextureInfo,
    pub base_color_factor: [f64; 4],
    pub metallic_factor: f64,
    pub roughness_factor: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GltfMaterial {
    pub name: String,
    pub pbr_metallic_roughness: GltfPbr,
    pub alpha_mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha_cutoff: Option<f64>,
    pub double_sided: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GltfMesh {
    pub name: String,
    pub primitives: Vec<GltfPrimitive>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GltfPrimitive {
    pub attributes: GltfAttributes,
    pub indices: usize,
    pub material: usize,
    #[serde(default)]
    pub mode: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GltfAttributes {
    #[serde(rename = "POSITION")]
    pub position: usize,
    #[serde(rename = "NORMAL")]
    pub normal: usize,
    #[serde(rename = "TEXCOORD_0")]
    pub texcoord_0: usize,
}

pub fn encode_glb(
    mesh: &PreparedProjectionMesh,
    spec: &ProjectionSpec,
    rgba_png: &[u8],
) -> Result<Vec<u8>, ApiError> {
    let mut bin = Vec::new();
    let mut views = Vec::new();
    let mut accessors = Vec::new();
    let mut gltf_meshes = Vec::new();
    let mut nodes = vec![GltfNode {
        name: "projection_camera".into(),
        camera: Some(0),
        mesh: None,
        translation: Some(spec.camera.pose_translation),
        rotation: Some(spec.camera.pose_rotation_xyzw),
    }];
    let mut scene_nodes = vec![0];

    for (i, plane) in mesh.planes.iter().enumerate() {
        let prim = append_plane_buffers(plane, &mut bin, &mut views, &mut accessors);
        gltf_meshes.push(GltfMesh {
            name: plane.name.clone(),
            primitives: vec![prim],
        });
        nodes.push(GltfNode {
            name: plane.name.clone(),
            camera: None,
            mesh: Some(i),
            translation: None,
            rotation: None,
        });
        scene_nodes.push(i + 1);
    }

    let img_view_idx = append_aligned_bytes(&mut bin, &mut views, rgba_png, None);
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }

    let root = build_gltf_root(
        spec,
        scene_nodes,
        nodes,
        bin.len(),
        views,
        accessors,
        img_view_idx,
        gltf_meshes,
    );

    let mut json_bytes = serde_json::to_vec(&root)
        .map_err(|_| ApiError::new(ErrorCode::Internal, "Failed to serialize glTF JSON"))?;
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(b' ');
    }

    let total_len = 12usize
        .checked_add(8 + json_bytes.len())
        .and_then(|n| n.checked_add(8 + bin.len()))
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| ApiError::new(ErrorCode::ResourceExhausted, "GLB exceeds 4 GiB limit"))?;

    let mut glb = Vec::with_capacity(total_len as usize);
    glb.extend_from_slice(&GLB_MAGIC.to_le_bytes());
    glb.extend_from_slice(&GLB_VERSION.to_le_bytes());
    glb.extend_from_slice(&total_len.to_le_bytes());
    glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    glb.extend_from_slice(&CHUNK_JSON.to_le_bytes());
    glb.extend_from_slice(&json_bytes);
    glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    glb.extend_from_slice(&CHUNK_BIN.to_le_bytes());
    glb.extend_from_slice(&bin);
    Ok(glb)
}

#[allow(clippy::too_many_arguments)]
fn build_gltf_root(
    spec: &ProjectionSpec,
    scene_nodes: Vec<usize>,
    nodes: Vec<GltfNode>,
    bin_len: usize,
    buffer_views: Vec<GltfBufferView>,
    accessors: Vec<GltfAccessor>,
    img_view_idx: usize,
    meshes: Vec<GltfMesh>,
) -> GltfRoot {
    GltfRoot {
        asset: GltfAsset {
            version: "2.0".into(),
            generator: "kinekino-projection/1".into(),
            extras: GltfExtras {
                kinekino_projection: spec.clone(),
            },
        },
        scene: 0,
        scenes: vec![GltfScene {
            name: "kinekino_projection_scene".into(),
            nodes: scene_nodes,
        }],
        nodes,
        cameras: vec![GltfCamera {
            name: "projection_camera".into(),
            kind: "perspective".into(),
            perspective: GltfPerspective {
                aspect_ratio: spec.camera.aspect_ratio,
                yfov: spec.camera.yfov_rad,
                znear: spec.camera.znear,
                zfar: spec.camera.zfar,
            },
        }],
        buffers: vec![GltfBuffer {
            byte_length: bin_len,
        }],
        buffer_views,
        accessors,
        samplers: vec![GltfSampler {
            mag_filter: 9729,
            min_filter: 9987,
            wrap_s: 33071,
            wrap_t: 33071,
        }],
        images: vec![GltfImage {
            buffer_view: img_view_idx,
            mime_type: "image/png".into(),
        }],
        textures: vec![GltfTexture {
            sampler: 0,
            source: 0,
        }],
        materials: vec![GltfMaterial {
            name: "projection_plate".into(),
            pbr_metallic_roughness: GltfPbr {
                base_color_texture: GltfTextureInfo {
                    index: 0,
                    tex_coord: 0,
                },
                base_color_factor: [1.0, 1.0, 1.0, spec.material.opacity],
                metallic_factor: 0.0,
                roughness_factor: 1.0,
            },
            alpha_mode: spec.material.alpha_mode.as_gltf_str().into(),
            alpha_cutoff: spec.material.alpha_cutoff,
            double_sided: true,
        }],
        meshes,
    }
}

fn append_aligned_bytes(
    bin: &mut Vec<u8>,
    views: &mut Vec<GltfBufferView>,
    bytes: &[u8],
    target: Option<u32>,
) -> usize {
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let byte_offset = bin.len();
    bin.extend_from_slice(bytes);
    let idx = views.len();
    views.push(GltfBufferView {
        buffer: 0,
        byte_offset,
        byte_length: bytes.len(),
        target,
    });
    idx
}

fn push_f32_accessor(
    bin: &mut Vec<u8>,
    views: &mut Vec<GltfBufferView>,
    accessors: &mut Vec<GltfAccessor>,
    bytes: &[u8],
    count: usize,
    acc_type: &str,
    bounds: Option<(Vec<f64>, Vec<f64>)>,
) -> usize {
    let view = append_aligned_bytes(bin, views, bytes, Some(34962));
    let idx = accessors.len();
    let (min, max) = match bounds {
        Some((mn, mx)) => (Some(mn), Some(mx)),
        None => (None, None),
    };
    accessors.push(GltfAccessor {
        buffer_view: view,
        byte_offset: 0,
        component_type: 5126,
        count,
        accessor_type: acc_type.into(),
        min,
        max,
    });
    idx
}

fn append_plane_buffers(
    plane: &MeshPlane,
    bin: &mut Vec<u8>,
    views: &mut Vec<GltfBufferView>,
    accessors: &mut Vec<GltfAccessor>,
) -> GltfPrimitive {
    let mut pos_bytes = Vec::with_capacity(plane.positions.len() * 12);
    for p in &plane.positions {
        for f in p {
            pos_bytes.extend_from_slice(&f.to_le_bytes());
        }
    }
    let pos_acc = push_f32_accessor(
        bin,
        views,
        accessors,
        &pos_bytes,
        plane.positions.len(),
        "VEC3",
        Some((
            plane.pos_min.iter().map(|&v| f64::from(v)).collect(),
            plane.pos_max.iter().map(|&v| f64::from(v)).collect(),
        )),
    );

    let mut norm_bytes = Vec::with_capacity(plane.normals.len() * 12);
    for n in &plane.normals {
        for f in n {
            norm_bytes.extend_from_slice(&f.to_le_bytes());
        }
    }
    let norm_acc = push_f32_accessor(
        bin,
        views,
        accessors,
        &norm_bytes,
        plane.normals.len(),
        "VEC3",
        None,
    );

    let mut uv_bytes = Vec::with_capacity(plane.texcoords.len() * 8);
    let mut uv_min = [f64::INFINITY; 2];
    let mut uv_max = [f64::NEG_INFINITY; 2];
    for uv in &plane.texcoords {
        for axis in 0..2 {
            let v = f64::from(uv[axis]);
            uv_min[axis] = uv_min[axis].min(v);
            uv_max[axis] = uv_max[axis].max(v);
            uv_bytes.extend_from_slice(&uv[axis].to_le_bytes());
        }
    }
    let uv_acc = push_f32_accessor(
        bin,
        views,
        accessors,
        &uv_bytes,
        plane.texcoords.len(),
        "VEC2",
        Some((uv_min.to_vec(), uv_max.to_vec())),
    );

    let mut idx_bytes = Vec::with_capacity(plane.indices.len() * 4);
    for &i in &plane.indices {
        idx_bytes.extend_from_slice(&i.to_le_bytes());
    }
    let idx_view = append_aligned_bytes(bin, views, &idx_bytes, Some(34963));
    let idx_acc = accessors.len();
    accessors.push(GltfAccessor {
        buffer_view: idx_view,
        byte_offset: 0,
        component_type: 5125,
        count: plane.indices.len(),
        accessor_type: "SCALAR".into(),
        min: None,
        max: None,
    });

    GltfPrimitive {
        attributes: GltfAttributes {
            position: pos_acc,
            normal: norm_acc,
            texcoord_0: uv_acc,
        },
        indices: idx_acc,
        material: 0,
        mode: Some(4),
    }
}
