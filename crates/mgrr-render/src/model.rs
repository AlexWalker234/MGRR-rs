//! Uploading a WMB4 model (+ its textures) to the GPU and drawing it.

use crate::material::{classify, PipelineKind, ShadingParams};
use crate::Renderer;
use glam::Vec3;
use mgrr_formats::dds::{Dds, DdsFormat};
use mgrr_formats::wmb::Wmb;
use mgrr_formats::wta::TextureSet;
use std::collections::HashMap;
use wgpu::util::DeviceExt;

/// GPU vertex: the WMB4 attributes expanded to plain floats on the CPU.
///
/// | WMB4 attribute | file encoding | here |
/// |---|---|---|
/// | position | 3 x f32 | `Float32x3` |
/// | normal | 11:11:10 packed signed | `Float32x3` |
/// | tangent | 4 x u8 (v-127)/127 | `Float32x4` (w = bitangent sign) |
/// | UV / UV2 | 2 x f16 | `Float32x2` |
/// | colour | 4 x u8 | `Unorm8x4` |
/// | bone indices | 4 x u8 (into the batch's bone set) | `Uint8x4` |
/// | bone weights | 4 x u8 | `Unorm8x4` |
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub tangent: [f32; 4],
    pub uv: [f32; 2],
    pub uv2: [f32; 2],
    pub color: [u8; 4],
    pub bone_indices: [u8; 4],
    pub bone_weights: [u8; 4],
}

impl GpuVertex {
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        const ATTRS: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2, 4 => Float32x2, 5 => Unorm8x4,
            6 => Uint8x4, 7 => Unorm8x4
        ];
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &ATTRS,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct MaterialUniform {
    params: [f32; 4],
    params2: [f32; 4],
}

struct GpuMaterial {
    bind_group: wgpu::BindGroup,
    shading: ShadingParams,
}

/// One `draw_indexed` call: a WMB4 batch with its material.
#[derive(Debug, Clone)]
pub struct Draw {
    pub vertex_group: usize,
    pub index_start: u32,
    pub index_count: u32,
    pub base_vertex: i32,
    /// Vertices of the batch (from `base_vertex`).
    pub vertex_count: u32,
    /// Index into `Wmb::batches`.
    pub batch: usize,
    pub material: usize,
    pub mesh: usize,
    /// Batch-data group (0-3) the batch came from.
    pub batch_group: usize,
    /// Index into `Wmb::bone_sets` (the batch's skinning palette), `None`
    /// for unskinned batches.
    pub bone_set: Option<usize>,
    pub visible: bool,
}

/// Upload statistics, for logs and docs.
#[derive(Debug, Clone, Default)]
pub struct ModelStats {
    pub textures_bc: usize,
    pub textures_cpu: usize,
    /// Texture refs (by id) that are not in the object's WTA (shared textures).
    pub textures_missing: Vec<u32>,
    pub unknown_shaders: Vec<String>,
    pub draws: usize,
    pub triangles: usize,
}

pub struct GpuModel {
    vertex_buffers: Vec<wgpu::Buffer>,
    index_buffers: Vec<wgpu::Buffer>,
    materials: Vec<GpuMaterial>,
    pub draws: Vec<Draw>,
    pub mesh_names: Vec<String>,
    pub shader_names: Vec<String>,
    pub stats: ModelStats,
    vertex_positions: Vec<Vec<Vec3>>,
    /// Per vertex group: (bone-set slot indices, weights), for CPU bounds.
    vertex_skin: Vec<Vec<([u8; 4], [f32; 4])>>,
    vertex_ranges: Vec<(usize, u32, u32)>,
    /// Model-space AABB (min, max) of each draw's vertices (bind pose).
    draw_bounds: Vec<(Vec3, Vec3)>,
    /// Union of `draw_bounds`.
    bounds: Option<(Vec3, Vec3)>,
    skin: Skinning,
}

/// GPU textures shared between models (a stage's map pieces all reference
/// the same room/common WTBs), keyed by (texture id, sRGB).
#[derive(Default)]
pub struct TextureLibrary {
    cache: HashMap<(u32, bool), Option<wgpu::TextureView>>,
    white: Option<wgpu::TextureView>,
    flat: Option<wgpu::TextureView>,
}

