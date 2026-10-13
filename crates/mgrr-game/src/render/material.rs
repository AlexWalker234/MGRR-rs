//! `D3dMaterial`: a Bevy `Material` shaped like a Direct3D 9 draw.
//!
//! The original renders every model with a compiled `ps_3_0` / `vs_3_0`
//! pair from `GameData/shader.dat` (`docs/re/shaders.md`) that reads float4
//! constant registers (`c0..c255`) and samplers (`s0..s15`). This material
//! carries exactly that interface, per material:
//!
//! * `ps` / `vs`: the pixel- and vertex-shader float4 constant registers,
//!   bound as `var<uniform> ps_c: array<vec4<f32>, 256>` (binding 0) and
//!   `vs_c` (binding 1);
//! * `s[0..16]`: one texture + sampler per D3D9 sampler register (bindings
//!   `2 + 2·n` texture, `3 + 2·n` sampler); the sampler state comes from the
//!   bound image (`Image::sampler`);
//! * `fragment` / `vertex`: the shader handles, chosen per material through
//!   the specialization key — shaders generated at load time (subsystem 10)
//!   plug in here via [`register_runtime_shader`];
//! * `state`: the fixed-function state D3D9 sets per draw (cull, alpha mode).
//!
//! Until the translator exists, `fragment` is one of our approximation
//! shaders (`shaders/model.wesl`, `shaders/water.wesl`, ports of
//! `mgrr-render`'s `model.wgsl`), which read their inputs from a reserved
//! register range (`APPROX_*` below; the game's own register map is in
//! `docs/re/shaders.md`: material parameters from c40, `light_Color` c61,
//! `fog` c67, ...). Their vertex stage (`shaders/model_vs.wesl`) is the
//! viewer's `vs_main` on Bevy's mesh bindings and skinning, writing Bevy's
//! `forward_io::VertexOutput`.

use bevy::asset::{uuid_handle, Asset};
use bevy::mesh::{MeshVertexAttribute, MeshVertexBufferLayoutRef, VertexFormat};
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, Face, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::Shader;
use mgrr_render::Lighting;

/// Number of float4 constant registers per shader stage (D3D9 SM3 `c#`).
pub const CONSTANT_REGISTERS: usize = 256;
/// D3D9 sampler registers `s0..s15`.
pub const SAMPLER_REGISTERS: usize = 16;
/// Cube-map sampler slots (a translated shader's cube samplers in order;
/// bindings `34 + 2·k` / `35 + 2·k`).
pub const CUBE_SLOTS: usize = 2;

/// Vertex attributes of meshes drawn with translated vertex shaders, in the
/// encodings of the game's vertex declarations (`render::d3d`).
pub mod d3d_attr {
    use super::*;
    /// TANGENT0 as UBYTE4N (the raw WMB4 bytes).
    pub const TANGENT: MeshVertexAttribute = MeshVertexAttribute::new("D3D_Tangent", 0x4d47_5201, VertexFormat::Unorm8x4);
    /// COLOR0 as UBYTE4N (byte order of the file, no D3DCOLOR swizzle).
    pub const COLOR: MeshVertexAttribute = MeshVertexAttribute::new("D3D_Color", 0x4d47_5202, VertexFormat::Unorm8x4);
    /// BLENDINDICES0 of unskinned draws (stage pieces with skinned vertex
    /// formats; Bevy's JOINT_INDEX would make the draw skinned).
    pub const BLEND_INDICES: MeshVertexAttribute = MeshVertexAttribute::new("D3D_BlendIndices", 0x4d47_5203, VertexFormat::Uint16x4);
    /// BLENDWEIGHT0 of unskinned draws.
    pub const BLEND_WEIGHT: MeshVertexAttribute = MeshVertexAttribute::new("D3D_BlendWeight", 0x4d47_5204, VertexFormat::Float32x4);
}

