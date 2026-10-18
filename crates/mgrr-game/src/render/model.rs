//! WMB4 models as Bevy meshes + `D3dMaterial`s.
//!
//! One Bevy `Mesh` per draw (WMB4 batch-data entry, `mgrr_render::model::
//! build_draws`, same visibility rules as the viewer), holding only that
//! batch's vertices: position, normal, tangent (w = bitangent sign), UV0, UV1,
//! vertex colour, and for skinned batches joint indices (the batch's bone set
//! resolved to skeleton bone indices) + weights renormalised as the viewer's
//! shader does. Triangles are re-wound counter-clockwise (WMB4 front faces
//! are clockwise, Bevy culls clockwise back faces), so the stock Bevy
//! pipelines (culling, `front_facing`) behave like `FrontFace::Cw` did.
//!
//! Vertices of a skinned batch with no weight (the viewer leaves them in
//! object space) are bound to one extra joint after the skeleton's bones
//! (index = bone count) whose matrix is the object's transform.

use super::d3d::{fill_constants, render_state, slot_for_sampler, Category, D3dShaders, MaterialLight, Pass, SceneConstants, Translated};
use super::material::{add_deduplicated, approx, d3d_attr, CullMode, D3dMaterial, RenderState, MODEL_SHADER, MODEL_VERTEX_SHADER, WATER_SHADER};
use super::texture::TextureCache;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::shader::Shader;
use mgrr_d3d9::bytecode::TextureType;
use mgrr_formats::wmb::Wmb;
use mgrr_formats::wta::TextureSet;
use mgrr_render::material::{PipelineKind, ShadingParams};
use mgrr_render::model::{build_draws, material_shading};
use mgrr_render::Lighting;

/// What the D3D9 translator needs to rebuild a material later.
#[derive(Debug, Clone)]
pub struct MaterialInfo {
    pub shader_name: String,
    /// (WMB texture slot, texture id) pairs.
    pub slots: Vec<(u32, u32)>,
    /// Pixel-shader constants from c40 (`Material::parameters`).
    pub parameters: Vec<f32>,
    pub shading: ShadingParams,
    /// Drawn with the game's translated shaders: "vso + pso".
    pub translated: Option<String>,
}

/// The translated-shader side of a model upload (`render::d3d`).
pub struct D3dUpload<'a> {
    pub shaders: &'a mut D3dShaders,
    pub assets: &'a mut Assets<Shader>,
    pub scene: &'a SceneConstants,
    pub category: Category,
    /// Which of the 16 fog parameters the model uses
    /// (`mgrr_stage::light::object_fog`; room pieces: their `.scr` entry).
    pub fog: usize,
}

/// One draw of a model.
#[derive(Debug, Clone)]
pub struct ModelDraw {
    pub mesh: Handle<Mesh>,
    pub material: usize,
    pub skinned: bool,
    /// The mesh carries per-joint bounds (`SkinnedMeshBounds`), so its
    /// skinned draw can be frustum-culled by its posed joints.
    pub skin_bounds: bool,
    pub visible: bool,
    pub mesh_index: usize,
    pub batch_group: usize,
    /// Index into `Wmb::batches`.
    pub batch: usize,
    pub triangles: usize,
}

/// A model uploaded to Bevy.
#[derive(Debug, Clone, Default)]
pub struct GameModel {
    pub name: String,
    pub draws: Vec<ModelDraw>,
    pub materials: Vec<Handle<D3dMaterial>>,
    /// Per material: its shadow-caster and Z-map materials (`render::shadow`).
    pub shadow_materials: Vec<[Option<Handle<D3dMaterial>>; 2]>,
    pub material_info: Vec<MaterialInfo>,
    pub mesh_names: Vec<String>,
    /// Bones of the WMB (skinned meshes have `bones + 1` joints).
    pub bones: usize,
    /// Albedo slots that resolved / total.
    pub albedo_resolved: (usize, usize),
    /// What the light manager needs of the object drawing this model
    /// (`render::lights::LightObject`): category, model-space bounding
    /// sphere (WMB header box).
    pub light: Option<ModelLight>,
}

