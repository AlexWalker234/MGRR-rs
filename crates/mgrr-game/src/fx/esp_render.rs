//! The game's own effect shaders (`shadereff.dat`) for the effect objects'
//! quads: each draw type of `mgrr_fx::esp` (the draw table `0x016E30A8`)
//! runs its vertex / pixel shader pair, translated to WGSL, with the
//! constants and textures its draw function sets (`esp::DRAW_BINDINGS`):
//! `g_WorldViewProjMatrix` (the quad's corners are built on the CPU in world
//! space, so it is the camera's view-projection), `g_MatrialColor` (the draw
//! colour), `g_Rate` / `g_BlendRate` / ... (the draw work's `+0x90`, `+0xA0`,
//! `+0xC0`), the scene's depth (`g_CameraParam` = (0, 1): our depth copy
//! holds the view distance) and the frame behind the effects.
//!
//! One draw per object, in the painter's order of `build_frame`, depth-tested
//! against the scene (reversed Z) without writing depth, blended with the
//! game's blend table, on the gamma-space canvas of `render.rs`.

use crate::render::d3d::D3dShaders;
use bevy::prelude::*;
use bevy::render::extract_resource::ExtractResource;
use bevy::render::RenderApp;
use bevy::shader::Shader;
use mgrr_d3d9::bytecode::Usage;
use mgrr_d3d9::ctab::{ConstantTable, RegisterSet};
use mgrr_d3d9::wgsl::{translate, PairOptions, ShaderInfo, StageBindings, VertexInput};
use mgrr_fx::esp::{Src, DRAW_BINDINGS, DRAW_SHADERS};
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::Arc;

/// Constant slots per draw (`vec4`s; 512 bytes, a multiple of the dynamic
/// uniform offset alignment).
pub const SLOTS: usize = 32;

/// A translated draw type.
#[derive(Debug, Clone)]
pub struct EspProgram {
    pub draw_type: u16,
    pub shader: Handle<Shader>,
    /// Constant slot → (constant name, row within it): the registers the
    /// two stages read, named by their constant tables.
    pub slots: Vec<(String, u32)>,
    /// Sampler register → source.
    pub samplers: Vec<(u32, Src)>,
    /// Constant name → source.
    pub consts: &'static [(&'static str, Src)],
    /// The static particle mesh a multi-particle draw type draws
    /// (`esp_multi::mesh_of`); `None` = the object's quad.
    pub mesh: Option<u8>,
}

/// The translated draw types (main world, extracted).
#[derive(Resource, Clone, Default)]
pub struct EspPrograms(pub Arc<HashMap<u16, Arc<EspProgram>>>);

impl ExtractResource<RenderApp> for EspPrograms {
    type Source = EspPrograms;
    fn extract_resource(source: &Self::Source) -> Self {
        source.clone()
    }
}

const PRELUDE: &str = "
struct FxK {
    v: array<vec4<f32>, 32>,
};
@group(0) @binding(0) var<uniform> fx_k: FxK;
@group(1) @binding(0) var fx_t0: texture_2d<f32>;
@group(1) @binding(1) var fx_s0: sampler;
@group(1) @binding(2) var fx_t1: texture_2d<f32>;
@group(1) @binding(3) var fx_s1: sampler;
@group(1) @binding(4) var fx_t2: texture_2d<f32>;
@group(1) @binding(5) var fx_s2: sampler;
@group(1) @binding(6) var fx_t3: texture_2d<f32>;
@group(1) @binding(7) var fx_s3: sampler;
var<private> fx_none: array<vec4<f32>, 256>;
";

/// Vertex inputs of the multi-particle meshes (half4 attributes): position,
/// texcoord 0, 1, 2 at locations 0..3; draw types 0x51 / 0x56..0x58 have no
/// texcoord 1 (`0x016D9288`).
fn multi_input(u: Usage, i: u32) -> Option<VertexInput> {
    match (u, i) {
        (Usage::Position, 0) => Some(VertexInput { location: 0, uint: false }),
        (Usage::TexCoord, n @ 0..=2) => Some(VertexInput { location: 1 + n, uint: false }),
        _ => None,
    }
}

