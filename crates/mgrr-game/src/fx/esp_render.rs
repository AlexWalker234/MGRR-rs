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
    pub samplers: &'static [(u32, Src)],
    /// Constant name → source.
    pub consts: &'static [(&'static str, Src)],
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
        match build_one(lib, shaders, t, &name) {
            Ok((shader, slots)) => {
                out.insert(t, Arc::new(EspProgram { draw_type: t, shader, slots, samplers, consts }));
            }
            Err(e) => warn!("effect draw type {t:#04x} ({name}) not translated: {e:#}"),
        }
    }
    info!("effect shaders: {} draw types translated", out.len());
    EspPrograms(Arc::new(out))
}

/// A translated shader and its constant slots.
type Built = (Handle<Shader>, Vec<(String, u32)>);

fn build_one(lib: &D3dShaders, shaders: &mut Assets<Shader>, t: u16, name: &str) -> anyhow::Result<Built> {
    let load = |ext: &str| -> anyhow::Result<mgrr_d3d9::Shader> {
        let b = lib.bytes(&format!("{name}.{ext}")).ok_or_else(|| anyhow::anyhow!("{name}.{ext} not in shadereff.dat"))?;
        Ok(mgrr_d3d9::Shader::parse(&b)?)
    };
    let vs = load("vso")?;
    let ps = load("pso")?;
    let mut slots: Vec<(String, u32)> = Vec::new();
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
                if n > 3 {
                    anyhow::bail!("sampler s{n}");
                }
                b.samplers.insert(n, (format!("fx_t{n}"), format!("fx_s{n}")));
            }
        }
        Ok(b)
    };
    let vs_b = stage(&vs, false)?;
    let ps_b = stage(&ps, true)?;
    let opts = PairOptions {
        vs: vs_b,
        ps: ps_b,
        vertex_input: &vertex_input,
        instance_index: false,
        color_targets: 1,
        half_pixel: None,
        alpha_test: None,
        depth_output: false,
        color_transform: None,
    };
    let src = translate(Some(&vs), Some(&ps), PRELUDE, &opts)?;
    if std::env::var_os("MGRR_DUMP_WGSL").is_some() {
        let dir = std::path::Path::new("re/tmp/wgsl");
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join(format!("esp_{t:02x}_{name}.wgsl")), &src);
    }
    let mut label = String::new();
    let _ = write!(label, "embedded://mgrr_runtime/esp_{t:02x}_{name}.wgsl");
    Ok((shaders.add(Shader::from_wgsl(src, label)), slots))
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
    /// First of its 6 vertices.
    pub first_vertex: u32,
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
    tex: AssetId<Image>,
    mask: Option<AssetId<Image>>,
    blend_tex: Option<AssetId<Image>>,
    white: AssetId<Image>,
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
    let src = |x: Src| -> [f32; 4] {
        match x {
            Src::Color => s.color.to_array(),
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
    for &(reg, x) in program.samplers {
        let r = reg as usize;
        if r > 3 {
            continue;
        }
        let (t, c) = match x {
            Src::Tex => (EspTex::Image(tex), tex_clamp),
            Src::Mask => (EspTex::Image(mask.unwrap_or(white)), mask_clamp),
            Src::BlendFrame => (EspTex::Image(blend_tex.unwrap_or(tex)), false),
            Src::Depth => (EspTex::Depth, true),
            Src::Frame => (EspTex::Frame, true),
            _ => continue,
        };
        textures[r] = Some(t);
        clamp[r] = c;
    }
    draws.push(EspDraw { program: program.clone(), blend: s.blend.index(), ztest: !(0x2E..=0x31).contains(&dw.draw_type), consts, textures, clamp, first_vertex });
}