/// Registers our approximation shaders read (not the game's own layout;
/// a translated shader gets its constants where its CTAB says).
pub mod approx {
    /// Material parameters as the game stores them: pixel-shader constants
    /// from c40 on (c40 `ambient_rate`, c41 `specularParam`, ...).
    pub const MATERIAL_PARAMS: usize = 40;
    pub const KEY_DIR: usize = 224;
    pub const KEY_COLOR: usize = 225;
    pub const FILL_DIR: usize = 226;
    pub const FILL_COLOR: usize = 227;
    pub const AMBIENT_SKY: usize = 228;
    pub const AMBIENT_GROUND: usize = 229;
    /// rgb fog colour (linear), w = fog enabled.
    pub const FOG_COLOR: usize = 230;
    /// x start, y end (metres from the eye), z max amount.
    pub const FOG_PARAMS: usize = 231;
    pub const BG_TOP: usize = 232;
    pub const BG_BOTTOM: usize = 233;
    /// w = scene time in seconds (water waves).
    pub const OPTIONS: usize = 234;
    /// x has normal map, y alpha reference (0 = off), z specular, w albedo alpha is a spec mask.
    pub const SHADING: usize = 235;
    /// x wrap lighting, y shininess, z unlit, w no fog.
    pub const SHADING2: usize = 236;
    /// Sampler register of the albedo (`Color_1_sampler` = s0 in the game too).
    pub const ALBEDO_SAMPLER: usize = 0;
    /// Sampler register of the normal map (`normalmap_sampler` is s3 in `ois`).
    pub const NORMAL_SAMPLER: usize = 3;
}

/// Built-in shader handles (inserted at startup, see `render::mod`).
pub const MODEL_SHADER: Handle<Shader> = uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a01");
pub const WATER_SHADER: Handle<Shader> = uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a02");
/// Vertex stage of the approximation shaders (`shaders/model_vs.wesl`).
pub const MODEL_VERTEX_SHADER: Handle<Shader> = uuid_handle!("5f6c2a1e-6b1d-4f0e-9a51-0d6c1c5e8a03");

/// Fixed-function state of one D3D9 draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CullMode {
    /// D3DCULL_NONE: double-sided.
    None,
    /// Back faces culled (our meshes are wound counter-clockwise; see `model.rs`).
    #[default]
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderState {
    pub cull: CullMode,
    /// Opaque / alpha-to-coverage cutout / blended (decides the Bevy phase).
    pub alpha: AlphaMode,
}

impl Default for RenderState {
    fn default() -> Self {
        RenderState { cull: CullMode::Back, alpha: AlphaMode::Opaque }
    }
}

/// A D3D9-style material (see the module docs).
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
#[bind_group_data(D3dMaterialKey)]
pub struct D3dMaterial {
    /// Pixel-shader float4 constants `c0..c255`.
    #[uniform(0)]
    pub ps: [Vec4; CONSTANT_REGISTERS],
    /// Vertex-shader float4 constants `c0..c255`.
    #[uniform(1)]
    pub vs: [Vec4; CONSTANT_REGISTERS],
    #[texture(2)]
    #[sampler(3)]
    pub s0: Option<Handle<Image>>,
    #[texture(4)]
    #[sampler(5)]
    pub s1: Option<Handle<Image>>,
    #[texture(6)]
    #[sampler(7)]
    pub s2: Option<Handle<Image>>,
    #[texture(8)]
    #[sampler(9)]
    pub s3: Option<Handle<Image>>,
    #[texture(10)]
    #[sampler(11)]
    pub s4: Option<Handle<Image>>,
    #[texture(12)]
    #[sampler(13)]
    pub s5: Option<Handle<Image>>,
    #[texture(14)]
    #[sampler(15)]
    pub s6: Option<Handle<Image>>,
    #[texture(16)]
    #[sampler(17)]
    pub s7: Option<Handle<Image>>,
    #[texture(18)]
    #[sampler(19)]
    pub s8: Option<Handle<Image>>,
    #[texture(20)]
    #[sampler(21)]
    pub s9: Option<Handle<Image>>,
    #[texture(22)]
    #[sampler(23)]
    pub s10: Option<Handle<Image>>,
    #[texture(24)]
    #[sampler(25)]
    pub s11: Option<Handle<Image>>,
    #[texture(26)]
    #[sampler(27)]
    pub s12: Option<Handle<Image>>,
    #[texture(28)]
    #[sampler(29)]
    pub s13: Option<Handle<Image>>,
    #[texture(30)]
    #[sampler(31)]
    pub s14: Option<Handle<Image>>,
    #[texture(32)]
    #[sampler(33)]
    pub s15: Option<Handle<Image>>,
    /// Cube-map slots of translated shaders (`CUBE_SLOTS`).
    #[texture(34, dimension = "cube")]
    #[sampler(35)]
    pub c0: Option<Handle<Image>>,
    #[texture(36, dimension = "cube")]
    #[sampler(37)]
    pub c1: Option<Handle<Image>>,
    /// The light manager's per-frame buffer (`render::lights`), shared by
    /// every material of the stage; a dummy for the rest.
    #[storage(38, read_only)]
    pub lights: Handle<ShaderBuffer>,
    /// Fragment shader (a WESL/WGSL module with one `@fragment` entry that
    /// takes `bevy_pbr::render::forward_io::VertexOutput`).
    pub fragment: Handle<Shader>,
    /// Vertex shader; `None` = Bevy's mesh vertex shader.
    pub vertex: Option<Handle<Shader>>,
    pub state: RenderState,
    /// Translated D3D9 vertex shader: bit `n` = it reads vertex attribute
    /// location `n` (`render::d3d::vertex_input`); 0 = Bevy's layout.
    pub vertex_inputs: u8,
    /// Drawn into a depth target of the shadow passes (`R32Float`: no
    /// blending).
    pub depth_target: bool,
}