fn multi_input3(u: Usage, i: u32) -> Option<VertexInput> {
    match (u, i) {
        (Usage::TexCoord, 1) => None,
        _ => multi_input(u, i),
    }
}

/// Mesh 12 (points) declares position and texcoord 0 only (`0x016D9260`).
fn multi_input_points(u: Usage, i: u32) -> Option<VertexInput> {
    match (u, i) {
        (Usage::Position, 0) | (Usage::TexCoord, 0) => multi_input(u, i),
        _ => None,
    }
}

/// The translated multi-particle draw types: samplers (`esp::DRAW_BINDINGS`
/// style, from their draw functions `0x00F75550` .. `0x00F76710`).
pub const MULTI_TYPES: &[(u16, &[(u32, Src)])] = &[
    // Point sprites (mesh 12); 0x4F and 0x53 draw nothing (`0x00F5C0D0`).
    (0x52, &[(0, Src::Tex)]),
    (0x56, &[(0, Src::Tex)]),
    (0x57, &[(0, Src::Tex)]),
    (0x58, &[(0, Src::Tex), (1, Src::Frame), (2, Src::Mask)]),
    (0x5E, &[(0, Src::Tex)]),
    (0x5F, &[(0, Src::Tex)]),
];

fn vertex_input(u: Usage, i: u32) -> Option<VertexInput> {
    match (u, i) {
        (Usage::Position, 0) => Some(VertexInput { location: 0, uint: false }),
        (Usage::TexCoord, 0) => Some(VertexInput { location: 1, uint: false }),
        (Usage::Color, 0) => Some(VertexInput { location: 2, uint: false }),
        _ => None,
    }
}

/// Translates every draw type of `DRAW_BINDINGS` (those failing are left to
/// the stand-in shader, with a warning).
pub fn build_esp_programs(lib: &D3dShaders, shaders: &mut Assets<Shader>) -> EspPrograms {
    let mut out = HashMap::new();
    for &(t, samplers, consts) in DRAW_BINDINGS {
        let name = DRAW_SHADERS[t as usize].to_ascii_lowercase();
        match build_one(lib, shaders, t, &name, &vertex_input) {
            Ok((shader, slots, names)) => {
                out.insert(t, Arc::new(EspProgram { draw_type: t, shader, slots, samplers: remap_samplers(samplers, &names), consts, mesh: None }));
            }
            Err(e) => warn!("effect draw type {t:#04x} ({name}) not translated: {e:#}"),
        }
    }
    for &(t, samplers) in MULTI_TYPES {
        let name = DRAW_SHADERS[t as usize].to_ascii_lowercase();
        let input: &dyn Fn(Usage, u32) -> Option<VertexInput> = match t {
            0x4F..=0x53 if mgrr_fx::esp_multi::mesh_of(t) == Some(12) => &multi_input_points,
            0x51 | 0x56..=0x58 => &multi_input3,
            _ => &multi_input,
        };
        match build_one(lib, shaders, t, &name, input) {
            Ok((shader, slots, names)) => {
                out.insert(t, Arc::new(EspProgram { draw_type: t, shader, slots, samplers: remap_samplers(samplers, &names), consts: &[], mesh: mgrr_fx::esp_multi::mesh_of(t) }));
            }
            Err(e) => warn!("effect draw type {t:#04x} ({name}) not translated: {e:#}"),
        }
    }
    info!("effect shaders: {} draw types translated", out.len());
    EspPrograms(Arc::new(out))
}

/// The constant slot of point-sprite programs holding the target's pixel
/// size.
pub const POINT_TARGET: &str = "fx:target";

/// A translated shader, its constant slots and its pixel shader's sampler
/// names → registers.
type Built = (Handle<Shader>, Vec<(String, u32)>, Vec<(String, u32)>);