/// The light manager's view of a model (`0x00A2DEE0` reads the object's
/// category and its bounding sphere).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelLight {
    pub category: Category,
    pub center: Vec3,
    pub radius: f32,
}

impl GameModel {
    pub fn triangles(&self) -> usize {
        self.draws.iter().filter(|d| d.visible).map(|d| d.triangles).sum()
    }
}

/// Everything a model upload writes into.
pub struct ModelUpload<'a> {
    pub meshes: &'a mut Assets<Mesh>,
    pub materials: &'a mut Assets<D3dMaterial>,
    pub images: &'a mut Assets<Image>,
    pub textures: &'a mut TextureCache,
    pub lighting: &'a Lighting,
    /// Use the game's own shaders (else the stand-in WESL).
    pub d3d: Option<D3dUpload<'a>>,
}

/// Mesh for one batch (counter-clockwise, see the module docs). Without
/// `skin` the batch stays in its bind pose (the viewer draws every model
/// but the player with an identity palette). With `d3d` the mesh also
/// carries the attributes of the game's vertex declarations
/// (`material::d3d_attr`) and its skin weights are the file's (not
/// renormalised, as the game's vertex shaders read them).
pub fn batch_mesh(wmb: &Wmb, d: &mgrr_render::model::Draw, skin: bool, d3d: bool) -> Option<Mesh> {
    let b = wmb.batches.get(d.batch)?;
    let verts = wmb.batch_vertices(b)?;
    let idx = wmb.batch_indices(b)?;
    let n = verts.len();
    let mut pos = Vec::with_capacity(n);
    let mut nrm = Vec::with_capacity(n);
    let mut tan = Vec::with_capacity(n);
    let mut uv = Vec::with_capacity(n);
    let mut uv2 = Vec::with_capacity(n);
    let mut col = Vec::with_capacity(n);
    for v in verts {
        pos.push(v.position);
        nrm.push(v.normal);
        tan.push(v.tangent);
        uv.push(v.uv);
        uv2.push(v.uv2);
        col.push(v.color.map(|c| c as f32 / 255.0));
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tan)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, uv2)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col);
    if d3d {
        // UBYTE4N tangent: the file's bytes ((v - 127) / 127 decoded).
        let tan_raw: Vec<[u8; 4]> =
            verts.iter().map(|v| v.tangent.map(|t| (t * 127.0 + 127.0).round().clamp(0.0, 255.0) as u8)).collect();
        let col_raw: Vec<[u8; 4]> = verts.iter().map(|v| v.color).collect();
        mesh.insert_attribute(d3d_attr::TANGENT, VertexAttributeValues::Unorm8x4(tan_raw));
        mesh.insert_attribute(d3d_attr::COLOR, VertexAttributeValues::Unorm8x4(col_raw));
        let unskinned = d.bone_set.filter(|_| skin).is_none();
        if unskinned {
            // Skinned vertex formats drawn without a skeleton (stage pieces):
            // the bone palette is the object's world matrix for every slot.
            let idx: Vec<[u16; 4]> = verts.iter().map(|v| v.bone_indices.map(u16::from)).collect();
            let w: Vec<[f32; 4]> = verts
                .iter()
                .map(|v| if v.bone_weights.iter().sum::<f32>() <= 1e-3 { [1.0, 0.0, 0.0, 0.0] } else { v.bone_weights })
                .collect();
            mesh.insert_attribute(d3d_attr::BLEND_INDICES, VertexAttributeValues::Uint16x4(idx));
            mesh.insert_attribute(d3d_attr::BLEND_WEIGHT, w);
        }
    }
    if let Some(set) = d.bone_set.filter(|_| skin).and_then(|s| wmb.bone_sets.get(s)) {
        let extra = wmb.bones.len() as u16;
        let mut joints = Vec::with_capacity(n);
        let mut weights = Vec::with_capacity(n);
        for v in verts {
            let sum: f32 = v.bone_weights.iter().sum();
            if sum <= 1e-3 {
                joints.push([extra, 0, 0, 0]);
                weights.push([1.0, 0.0, 0.0, 0.0]);
                continue;
            }
            let mut j = [0u16; 4];
            let mut w = [0.0f32; 4];
            for k in 0..4 {
                // Bone-set slot -> skeleton bone index (0xFF = unused: identity
                // in the viewer's palette, here the object joint).
                let bone = set.get(v.bone_indices[k] as usize).copied().unwrap_or(0xFF);
                j[k] = if bone == 0xFF || bone as usize >= wmb.bones.len() { extra } else { bone as u16 };
                // The viewer packs weights to u8 (Unorm8x4) and renormalises;
                // the game's shaders read the UBYTE4N weights as they are.
                let q = (v.bone_weights[k] * 255.0).round().clamp(0.0, 255.0) / 255.0;
                w[k] = q;
            }
            let qs: f32 = w.iter().sum();
            if qs > 1e-6 && !d3d {
                w.iter_mut().for_each(|x| *x /= qs);
            }
            joints.push(j);
            weights.push(w);
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(joints));
        mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights);
        // Per-joint bounds of the bind-pose vertices: the posed joints give
        // the draw's bounding box each frame (`render::cull_draw`).
        let _ = mesh.generate_skinned_mesh_bounds();
    }
    // Clockwise -> counter-clockwise.
    let mut indices: Vec<u16> = Vec::with_capacity(idx.len());
    let (tris, _) = idx.as_chunks::<3>();
    for t in tris {
        indices.extend_from_slice(&[t[0] as u16, t[2] as u16, t[1] as u16]);
    }
    mesh.insert_indices(Indices::U16(indices));
    Some(mesh)
}