impl Default for D3dMaterial {
    fn default() -> Self {
        D3dMaterial {
            ps: [Vec4::ZERO; CONSTANT_REGISTERS],
            vs: [Vec4::ZERO; CONSTANT_REGISTERS],
            s0: None,
            s1: None,
            s2: None,
            s3: None,
            s4: None,
            s5: None,
            s6: None,
            s7: None,
            s8: None,
            s9: None,
            s10: None,
            s11: None,
            s12: None,
            s13: None,
            s14: None,
            s15: None,
            c0: None,
            c1: None,
            lights: super::lights::LIGHTS_BUFFER,
            fragment: MODEL_SHADER,
            vertex: None,
            state: RenderState::default(),
            vertex_inputs: 0,
            depth_target: false,
        }
    }
}

impl D3dMaterial {
    /// Sampler register `n` (`s0..s15`).
    pub fn sampler_mut(&mut self, n: usize) -> &mut Option<Handle<Image>> {
        match n {
            0 => &mut self.s0,
            1 => &mut self.s1,
            2 => &mut self.s2,
            3 => &mut self.s3,
            4 => &mut self.s4,
            5 => &mut self.s5,
            6 => &mut self.s6,
            7 => &mut self.s7,
            8 => &mut self.s8,
            9 => &mut self.s9,
            10 => &mut self.s10,
            11 => &mut self.s11,
            12 => &mut self.s12,
            13 => &mut self.s13,
            14 => &mut self.s14,
            _ => &mut self.s15,
        }
    }

    /// Cube slot `k` (`CUBE_SLOTS`).
    pub fn cube_mut(&mut self, k: usize) -> &mut Option<Handle<Image>> {
        match k {
            0 => &mut self.c0,
            _ => &mut self.c1,
        }
    }

    /// Writes the stage lighting / fog into the approximation registers.
    pub fn set_lighting(&mut self, l: &Lighting) {
        let v4 = |v: Vec3, w: f32| Vec4::new(v.x, v.y, v.z, w);
        let fog_on = l.fog_far > l.fog_near && l.fog_max > 0.0;
        let (fog_near, fog_far) = super::fog_range(l.fog_near, l.fog_far);
        self.ps[approx::KEY_DIR] = v4(l.key_dir, 0.0);
        self.ps[approx::KEY_COLOR] = v4(l.key_color, 0.0);
        self.ps[approx::FILL_DIR] = v4(l.fill_dir, 0.0);
        self.ps[approx::FILL_COLOR] = v4(l.fill_color, 0.0);
        self.ps[approx::AMBIENT_SKY] = v4(l.ambient_sky, 0.0);
        self.ps[approx::AMBIENT_GROUND] = v4(l.ambient_ground, 0.0);
        self.ps[approx::FOG_COLOR] = v4(l.fog_color, if fog_on { 1.0 } else { 0.0 });
        self.ps[approx::FOG_PARAMS] = Vec4::new(fog_near, fog_far.max(fog_near + 1e-3), l.fog_max, 0.0);
        self.ps[approx::BG_TOP] = v4(l.bg_top, 0.0);
        self.ps[approx::BG_BOTTOM] = v4(l.bg_bottom, 0.0);
    }