/// The bindings' sampler `n` is the draw function's `g_Sampler<n>` handle
/// (`re/ca/t7.py`); some shaders hold `g_Sampler<n>` in another register
/// (`EspShaderScreenBlur`: `g_Sampler1` in s0), so the binding moves there.
fn remap_samplers(list: &[(u32, Src)], names: &[(String, u32)]) -> Vec<(u32, Src)> {
    list.iter()
        .map(|&(n, s)| {
            let at_n = names.iter().any(|(nm, r)| *r == n && *nm == format!("g_Sampler{n}"));
            let moved = names.iter().find(|(nm, _)| *nm == format!("g_Sampler{n}")).map(|&(_, r)| r);
            match (at_n, moved) {
                (false, Some(r)) => (sampler_slot(r, names).unwrap_or(r), s),
                _ => (n, s),
            }
        })
        .collect()
}

/// Our texture slot (0..3) of pixel-shader sampler register `reg`: the
/// register itself, or for a register above s3 the `n` of the
/// `g_Sampler<n>` it holds (`EspShaderPsMask_SP` keeps `g_Sampler2`, the
/// scene depth, in s13), when no other register uses that slot.
fn sampler_slot(reg: u32, names: &[(String, u32)]) -> Option<u32> {
    if reg <= 3 {
        return Some(reg);
    }
    let (name, _) = names.iter().find(|(_, r)| *r == reg)?;
    // `g_SamplerZmap` (s13 of the soft-particle mono shader): the scene
    // depth, bound to the first free slot from 3 down.
    let n: u32 = match name.strip_prefix("g_Sampler")? {
        "Zmap" => (0..=3).rev().find(|&k| !names.iter().any(|(_, r)| *r == k))?,
        k => k.parse().ok()?,
    };
    (n <= 3 && !names.iter().any(|(_, r)| *r == n)).then_some(n)
}

fn build_one(lib: &D3dShaders, shaders: &mut Assets<Shader>, t: u16, name: &str, input: &dyn Fn(Usage, u32) -> Option<VertexInput>) -> anyhow::Result<Built> {
    let points = mgrr_fx::esp_multi::mesh_of(t) == Some(12);
    let load = |ext: &str| -> anyhow::Result<mgrr_d3d9::Shader> {
        let b = lib.bytes(&format!("{name}.{ext}")).ok_or_else(|| anyhow::anyhow!("{name}.{ext} not in shadereff.dat"))?;
        Ok(mgrr_d3d9::Shader::parse(&b)?)
    };
    let vs = load("vso")?;
    let ps = load("pso")?;
    let sampler_names: Vec<(String, u32)> = ps
        .ctab_bytes()
        .map(ConstantTable::parse)
        .transpose()?
        .unwrap_or_default()
        .constants
        .iter()
        .filter(|c| c.set == RegisterSet::Sampler)
        .map(|c| (c.name.clone(), c.register))
        .collect();
    let mut slots: Vec<(String, u32)> = Vec::new();
    if points {
        // Slot 0: (1 / width, 1 / height) of the target for the sprites.
        slots.push((POINT_TARGET.into(), 0));
    }
    let mut stage = |sh: &mgrr_d3d9::Shader, pixel: bool| -> anyhow::Result<StageBindings> {
        let ctab = sh.ctab_bytes().map(ConstantTable::parse).transpose()?.unwrap_or_default();
        let info = ShaderInfo::of(sh);
        let mut b = StageBindings { constants: "fx_none".into(), ..default() };
        for &r in &info.const_reads {
            if info.float_defs.contains_key(&r) {
                continue;
            }
            let (cname, row) = match ctab.find(RegisterSet::Float4, r) {
                Some(c) => (c.name.clone(), r - c.register),
                None => (format!("?c{r}"), 0),
            };
            let key = (cname, row);
            let i = match slots.iter().position(|s| *s == key) {
                Some(i) => i,
                None => {
                    slots.push(key);
                    slots.len() - 1
                }
            };
            if i >= SLOTS {
                anyhow::bail!("more than {SLOTS} constant registers");
            }
            b.overrides.insert(r, format!("fx_k.v[{i}]"));
        }
        if pixel {
            for &(n, _) in &info.samplers {
                let slot = sampler_slot(n, &sampler_names).ok_or_else(|| anyhow::anyhow!("sampler s{n}"))?;
                b.samplers.insert(n, (format!("fx_t{slot}"), format!("fx_s{slot}")));
            }
        }
        Ok(b)
    };
    let vs_b = stage(&vs, false)?;
    let ps_b = stage(&ps, true)?;
    let opts = PairOptions {
        vs: vs_b,
        ps: ps_b,
        vertex_input: input,
        instance_index: false,
        color_targets: 1,
        half_pixel: None,
        alpha_test: None,
        depth_output: false,
        color_transform: None,
        point_sprite: points.then(|| "fx_k.v[0].xy".to_string()),
        d3d_depth: points,
    };
    let src = translate(Some(&vs), Some(&ps), PRELUDE, &opts)?;
    if std::env::var_os("MGRR_DUMP_WGSL").is_some() {
        let dir = std::path::Path::new("re/tmp/wgsl");
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join(format!("esp_{t:02x}_{name}.wgsl")), &src);
    }
    let mut label = String::new();
    let _ = write!(label, "embedded://mgrr_runtime/esp_{t:02x}_{name}.wgsl");
    Ok((shaders.add(Shader::from_wgsl(src, label)), slots, sampler_names))
}