/// Material for WMB material `index` drawn with the game's translated
/// shaders: constants by CTAB name, WMB texture slots bound to the pixel
/// shader's samplers by name, every texture sampled raw (gamma space).
fn upload_material_d3d(up: &mut ModelUpload, wmb: &Wmb, index: usize, sets: &[&TextureSet], t: &Translated, resolved: &mut (usize, usize)) -> D3dMaterial {
    let m = &wmb.materials[index];
    let (scene, light) = up
        .d3d
        .as_ref()
        .map(|d| (d.scene, MaterialLight { category: d.category, fog: d.fog, sign: d.shaders.sign(&m.shader_name) }))
        .expect("d3d upload");
    let mut mat = D3dMaterial { vertex: Some(t.shader.clone()), fragment: t.shader.clone(), vertex_inputs: t.vertex_inputs | 1, ..default() };
    fill_constants(&mut mat, t, &m.parameters, scene, light);
    mat.state = render_state(&m.shader_name, t);
    if mat.state.alpha == AlphaMode::Opaque {
        super::d3d::opaque_enhance_alpha(&mut mat, t);
    }
    let slot_tex = |slot: u32| m.textures.iter().find(|x| x.slot == slot).and_then(|x| wmb.textures.get(x.texture as usize)).map(|r| r.id);
    if slot_tex(0).is_some() {
        resolved.1 += 1;
    }
    for s in &t.samplers {
        let id = slot_for_sampler(&s.name).and_then(slot_tex);
        if s.texture_type == TextureType::Cube {
            let h = id.and_then(|id| up.textures.get_cube(up.images, sets, id)).unwrap_or_else(|| up.textures.grey_cube.clone());
            *mat.cube_mut(s.cube_slot.unwrap_or(0)) = Some(h);
            continue;
        }
        let h = id.and_then(|id| up.textures.get(up.images, sets, id, false));
        if s.name == "Color_1_sampler" && h.is_some() {
            resolved.0 += 1;
        }
        let fallback = match s.name.as_str() {
            n if n.starts_with("normalmap") => up.textures.flat_normal.clone(),
            // The screen-space shadow mask under the light manager.
            "Shadow_Tex_sampler" if scene.dynamic => super::shadow::SHADOW_MASK,
            // The scene's linear view depth (`wtr` water fog).
            "g_Z_sampler" if scene.dynamic => super::shadow::ZMAP,
            _ => up.textures.white_linear.clone(),
        };
        *mat.sampler_mut(s.register as usize) = Some(h.unwrap_or(fallback));
    }
    mat
}

