//! The game's own D3D9 shaders, translated to WGSL at load time.
//!
//! * `shader.dat`, `shader2.dat`, `shadereff.dat` (loose DATs of `vs_3_0` /
//!   `ps_3_0` bytecode) are read from the user's install;
//! * `shadersetting.bxm` maps a WMB material's shader name to its vertex /
//!   pixel shader pair (`use_vsoname`, `use_psoname` → `shader_pso`), as the
//!   engine's shader table (`0x00FB2B80` "shaderTblCreate") does;
//! * each pair is translated once by `mgrr-d3d9` into one WESL module
//!   (`vertex` + `fragment` entry points) whose constant registers are bound
//!   by CTAB name: engine values that change per frame or per object (view /
//!   projection / world matrices, the bone palette, view-space light
//!   directions) are read from Bevy's view, mesh and skin bindings; everything
//!   else is a `D3dMaterial` register filled on the CPU by
//!   [`fill_constants`] (the per-draw constant block of `0x00FC9CE0`);
//! * the material's WMB texture slots are bound to the pixel shader's
//!   samplers by sampler name (`slot_for_sampler`); shared textures (WMB
//!   texture refs not in the object's WTA) come from `core.dtt`'s
//!   `pre_texture.wtb`.
//!
//! The generated source is never written to disk or the repository.
//! Register map: `docs/re/shaders.md`; translator: `docs/shaders.md`.

use super::material::{CullMode, D3dMaterial, RenderState, CUBE_SLOTS};
use bevy::prelude::*;
use bevy::shader::Shader;
use mgrr_d3d9::bytecode::{TextureType, Usage};
use mgrr_d3d9::ctab::{Constant, ConstantTable, RegisterSet};
use mgrr_d3d9::wgsl::{translate, PairOptions, RelativeRange, ShaderInfo, StageBindings, VertexInput};
use mgrr_d3d9::{Opcode, Shader as D3dShader};
use mgrr_formats::bxm::Bxm;
use mgrr_formats::dat::Dat;
use mgrr_formats::shadersign::{self, ShaderSign};
use mgrr_stage::gad::GadWork;
use mgrr_vfs::Vfs;
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::Arc;

/// Pixel-shader registers the translated shaders never use (the install's
/// shaders stop below c204): engine inputs read by the generated overrides.
pub mod reserved {
    /// World-space direction towards the key light (w copied to `lightpos.w`)
    /// for scenes without the light manager (the radio face).
    pub const LIGHT_DIR: usize = 240;
    /// The object's light descriptor (`+0x374`): ambient, light, specular,
    /// cube slot indices (floats), both stages.
    pub const LIGHT_DESC: usize = 241;
    /// (apply-scale column, light-map variant, fog index, 1 = constants
    /// from the light manager's buffer), both stages.
    pub const LIGHT_MODE: usize = 242;
}

/// Object category of the GAD apply scales (`m_scale[6]`), set per object
/// id by `0x009FD700` (`mgrr_stage::light::object_category`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Player = 0,
    Enemy = 1,
    Object = 2,
    Stage = 3,
    Effect = 4,
    Ui = 5,
}

impl Category {
    pub fn from_index(c: u8) -> Category {
        match c {
            0 => Category::Player,
            1 => Category::Enemy,
            3 => Category::Stage,
            4 => Category::Effect,
            5 => Category::Ui,
            _ => Category::Object,
        }
    }
}

/// Vertex attribute locations of the translated vertex shaders (the game's
/// vertex declarations, `0x00F905E0..0x00F908E0`: position FLOAT3,
/// normal FLOAT3 (own stream), texcoord FLOAT16_2, tangent UBYTE4N, colour
/// UBYTE4N, blend indices UBYTE4, blend weights UBYTE4N).
pub fn vertex_input(usage: Usage, index: u32) -> Option<VertexInput> {
    let (location, uint) = match (usage, index) {
        (Usage::Position, 0) => (0, false),
        (Usage::Normal, 0) => (1, false),
        (Usage::TexCoord, 0) => (2, false),
        (Usage::TexCoord, 1) => (3, false),
        (Usage::Tangent, 0) => (4, false),
        (Usage::Color, 0) => (5, false),
        (Usage::BlendIndices, 0) => (6, true),
        (Usage::BlendWeight, 0) => (7, false),
        _ => return None,
    };
    Some(VertexInput { location, uint })
}

/// How a pixel-shader sampler is fed.
#[derive(Debug, Clone, PartialEq)]
pub struct SamplerUse {
    pub register: u32,
    pub name: String,
    pub texture_type: TextureType,
    /// Cube slot (`D3dMaterial::c0..`) for cube samplers.
    pub cube_slot: Option<usize>,
}

/// One translated vertex / pixel shader pair.
#[derive(Debug)]
pub struct Translated {
    pub vs_name: String,
    pub ps_name: String,
    pub shader: Handle<Shader>,
    pub vs_ctab: ConstantTable,
    pub ps_ctab: ConstantTable,
    /// Bit `n` = the vertex shader reads attribute location `n`.
    pub vertex_inputs: u8,
    pub samplers: Vec<SamplerUse>,
    /// The pixel shader discards pixels itself (`texkill`): drawn as a cutout.
    pub texkill: bool,
}