/// A texture of an effect draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EspTex {
    Image(AssetId<Image>),
    /// The scene's view distance (our depth copy).
    Depth,
    /// The frame before the effects.
    Frame,
}

/// One quad vertex (world position, texture coordinate, vertex colour).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct EspVertex {
    pub position: [f32; 4],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

/// One effect object's draw.
#[derive(Debug, Clone)]
pub struct EspDraw {
    pub program: Arc<EspProgram>,
    /// The game's blend index (`+0x12`).
    pub blend: u8,
    /// Depth test on (draw work `+0x0C` bit 0x8000 clear).
    pub ztest: bool,
    pub consts: [[f32; 4]; SLOTS],
    /// Textures of sampler registers 0..3 and whether they clamp.
    pub textures: [Option<EspTex>; 4],
    pub clamp: [bool; 4],
    /// Its vertices (6 for a quad, the triangle list of a ribbon).
    pub first_vertex: u32,
    pub vertex_count: u32,
    /// A multi-particle draw: (mesh, stream variant, index count).
    pub mesh: Option<(u8, u8, u32)>,
}

/// Adds one effect object's draw (world-space quad with the game's draw
/// work) to the frame; `tex` / `mask` / `blend_tex` are its textures.
#[allow(clippy::too_many_arguments)]
pub fn push_draw(
    vertices: &mut Vec<EspVertex>,
    draws: &mut Vec<EspDraw>,
    program: &Arc<EspProgram>,
    s: &mgrr_fx::Sprite,
    dw: &mgrr_fx::esp::DrawWork,
    view_proj: Mat4,
    screen: bool,
    tex: AssetId<Image>,
    mask: Option<AssetId<Image>>,
    blend_tex: Option<AssetId<Image>>,
) {
    let Some((ax, ay)) = s.axes else { return };
    let first_vertex = vertices.len() as u32;
    let corner = |u: f32, v: f32| {
        let p = s.position + ax * ((u - s.pivot.x) * s.size.x) + ay * ((s.pivot.y - v) * s.size.y);
        let uv = [s.uv[0] + (s.uv[2] - s.uv[0]) * u, s.uv[1] + (s.uv[3] - s.uv[1]) * v];
        EspVertex { position: [p.x, p.y, p.z, 1.0], uv, color: [1.0; 4] }
    };
    let (a, b, c, d) = (corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0), corner(1.0, 1.0));
    vertices.extend([a, b, c, b, d, c]);
    let (consts, textures, clamp) = draw_inputs(program, dw, s.color, view_proj, tex, mask, blend_tex);
    draws.push(EspDraw { program: program.clone(), blend: s.blend.index(), ztest: !screen && !(0x2E..=0x31).contains(&dw.draw_type), consts, textures, clamp, first_vertex, vertex_count: 6, mesh: None });
}