impl TextureLibrary {
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of distinct textures uploaded so far.
    pub fn uploaded(&self) -> usize {
        self.cache.values().filter(|v| v.is_some()).count()
    }

    /// Looks `id` up in `sets` (first hit wins) and uploads it once.
    fn get(&mut self, r: &Renderer, sets: &[&TextureSet], id: u32, srgb: bool, stats: &mut ModelStats) -> Option<wgpu::TextureView> {
        if let Some(v) = self.cache.get(&(id, srgb)) {
            return v.clone();
        }
        let v = sets.iter().find_map(|s| s.get(id)).and_then(|t| {
            let dds = Dds::parse(t.dds).ok()?;
            upload_dds(r, &dds, srgb, stats)
        });
        self.cache.insert((id, srgb), v.clone());
        v
    }

    fn white(&mut self, r: &Renderer) -> wgpu::TextureView {
        self.white.get_or_insert_with(|| solid_texture(r, [255, 255, 255, 255], true)).clone()
    }

    fn flat(&mut self, r: &Renderer) -> wgpu::TextureView {
        self.flat.get_or_insert_with(|| solid_texture(r, [128, 128, 255, 255], false)).clone()
    }
}

/// GPU skinning state. The WMB's bone sets are flattened into one palette
/// buffer of matrices (`palette`); a skinned draw passes `1 + offset of its
/// bone set` as `first_instance`, so the vertex shader reads
/// `palette[instance_index - 1 + bone_index]`. `first_instance` 0 = unskinned.
struct Skinning {
    bone_sets: Vec<Vec<u8>>,
    /// Offset of each bone set in the palette.
    offsets: Vec<u32>,
    bone_count: usize,
    buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    /// CPU copy of the palette (reused every update).
    scratch: Vec<[[f32; 4]; 4]>,
}

/// Default damage state: meshes named `*_dam1` / `*_dam2` (damaged variants),
/// `danmen*` (cut cross-sections) and `*blood*` are hidden; `*_dam0` and
/// unsuffixed meshes are shown.
pub fn default_mesh_visible(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    if n.contains("danmen") || n.contains("blood") {
        return false;
    }
    if n.contains("_dam") {
        return n.contains("dam0");
    }
    true
}

enum TexKind {
    Albedo,
    Normal,
}

/// Pipeline + shading for material `m` of `wmb`: the shader-name
/// classification, specular from the material parameters (c41 =
/// `specularParam`) and stage cutouts from the albedo's WTA alpha flags.
/// `sets` are the texture sets the model's textures are looked up in.
/// Shared by `GpuModel` and the Bevy port (`mgrr-game`).
pub fn material_shading(wmb: &Wmb, m: &mgrr_formats::wmb::Material, sets: &[&TextureSet]) -> ShadingParams {
    let mut shading = classify(&m.shader_name);
    // Parameters are the pixel-shader constants from c40 on; c41 is
    // `specularParam` (x = intensity, z = exponent; docs/render.md).
    if let (true, Some(&s), Some(&e)) = (shading.specular > 0.0, m.parameters.get(4), m.parameters.get(6)) {
        if (0.0..=10.0).contains(&s) && (1.0..=512.0).contains(&e) {
            shading.specular = (s * 0.3).min(1.2);
            shading.shininess = e;
        }
    }
    // Stage shaders (siv/sis): an albedo texture flagged as having
    // alpha (WTA flags 0x20000000 / 0x10000000) is cut out — foliage,
    // fences, decals. (Characters use albedo alpha as a spec mask.)
    if shading.pipeline == PipelineKind::Opaque && !shading.alpha_is_spec_mask {
        let stage_family = m.shader_name.get(..3).is_some_and(|f| f.eq_ignore_ascii_case("siv") || f.eq_ignore_ascii_case("sis"));
        let albedo_flags = m
            .textures
            .iter()
            .find(|t| t.slot == 0)
            .and_then(|t| wmb.textures.get(t.texture as usize))
            .and_then(|r| sets.iter().find_map(|s| s.get(r.id)))
            .map_or(0, |t| t.flags);
        if stage_family && albedo_flags & 0x3000_0000 != 0 {
            shading.pipeline = PipelineKind::Cutout;
        }
    }
    shading
}