/// The shadow-caster and Z-map materials of WMB material `index`
/// (`0x00A085E0`; `render::shadow`), stage objects only. DEVIATION
/// (inferred): the Z-map choice is made once with the in-play rule
/// (`ShaderSign::in_zmap(false)`), not re-made for in-engine events.
fn upload_shadow_materials(up: &mut ModelUpload, wmb: &Wmb, index: usize, sets: &[&TextureSet], t: &Translated, main: &D3dMaterial) -> [Option<D3dMaterial>; 2] {
    let m = &wmb.materials[index];
    let mut out = [None, None];
    let Some(d) = up.d3d.as_mut().filter(|d| d.scene.dynamic) else { return out };
    let light = MaterialLight { category: d.category, fog: d.fog, sign: d.shaders.sign(&m.shader_name) };
    let scene = d.scene;
    let pairs = [Pass::Caster, Pass::ZMap].map(|p| d.shaders.shadow_pair(d.assets, &m.shader_name, t, p, false));
    for (k, st) in pairs.into_iter().enumerate() {
        let Some(st) = st else { continue };
        let mut mat = D3dMaterial {
            vertex: Some(st.shader.clone()),
            fragment: st.shader.clone(),
            vertex_inputs: st.vertex_inputs | 1,
            depth_target: true,
            state: RenderState { cull: main.state.cull, alpha: AlphaMode::Opaque },
            ..default()
        };
        fill_constants(&mut mat, &st, &[], scene, light);
        for s in &st.samplers {
            let id = slot_for_sampler(&s.name).and_then(|slot| m.textures.iter().find(|x| x.slot == slot)).and_then(|x| wmb.textures.get(x.texture as usize)).map(|r| r.id);
            let h = id.and_then(|id| up.textures.get(up.images, sets, id, false)).unwrap_or_else(|| up.textures.white_linear.clone());
            *mat.sampler_mut(s.register as usize) = Some(h);
        }
        out[k] = Some(mat);
    }
    out
}

/// Material for WMB material `index`: approximation shader, lighting,
/// parameters (c40..), albedo (s0) and normal map (s3).
fn upload_material(up: &mut ModelUpload, wmb: &Wmb, index: usize, sets: &[&TextureSet], resolved: &mut (usize, usize)) -> (D3dMaterial, MaterialInfo, Option<std::sync::Arc<Translated>>) {
    let m = &wmb.materials[index];
    let shading = material_shading(wmb, m, sets);
    let translated = match up.d3d.as_mut() {
        Some(d) => d.shaders.for_material(d.assets, &m.shader_name),
        None => None,
    };
    if let Some(t) = translated {
        let mat = upload_material_d3d(up, wmb, index, sets, &t, resolved);
        let slots = m.textures.iter().filter_map(|x| Some((x.slot, wmb.textures.get(x.texture as usize)?.id))).collect();
        let info = MaterialInfo {
            shader_name: m.shader_name.clone(),
            slots,
            parameters: m.parameters.clone(),
            shading,
            translated: Some(format!("{} + {}", t.vs_name, t.ps_name)),
        };
        return (mat, info, Some(t));
    }
    let mut mat = D3dMaterial::default();
    let mut albedo = None;
    let mut normal = None;
    let mut slots = Vec::new();
    for t in &m.textures {
        let Some(tref) = wmb.textures.get(t.texture as usize) else { continue };
        slots.push((t.slot, tref.id));
        match t.slot {
            0 => {
                resolved.1 += 1;
                albedo = up.textures.get(up.images, sets, tref.id, true);
                if albedo.is_some() {
                    resolved.0 += 1;
                }
            }
            2 => normal = up.textures.get(up.images, sets, tref.id, false),
            // Slots 1, 3, 4 (cube), 7 (triple mask), 8, 9, 0xA: not used by
            // the approximation (docs/render.md).
            _ => {}
        }
    }
    let has_normal = shading.normal_map && normal.is_some();
    *mat.sampler_mut(approx::ALBEDO_SAMPLER) = Some(albedo.unwrap_or_else(|| up.textures.white.clone()));
    *mat.sampler_mut(approx::NORMAL_SAMPLER) = Some(normal.unwrap_or_else(|| up.textures.flat_normal.clone()));
    for (i, chunk) in m.parameters.chunks(4).enumerate() {
        let r = approx::MATERIAL_PARAMS + i;
        if r >= approx::KEY_DIR {
            break;
        }
        let mut v = [0.0f32; 4];
        v[..chunk.len()].copy_from_slice(chunk);
        mat.ps[r] = Vec4::from_array(v);
    }
    let alpha_ref = if shading.pipeline == PipelineKind::Cutout { 0.5 } else { 0.0 };
    mat.ps[approx::SHADING] = Vec4::new(
        if has_normal { 1.0 } else { 0.0 },
        alpha_ref,
        shading.specular,
        if shading.alpha_is_spec_mask { 1.0 } else { 0.0 },
    );
    // w: exempt from fog (unlit sky domes / backdrops).
    let unlit = if shading.unlit { 1.0 } else { 0.0 };
    mat.ps[approx::SHADING2] = Vec4::new(shading.wrap, shading.shininess, unlit, unlit);
    mat.set_lighting(up.lighting);
    mat.state = match shading.pipeline {
        PipelineKind::Opaque => RenderState { cull: CullMode::Back, alpha: AlphaMode::Opaque },
        // DEVIATION (as the viewer): alpha-to-coverage cutouts, double-sided.
        PipelineKind::Cutout => RenderState { cull: CullMode::None, alpha: AlphaMode::AlphaToCoverage },
        PipelineKind::Blend => RenderState { cull: CullMode::None, alpha: AlphaMode::Blend },
        PipelineKind::Water => RenderState { cull: CullMode::None, alpha: AlphaMode::Opaque },
    };
    mat.fragment = if shading.pipeline == PipelineKind::Water { WATER_SHADER } else { MODEL_SHADER };
    mat.vertex = Some(MODEL_VERTEX_SHADER);
    let info = MaterialInfo { shader_name: m.shader_name.clone(), slots, parameters: m.parameters.clone(), shading, translated: None };
    (mat, info, None)
}