/// Adds a strip / trail / beam (`mgrr_fx::trail::Ribbon` with the game's
/// draw work): its world-space triangle list with the object's draw type,
/// as `0x00F27B30` / `0x00F27760` / `0x00F2A550` hand it to the draw table.
pub fn push_ribbon(
    vertices: &mut Vec<EspVertex>,
    draws: &mut Vec<EspDraw>,
    program: &Arc<EspProgram>,
    rb: &mgrr_fx::trail::Ribbon,
    view_proj: Mat4,
    tex: AssetId<Image>,
    mask: Option<AssetId<Image>>,
    blend_tex: Option<AssetId<Image>>,
) {
    let Some(rd) = rb.draw.as_ref() else { return };
    if rb.vertices.is_empty() {
        return;
    }
    let first_vertex = vertices.len() as u32;
    vertices.extend(rb.vertices.iter().map(|v| EspVertex { position: [v.position.x, v.position.y, v.position.z, 1.0], uv: v.uv.to_array(), color: v.color.to_array() }));
    let dw = &rd.work;
    let (consts, textures, clamp) = draw_inputs(program, dw, rd.color, view_proj, tex, mask, blend_tex);
    draws.push(EspDraw {
        program: program.clone(),
        blend: rb.blend.index(),
        ztest: !(0x2E..=0x31).contains(&dw.draw_type),
        consts,
        textures,
        clamp,
        first_vertex,
        vertex_count: rb.vertices.len() as u32,
        mesh: None,
    });
}

type DrawInputs = ([[f32; 4]; SLOTS], [Option<EspTex>; 4], [bool; 4]);

/// The constants and textures a draw function of the table `0x016E30A8`
/// sets from the draw work (`esp::DRAW_BINDINGS`).
#[allow(clippy::too_many_arguments)]
fn draw_inputs(
    program: &EspProgram,
    dw: &mgrr_fx::esp::DrawWork,
    color: Vec4,
    view_proj: Mat4,
    tex: AssetId<Image>,
    mask: Option<AssetId<Image>>,
    blend_tex: Option<AssetId<Image>>,
) -> DrawInputs {
    let src = |x: Src| -> [f32; 4] {
        match x {
            Src::Color => color.to_array(),
            Src::P90 => dw.p90,
            Src::Pa0 => dw.pa0,
            Src::BlendRate => [dw.blend_rate, 0.0, 0.0, 0.0],
            _ => [0.0; 4],
        }
    };
    let mut consts = [[0.0f32; 4]; SLOTS];
    for (i, (name, row)) in program.slots.iter().enumerate() {
        consts[i] = match name.as_str() {
            "g_WorldViewProjMatrix" => {
                let r = *row as usize & 3;
                [view_proj.x_axis[r], view_proj.y_axis[r], view_proj.z_axis[r], view_proj.w_axis[r]]
            }
            // Our depth copy holds the view distance: x * 1 + 0.
            "g_CameraParam" => [0.0, 1.0, 0.0, 0.0],
            // No D3D9 half-texel offset.
            "g_TargetUvParam" => [0.0; 4],
            n => program.consts.iter().find(|(c, _)| *c == n).map_or([0.0; 4], |&(_, x)| src(x)),
        };
    }
    let mut textures = [None; 4];
    let mut clamp = [true; 4];
    // Address modes of the draw functions: `+0x08` 0x40 clamps both, 0x200
    // clamps the mask, 0x400 the texture; else they wrap.
    let f = dw.flags;
    let (tex_clamp, mask_clamp) = if f & 0x40 != 0 {
        (true, true)
    } else if f & 0x200 != 0 {
        (false, true)
    } else if f & 0x400 != 0 {
        (true, false)
    } else {
        (false, false)
    };
    for &(reg, x) in &program.samplers {
        let r = reg as usize;
        if r > 3 {
            continue;
        }
        let (t, c) = match x {
            Src::Tex => (EspTex::Image(tex), tex_clamp),
            // Without a mask texture (`+0x38` bit 0x8000000 clear) the
            // mask slot `+0x1C` is the colour texture `+0x18` itself
            // (`0x00F26B40`): the shimmer family's alpha is its map's.
            Src::Mask => (EspTex::Image(mask.unwrap_or(tex)), mask_clamp),
            Src::BlendFrame => (EspTex::Image(blend_tex.unwrap_or(tex)), false),
            Src::Depth => (EspTex::Depth, true),
            Src::Frame => (EspTex::Frame, true),
            _ => continue,
        };
        textures[r] = Some(t);
        clamp[r] = c;
    }
    (consts, textures, clamp)
}