/// The draw calls of a model: every batch-data entry of every group, in
/// mesh order, with the default visibility (group 0 only unless a mesh has
/// nothing there; damage / cut / blood meshes hidden). Shared by
/// `GpuModel` and the Bevy port.
pub fn build_draws(wmb: &Wmb) -> Vec<Draw> {
    let mut draws = Vec::new();
    for (mi, mesh) in wmb.meshes.iter().enumerate() {
        let has_group0 = !mesh.batch_lists[0].is_empty();
        for (g, list) in mesh.batch_lists.iter().enumerate() {
            for &e in list {
                let Some(d) = wmb.batch_data[g].get(e as usize) else { continue };
                let Some(b) = wmb.batches.get(d.batch as usize) else { continue };
                if (d.material as usize) >= wmb.materials.len() || wmb.batch_indices(b).is_none() {
                    continue;
                }
                draws.push(Draw {
                    vertex_group: b.vertex_group as usize,
                    index_start: b.index_start,
                    index_count: b.index_count,
                    base_vertex: b.vertex_start as i32,
                    vertex_count: b.vertex_count,
                    batch: d.batch as usize,
                    material: d.material as usize,
                    mesh: mi,
                    batch_group: g,
                    bone_set: (d.bone_set != 0xFFFF && (d.bone_set as usize) < wmb.bone_sets.len()).then_some(d.bone_set as usize),
                    // Batch-data groups 1-3 hold alternate geometry (pl0100's
                    // group 3 is the exposed cyborg skull/limbs under the skin);
                    // only group 0 is drawn unless a mesh has nothing there.
                    visible: default_mesh_visible(&mesh.name) && (g == 0 || !has_group0),
                });
            }
        }
    }
    draws
}

impl GpuModel {
    pub fn upload(r: &Renderer, wmb: &Wmb, tex: &TextureSet) -> GpuModel {
        Self::upload_shared(r, wmb, &[tex], &mut TextureLibrary::new())
    }