/// Which of the engine's model passes a translation draws in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pass {
    /// The colour pass (the material's own pair).
    Main,
    /// A shadow cascade (`0x00A42BA0`): `ModelShaderShadowCaster*`, the
    /// cascade's light view / projection from the drawing view, D3D depth.
    Caster,
    /// The screen-space Z map the shadow receiver reads (`g_Z_sampler`):
    /// `ModelShaderZMap*`, linear view depth over (near, far).
    ZMap,
}

/// The install's shaders and the translations made so far.
#[derive(Resource)]
pub struct D3dShaders {
    members: HashMap<String, Arc<Vec<u8>>>,
    /// Material shader name (lower case) → (vso, pso) member names.
    settings: HashMap<String, (String, String)>,
    /// Material shader name (lower case) → its row's `ShaderSign.dat` record.
    signs: HashMap<String, ShaderSign>,
    cache: HashMap<(String, String, Pass), Option<Arc<Translated>>>,
    pub translated: usize,
    pub failed: usize,
}

impl D3dShaders {
    pub fn load(vfs: &Vfs) -> anyhow::Result<D3dShaders> {
        let mut members = HashMap::new();
        for file in ["shader.dat", "shader2.dat", "shadereff.dat"] {
            let data = vfs.read_any(file)?;
            let dat = Dat::parse(&data)?;
            for e in &dat.entries {
                // Names stored twice keep their first copy (the engine's
                // lookup walks the table in order).
                if let Some(b) = dat.bytes(e) {
                    members.entry(e.name.to_ascii_lowercase()).or_insert_with(|| Arc::new(b.to_vec()));
                }
            }
        }
        let sb = vfs.read("shadersetting.bxm")?;
        let bxm = Bxm::parse(&sb)?;
        let works: Vec<HashMap<String, String>> = bxm
            .root
            .children_named("Work")
            .map(|w| w.children.iter().map(|c| (c.name.clone(), c.text().trim().to_string())).collect())
            .collect();
        let by_name: HashMap<String, &HashMap<String, String>> =
            works.iter().filter_map(|w| Some((w.get("shader_name")?.to_ascii_lowercase(), w))).collect();
        let mut settings = HashMap::new();
        for (name, w) in &by_name {
            let (Some(vs), Some(ps)) = (w.get("use_vsoname"), w.get("use_psoname")) else { continue };
            let pso = by_name
                .get(&ps.to_ascii_lowercase())
                .and_then(|p| p.get("shader_pso"))
                .filter(|s| !s.is_empty())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| format!("modelshader{}.pso", ps.to_ascii_lowercase()));
            settings.insert(name.clone(), (format!("{}.vso", vs.to_ascii_lowercase()), pso));
        }
        // `ShaderSign.dat`: record k ↔ `<Work>` row k (`0x00FB73D0`).
        let mut signs = HashMap::new();
        match vfs.read("ShaderSign.dat").map_err(anyhow::Error::from).and_then(|b| Ok(shadersign::parse(&b)?)) {
            Ok(recs) => {
                for (w, s) in works.iter().zip(recs) {
                    if let Some(n) = w.get("shader_name") {
                        signs.entry(n.to_ascii_lowercase()).or_insert(s);
                    }
                }
            }
            Err(e) => warn!("ShaderSign.dat: {e:#}"),
        }
        info!("d3d shaders: {} members, {} shader settings, {} signs", members.len(), settings.len(), signs.len());
        Ok(D3dShaders { members, settings, signs, cache: HashMap::new(), translated: 0, failed: 0 })
    }

    /// The `ShaderSign.dat` record of a material shader name.
    pub fn sign(&self, shader_name: &str) -> Option<ShaderSign> {
        self.signs.get(&shader_name.to_ascii_lowercase()).copied()
    }

    /// The (vso, pso) pair of a material shader name.
    pub fn pair_for(&self, shader_name: &str) -> Option<&(String, String)> {
        self.settings.get(&shader_name.to_ascii_lowercase())
    }

    pub fn bytes(&self, member: &str) -> Option<Arc<Vec<u8>>> {
        self.members.get(&member.to_ascii_lowercase()).cloned()
    }

    /// The translated pair for a material shader name (`None` when unknown
    /// or not translatable: the caller falls back to the stand-in shaders).
    pub fn for_material(&mut self, shaders: &mut Assets<Shader>, shader_name: &str) -> Option<Arc<Translated>> {
        // `wtr` model shaders draw the depth-faded water fog over the scene
        // (scene depth from the Z map, s13). DEVIATION: the animated sea
        // surface comes from the effect water shaders (shadereff.dat), not
        // ported yet.
        let (vs, ps) = self.pair_for(shader_name)?.clone();
        self.pair(shaders, &vs, &ps)
    }

    pub fn pair(&mut self, shaders: &mut Assets<Shader>, vs: &str, ps: &str) -> Option<Arc<Translated>> {
        self.pair_pass(shaders, vs, ps, Pass::Main)
    }

    /// The shadow-caster / Z-map shaders of a material (`0x00A085E0`): the
    /// skinned or `Scr` (rigid) vertex shader as the material's own vertex
    /// shader reads a bone palette, the `Nki` (alpha-tested) variant for
    /// `+0x10` / `+0x2C` settings. `None` when the setting draws nothing in
    /// that pass.
    pub fn shadow_pair(&mut self, shaders: &mut Assets<Shader>, shader_name: &str, main: &Translated, pass: Pass, event: bool) -> Option<Arc<Translated>> {
        // The water fog reads the Z map, so it never draws into it.
        if shader_name.get(..3).is_some_and(|f| f.eq_ignore_ascii_case("wtr")) {
            return None;
        }
        let sign = self.sign(shader_name)?;
        let wanted = match pass {
            Pass::Main => false,
            Pass::Caster => sign.casts_shadow(),
            Pass::ZMap => sign.in_zmap(event),
        };
        if !wanted {
            return None;
        }
        let skinned = main.vs_ctab.constants.iter().any(|c| c.name == "g_WorldArray");
        let nki = if sign.nuki() || sign.nuki2() { "nki" } else { "" };
        let base = match pass {
            Pass::Caster => "modelshadershadowcaster",
            _ => "modelshaderzmap",
        };
        let vs = if skinned { format!("{base}{nki}.vso") } else { format!("{base}scr{nki}.vso") };
        let ps = format!("{base}scr{nki}.pso");
        self.pair_pass(shaders, &vs, &ps, pass)
    }

    pub fn pair_pass(&mut self, shaders: &mut Assets<Shader>, vs: &str, ps: &str, pass: Pass) -> Option<Arc<Translated>> {
        let key = (vs.to_string(), ps.to_string(), pass);
        if let Some(t) = self.cache.get(&key) {
            return t.clone();
        }
        let t = match self.translate(shaders, vs, ps, pass) {
            Ok(t) => {
                self.translated += 1;
                Some(Arc::new(t))
            }
            Err(e) => {
                self.failed += 1;
                warn!("d3d shaders: {vs} + {ps} not translated: {e:#}");
                None
            }
        };
        self.cache.insert(key, t.clone());
        t
    }

    fn translate(&self, shaders: &mut Assets<Shader>, vs_name: &str, ps_name: &str, pass: Pass) -> anyhow::Result<Translated> {
        let vb = self.bytes(vs_name).ok_or_else(|| anyhow::anyhow!("{vs_name} not in the shader DATs"))?;
        let pb = self.bytes(ps_name).ok_or_else(|| anyhow::anyhow!("{ps_name} not in the shader DATs"))?;
        let vs = D3dShader::parse(&vb)?;
        let ps = D3dShader::parse(&pb)?;
        let vs_ctab = vs.ctab_bytes().map(ConstantTable::parse).transpose()?.unwrap_or_default();
        let ps_ctab = ps.ctab_bytes().map(ConstantTable::parse).transpose()?.unwrap_or_default();
        let vs_info = ShaderInfo::of(&vs);
        let ps_info = ShaderInfo::of(&ps);
        if !vs_info.samplers.is_empty() {
            anyhow::bail!("vertex texture fetch is not wired up");
        }
        let max_ps = ps_info.const_reads.iter().next_back().copied().unwrap_or(0);
        if max_ps as usize >= reserved::LIGHT_DIR {
            anyhow::bail!("pixel shader reads c{max_ps} (reserved range)");
        }

        let mut prelude = String::new();
        prelude.push_str(PRELUDE);
        prelude.push_str(&super::lights::wgsl_prelude());
        // Samplers: 2D at s<n>, cube maps in the cube slots.
        let mut samplers = Vec::new();
        let mut ps_b = StageBindings { constants: "mgrr_ps_c".into(), ..default() };
        let mut cube = 0;
        for &(n, ty) in &ps_info.samplers {
            let name = ps_ctab.find(RegisterSet::Sampler, n).map(|c| c.name.clone()).unwrap_or_default();
            let use_ = match ty {
                TextureType::Cube => {
                    if cube >= CUBE_SLOTS {
                        anyhow::bail!("more than {CUBE_SLOTS} cube samplers");
                    }
                    let b = 34 + 2 * cube as u32;
                    let _ = writeln!(prelude, "@group(constants::MATERIAL_BIND_GROUP) @binding({b}) var mgrr_cube{cube}_t: texture_cube<f32>;");
                    let _ = writeln!(prelude, "@group(constants::MATERIAL_BIND_GROUP) @binding({}) var mgrr_cube{cube}_s: sampler;", b + 1);
                    ps_b.samplers.insert(n, (format!("mgrr_cube{cube}_t"), format!("mgrr_cube{cube}_s")));
                    cube += 1;
                    SamplerUse { register: n, name, texture_type: ty, cube_slot: Some(cube - 1) }
                }
                TextureType::Tex2d => {
                    let b = 2 + 2 * n;
                    let _ = writeln!(prelude, "@group(constants::MATERIAL_BIND_GROUP) @binding({b}) var mgrr_s{n}_t: texture_2d<f32>;");
                    let _ = writeln!(prelude, "@group(constants::MATERIAL_BIND_GROUP) @binding({}) var mgrr_s{n}_s: sampler;", b + 1);
                    ps_b.samplers.insert(n, (format!("mgrr_s{n}_t"), format!("mgrr_s{n}_s")));
                    SamplerUse { register: n, name, texture_type: ty, cube_slot: None }
                }
                t => anyhow::bail!("sampler s{n} of type {t:?}"),
            };
            samplers.push(use_);
        }
        let mut vs_b = StageBindings { constants: "mgrr_vs_c".into(), ..default() };
        vs_b.prologue = "    mgrr_instance = inp.instance_index;\n    mgrr_world = mesh_functions::get_world_from_local(mgrr_instance);\n    mgrr_tag = mesh_functions::get_tag(mgrr_instance);\n".into();
        // The light manager's object index (the draw's `MeshTag`) for the
        // pixel stage's point lights.
        vs_b.flat_varyings.push(("mgrr_tag_v".into(), "mgrr_tag".into()));
        ps_b.prologue = "    mgrr_tag = inp.mgrr_tag_v;\n".into();
        engine_overrides(&vs_ctab, &mut vs_b, true);
        engine_overrides(&ps_ctab, &mut ps_b, false);
        if pass != Pass::Main {
            shadow_overrides(&vs_ctab, &mut vs_b, true);
            shadow_overrides(&ps_ctab, &mut ps_b, false);
        }

        let opts = PairOptions {
            vs: vs_b,
            ps: ps_b,
            vertex_input: &vertex_input,
            instance_index: true,
            color_targets: 1,
            half_pixel: Some("(vec2<f32>(1.0) / view.viewport.zw)".into()),
            alpha_test: None,
            depth_output: false,
            // Shadow / Z-map targets hold depths, not colours.
            color_transform: (pass == Pass::Main).then(|| "mgrr_gamma_out".into()),
            point_sprite: None,
            // The cascade projection is the exe's D3DX ortho (z 0..1).
            d3d_depth: pass == Pass::Caster,
        };
        let source = translate(Some(&vs), Some(&ps), &prelude, &opts)?;
        if std::env::var_os("MGRR_DUMP_WGSL").is_some() {
            let dir = std::path::Path::new("re/tmp/wgsl");
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::write(dir.join(format!("{}__{}.wesl", vs_name.replace('.', "_"), ps_name.replace('.', "_"))), &source);
        }
        let name = format!("{}__{}__{pass:?}", vs_name.replace('.', "_"), ps_name.replace('.', "_"));
        let shader = super::material::register_runtime_shader(shaders, &name, source, true);
        let mut vertex_inputs = 0u8;
        for &(_, u, i, _) in &vs_info.inputs {
            if let Some(v) = vertex_input(u, i) {
                vertex_inputs |= 1 << v.location;
            }
        }
        let texkill = ps.instructions.iter().any(|i| i.opcode == Opcode::TexKill);
        Ok(Translated { vs_name: vs_name.into(), ps_name: ps_name.into(), shader, vs_ctab, ps_ctab, vertex_inputs, samplers, texkill })
    }
}