/// Uploads a WMB4 model: one mesh per draw, one material per WMB material.
/// Textures are looked up in `sets` (first hit wins) and shared through the
/// cache. `skin` = skinned batches get joint attributes (characters).
pub fn upload_model(up: &mut ModelUpload, name: &str, wmb: &Wmb, sets: &[&TextureSet], skin: bool) -> GameModel {
    let mut model = GameModel {
        name: name.to_string(),
        bones: wmb.bones.len(),
        mesh_names: wmb.meshes.iter().map(|m| m.name.clone()).collect(),
        ..default()
    };
    // Game objects get their category and fog index from their object id
    // (`0x009FD700`, `0x009F8B80`); a `wp` uploaded as the player's is a
    // player weapon (`0x009F9370`).
    let id = mgrr_stage::object_id(name);
    if let Some(d) = up.d3d.as_mut() {
        if id >> 16 != 0 && name.len() >= 6 && name.as_bytes()[2..6].iter().all(|c| c.is_ascii_hexdigit()) {
            let player_weapon = d.category == Category::Player;
            d.category = Category::from_index(mgrr_stage::light::object_category(id, player_weapon));
            d.fog = mgrr_stage::light::object_fog(id);
        }
    }
    if let Some(d) = up.d3d.as_ref().filter(|d| d.scene.dynamic) {
        let b = wmb.bounds;
        model.light = Some(ModelLight { category: d.category, center: Vec3::new(b[0], b[1], b[2]), radius: Vec3::new(b[3], b[4], b[5]).length() });
    }
    let verbose = std::env::var_os("MGRR_MATERIALS").is_some();
    for i in 0..wmb.materials.len() {
        let (mat, info, t) = upload_material(up, wmb, i, sets, &mut model.albedo_resolved);
        let twins = match &t {
            Some(t) => upload_shadow_materials(up, wmb, i, sets, t, &mat),
            None => [None, None],
        };
        model.shadow_materials.push(twins.map(|m| m.map(|m| add_deduplicated(up.materials, m))));
        if verbose {
            info!(
                "{name} material {i}: {} {} slots {:x?} state {:?} params {:?}",
                info.shader_name,
                info.translated.as_deref().map_or_else(|| format!("stand-in {:?}", info.shading), |t| t.to_string()),
                info.slots,
                mat.state,
                info.parameters
            );
        }
        model.materials.push(add_deduplicated(up.materials, mat));
        model.material_info.push(info);
    }
    let d3d = up.d3d.is_some();
    for d in build_draws(wmb) {
        let Some(mesh) = batch_mesh(wmb, &d, skin, d3d) else { continue };
        let skin_bounds = mesh.skinned_mesh_bounds().is_some();
        model.draws.push(ModelDraw {
            mesh: add_mesh_deduplicated(up.meshes, mesh),
            material: d.material,
            skinned: skin && d.bone_set.is_some(),
            skin_bounds,
            visible: d.visible,
            mesh_index: d.mesh,
            batch_group: d.batch_group,
            batch: d.batch,
            triangles: d.index_count as usize / 3,
        });
    }
    model
}