    /// Sets the scene time the approximation water shader animates with.
    pub fn set_time(&mut self, seconds: f32) {
        self.ps[approx::OPTIONS].w = seconds;
    }
}

impl D3dMaterial {
    /// Everything a draw reads of this material, as one comparable tuple of
    /// bit patterns / ids (`state.alpha` by its variant and cutoff).
    fn content_eq(&self, o: &D3dMaterial) -> bool {
        let regs = |a: &[Vec4; CONSTANT_REGISTERS], b: &[Vec4; CONSTANT_REGISTERS]| a.iter().zip(b).all(|(x, y)| x.to_array().map(f32::to_bits) == y.to_array().map(f32::to_bits));
        regs(&self.ps, &o.ps)
            && regs(&self.vs, &o.vs)
            && self.textures().iter().zip(o.textures()).all(|(a, b)| a.map(|h| h.id()) == b.map(|h| h.id()))
            && self.lights.id() == o.lights.id()
            && self.fragment.id() == o.fragment.id()
            && self.vertex.as_ref().map(|h| h.id()) == o.vertex.as_ref().map(|h| h.id())
            && self.state.cull == o.state.cull
            && alpha_bits(self.state.alpha) == alpha_bits(o.state.alpha)
            && self.vertex_inputs == o.vertex_inputs
            && self.depth_target == o.depth_target
    }

    fn textures(&self) -> [Option<&Handle<Image>>; SAMPLER_REGISTERS + CUBE_SLOTS] {
        [
            self.s0.as_ref(), self.s1.as_ref(), self.s2.as_ref(), self.s3.as_ref(), self.s4.as_ref(), self.s5.as_ref(), self.s6.as_ref(), self.s7.as_ref(),
            self.s8.as_ref(), self.s9.as_ref(), self.s10.as_ref(), self.s11.as_ref(), self.s12.as_ref(), self.s13.as_ref(), self.s14.as_ref(), self.s15.as_ref(),
            self.c0.as_ref(), self.c1.as_ref(),
        ]
    }

    fn content_hash(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for v in self.ps.iter().chain(self.vs.iter()) {
            v.to_array().map(f32::to_bits).hash(&mut h);
        }
        for t in self.textures() {
            t.map(|t| t.id()).hash(&mut h);
        }
        self.fragment.id().hash(&mut h);
        self.vertex.as_ref().map(|v| v.id()).hash(&mut h);
        self.state.cull.hash(&mut h);
        alpha_bits(self.state.alpha).hash(&mut h);
        (self.vertex_inputs, self.depth_target).hash(&mut h);
        h.finish()
    }
}

fn alpha_bits(a: AlphaMode) -> (u8, u32) {
    match a {
        AlphaMode::Opaque => (0, 0),
        AlphaMode::Mask(c) => (1, c.to_bits()),
        AlphaMode::Blend => (2, 0),
        AlphaMode::Premultiplied => (3, 0),
        AlphaMode::AlphaToCoverage => (4, 0),
        AlphaMode::Add => (5, 0),
        AlphaMode::Multiply => (6, 0),
    }
}

/// Materials of model uploads by content: two WMB materials (of any model)
/// that bind the same textures, constants, shaders and state share one asset,
/// hence one bind group, so Bevy batches their draws (same mesh) and builds
/// fewer batch sets and preprocess bind groups per view.
/// DEVIATION (performance only): the D3D9 game sets each draw's states one by
/// one; the image is the same.
static DEDUP: std::sync::Mutex<Option<std::collections::HashMap<u64, Vec<AssetId<D3dMaterial>>>>> = std::sync::Mutex::new(None);