/// Bevy bindings and helpers the generated modules use.
const PRELUDE: &str = "\
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::mesh_bindings::mesh;
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::skinning;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> mgrr_ps_c: array<vec4<f32>, 256>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> mgrr_vs_c: array<vec4<f32>, 256>;

var<private> mgrr_instance: u32;
var<private> mgrr_world: mat4x4<f32>;
var<private> mgrr_tag: u32;

// Row `r` of a column-vector matrix = D3D9 register `c<base + r>` of the
// transposed matrix the engine uploads (`0x00F9E7B0`).
fn mgrr_row(m: mat4x4<f32>, r: u32) -> vec4<f32> {
    return vec4<f32>(m[0][r], m[1][r], m[2][r], m[3][r]);
}

// g_WorldArray: 3 registers per bone (rows 0..2 of the bone's world matrix).
fn mgrr_bone_row(i: i32) -> vec4<f32> {
    let k = u32(max(i, 0));
    var m = mgrr_world;
@if(SKINNED && !SKINS_USE_UNIFORM_BUFFERS) {
    m = skinning::joint_matrices[mesh[mgrr_instance].current_skin_index + k / 3u];
}
@if(SKINNED && SKINS_USE_UNIFORM_BUFFERS) {
    m = skinning::joint_matrices.data[k / 3u];
}
    return mgrr_row(m, k % 3u);
}