    /// Uploads a model whose textures are looked up in several texture sets
    /// (first hit wins), sharing GPU textures through `lib`.
    pub fn upload_shared(r: &Renderer, wmb: &Wmb, sets: &[&TextureSet], lib: &mut TextureLibrary) -> GpuModel {
        let device = &r.device;
        let mut stats = ModelStats::default();
        let mut vertex_buffers = Vec::new();
        let mut index_buffers = Vec::new();
        let mut vertex_positions: Vec<Vec<Vec3>> = Vec::new();
        let mut vertex_skin = Vec::new();
        for (gi, g) in wmb.vertex_groups.iter().enumerate() {
            let verts: Vec<GpuVertex> = g
                .vertices
                .iter()
                .map(|v| GpuVertex {
                    position: v.position,
                    normal: v.normal,
                    tangent: v.tangent,
                    uv: v.uv,
                    uv2: v.uv2,
                    color: v.color,
                    bone_indices: v.bone_indices,
                    bone_weights: v.bone_weights.map(|w| (w * 255.0).round().clamp(0.0, 255.0) as u8),
                })
                .collect();
            vertex_positions.push(g.vertices.iter().map(|v| Vec3::from(v.position)).collect());
            vertex_skin.push(g.vertices.iter().map(|v| (v.bone_indices, v.bone_weights)).collect());
            // Indices are u16 in the file; keep them u16 on the GPU.
            let mut idx: Vec<u16> = g.indices.iter().map(|&i| i as u16).collect();
            if idx.len() % 2 == 1 {
                idx.push(0); // COPY_BUFFER_ALIGNMENT padding
            }
            vertex_buffers.push(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("vertex group {gi}")),
                contents: if verts.is_empty() { &[0u8; 64] } else { bytemuck::cast_slice(&verts) },
                usage: wgpu::BufferUsages::VERTEX,
            }));
            index_buffers.push(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("index group {gi}")),
                contents: if idx.is_empty() { &[0u8; 4] } else { bytemuck::cast_slice(&idx) },
                usage: wgpu::BufferUsages::INDEX,
            }));
        }

        // Textures, created on first use per (texture ref, colour space).
        let white = lib.white(r);
        let flat = lib.flat(r);
        let mut load = |id: u32, srgb: bool, stats: &mut ModelStats| lib.get(r, sets, id, srgb, stats);

        let mut materials = Vec::new();
        for m in &wmb.materials {
            let shading = material_shading(wmb, m, sets);
            if !shading.known && !stats.unknown_shaders.contains(&m.shader_name) {
                stats.unknown_shaders.push(m.shader_name.clone());
            }
            let mut albedo = None;
            let mut normal = None;
            for t in &m.textures {
                let kind = match t.slot {
                    0 => TexKind::Albedo,
                    2 => TexKind::Normal,
                    _ => continue, // slots 1, 3, 4, 7, 8, 9, 0xA: not used yet (docs/render.md)
                };
                let Some(tref) = wmb.textures.get(t.texture as usize) else { continue };
                let view = load(tref.id, matches!(kind, TexKind::Albedo), &mut stats);
                if view.is_none() && !stats.textures_missing.contains(&tref.id) {
                    stats.textures_missing.push(tref.id);
                }
                match kind {
                    TexKind::Albedo => albedo = view,
                    TexKind::Normal => normal = view,
                }
            }
            let has_normal = shading.normal_map && normal.is_some();
            let alpha_ref = if shading.pipeline == PipelineKind::Cutout { 0.5 } else { 0.0 };
            let u = MaterialUniform {
                params: [
                    if has_normal { 1.0 } else { 0.0 },
                    alpha_ref,
                    shading.specular,
                    if shading.alpha_is_spec_mask { 1.0 } else { 0.0 },
                ],
                // w: exempt from fog (unlit sky domes / backdrops).
                params2: [
                    shading.wrap,
                    shading.shininess,
                    if shading.unlit { 1.0 } else { 0.0 },
                    if shading.unlit { 1.0 } else { 0.0 },
                ],
            };
            let ubuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&m.shader_name),
                contents: bytemuck::bytes_of(&u),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let albedo = albedo.unwrap_or_else(|| white.clone());
            let normal = normal.unwrap_or_else(|| flat.clone());
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&m.shader_name),
                layout: r.material_layout(),
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&albedo) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&normal) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&r.sampler) },
                ],
            });
            materials.push(GpuMaterial { bind_group, shading });
        }

        // Draws: every batch-data entry of every group, in mesh order.
        let draws = build_draws(wmb);
        let mut vertex_ranges = Vec::with_capacity(draws.len());
        for d in &draws {
            stats.triangles += d.index_count as usize / 3;
            vertex_ranges.push((d.vertex_group, d.base_vertex as u32, d.vertex_count));
        }
        stats.draws = draws.len();
        let draw_bounds: Vec<(Vec3, Vec3)> = vertex_ranges
            .iter()
            .map(|&(g, start, count)| {
                let p = &vertex_positions[g];
                let s = (start as usize).min(p.len());
                let e = (s + count as usize).min(p.len());
                p[s..e]
                    .iter()
                    .fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), v: &Vec3| (lo.min(*v), hi.max(*v)))
            })
            .collect();
        let bounds = draw_bounds
            .iter()
            .filter(|(lo, hi)| lo.cmple(*hi).all())
            .fold(None, |acc: Option<(Vec3, Vec3)>, &(lo, hi)| match acc {
                None => Some((lo, hi)),
                Some((a, b)) => Some((a.min(lo), b.max(hi))),
            });

        // Skinning palette: every bone set back to back, initialised to
        // identity (= bind pose).
        let mut offsets = Vec::new();
        let mut total = 0u32;
        for s in &wmb.bone_sets {
            offsets.push(total);
            total += s.len() as u32;
        }
        let scratch = vec![glam::Mat4::IDENTITY.to_cols_array_2d(); (total as usize).max(1)];
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bone palette"),
            contents: bytemuck::cast_slice(&scratch),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bone palette"),
            layout: r.skin_layout(),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        let skin = Skinning {
            bone_sets: wmb.bone_sets.clone(),
            offsets,
            bone_count: wmb.bones.len(),
            buffer,
            bind_group,
            scratch,
        };
        GpuModel {
            vertex_buffers,
            index_buffers,
            materials,
            draws,
            mesh_names: wmb.meshes.iter().map(|m| m.name.clone()).collect(),
            shader_names: wmb.materials.iter().map(|m| m.shader_name.clone()).collect(),
            stats,
            vertex_positions,
            vertex_skin,
            vertex_ranges,
            draw_bounds,
            bounds,
            skin,
        }
    }

    /// Model-space AABB (min, max) over all draws, bind pose.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        self.bounds
    }

    /// Model-space AABB of each entry of `draws` (bind pose; an empty draw
    /// has min > max and is never in the frustum).
    pub fn draw_bounds(&self) -> &[(Vec3, Vec3)] {
        &self.draw_bounds
    }

    /// Number of bones the skinning matrices passed to `set_skin` must cover.
    pub fn bone_count(&self) -> usize {
        self.skin.bone_count
    }

    /// Uploads skinning matrices (one per model bone, model space:
    /// `world * inverse_bind`). They are expanded per bone set into the
    /// palette; missing entries and unused (0xFF) slots get identity.
    pub fn set_skin(&mut self, queue: &wgpu::Queue, skin: &[glam::Mat4]) {
        let s = &mut self.skin;
        for (set, &off) in s.bone_sets.iter().zip(&s.offsets) {
            for (k, &b) in set.iter().enumerate() {
                let m = skin.get(b as usize).copied().unwrap_or(glam::Mat4::IDENTITY);
                s.scratch[off as usize + k] = m.to_cols_array_2d();
            }
        }
        queue.write_buffer(&s.buffer, 0, bytemuck::cast_slice(&s.scratch));
    }

    /// Bounds of the visible vertices after skinning with `skin` (CPU).
    pub fn skinned_bounds(&self, skin: &[glam::Mat4]) -> Option<(Vec3, Vec3)> {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        let mut any = false;
        for (d, &(g, start, count)) in self.draws.iter().zip(&self.vertex_ranges) {
            if !d.visible {
                continue;
            }
            let (Some(p), Some(sk)) = (self.vertex_positions.get(g), self.vertex_skin.get(g)) else { continue };
            let set = d.bone_set.and_then(|i| self.skin.bone_sets.get(i));
            for (v, (bi, bw)) in p.iter().zip(sk).skip(start as usize).take(count as usize) {
                let pos = match set {
                    Some(set) if bw.iter().sum::<f32>() > 1e-3 => {
                        let mut acc = Vec3::ZERO;
                        for k in 0..4 {
                            if bw[k] > 0.0 {
                                let b = set.get(bi[k] as usize).copied().unwrap_or(0xFF) as usize;
                                let m = skin.get(b).copied().unwrap_or(glam::Mat4::IDENTITY);
                                acc += m.transform_point3(*v) * bw[k];
                            }
                        }
                        acc
                    }
                    _ => *v,
                };
                lo = lo.min(pos);
                hi = hi.max(pos);
                any = true;
            }
        }
        any.then_some((lo, hi))
    }

    /// Axis-aligned bounds of the vertices referenced by visible draws.
    pub fn visible_bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        let mut any = false;
        for (d, &(g, start, count)) in self.draws.iter().zip(&self.vertex_ranges) {
            if !d.visible {
                continue;
            }
            let Some(p) = self.vertex_positions.get(g) else { continue };
            for v in p.iter().skip(start as usize).take(count as usize) {
                lo = lo.min(*v);
                hi = hi.max(*v);
                any = true;
            }
        }
        any.then_some((lo, hi))
    }

    pub fn shading(&self, material: usize) -> Option<&ShadingParams> {
        self.materials.get(material).map(|m| &m.shading)
    }

    /// Records the visible draws that use pipeline `kind` for instance
    /// `object` (index into the renderer's per-frame object transforms);
    /// `mask[i]` = draw `i` is inside the view frustum.
    pub(crate) fn draw_object(&self, pass: &mut wgpu::RenderPass<'_>, kind: PipelineKind, object: u32, mask: &[bool]) {
        let mut bound = false;
        let mut last_material = usize::MAX;
        let mut last_group = usize::MAX;
        for (i, d) in self.draws.iter().enumerate() {
            if !d.visible || !mask.get(i).copied().unwrap_or(true) {
                continue;
            }
            let m = &self.materials[d.material];
            if m.shading.pipeline != kind {
                continue;
            }
            if !bound {
                pass.set_bind_group(2, &self.skin.bind_group, &[]);
                bound = true;
            }
            if d.material != last_material {
                pass.set_bind_group(1, &m.bind_group, &[]);
                last_material = d.material;
            }
            if d.vertex_group != last_group {
                pass.set_vertex_buffer(0, self.vertex_buffers[d.vertex_group].slice(..));
                pass.set_index_buffer(self.index_buffers[d.vertex_group].slice(..), wgpu::IndexFormat::Uint16);
                last_group = d.vertex_group;
            }
            // first_instance packs the object index (upper 16 bits) and the
            // palette base + 1 (lower 16 bits, 0 = unskinned; see `Skinning`).
            let palette = d.bone_set.map_or(0, |s| 1 + self.skin.offsets[s]).min(0xFFFF);
            let inst = (object << 16) | palette;
            pass.draw_indexed(d.index_start..d.index_start + d.index_count, d.base_vertex, inst..inst + 1);
        }
    }
}