/// `materials.add(mat)`, or the live asset with identical content.
pub fn add_deduplicated(materials: &mut Assets<D3dMaterial>, mat: D3dMaterial) -> Handle<D3dMaterial> {
    // `MGRR_NO_MATERIAL_DEDUP=1`: one asset per material again (profiling).
    if std::env::var_os("MGRR_NO_MATERIAL_DEDUP").is_some() {
        return materials.add(mat);
    }
    let key = mat.content_hash();
    let mut guard = DEDUP.lock().unwrap_or_else(|e| e.into_inner());
    let bucket = guard.get_or_insert_with(Default::default).entry(key).or_default();
    bucket.retain(|id| materials.contains(*id));
    let same = bucket.iter().copied().find(|id| materials.get(*id).is_some_and(|m| m.content_eq(&mat)));
    if let Some(h) = same.and_then(|id| materials.get_strong_handle(id)) {
        return h;
    }
    let h = materials.add(mat);
    bucket.push(h.id());
    h
}

/// What makes two `D3dMaterial`s need different pipelines.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct D3dMaterialKey {
    pub fragment: Handle<Shader>,
    pub vertex: Option<Handle<Shader>>,
    pub cull: CullMode,
    pub vertex_inputs: u8,
    pub depth_target: bool,
}

impl From<&D3dMaterial> for D3dMaterialKey {
    fn from(m: &D3dMaterial) -> Self {
        D3dMaterialKey { fragment: m.fragment.clone(), vertex: m.vertex.clone(), cull: m.state.cull, vertex_inputs: m.vertex_inputs, depth_target: m.depth_target }
    }
}

/// Vertex attribute at a translated shader's input location (the mesh's
/// Bevy joint attributes when it is skinned, the D3D ones otherwise).
fn d3d_attribute(location: u32, layout: &MeshVertexBufferLayoutRef) -> MeshVertexAttribute {
    match location {
        0 => Mesh::ATTRIBUTE_POSITION,
        1 => Mesh::ATTRIBUTE_NORMAL,
        2 => Mesh::ATTRIBUTE_UV_0,
        3 => Mesh::ATTRIBUTE_UV_1,
        4 => d3d_attr::TANGENT,
        5 => d3d_attr::COLOR,
        6 => {
            if layout.0.contains(Mesh::ATTRIBUTE_JOINT_INDEX) {
                Mesh::ATTRIBUTE_JOINT_INDEX
            } else {
                d3d_attr::BLEND_INDICES
            }
        }
        _ => {
            if layout.0.contains(Mesh::ATTRIBUTE_JOINT_WEIGHT) {
                Mesh::ATTRIBUTE_JOINT_WEIGHT
            } else {
                d3d_attr::BLEND_WEIGHT
            }
        }
    }
}

impl Material for D3dMaterial {
    fn alpha_mode(&self) -> AlphaMode {
        self.state.alpha
    }

    // No Bevy lights / shadow maps / prepasses: the game's own lighting is in
    // the shaders.
    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let k = &key.bind_group_data;
        if let Some(v) = &k.vertex {
            descriptor.vertex.shader = v.clone();
        }
        if k.vertex_inputs != 0 {
            // A translated vertex shader: its own attribute locations.
            let attrs: Vec<_> =
                (0..8u32).filter(|l| k.vertex_inputs & (1 << l) != 0).map(|l| d3d_attribute(l, layout).at_shader_location(l)).collect();
            descriptor.vertex.buffers = vec![layout.0.get_layout(&attrs)?];
        }
        if let Some(f) = descriptor.fragment.as_mut() {
            f.shader = k.fragment.clone();
            if k.depth_target {
                for t in f.targets.iter_mut().flatten() {
                    t.blend = None;
                }
            }
        }
        descriptor.primitive.cull_mode = match k.cull {
            CullMode::None => None,
            CullMode::Back => Some(Face::Back),
        };
        Ok(())
    }
}

/// Registers a shader generated at runtime (e.g. WGSL translated from the
/// game's D3D9 bytecode) and returns its handle for `D3dMaterial::fragment`
/// / `vertex`. `name` must be unique (`modelshaderois00_xxxex`); WESL
/// sources may `import bevy_pbr::...` and use
/// `@group(constants::MATERIAL_BIND_GROUP)` for the material bindings.
pub fn register_runtime_shader(shaders: &mut Assets<Shader>, name: &str, source: String, wesl: bool) -> Handle<Shader> {
    let path = format!("embedded://mgrr_runtime/{name}.{}", if wesl { "wesl" } else { "wgsl" });
    let shader = if wesl { Shader::from_wesl(source, path) } else { Shader::from_wgsl(source, path) };
    shaders.add(shader)
}