// View-space direction of a world-space direction.
fn mgrr_view_dir(d: vec4<f32>) -> vec4<f32> {
    return vec4<f32>((view.view_from_world * vec4<f32>(d.xyz, 0.0)).xyz, d.w);
}

// The game renders in gamma space (D3DRS_SRGBWRITEENABLE 0, textures sampled
// raw): store the gamma value in the sRGB target unchanged.
fn mgrr_gamma_out(c: vec4<f32>) -> vec4<f32> {
    let x = clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let lo = x / 12.92;
    let hi = pow((x + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return vec4<f32>(select(hi, lo, x <= vec3<f32>(0.04045)), c.a);
}
";

/// GPU-side values by CTAB name (see the module docs).
fn engine_overrides(ctab: &ConstantTable, b: &mut StageBindings, vertex: bool) {
    for c in ctab.constants.iter().filter(|c| c.set == RegisterSet::Float4) {
        let matrix: Option<&str> = match c.name.as_str() {
            "g_View" | "view" => Some("view.view_from_world"),
            "g_Proj" | "proj" | "g_Projection" => Some("view.clip_from_view"),
            "g_ViewProjection" | "g_ViewProj" | "g_ViewProjMatrix" | "g_OldViewProjection" => Some("view.clip_from_world"),
            "g_ViewInverseMatrix" | "viewInverseMatrix" | "g_IView" => Some("view.world_from_view"),
            "g_WorldMatrix" | "g_World" | "worldMatrix" | "g_oldWorld" if vertex => Some("mgrr_world"),
            "g_WorldView" | "Rmodelview" if vertex => Some("(view.view_from_world * mgrr_world)"),
            "g_WorldViewProj" | "g_WorldViewProjMatrix" if vertex => Some("(view.clip_from_world * mgrr_world)"),
            _ => None,
        };
        if let Some(m) = matrix {
            for r in 0..c.count.min(4) {
                b.overrides.insert(c.register + r, format!("mgrr_row({m}, {r}u)"));
            }
            continue;
        }
        match c.name.as_str() {
            // DEVIATION: the game uploads each draw's bone set (≤ 48 bones) and
            // the vertices index that palette; our meshes carry skeleton bone
            // indices (Bevy's joint list of the whole model), so the range
            // covers 256 bones. Same matrices, same arithmetic.
            "g_WorldArray" if vertex => {
                b.relative.push(RelativeRange {
                    start: c.register,
                    count: c.count.max(3 * 256),
                    direct_count: c.count,
                    function: "mgrr_bone_row".into(),
                })
            }
            // (`eyeLightDir` of the eye shaders is a material parameter, c44/c45.)
            "lightpos" | "g_eyeLightDir" if !vertex => {
                let stat = format!("mgrr_view_dir(mgrr_ps_c[{}])", reserved::LIGHT_DIR);
                b.overrides.insert(c.register, dynamic(&b.constants, c.register, &stat, "mgrr_light_pos(D)"));
            }
            "light_Color" => {
                let stat = format!("{}[{}]", b.constants, c.register);
                b.overrides.insert(c.register, dynamic(&b.constants, c.register, &stat, "mgrr_light_color(D, M)"));
            }
            "ambient_rate_rate" => {
                let stat = format!("{}[{}]", b.constants, c.register);
                b.overrides.insert(c.register, dynamic(&b.constants, c.register, &stat, "mgrr_ambient(D, M)"));
            }
            "fog" | "g_FogCol" | "g_fogCol" => {
                let stat = format!("{}[{}]", b.constants, c.register);
                b.overrides.insert(c.register, dynamic(&b.constants, c.register, &stat, "mgrr_fog_color(M)"));
            }
            "fogParam" | "g_FogParam" | "g_fogParam" => {
                let stat = format!("{}[{}]", b.constants, c.register);
                b.overrides.insert(c.register, dynamic(&b.constants, c.register, &stat, "mgrr_fog_param(M)"));
            }
            // Half a texel of the screen-space shadow mask (`0x00A42ED0`).
            "g_TargetUvParam" if !vertex => {
                let stat = format!("{}[{}]", b.constants, c.register);
                let dynv = format!("mgrr_lb[{}u]", super::lights::layout::SHADOW + 2);
                b.overrides.insert(c.register, dynamic(&b.constants, c.register, &stat, &dynv));
            }
            // The Z map's camera (near, far − near, 1/p00, 1/p11), read by
            // the water shaders (`wtr`) to linearise the scene depth.
            "g_CameraParam" if !vertex => {
                let stat = format!("{}[{}]", b.constants, c.register);
                let dynv = format!("mgrr_lb[{}u]", super::lights::layout::SHADOW + 1);
                b.overrides.insert(c.register, dynamic(&b.constants, c.register, &stat, &dynv));
            }
            name => {
                if let Some((slot, pos, ev)) = point_light_slot(name) {
                    let stat = format!("{}[{}]", b.constants, c.register);
                    let dynv = format!("mgrr_point({slot}u, {pos}, {ev}, M)");
                    b.overrides.insert(c.register, dynamic(&b.constants, c.register, &stat, &dynv));
                }
            }
        }
    }
    // The light-map variant rewrites the first material register
    // (`ambient_rate`, c40) with `1 − m_LightMapShadowPow` (`0x00FAF0B0`).
    if !vertex {
        let stat = format!("{}[40]", b.constants);
        b.overrides.entry(40).or_insert_with(|| dynamic(&b.constants, 40, &stat, "mgrr_ambient_rate(S, M)"));
    }
}

/// Shadow-pass registers (`0x00A3C4F0` per cascade, `0x00A42BA0`): the
/// cascade's light view-projection / view come from the drawing view (one
/// Bevy camera per cascade), the per-frame values from the light manager's
/// buffer (`render::lights::layout::SHADOW`).
fn shadow_overrides(ctab: &ConstantTable, b: &mut StageBindings, vertex: bool) {
    let s = super::lights::layout::SHADOW;
    for c in ctab.constants.iter().filter(|c| c.set == RegisterSet::Float4) {
        let matrix = match c.name.as_str() {
            "g_ShadowViewProjection" | "g_ShadowViewProj" => Some("view.clip_from_world"),
            "g_ShadowView" => Some("view.view_from_world"),
            _ => None,
        };
        if let Some(m) = matrix {
            for r in 0..c.count.min(4) {
                b.overrides.insert(c.register + r, format!("mgrr_row({m}, {r}u)"));
            }
            continue;
        }
        let v = match c.name.as_str() {
            // VS: 1 / far (`+0x8C`); PS: the cascade's depth limit / far.
            "g_ShadowFarInv" if vertex => format!("vec4<f32>(mgrr_lb[{s}u].x, 0.0, 0.0, 0.0)"),
            "g_ShadowFarInv" => format!("vec4<f32>(mgrr_lb[{s}u].y, 0.0, 0.0, 0.0)"),
            "g_nkiBase" => format!("vec4<f32>(mgrr_lb[{s}u].z, 0.0, 0.0, 0.0)"),
            "g_CameraParam" => format!("mgrr_lb[{}u]", s + 1),
            _ => continue,
        };
        b.overrides.insert(c.register, v);
    }
}

/// A register read that switches to the light manager's buffer when the
/// material's mode register says so: `D` / `M` / `S` in `dynv` stand for the
/// descriptor, the mode and the static value.
fn dynamic(arr: &str, _reg: u32, stat: &str, dynv: &str) -> String {
    let d = format!("{arr}[{}]", reserved::LIGHT_DESC);
    let m = format!("{arr}[{}]", reserved::LIGHT_MODE);
    let dynv = dynv.replace("D", &d).replace("M,", &format!("{m},")).replace("M)", &format!("{m})")).replace("(S,", &format!("({stat},"));
    format!("select({stat}, {dynv}, {m}.w > 0.5)")
}

/// Point-light registers → (object light slot, position register, `ev`
/// shader light): slot 1 = `point_light1`, 2 = `point_light2`, 0 = the
/// muzzle (effect) light, 3..5 the event shaders' three (`0x00FAF2F0`,
/// `0x00FC9CE0`).
fn point_light_slot(name: &str) -> Option<(u32, bool, bool)> {
    Some(match name {
        "point_light1" => (1, false, false),
        "point_lightpos1" => (1, true, false),
        "point_light2" => (2, false, false),
        "point_lightpos2" => (2, true, false),
        "muzzle_light" => (0, false, false),
        "muzzle_lightpos" => (0, true, false),
        "point_lightEv0" => (3, false, true),
        "point_lightposEv0" => (3, true, true),
        "point_lightEv1" => (4, false, true),
        "point_lightposEv1" => (4, true, true),
        "point_lightEv2" => (5, false, true),
        "point_lightposEv2" => (5, true, true),
        _ => return None,
    })
}

/// WMB texture slot a pixel-shader sampler reads, by sampler name (from the
/// slot lists of every material using each sampler, `docs/re/shaders.md`).
pub fn slot_for_sampler(name: &str) -> Option<u32> {
    Some(match name {
        "Color_1_sampler" | "g_Sampler0" => 0,
        "Color_2_sampler" => 1,
        "normalmap_sampler" | "normalmap1_sampler" => 2,
        "normalmap2_sampler" => 3,
        "cubemap_sampler" | "cubemap2_sampler" => 4,
        "tripleMask_sampler" | "A_Occ_sampler" => 7,
        "specularmap_sampler" | "incidence_sampler" => 8,
        "Spec_Pow_sampler" => 9,
        "weightmap1_sampler" => 10,
        _ => return None,
    })
}

/// Per-stage values the constant provider needs.
#[derive(Debug, Clone)]
pub struct SceneConstants {
    pub gad: Option<GadWork>,
    /// Lights / fog come from the light manager's per-frame buffer
    /// (`render::lights`); else they are baked from `gad` at upload.
    pub dynamic: bool,
}

impl SceneConstants {
    pub fn new(gad: Option<GadWork>) -> Self {
        SceneConstants { gad, dynamic: false }
    }

    /// A scene lit by the light manager (the stage).
    pub fn managed(gad: Option<GadWork>) -> Self {
        SceneConstants { gad, dynamic: true }
    }
}

/// What the per-draw light code needs of a material and its object.
#[derive(Debug, Clone, Copy)]
pub struct MaterialLight {
    pub category: Category,
    /// Fog parameter index (`mgrr_stage::light::object_fog`).
    pub fog: usize,
    pub sign: Option<ShaderSign>,
}

impl MaterialLight {
    /// Apply-scale column (`0x00FAF0B0`): category, or 4 / 5 by the sign.
    pub fn column(&self) -> usize {
        let s = self.sign;
        mgrr_stage::light::scale_column(self.category as u8, s.is_some_and(|s| s.scale4()), s.is_some_and(|s| s.scale5()))
    }

    pub fn light_map_shadow(&self) -> bool {
        self.sign.is_some_and(|s| s.light_map_shadow())
    }
}

fn set(regs: &mut [Vec4], c: &Constant, v: Vec4) {
    if let Some(r) = regs.get_mut(c.register as usize) {
        *r = v;
    }
}

/// Fills a material's constant registers the way the engine's per-draw
/// constant block would (`0x00FC9CE0` / `0x00FC85F0` / `0x00FB0190`):
/// CTAB defaults, the WMB material parameters from c40, then the stage
/// lighting / fog / engine switches by name.
pub fn fill_constants(mat: &mut D3dMaterial, t: &Translated, params: &[f32], scene: &SceneConstants, light: MaterialLight) {
    let fog_index = light.fog;
    for (ctab, regs) in [(&t.ps_ctab, &mut mat.ps), (&t.vs_ctab, &mut mat.vs)] {
        for c in ctab.constants.iter().filter(|c| c.set == RegisterSet::Float4) {
            if let Some(d) = &c.default {
                for (k, ch) in d.as_chunks::<4>().0.iter().enumerate() {
                    if let Some(r) = regs.get_mut(c.register as usize + k) {
                        *r = Vec4::from_array(*ch);
                    }
                }
            }
        }
    }
    // Material parameters: pixel-shader constants from c40 (`0x00FC9CE0`
    // copies the block to c40 with the shader's register count).
    for (i, chunk) in params.chunks(4).enumerate() {
        let mut v = [0.0f32; 4];
        v[..chunk.len()].copy_from_slice(chunk);
        if 40 + i < reserved::LIGHT_DIR {
            mat.ps[40 + i] = Vec4::from_array(v);
        }
    }
    // Baked values (scenes without the light manager): the Work's slot 0
    // lights through the per-draw code's formulas (`0x00FAC7D0`).
    let col = light.column();
    let gad = scene.gad.as_ref();
    let light0 = gad.and_then(|g| g.dir.first());
    let amb0 = gad.and_then(|g| g.ambient.first());
    let fog0 = gad.and_then(|g| g.fog.get(fog_index).or(g.fog.first()));
    let light_color = light0.map_or(Vec4::ONE, |l| (l.premultiplied() * l.apply_scale[col]).extend(l.spec_rate * l.spec_apply_scale[col]));
    let light_dir = light0.map_or(Vec3::new(0.0, 1.0, 0.0), |l| l.direction());
    let lms = gad.map_or(Vec3::ONE, |g| g.light_map_shadow_pow);
    let mut ambient = amb0.map_or(Vec4::new(0.5, 0.5, 0.5, 1.0), |a| (a.premultiplied() * a.apply_scale[col]).extend(light0.map_or(1.0, |l| l.cube_rate * l.cube_apply_scale[col])));
    if light.light_map_shadow() {
        ambient = lms.extend(ambient.w);
        mat.ps[40] = (Vec3::ONE - lms).extend(mat.ps[40].w);
    }
    let (fog_color, fog_near, fog_far) = fog0.map_or((Vec3::splat(0.5), 1.0e6, 1.0e6 + 1.0), |f| {
        let (n, x) = super::fog_range(f.near, f.far);
        (f.color.truncate(), n, x)
    });
    // fogParam: fog factor = saturate((z_view + y) * x), 1 at near, 0 at far
    // (view space looks down -z: z_view = -distance).
    let fog_param = Vec4::new(1.0 / (fog_far - fog_near).max(1e-3), fog_far, 0.0, 0.0);
    // `lightpos.w` = 1 (`0x00FAC7D0`).
    mat.ps[reserved::LIGHT_DIR] = light_dir.extend(1.0);
    let mode = Vec4::new(col as f32, if light.light_map_shadow() { 1.0 } else { 0.0 }, fog_index as f32, if scene.dynamic && std::env::var_os("MGRR_STATIC_LIGHTS").is_none() { 1.0 } else { 0.0 });
    for regs in [&mut mat.ps, &mut mat.vs] {
        regs[reserved::LIGHT_DESC] = Vec4::ZERO;
        regs[reserved::LIGHT_MODE] = mode;
    }
    for (ctab, regs, vertex) in [(&t.ps_ctab, &mut mat.ps, false), (&t.vs_ctab, &mut mat.vs, true)] {
        for c in ctab.constants.iter().filter(|c| c.set == RegisterSet::Float4) {
            match c.name.as_str() {
                "light_Color" => set(regs, c, light_color),
                "ambient_rate_rate" => set(regs, c, ambient),
                "fog" | "g_FogCol" | "g_fogCol" => set(regs, c, fog_color.extend(0.0)),
                "fogParam" if vertex => set(regs, c, fog_param),
                "fogParam" | "g_FogParam" | "g_fogParam" => set(regs, c, fog_param),
                "fognear" => set(regs, c, Vec4::splat(fog_near)),
                "fogfar" => set(regs, c, Vec4::splat(fog_far)),
                // Colour multiplier before the fog; w = output alpha (the
                // engine writes 0 for opaque draws, `0x00FB0190`, applied by
                // `opaque_enhance_alpha`; cutouts need it as coverage, so 1).
                "prefogcolor_enhance" | "finalcolor_enhance" => set(regs, c, Vec4::ONE),
                "g_All_Offset" | "g_All_OffsetSp" | "g_uvOffset" => set(regs, c, Vec4::ZERO),
                // shadow = saturate(mask.z + g_ShadowUse): 0 under the light
                // manager (the screen-space mask of `render::shadow`), 1 =
                // fully lit elsewhere. DEVIATION (inferred): the exe takes it
                // per draw from the draw block's `+0x364` (`0x00A16950`),
                // whose writer is not traced; every managed draw uses 0.
                "g_ShadowUse" => set(regs, c, if scene.dynamic { Vec4::ZERO } else { Vec4::ONE }),
                "g_ShadowFarInvPs" | "g_ShadowFarInv" => set(regs, c, Vec4::ZERO),
                "g_TargetUvParam" => set(regs, c, Vec4::ZERO),
                // Point / muzzle / spot lights off (w = 0 range).
                "point_light1" | "point_light2" | "muzzle_light" | "point_lightEv0" | "point_lightEv1" | "point_lightEv2" => {
                    set(regs, c, Vec4::ZERO)
                }
                "point_lightpos1" | "point_lightpos2" | "muzzle_lightpos" | "point_lightposEv0" | "point_lightposEv1" | "point_lightposEv2" => {
                    set(regs, c, Vec4::new(0.0, 0.0, 1.0e5, 0.0))
                }
                "g_SkyHemisphereColor" | "g_GroundHemisphereColor" => set(regs, c, Vec4::ZERO),
                _ => {}
            }
        }
    }
}

/// `0x00FB0190`: the enhance colour's w (the shader's output-alpha term)
/// becomes 0 for an ordinary opaque draw when it is exactly 1, so opaque
/// geometry leaves no glare mask in the frame's alpha (read by the glare's
/// bright pass, `render::glare`). DEVIATION (*inferred*): the exe's
/// conditions (draw flags `+0x10` / `+0x2C` / `+0x54`, block `+0x36C` bit
/// 0x2000, `DAT_01BE1F40`) are not traced; here: every material drawn
/// opaque (not a cutout, not blended).
pub fn opaque_enhance_alpha(mat: &mut D3dMaterial, t: &Translated) {
    for c in t.ps_ctab.constants.iter().filter(|c| c.set == RegisterSet::Float4) {
        if matches!(c.name.as_str(), "prefogcolor_enhance" | "finalcolor_enhance") {
            if let Some(r) = mat.ps.get_mut(c.register as usize) {
                if r.w == 1.0 {
                    r.w = 0.0;
                }
            }
        }
    }
}

/// Render state of a translated material. DEVIATION: the original's blend /
/// alpha-test states come from `ShaderSign.dat` (`0x00FB73D0`), not traced
/// yet: shaders that discard pixels (`texkill`) draw as alpha-to-coverage
/// cutouts, double-sided; `gla` (glass) and `wtr` (water fog, alpha from
/// the depth fade) blend; everything else is opaque.
pub fn render_state(shader_name: &str, t: &Translated) -> RenderState {
    let family = shader_name.get(..3).unwrap_or("").to_ascii_lowercase();
    if family == "gla" || family == "wtr" {
        RenderState { cull: CullMode::None, alpha: AlphaMode::Blend }
    } else if t.texkill {
        RenderState { cull: CullMode::None, alpha: AlphaMode::AlphaToCoverage }
    } else {
        RenderState { cull: CullMode::Back, alpha: AlphaMode::Opaque }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampler_slots() {
        assert_eq!(slot_for_sampler("Color_1_sampler"), Some(0));
        assert_eq!(slot_for_sampler("normalmap_sampler"), Some(2));
        assert_eq!(slot_for_sampler("A_Occ_sampler"), Some(7));
        assert_eq!(slot_for_sampler("Spec_Pow_sampler"), Some(9));
        assert_eq!(slot_for_sampler("Shadow_Tex_sampler"), None);
    }

    #[test]
    fn vertex_locations_are_unique() {
        use Usage::*;
        let all = [(Position, 0), (Normal, 0), (TexCoord, 0), (TexCoord, 1), (Tangent, 0), (Color, 0), (BlendIndices, 0), (BlendWeight, 0)];
        let mut seen = 0u8;
        for (u, i) in all {
            let v = vertex_input(u, i).unwrap();
            assert_eq!(seen & (1 << v.location), 0);
            seen |= 1 << v.location;
            assert_eq!(v.uint, u == BlendIndices);
        }
        assert!(vertex_input(TexCoord, 5).is_none());
    }
}