pub(crate) fn solid_texture(r: &Renderer, rgba: [u8; 4], srgb: bool) -> wgpu::TextureView {
    let format = if srgb { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm };
    let t = r.device.create_texture_with_data(
        &r.queue,
        &wgpu::TextureDescriptor {
            label: Some("solid"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &rgba,
    );
    t.create_view(&Default::default())
}

fn bc_format(f: DdsFormat, srgb: bool) -> Option<wgpu::TextureFormat> {
    use wgpu::TextureFormat as T;
    Some(match (f, srgb) {
        (DdsFormat::Dxt1, false) => T::Bc1RgbaUnorm,
        (DdsFormat::Dxt1, true) => T::Bc1RgbaUnormSrgb,
        (DdsFormat::Dxt3, false) => T::Bc2RgbaUnorm,
        (DdsFormat::Dxt3, true) => T::Bc2RgbaUnormSrgb,
        (DdsFormat::Dxt5, false) => T::Bc3RgbaUnorm,
        (DdsFormat::Dxt5, true) => T::Bc3RgbaUnormSrgb,
        (DdsFormat::Bc4, _) => T::Bc4RUnorm,
        (DdsFormat::Bc5, _) => T::Bc5RgUnorm,
        _ => return None,
    })
}

/// Uploads a DDS: block-compressed levels as-is when the device supports BC
/// (and the top level is a whole number of blocks), otherwise the top mip
/// decoded to RGBA8 on the CPU. Cube maps and unknown formats return `None`.
pub(crate) fn upload_dds(r: &Renderer, dds: &Dds, srgb: bool, stats: &mut ModelStats) -> Option<wgpu::TextureView> {
    if dds.cubemap || dds.width == 0 || dds.height == 0 {
        return None;
    }
    let size = wgpu::Extent3d { width: dds.width, height: dds.height, depth_or_array_layers: 1 };
    let desc = |format, mips| wgpu::TextureDescriptor {
        label: Some("dds"),
        size,
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    };
    let bc = bc_format(dds.format, srgb).filter(|_| r.bc && dds.width.is_multiple_of(4) && dds.height.is_multiple_of(4));
    if let Some(format) = bc {
        // Only keep levels that are fully present in the payload.
        let max_mips = 32 - dds.width.max(dds.height).leading_zeros();
        let mut levels = Vec::new();
        for l in 0..dds.mip_count.min(max_mips) {
            match dds.level(l) {
                Some(d) => levels.push(d),
                None => break,
            }
        }
        if !levels.is_empty() {
            let tex = r.device.create_texture(&desc(format, levels.len() as u32));
            let block = dds.format.block_bytes().unwrap_or(16) as u32;
            for (l, data) in levels.iter().enumerate() {
                let (w, h) = ((dds.width >> l).max(1), (dds.height >> l).max(1));
                let (bw, bh) = (w.div_ceil(4), h.div_ceil(4));
                r.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &tex,
                        mip_level: l as u32,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    data,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bw * block), rows_per_image: Some(bh) },
                    wgpu::Extent3d { width: bw * 4, height: bh * 4, depth_or_array_layers: 1 },
                );
            }
            stats.textures_bc += 1;
            return Some(tex.create_view(&Default::default()));
        }
    }
    let rgba = dds.decode_rgba8()?;
    let format = if srgb { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm };
    let tex = r.device.create_texture_with_data(&r.queue, &desc(format, 1), wgpu::util::TextureDataOrder::LayerMajor, &rgba);
    stats.textures_cpu += 1;
    Some(tex.create_view(&Default::default()))
}