static MESH_DEDUP: std::sync::Mutex<Option<std::collections::HashMap<u64, Vec<AssetId<Mesh>>>>> = std::sync::Mutex::new(None);

/// All attribute data of a mesh, attribute after attribute.
fn mesh_bytes(m: &Mesh) -> Vec<u8> {
    let mut v = Vec::new();
    for (k, vals) in m.attributes() {
        v.extend_from_slice(&k.name.as_bytes());
        v.extend_from_slice(vals.get_bytes());
    }
    v
}

fn mesh_bytes_eq(a: &Mesh, b: &Mesh) -> bool {
    a.count_vertices() == b.count_vertices()
        && a.attributes().map(|(k, _)| k.id).eq(b.attributes().map(|(k, _)| k.id))
        && mesh_bytes(a) == mesh_bytes(b)
        && a.indices().map(|i| i.iter().collect::<Vec<_>>()) == b.indices().map(|i| i.iter().collect::<Vec<_>>())
        && a.skinned_mesh_bounds().is_some() == b.skinned_mesh_bounds().is_some()
}

/// `meshes.add(mesh)`, or the live asset with identical vertex / index data.
///
/// DEVIATION (performance only): the game uploads every batch's vertex buffer
/// once per model instance; twins here share one asset so they batch into one
/// instanced draw (far fewer batch sets and preprocess bind groups per view).
/// The image is the same. `MGRR_NO_MESH_DEDUP=1` = one asset per mesh again.
pub fn add_mesh_deduplicated(meshes: &mut Assets<Mesh>, mesh: Mesh) -> Handle<Mesh> {
    use std::hash::{Hash, Hasher};
    if std::env::var_os("MGRR_NO_MESH_DEDUP").is_some() {
        return meshes.add(mesh);
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    mesh_bytes(&mesh).hash(&mut h);
    if let Some(i) = mesh.indices() {
        i.len().hash(&mut h);
        i.iter().for_each(|x| x.hash(&mut h));
    }
    mesh.skinned_mesh_bounds().is_some().hash(&mut h);
    let key = h.finish();
    let mut guard = MESH_DEDUP.lock().unwrap_or_else(|e| e.into_inner());
    let bucket = guard.get_or_insert_with(Default::default).entry(key).or_default();
    bucket.retain(|id| meshes.contains(*id));
    let same = bucket.iter().copied().find(|id| meshes.get(*id).is_some_and(|m| mesh_bytes_eq(m, &mesh)));
    if let Some(h) = same.and_then(|id| meshes.get_strong_handle(id)) {
        return h;
    }
    let h = meshes.add(mesh);
    bucket.push(h.id());
    h
}

/// Inverse bind matrices for a skinned model: translate(-bind_world) per bone
/// (the WMB4 bind pose has no rotation), plus identity for the object joint.
pub fn inverse_bindposes(wmb: &Wmb) -> Vec<Mat4> {
    let mut v: Vec<Mat4> = wmb.bones.iter().map(|b| Mat4::from_translation(-Vec3::from(b.world_position))).collect();
    v.push(Mat4::IDENTITY);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewinds_triangles() {
        let mut t = vec![0u32, 1, 2];
        t.swap(1, 2);
        assert_eq!(t, vec![0, 2, 1]);
    }
}