/// Adds one multi-particle draw (`mgrr_fx::MultiOut`) to the frame.
#[allow(clippy::too_many_arguments)]
pub fn push_multi(
    draws: &mut Vec<EspDraw>,
    program: &Arc<EspProgram>,
    m: &mgrr_fx::MultiOut,
    view: Mat4,
    view_proj: Mat4,
    cam_fwd: Vec3,
    tex: AssetId<Image>,
    mask: Option<AssetId<Image>>,
) {
    let Some(mesh_id) = program.mesh else { return };
    let Some(per) = mgrr_fx::esp_multi::MultiMesh::index_count(mesh_id) else { return };
    let max = mgrr_fx::esp_multi::MultiMesh::capacity(mesh_id);
    let count = m.draw.count.min(max);
    if count == 0 {
        return;
    }
    let d = &m.draw;
    let mut wvp = view_proj * d.world;
    let row = |mat: &Mat4, r: usize| [mat.x_axis[r], mat.y_axis[r], mat.z_axis[r], mat.w_axis[r]];
    if mesh_id == 12 {
        // The point shaders size their sprites by the clip z of a D3D
        // projection (0 at the near plane): our reversed infinite one has
        // z = near, so z_d3d = w − near (the translation turns it back).
        let (r2, r3) = (row(&wvp, 2), row(&wvp, 3));
        let mut t = wvp.transpose();
        t.z_axis = Vec4::from_array(std::array::from_fn(|i| r3[i] - r2[i]));
        wvp = t.transpose();
    }
    let rot = mgrr_fx::esp_multi::rot_matrix(&d.world, &view, false);
    let mut consts = [[0.0f32; 4]; SLOTS];
    for (i, (name, r)) in program.slots.iter().enumerate() {
        let r = *r as usize & 3;
        consts[i] = match name.as_str() {
            "g_WorldViewProjMatrix" => row(&wvp, r),
            "g_RotMatrix" => row(&rot, r),
            "g_MatrialColor" => d.color.to_array(),
            "g_Param" => d.get(0x90),
            "g_ColParam" => d.get(0xA0),
            "g_Rate" => d.get(0xA0),
            "g_spd" => d.get(0xD0),
            "g_r_spd" => d.get(0xE0),
            "g_z_rot_param" => d.get(0xF0),
            "g_CamVec" if d.draw_type == 0x5E => d.get(0xF0),
            "g_CamVec" => mgrr_fx::esp_multi::cam_vec(cam_fwd),
            "g_alpha_param" => d.get(0x100),
            "g_r_pos" | "g_ofs_pos" => d.get(0x110),
            "g_GravVec" | "g_sp_color" => d.get(0x120),
            "g_CameraParam" => [0.0, 1.0, 0.0, 0.0],
            _ => [0.0; 4],
        };
    }
    let mut textures = [None; 4];
    let mut clamp = [true; 4];
    let clamp_all = m.work.flags & 0x40 != 0;
    for &(reg, x) in &program.samplers {
        let r = reg as usize;
        let (t, c) = match x {
            Src::Tex => (EspTex::Image(tex), clamp_all),
            Src::Mask => (EspTex::Image(mask.unwrap_or(tex)), clamp_all),
            Src::Depth => (EspTex::Depth, true),
            Src::Frame => (EspTex::Frame, true),
            _ => continue,
        };
        textures[r] = Some(t);
        clamp[r] = c;
    }
    draws.push(EspDraw {
        program: program.clone(),
        blend: m.blend.index(),
        ztest: true,
        consts,
        textures,
        clamp,
        first_vertex: 0,
        vertex_count: 0,
        mesh: Some((mesh_id, d.variant, count * per)),
    });
}