//! Direct3D 9 shader model 3 bytecode → WGSL.
//!
//! A vertex / pixel shader pair becomes one WGSL module with a `vertex` and a
//! `fragment` entry point sharing one `Varyings` struct (D3D9 links the
//! stages by semantic: `dcl_texcoord3 o4` in the vertex shader feeds
//! `dcl_texcoord3 v2` in the pixel shader, so both use `texcoord3` at the
//! same location). Every register is a `vec4<f32>` local; every instruction
//! becomes a statement with D3D9's semantics (`docs/shaders.md`):
//!
//! * `rcp` / `rsq` of 0 give FLT_MAX (so `0 · rcp(0) = 0`, as D3D9 drivers
//!   behave), `rsq` / `log` / `pow` take `|x|`, `log(0)` = −FLT_MAX;
//! * `nrm` scales all four components by `rsq(dot3)`; `sincos` writes
//!   (cos, sin); `cmp` tests `>= 0`, `cnd` `> 0.5`; `lrp`, `dp2add`, `lit`,
//!   `dst`, `m4x4`.. as in the reference rasterizer;
//! * `mova` rounds half away from zero; relative constant reads outside
//!   `c0..c255` return 0; `def` constants override application constants
//!   (also for relative reads);
//! * `texkill` discards when any component is negative; `texldp` divides by
//!   w, `texldb` biases by w, `texldl` / `texldd` sample a level / gradient;
//! * `vPos` is the pixel's top-left corner (D3D9 pixel centres are on
//!   integers), `vFace` is ±1;
//! * optional fixed-function emulation: D3D9 half-pixel rasterisation offset
//!   (`half_pixel`) and the alpha test (`alpha_test`).
//!
//! Which registers the engine provides (matrices, lights, bone palettes) and
//! where the material's constants and samplers live is decided by the host
//! through [`StageBindings`]; the generated code itself has no bindings
//! except in [`translate_standalone`].

use crate::bytecode::*;
use crate::{Error, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// How one `dcl_<usage><index> v#` vertex input is fed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VertexInput {
    pub location: u32,
    /// The attribute is an unsigned-integer format (`vec4<u32>` in WGSL,
    /// converted to float like D3D9's UBYTE4).
    pub uint: bool,
}

/// Relative constant reads of `c[start .. start + count)` answered by a host
/// function `fn(i: i32) -> vec4<f32>` with `i` relative to `start`; direct
/// (non-relative) reads use it for `c[start .. start + direct_count)` only.
#[derive(Debug, Clone, PartialEq)]
pub struct RelativeRange {
    pub start: u32,
    pub count: u32,
    pub direct_count: u32,
    pub function: String,
}

/// Where one stage's resources come from.
#[derive(Debug, Clone, Default)]
pub struct StageBindings {
    /// Indexable WGSL expression of the `c0..c255` float4 array (application
    /// constants), e.g. `ps_c`.
    pub constants: String,
    /// Register → `vec4<f32>` expression replacing the array read (values the
    /// engine sets per draw / per frame). Must only use module-scope names.
    pub overrides: BTreeMap<u32, String>,
    /// Relative-addressing ranges answered by host functions (bone palettes).
    pub relative: Vec<RelativeRange>,
    /// Sampler register → (texture variable, sampler variable).
    pub samplers: BTreeMap<u32, (String, String)>,
    /// Statements at the start of the entry point (e.g. setting module-scope
    /// `var<private>`s the overrides read).
    pub prologue: String,
    /// Vertex stage only: extra `u32` varyings interpolated `flat`, as
    /// (name, WGSL expression written by the vertex stage); the pixel stage
    /// reads them as `inp.<name>` (host data per draw, e.g. an object index).
    pub flat_varyings: Vec<(String, String)>,
}

/// D3DCMPFUNC of the alpha test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpFunc {
    Never,
    Less,
    Equal,
    LessEqual,
    Greater,
    NotEqual,
    GreaterEqual,
    Always,
}

impl CmpFunc {
    /// From the D3DCMPFUNC value (1..8).
    pub fn from_d3d(v: u32) -> Option<CmpFunc> {
        Some(match v {
            1 => CmpFunc::Never,
            2 => CmpFunc::Less,
            3 => CmpFunc::Equal,
            4 => CmpFunc::LessEqual,
            5 => CmpFunc::Greater,
            6 => CmpFunc::NotEqual,
            7 => CmpFunc::GreaterEqual,
            8 => CmpFunc::Always,
            _ => return None,
        })
    }
}

/// D3DRS_ALPHATESTENABLE emulation: keep the pixel when
/// `oC0.a <func> reference`.
#[derive(Debug, Clone, PartialEq)]
pub struct AlphaTest {
    pub func: CmpFunc,
    /// `f32` expression (D3DRS_ALPHAREF / 255).
    pub reference: String,
}

/// Translation of a vertex + pixel shader pair.
pub struct PairOptions<'a> {
    pub vs: StageBindings,
    pub ps: StageBindings,
    /// Vertex attribute for each `dcl_<usage><index>` input; `None` reads the
    /// D3D9 default (0, 0, 0, 1).
    pub vertex_input: &'a dyn Fn(Usage, u32) -> Option<VertexInput>,
    /// Adds `@builtin(instance_index) instance_index: u32` to the vertex input.
    pub instance_index: bool,
    /// Pixel shader colour outputs written to render targets (`oC0..`).
    pub color_targets: u32,
    /// `vec2<f32>` expression = (1 / width, 1 / height) of the render target:
    /// shifts the output position like D3D9's pixel-centre convention.
    pub half_pixel: Option<String>,
    pub alpha_test: Option<AlphaTest>,
    /// Write the pixel shader's `oDepth` (when it has one).
    pub depth_output: bool,
    /// Host function `fn(vec4<f32>) -> vec4<f32>` applied to `oC0` before it
    /// is written (e.g. storing a gamma-space colour in an sRGB target).
    pub color_transform: Option<String>,
    /// D3D9 point sprites (D3DPT_POINTLIST with D3DRS_POINTSPRITEENABLE):
    /// `vec2<f32>` expression = (1 / width, 1 / height) of the render
    /// target. Each point is drawn as a 4-vertex triangle strip (vertex
    /// index 0..3; the vertex attributes step per instance), `oPts` pixels
    /// wide, and the pixel shader's texture coordinate 0 runs (0, 0) at the
    /// top left to (1, 1) at the bottom right.
    pub point_sprite: Option<String>,
    /// The vertex shader is fed a D3D-style projection (clip z from 0 at
    /// the near plane to w at the far plane): its clip z is turned into the
    /// host's reversed Z (`w − z`).
    pub d3d_depth: bool,
}

/// What a shader declares and uses.
#[derive(Debug, Clone, Default)]
pub struct ShaderInfo {
    /// (register, usage, index, centroid) of `dcl` inputs.
    pub inputs: Vec<(u32, Usage, u32, bool)>,
    /// (register, usage, index) of `dcl` outputs (vs_3_0).
    pub outputs: Vec<(u32, Usage, u32)>,
    pub samplers: Vec<(u32, TextureType)>,
    pub float_defs: BTreeMap<u32, [u32; 4]>,
    pub int_defs: BTreeMap<u32, [i32; 4]>,
    pub bool_defs: BTreeMap<u32, bool>,
    pub temps: BTreeSet<u32>,
    pub color_outputs: BTreeSet<u32>,
    pub writes_depth: bool,
    pub uses_vpos: bool,
    pub uses_vface: bool,
    pub uses_loop: bool,
    pub uses_predicate: bool,
    /// Float constant registers read directly / through relative addressing.
    pub const_reads: BTreeSet<u32>,
    pub relative_reads: bool,
}

impl ShaderInfo {
    pub fn of(shader: &Shader) -> ShaderInfo {
        let mut info = ShaderInfo::default();
        for ins in &shader.instructions {
            match ins.opcode {
                Opcode::Dcl => {
                    let d = ins.dst.expect("dcl has a destination");
                    match ins.decl {
                        Some(Decl::Sampler(t)) => info.samplers.push((d.reg.num, t)),
                        Some(Decl::Semantic { usage, index }) => match d.reg.kind {
                            RegType::Input => info.inputs.push((d.reg.num, usage, index, d.centroid)),
                            RegType::Output => info.outputs.push((d.reg.num, usage, index)),
                            _ => {}
                        },
                        _ => {
                            if d.reg.kind == RegType::MiscType {
                                if d.reg.num == 0 {
                                    info.uses_vpos = true;
                                } else {
                                    info.uses_vface = true;
                                }
                            }
                        }
                    }
                }
                Opcode::Def => {
                    let d = ins.dst.expect("def");
                    info.float_defs.insert(d.reg.float_const_index().unwrap_or(d.reg.num), [ins.imm[0], ins.imm[1], ins.imm[2], ins.imm[3]]);
                }
                Opcode::DefI => {
                    let d = ins.dst.expect("defi");
                    info.int_defs.insert(d.reg.num, [ins.imm[0] as i32, ins.imm[1] as i32, ins.imm[2] as i32, ins.imm[3] as i32]);
                }
                Opcode::DefB => {
                    let d = ins.dst.expect("defb");
                    info.bool_defs.insert(d.reg.num, ins.imm[0] != 0);
                }
                _ => {
                    if let Some(d) = &ins.dst {
                        match d.reg.kind {
                            RegType::Temp => {
                                info.temps.insert(d.reg.num);
                            }
                            RegType::ColorOut => {
                                info.color_outputs.insert(d.reg.num);
                            }
                            RegType::DepthOut => info.writes_depth = true,
                            RegType::Predicate => info.uses_predicate = true,
                            _ => {}
                        }
                    }
                    for (si, s) in ins.src.iter().chain(ins.predicate.iter()).enumerate() {
                        match s.reg.kind {
                            RegType::Temp => {
                                info.temps.insert(s.reg.num);
                            }
                            RegType::MiscType => {
                                if s.reg.num == 0 {
                                    info.uses_vpos = true;
                                } else {
                                    info.uses_vface = true;
                                }
                            }
                            RegType::Predicate => info.uses_predicate = true,
                            _ => {}
                        }
                        if let Some(c) = s.reg.float_const_index() {
                            if s.rel.is_some() {
                                info.relative_reads = true;
                            } else {
                                info.const_reads.insert(c);
                                // Matrix macros read consecutive registers.
                                let extra = match ins.opcode {
                                    Opcode::M4x4 | Opcode::M3x4 => 3,
                                    Opcode::M4x3 | Opcode::M3x3 => 2,
                                    Opcode::M3x2 => 1,
                                    _ => 0,
                                };
                                if si == 1 {
                                    for k in 1..=extra {
                                        info.const_reads.insert(c + k);
                                    }
                                }
                            }
                        }
                        if let Some(r) = &s.rel {
                            if r.reg.kind == RegType::Loop {
                                info.uses_loop = true;
                            }
                        }
                    }
                    if matches!(ins.opcode, Opcode::Loop) {
                        info.uses_loop = true;
                    }
                }
            }
        }
        info
    }

    /// The sampler type of `s<n>`.
    pub fn sampler_type(&self, n: u32) -> Option<TextureType> {
        self.samplers.iter().find(|s| s.0 == n).map(|s| s.1)
    }
}

/// Name of the varying for a semantic.
pub fn varying_name(usage: Usage, index: u32) -> String {
    format!("{}{}", usage.name(), index)
}

/// Interstage location of a semantic: texcoord n → n, color n → 10 + n,
/// fog → 12, others assigned 13.. in order (see `assign_locations`).
fn fixed_location(usage: Usage, index: u32) -> Option<u32> {
    match usage {
        Usage::TexCoord if index < 10 => Some(index),
        Usage::Color if index < 2 => Some(10 + index),
        Usage::Fog if index == 0 => Some(12),
        _ => None,
    }
}

const COMP: [char; 4] = ['x', 'y', 'z', 'w'];

fn fmt_f32(v: u32) -> String {
    let f = f32::from_bits(v);
    if !f.is_finite() || (f != 0.0 && f.abs() < f32::MIN_POSITIVE) {
        return format!("bitcast<f32>({v:#010x}u)");
    }
    let s = format!("{f:?}");
    if s.contains('.') || s.contains('e') {
        s
    } else {
        format!("{s}.0")
    }
}

fn swizzle_text(sw: &[u8; 4]) -> String {
    sw.iter().map(|&c| COMP[c as usize & 3]).collect()
}

/// One stage being translated.
struct StageGen<'a> {
    shader: &'a Shader,
    info: ShaderInfo,
    b: &'a StageBindings,
    /// `VC` / `PC` prefix of module constants, `vs` / `ps` of functions.
    cprefix: &'static str,
    fprefix: &'static str,
    /// ps input register → varying name.
    ps_inputs: BTreeMap<u32, String>,
    /// vs input register → (expression).
    vs_inputs: BTreeMap<u32, String>,
    body: String,
    indent: usize,
    rep_depth: usize,
    loop_depth: usize,
}

impl StageGen<'_> {
    fn line(&mut self, s: &str) {
        for _ in 0..self.indent {
            self.body.push_str("    ");
        }
        self.body.push_str(s);
        self.body.push('\n');
    }

    fn rel_index(&self, rel: &RelAddr, num: u32) -> Result<String> {
        let idx = match rel.reg.kind {
            RegType::AddrOrTexture => format!("a{}.{}", rel.reg.num, COMP[rel.component as usize & 3]),
            RegType::Loop => "aL".to_string(),
            k => return Err(Error::Unsupported(format!("relative addressing through {k:?}"))),
        };
        Ok(if num == 0 { idx } else { format!("({idx} + {num})") })
    }

    /// Value of a float constant register (no relative addressing).
    fn const_value(&self, reg: u32) -> String {
        if self.info.float_defs.contains_key(&reg) {
            return format!("{}{reg}", self.cprefix);
        }
        if let Some(e) = self.b.overrides.get(&reg) {
            return format!("({e})");
        }
        for r in &self.b.relative {
            if reg >= r.start && reg < r.start + r.direct_count {
                return format!("{}({})", r.function, reg - r.start);
            }
        }
        if reg >= 256 {
            return "vec4<f32>(0.0)".into();
        }
        format!("{}[{reg}]", self.b.constants)
    }

    /// The raw vec4 value of a source register.
    fn reg_value(&self, reg: &Register, rel: &Option<RelAddr>) -> Result<String> {
        use RegType::*;
        Ok(match reg.kind {
            Temp => format!("r{}", reg.num),
            Input => {
                if rel.is_some() {
                    return Err(Error::Unsupported("relative input addressing".into()));
                }
                match self.shader.stage {
                    Stage::Vertex => self.vs_inputs.get(&reg.num).cloned().unwrap_or_else(|| "vec4<f32>(0.0, 0.0, 0.0, 1.0)".into()),
                    Stage::Pixel => match self.ps_inputs.get(&reg.num) {
                        Some(n) => format!("inp.{n}"),
                        None => "vec4<f32>(0.0)".into(),
                    },
                }
            }
            Const | Const2 | Const3 | Const4 => {
                let c = reg.float_const_index().unwrap_or(reg.num);
                match rel {
                    Some(r) => format!("{}_crel({})", self.fprefix, self.rel_index(r, c)?),
                    None => self.const_value(c),
                }
            }
            ConstInt => match self.info.int_defs.get(&reg.num) {
                Some(_) => format!("vec4<f32>({}I{})", self.cprefix, reg.num),
                None => return Err(Error::Unsupported(format!("integer constant i{} not defined in the shader", reg.num))),
            },
            ConstBool => return Err(Error::Unsupported("boolean register as a float source".into())),
            Loop => "vec4<f32>(f32(aL))".into(),
            MiscType => {
                if reg.num == 0 {
                    // D3D9 pixel centres are on integer coordinates.
                    "vec4<f32>(inp.position.xy - vec2<f32>(0.5), 0.0, 0.0)".into()
                } else {
                    "vec4<f32>(select(-1.0, 1.0, front_facing))".into()
                }
            }
            AddrOrTexture if self.shader.stage == Stage::Vertex => format!("vec4<f32>(a{})", reg.num),
            k => return Err(Error::Unsupported(format!("source register type {k:?}"))),
        })
    }

    /// A source operand: register, swizzle, modifier → vec4 expression.
    fn src(&self, s: &Src) -> Result<String> {
        self.src_offset(s, 0)
    }

    /// Source with the register number advanced by `k` (matrix macros).
    fn src_offset(&self, s: &Src, k: u32) -> Result<String> {
        let mut reg = s.reg;
        reg.num += k;
        let mut v = self.reg_value(&reg, &s.rel)?;
        if !s.is_identity_swizzle() {
            v = format!("{v}.{}", swizzle_text(&s.swizzle));
        }
        use SrcMod::*;
        Ok(match s.modifier {
            None => v,
            Neg => format!("(-{v})"),
            Abs => format!("abs({v})"),
            AbsNeg => format!("(-abs({v}))"),
            Bias => format!("({v} - vec4<f32>(0.5))"),
            BiasNeg => format!("(-({v} - vec4<f32>(0.5)))"),
            Sign => format!("({v} * 2.0 - vec4<f32>(1.0))"),
            SignNeg => format!("(-({v} * 2.0 - vec4<f32>(1.0)))"),
            Comp => format!("(vec4<f32>(1.0) - {v})"),
            X2 => format!("({v} * 2.0)"),
            X2Neg => format!("(-({v} * 2.0))"),
            Dz => format!("({v} / {v}.z)"),
            Dw => format!("({v} / {v}.w)"),
            Not | Unknown(_) => return Err(Error::Unsupported(format!("source modifier {:?}", s.modifier))),
        })
    }

    /// First component of a source (replicate-swizzle scalar operands).
    fn scalar(&self, s: &Src) -> Result<String> {
        Ok(format!("{}.x", self.src(s)?))
    }

    /// Assigns a vec4 expression to the destination under its write mask.
    fn assign(&mut self, d: &Dst, expr: String) -> Result<()> {
        let e = if d.saturate { format!("saturate({expr})") } else { expr };
        let target = match d.reg.kind {
            RegType::Temp => format!("r{}", d.reg.num),
            RegType::Output => {
                if d.rel.is_some() {
                    return Err(Error::Unsupported("relative output addressing".into()));
                }
                format!("o{}", d.reg.num)
            }
            RegType::ColorOut => format!("oC{}", d.reg.num),
            RegType::DepthOut => {
                self.line(&format!("oDepth = ({e}).x;"));
                return Ok(());
            }
            RegType::AddrOrTexture if self.shader.stage == Stage::Vertex => {
                return Err(Error::Unsupported("address register written by a non-mova instruction".into()))
            }
            k => return Err(Error::Unsupported(format!("destination register type {k:?}"))),
        };
        if d.mask == 0xF {
            self.line(&format!("{target} = {e};"));
        } else {
            let mut s = format!("{{ let t = {e};");
            for (i, c) in COMP.iter().enumerate() {
                if d.mask & (1 << i) != 0 {
                    let _ = write!(s, " {target}.{c} = t.{c};");
                }
            }
            s.push_str(" }");
            self.line(&s);
        }
        Ok(())
    }

    fn cmp_op(c: Comparison) -> &'static str {
        match c {
            Comparison::Gt => ">",
            Comparison::Eq => "==",
            Comparison::Ge => ">=",
            Comparison::Lt => "<",
            Comparison::Ne => "!=",
            Comparison::Le => "<=",
        }
    }

    fn texture(&self, n: u32) -> Result<(String, String, TextureType)> {
        let ty = self.info.sampler_type(n).unwrap_or(TextureType::Tex2d);
        let (t, s) = self.b.samplers.get(&n).cloned().ok_or_else(|| Error::Unsupported(format!("sampler s{n} has no binding")))?;
        Ok((t, s, ty))
    }

    fn coord(ty: TextureType, v: &str) -> String {
        match ty {
            TextureType::Cube | TextureType::Volume => format!("{v}.xyz"),
            _ => format!("{v}.xy"),
        }
    }

    fn instruction(&mut self, ins: &Instruction) -> Result<()> {
        use Opcode::*;
        if ins.predicate.is_some() {
            return Err(Error::Unsupported("predicated instruction".into()));
        }
        let src = |i: usize| -> &Src { &ins.src[i] };
        match ins.opcode {
            Nop | Dcl | Def | DefI | DefB => {}
            Mov => {
                let e = self.src(src(0))?;
                self.assign(ins.dst.as_ref().unwrap(), e)?;
            }
            Add | Sub | Mul | Min | Max | Slt | Sge => {
                let a = self.src(src(0))?;
                let b = self.src(src(1))?;
                let e = match ins.opcode {
                    Add => format!("({a} + {b})"),
                    Sub => format!("({a} - {b})"),
                    Mul => format!("({a} * {b})"),
                    Min => format!("min({a}, {b})"),
                    Max => format!("max({a}, {b})"),
                    Slt => format!("select(vec4<f32>(0.0), vec4<f32>(1.0), {a} < {b})"),
                    _ => format!("select(vec4<f32>(0.0), vec4<f32>(1.0), {a} >= {b})"),
                };
                self.assign(ins.dst.as_ref().unwrap(), e)?;
            }
            Mad => {
                let (a, b, c) = (self.src(src(0))?, self.src(src(1))?, self.src(src(2))?);
                self.assign(ins.dst.as_ref().unwrap(), format!("({a} * {b} + {c})"))?;
            }
            Lrp => {
                let (a, b, c) = (self.src(src(0))?, self.src(src(1))?, self.src(src(2))?);
                self.assign(ins.dst.as_ref().unwrap(), format!("({a} * ({b} - {c}) + {c})"))?;
            }
            Cmp => {
                let (a, b, c) = (self.src(src(0))?, self.src(src(1))?, self.src(src(2))?);
                self.assign(ins.dst.as_ref().unwrap(), format!("select({c}, {b}, {a} >= vec4<f32>(0.0))"))?;
            }
            Cnd => {
                let (a, b, c) = (self.src(src(0))?, self.src(src(1))?, self.src(src(2))?);
                self.assign(ins.dst.as_ref().unwrap(), format!("select({c}, {b}, {a} > vec4<f32>(0.5))"))?;
            }
            Dp2Add => {
                let (a, b, c) = (self.src(src(0))?, self.src(src(1))?, self.scalar(src(2))?);
                self.assign(ins.dst.as_ref().unwrap(), format!("vec4<f32>(dot(({a}).xy, ({b}).xy) + {c})"))?;
            }
            Dp3 => {
                let (a, b) = (self.src(src(0))?, self.src(src(1))?);
                self.assign(ins.dst.as_ref().unwrap(), format!("vec4<f32>(dot(({a}).xyz, ({b}).xyz))"))?;
            }
            Dp4 => {
                let (a, b) = (self.src(src(0))?, self.src(src(1))?);
                self.assign(ins.dst.as_ref().unwrap(), format!("vec4<f32>(dot({a}, {b}))"))?;
            }
            Rcp => {
                let a = self.scalar(src(0))?;
                self.assign(ins.dst.as_ref().unwrap(), format!("vec4<f32>(d3d_rcp({a}))"))?;
            }
            Rsq => {
                let a = self.scalar(src(0))?;
                self.assign(ins.dst.as_ref().unwrap(), format!("vec4<f32>(d3d_rsq({a}))"))?;
            }
            Exp | ExpP => {
                let a = self.scalar(src(0))?;
                self.assign(ins.dst.as_ref().unwrap(), format!("vec4<f32>(exp2({a}))"))?;
            }
            Log | LogP => {
                let a = self.scalar(src(0))?;
                self.assign(ins.dst.as_ref().unwrap(), format!("vec4<f32>(d3d_log({a}))"))?;
            }
            Pow => {
                let (a, b) = (self.scalar(src(0))?, self.scalar(src(1))?);
                self.assign(ins.dst.as_ref().unwrap(), format!("vec4<f32>(d3d_pow({a}, {b}))"))?;
            }
            Frc => {
                let a = self.src(src(0))?;
                self.assign(ins.dst.as_ref().unwrap(), format!("fract({a})"))?;
            }
            Abs => {
                let a = self.src(src(0))?;
                self.assign(ins.dst.as_ref().unwrap(), format!("abs({a})"))?;
            }
            Sgn => {
                let a = self.src(src(0))?;
                self.assign(ins.dst.as_ref().unwrap(), format!("sign({a})"))?;
            }
            Nrm => {
                let a = self.src(src(0))?;
                self.assign(ins.dst.as_ref().unwrap(), format!("d3d_nrm({a})"))?;
            }
            SinCos => {
                let a = self.scalar(src(0))?;
                self.assign(ins.dst.as_ref().unwrap(), format!("vec4<f32>(cos({a}), sin({a}), 0.0, 0.0)"))?;
            }
            Crs => {
                let (a, b) = (self.src(src(0))?, self.src(src(1))?);
                self.assign(ins.dst.as_ref().unwrap(), format!("vec4<f32>(cross(({a}).xyz, ({b}).xyz), 0.0)"))?;
            }
            Lit => {
                let a = self.src(src(0))?;
                self.assign(ins.dst.as_ref().unwrap(), format!("d3d_lit({a})"))?;
            }
            Dst => {
                let (a, b) = (self.src(src(0))?, self.src(src(1))?);
                self.assign(ins.dst.as_ref().unwrap(), format!("vec4<f32>(1.0, ({a}).y * ({b}).y, ({a}).z, ({b}).w)"))?;
            }
            M4x4 | M4x3 | M3x4 | M3x3 | M3x2 => {
                let (dot, rows) = match ins.opcode {
                    M4x4 => (4, 4),
                    M4x3 => (4, 3),
                    M3x4 => (3, 4),
                    M3x3 => (3, 3),
                    _ => (3, 2),
                };
                let a = self.src(src(0))?;
                let mut parts = Vec::new();
                for k in 0..4 {
                    if k < rows {
                        let b = self.src_offset(src(1), k)?;
                        parts.push(if dot == 4 { format!("dot({a}, {b})") } else { format!("dot(({a}).xyz, ({b}).xyz)") });
                    } else {
                        parts.push("0.0".into());
                    }
                }
                self.assign(ins.dst.as_ref().unwrap(), format!("vec4<f32>({})", parts.join(", ")))?;
            }
            Dsx | Dsy => {
                let a = self.src(src(0))?;
                let f = if ins.opcode == Dsx { "dpdx" } else { "dpdy" };
                self.assign(ins.dst.as_ref().unwrap(), format!("{f}({a})"))?;
            }
            Mova => {
                let d = ins.dst.unwrap();
                let a = self.src(src(0))?;
                let mut s = format!("{{ let t = {a}; let i = vec4<i32>(floor(abs(t) + vec4<f32>(0.5)) * sign(t));");
                for (i, c) in COMP.iter().enumerate() {
                    if d.mask & (1 << i) != 0 {
                        let _ = write!(s, " a{}.{c} = i.{c};", d.reg.num);
                    }
                }
                s.push_str(" }");
                self.line(&s);
            }
            TexKill => {
                let d = ins.dst.unwrap();
                let v = self.reg_value(&d.reg, &None)?;
                self.line(&format!("if (any({v} < vec4<f32>(0.0))) {{ discard; }}"));
            }
            Tex | TexLdl | TexLdd => {
                let s = src(1);
                let (t, smp, ty) = self.texture(s.reg.num)?;
                let c = self.src(src(0))?;
                let mut e = match ins.opcode {
                    TexLdl => format!("textureSampleLevel({t}, {smp}, {}, ({c}).w)", Self::coord(ty, &format!("({c})"))),
                    TexLdd => {
                        let (dx, dy) = (self.src(src(2))?, self.src(src(3))?);
                        format!(
                            "textureSampleGrad({t}, {smp}, {}, {}, {})",
                            Self::coord(ty, &format!("({c})")),
                            Self::coord(ty, &format!("({dx})")),
                            Self::coord(ty, &format!("({dy})"))
                        )
                    }
                    _ => match ins.tex_variant() {
                        1 => {
                            let p = format!("(({c}) / ({c}).w)");
                            format!("textureSample({t}, {smp}, {})", Self::coord(ty, &p))
                        }
                        2 => format!("textureSampleBias({t}, {smp}, {}, ({c}).w)", Self::coord(ty, &format!("({c})"))),
                        _ => format!("textureSample({t}, {smp}, {})", Self::coord(ty, &format!("({c})"))),
                    },
                };
                if self.shader.stage == Stage::Vertex && ins.opcode != TexLdl {
                    return Err(Error::Unsupported("texld in a vertex shader".into()));
                }
                if !s.is_identity_swizzle() {
                    e = format!("{e}.{}", swizzle_text(&s.swizzle));
                }
                self.assign(ins.dst.as_ref().unwrap(), e)?;
            }
            If => {
                let s = src(0);
                let cond = match s.reg.kind {
                    RegType::ConstBool => match self.info.bool_defs.get(&s.reg.num) {
                        Some(v) => v.to_string(),
                        None => return Err(Error::Unsupported("if on an application boolean".into())),
                    },
                    k => return Err(Error::Unsupported(format!("if on {k:?}"))),
                };
                self.line(&format!("if ({cond}) {{"));
                self.indent += 1;
            }
            Ifc => {
                let c = ins.comparison().ok_or_else(|| Error::Unsupported("ifc comparison".into()))?;
                let (a, b) = (self.scalar(src(0))?, self.scalar(src(1))?);
                self.line(&format!("if ({a} {} {b}) {{", Self::cmp_op(c)));
                self.indent += 1;
            }
            Else => {
                self.indent = self.indent.saturating_sub(1);
                self.line("} else {");
                self.indent += 1;
            }
            EndIf | EndRep => {
                self.indent = self.indent.saturating_sub(1);
                self.line("}");
                if ins.opcode == EndRep {
                    self.rep_depth -= 1;
                }
            }
            Rep => {
                let s = src(0);
                let n = match (s.reg.kind, self.info.int_defs.get(&s.reg.num)) {
                    (RegType::ConstInt, Some(v)) => v[0].clamp(0, 255),
                    _ => return Err(Error::Unsupported("rep on an application integer".into())),
                };
                let v = format!("rep{}", self.rep_depth);
                self.rep_depth += 1;
                self.line(&format!("for (var {v}: i32 = 0; {v} < {n}; {v} += 1) {{"));
                self.indent += 1;
            }
            Loop => {
                let s = src(1);
                let v = match (s.reg.kind, self.info.int_defs.get(&s.reg.num)) {
                    (RegType::ConstInt, Some(v)) => *v,
                    _ => return Err(Error::Unsupported("loop on an application integer".into())),
                };
                let k = format!("loop{}", self.loop_depth);
                self.loop_depth += 1;
                self.line(&format!("aL = {};", v[1]));
                self.line(&format!("for (var {k}: i32 = 0; {k} < {}; {k} += 1) {{", v[0].clamp(0, 255)));
                self.indent += 1;
                // The step is applied at `endloop`; remember it in a comment-free way.
                self.line(&format!("let aL_step{} = {};", self.loop_depth - 1, v[2]));
            }
            EndLoop => {
                self.loop_depth -= 1;
                let s = format!("aL += aL_step{};", self.loop_depth);
                self.line(&s);
                self.indent = self.indent.saturating_sub(1);
                self.line("}");
            }
            Break => self.line("break;"),
            BreakC => {
                let c = ins.comparison().ok_or_else(|| Error::Unsupported("breakc comparison".into()))?;
                let (a, b) = (self.scalar(src(0))?, self.scalar(src(1))?);
                self.line(&format!("if ({a} {} {b}) {{ break; }}", Self::cmp_op(c)));
            }
            op => return Err(Error::Unsupported(format!("opcode {op:?}"))),
        }
        Ok(())
    }

    fn generate(&mut self) -> Result<()> {
        let instructions = self.shader.instructions.clone();
        for ins in &instructions {
            self.instruction(ins)?;
        }
        if self.indent != 1 {
            return Err(Error::Unsupported("unbalanced control flow".into()));
        }
        Ok(())
    }

    /// Module-level constants (`def`, `defi`) and the relative accessor.
    fn module_items(&self, out: &mut String) {
        for (r, v) in &self.info.float_defs {
            let _ = writeln!(out, "const {}{r}: vec4<f32> = vec4<f32>({}, {}, {}, {});", self.cprefix, fmt_f32(v[0]), fmt_f32(v[1]), fmt_f32(v[2]), fmt_f32(v[3]));
        }
        for (r, v) in &self.info.int_defs {
            let _ = writeln!(out, "const {}I{r}: vec4<i32> = vec4<i32>({}, {}, {}, {});", self.cprefix, v[0], v[1], v[2], v[3]);
        }
        if self.info.relative_reads {
            let _ = writeln!(out, "fn {}_crel(i: i32) -> vec4<f32> {{", self.fprefix);
            for r in self.info.float_defs.keys() {
                let _ = writeln!(out, "    if (i == {r}) {{ return {}{r}; }}", self.cprefix);
            }
            // Host ranges first: a widened range (bone palettes) wins over
            // the per-register overrides it overlaps.
            for r in &self.b.relative {
                let _ = writeln!(out, "    if (i >= {} && i < {}) {{ return {}(i - {}); }}", r.start, r.start + r.count, r.function, r.start);
            }
            for (r, e) in &self.b.overrides {
                let _ = writeln!(out, "    if (i == {r}) {{ return {e}; }}");
            }
            let _ = writeln!(out, "    if (i < 0 || i >= 256) {{ return vec4<f32>(0.0); }}");
            let _ = writeln!(out, "    return {}[i];", self.b.constants);
            let _ = writeln!(out, "}}");
        }
    }

    fn locals(&self) -> String {
        let mut s = String::new();
        for t in &self.info.temps {
            let _ = writeln!(s, "    var r{t}: vec4<f32> = vec4<f32>(0.0);");
        }
        if self.shader.stage == Stage::Vertex && self.shader.instructions.iter().any(|i| i.opcode == Opcode::Mova) {
            s.push_str("    var a0: vec4<i32> = vec4<i32>(0);\n");
        }
        if self.info.uses_loop {
            s.push_str("    var aL: i32 = 0;\n");
        }
        s
    }
}

const HELPERS: &str = "\
const D3D_FLT_MAX: f32 = 3.4028234663852886e38;
fn d3d_rcp(x: f32) -> f32 {
    if (x == 0.0) { return D3D_FLT_MAX; }
    return 1.0 / x;
}
fn d3d_rsq(x: f32) -> f32 {
    let a = abs(x);
    if (a == 0.0) { return D3D_FLT_MAX; }
    return inverseSqrt(a);
}
fn d3d_log(x: f32) -> f32 {
    let a = abs(x);
    if (a == 0.0) { return -D3D_FLT_MAX; }
    return log2(a);
}
fn d3d_pow(x: f32, y: f32) -> f32 {
    let a = abs(x);
    if (a == 0.0) {
        if (y == 0.0) { return 1.0; }
        if (y < 0.0) { return D3D_FLT_MAX; }
        return 0.0;
    }
    return exp2(y * log2(a));
}
fn d3d_nrm(v: vec4<f32>) -> vec4<f32> {
    return v * d3d_rsq(dot(v.xyz, v.xyz));
}
fn d3d_lit(s: vec4<f32>) -> vec4<f32> {
    var r = vec4<f32>(1.0, 0.0, 0.0, 1.0);
    if (s.x > 0.0) {
        r.y = s.x;
        if (s.y > 0.0) { r.z = d3d_pow(s.y, clamp(s.w, -128.0, 128.0)); }
    }
    return r;
}
";

/// A varying of the module's interface.
#[derive(Debug, Clone)]
struct Varying {
    name: String,
    location: u32,
    centroid: bool,
}

fn assign_locations(semantics: &BTreeSet<(Usage, u32)>) -> Result<Vec<(Usage, u32, u32)>> {
    let mut out = Vec::new();
    let mut next = 13;
    for &(u, i) in semantics {
        let loc = match fixed_location(u, i) {
            Some(l) => l,
            None => {
                let l = next;
                next += 1;
                l
            }
        };
        if loc > 15 {
            return Err(Error::Unsupported("more than 16 varyings".into()));
        }
        out.push((u, i, loc));
    }
    Ok(out)
}

/// Translates a vertex shader and/or a pixel shader into one WGSL module
/// (without binding declarations: `prelude` must declare what the bindings
/// name). Returns the module source.
pub fn translate(vs: Option<&Shader>, ps: Option<&Shader>, prelude: &str, opts: &PairOptions) -> Result<String> {
    for (s, st) in [(vs, Stage::Vertex), (ps, Stage::Pixel)] {
        if let Some(s) = s {
            if s.stage != st || s.major != 3 {
                return Err(Error::Unsupported(format!("{} (only vs_3_0 / ps_3_0)", s.profile())));
            }
        }
    }
    let vs_info = vs.map(ShaderInfo::of);
    let ps_info = ps.map(ShaderInfo::of);
    // Interface: the union of vertex outputs (but position / psize) and pixel inputs.
    let mut sems: BTreeSet<(Usage, u32)> = BTreeSet::new();
    let mut centroid: BTreeSet<(Usage, u32)> = BTreeSet::new();
    if let Some(i) = &vs_info {
        for &(_, u, n) in &i.outputs {
            if !matches!((u, n), (Usage::Position, 0) | (Usage::PSize, _)) {
                sems.insert((u, n));
            }
        }
    }
    if let Some(i) = &ps_info {
        for &(_, u, n, c) in &i.inputs {
            sems.insert((u, n));
            if c {
                centroid.insert((u, n));
            }
        }
    }
    let varyings: Vec<Varying> = assign_locations(&sems)?
        .into_iter()
        .map(|(u, i, location)| Varying { name: varying_name(u, i), location, centroid: centroid.contains(&(u, i)) })
        .collect();

    let mut out = String::new();
    out.push_str("// Generated at runtime from Direct3D 9 shader bytecode (mgrr-d3d9); not stored.\n");
    out.push_str(prelude);
    out.push('\n');
    out.push_str(HELPERS);

    // Interface structs.
    out.push_str("struct Varyings {\n    @builtin(position) position: vec4<f32>,\n");
    for v in &varyings {
        let interp = if v.centroid { " @interpolate(perspective, centroid)" } else { "" };
        let _ = writeln!(out, "    @location({}){interp} {}: vec4<f32>,", v.location, v.name);
    }
    let first = varyings.iter().map(|v| v.location + 1).max().unwrap_or(0);
    for (next, (name, _)) in (first..).zip(&opts.vs.flat_varyings) {
        if next >= 16 {
            return Err(Error::Unsupported("no varying location left for a flat host varying".into()));
        }
        let _ = writeln!(out, "    @location({next}) @interpolate(flat) {name}: u32,");
    }
    out.push_str("};\n");

    // ---------------------------------------------------------- vertex
    if let (Some(vs), Some(info)) = (vs, vs_info.clone()) {
        let mut inputs = BTreeMap::new();
        let mut fields = String::new();
        for &(reg, usage, index, _) in &info.inputs {
            match (opts.vertex_input)(usage, index) {
                Some(vi) => {
                    let ty = if vi.uint { "vec4<u32>" } else { "vec4<f32>" };
                    let _ = writeln!(fields, "    @location({}) v{reg}: {ty},", vi.location);
                    inputs.insert(reg, if vi.uint { format!("vec4<f32>(inp.v{reg})") } else { format!("inp.v{reg}") });
                }
                None => {
                    inputs.insert(reg, "vec4<f32>(0.0, 0.0, 0.0, 1.0)".to_string());
                }
            }
        }
        if opts.instance_index {
            fields.push_str("    @builtin(instance_index) instance_index: u32,\n");
        }
        if opts.point_sprite.is_some() {
            fields.push_str("    @builtin(vertex_index) pt_corner: u32,\n");
        }
        if fields.is_empty() {
            fields.push_str("    @builtin(vertex_index) vertex_index: u32,\n");
        }
        let _ = write!(out, "struct VsInput {{\n{fields}}};\n");
        let mut g = StageGen {
            shader: vs,
            info,
            b: &opts.vs,
            cprefix: "VC",
            fprefix: "vs",
            ps_inputs: BTreeMap::new(),
            vs_inputs: inputs,
            body: String::new(),
            indent: 1,
            rep_depth: 0,
            loop_depth: 0,
        };
        g.generate()?;
        g.module_items(&mut out);
        out.push_str("@vertex\nfn vertex(inp: VsInput) -> Varyings {\n");
        out.push_str(&opts.vs.prologue);
        out.push_str(&g.locals());
        let mut pos_reg = None;
        for &(reg, u, n) in &g.info.outputs {
            let _ = writeln!(out, "    var o{reg}: vec4<f32> = vec4<f32>(0.0);");
            if (u, n) == (Usage::Position, 0) {
                pos_reg = Some(reg);
            }
        }
        out.push_str(&g.body);
        out.push_str("    var out: Varyings;\n");
        match pos_reg {
            Some(r) => {
                let _ = writeln!(out, "    out.position = o{r};");
            }
            None => out.push_str("    out.position = vec4<f32>(0.0, 0.0, 0.0, 1.0);\n"),
        }
        if opts.d3d_depth {
            out.push_str("    out.position.z = out.position.w - out.position.z;\n");
        }
        if let Some(hp) = &opts.half_pixel {
            // D3D9 samples pixels at integer coordinates: move the geometry by
            // half a pixel right and down.
            let _ = writeln!(out, "    out.position = vec4<f32>(out.position.xy + vec2<f32>(1.0, -1.0) * ({hp}) * out.position.w, out.position.zw);");
        }
        for v in &varyings {
            let src = g
                .info
                .outputs
                .iter()
                .find(|&&(_, u, n)| varying_name(u, n) == v.name)
                .map(|&(r, _, _)| format!("o{r}"))
                .unwrap_or_else(|| "vec4<f32>(0.0)".into());
            let _ = writeln!(out, "    out.{} = {src};", v.name);
        }
        for (name, expr) in &opts.vs.flat_varyings {
            let _ = writeln!(out, "    out.{name} = {expr};");
        }
        if let Some(px) = &opts.point_sprite {
            let size = g
                .info
                .outputs
                .iter()
                .find(|&&(_, u, _)| u == Usage::PSize)
                .map(|&(r, _, _)| format!("max(o{r}.x, 1.0)"))
                .unwrap_or_else(|| "1.0".into());
            out.push_str("    let pt_uv = vec2<f32>(f32(inp.pt_corner & 1u), f32(inp.pt_corner >> 1u));\n");
            let _ = writeln!(
                out,
                "    out.position = vec4<f32>(out.position.xy + (pt_uv * 2.0 - 1.0) * vec2<f32>(1.0, -1.0) * {size} * ({px}) * out.position.w, out.position.zw);"
            );
            if varyings.iter().any(|v| v.name == varying_name(Usage::TexCoord, 0)) {
                let _ = writeln!(out, "    out.{} = vec4<f32>(pt_uv, 0.0, 1.0);", varying_name(Usage::TexCoord, 0));
            }
        }
        out.push_str("    return out;\n}\n");
    }

    // ----------------------------------------------------------- pixel
    if let (Some(ps), Some(info)) = (ps, ps_info.clone()) {
        let mut ps_inputs = BTreeMap::new();
        for &(reg, u, n, _) in &info.inputs {
            ps_inputs.insert(reg, varying_name(u, n));
        }
        let depth = opts.depth_output && info.writes_depth;
        out.push_str("struct PsOutput {\n");
        for i in 0..opts.color_targets {
            let _ = writeln!(out, "    @location({i}) color{i}: vec4<f32>,");
        }
        if depth {
            out.push_str("    @builtin(frag_depth) depth: f32,\n");
        }
        if opts.color_targets == 0 && !depth {
            return Err(Error::Unsupported("pixel shader without outputs".into()));
        }
        out.push_str("};\n");
        let mut g = StageGen {
            shader: ps,
            info,
            b: &opts.ps,
            cprefix: "PC",
            fprefix: "ps",
            ps_inputs,
            vs_inputs: BTreeMap::new(),
            body: String::new(),
            indent: 1,
            rep_depth: 0,
            loop_depth: 0,
        };
        g.generate()?;
        g.module_items(&mut out);
        out.push_str("@fragment\nfn fragment(inp: Varyings, @builtin(front_facing) front_facing: bool) -> PsOutput {\n");
        out.push_str(&opts.ps.prologue);
        out.push_str(&g.locals());
        for i in 0..opts.color_targets.max(g.info.color_outputs.iter().next_back().map_or(0, |m| m + 1)) {
            let _ = writeln!(out, "    var oC{i}: vec4<f32> = vec4<f32>(0.0);");
        }
        if g.info.writes_depth {
            out.push_str("    var oDepth: f32 = inp.position.z;\n");
        }
        out.push_str(&g.body);
        if let Some(at) = &opts.alpha_test {
            let cond = match at.func {
                CmpFunc::Never => "false".to_string(),
                CmpFunc::Always => "true".to_string(),
                f => {
                    let op = match f {
                        CmpFunc::Less => "<",
                        CmpFunc::Equal => "==",
                        CmpFunc::LessEqual => "<=",
                        CmpFunc::Greater => ">",
                        CmpFunc::NotEqual => "!=",
                        _ => ">=",
                    };
                    format!("oC0.a {op} ({})", at.reference)
                }
            };
            let _ = writeln!(out, "    if (!({cond})) {{ discard; }}");
        }
        out.push_str("    var out: PsOutput;\n");
        for i in 0..opts.color_targets {
            match (&opts.color_transform, i) {
                (Some(f), 0) => {
                    let _ = writeln!(out, "    out.color0 = {f}(oC0);");
                }
                _ => {
                    let _ = writeln!(out, "    out.color{i} = oC{i};");
                }
            }
        }
        if depth {
            out.push_str("    out.depth = oDepth;\n");
        }
        out.push_str("    return out;\n}\n");
    }
    Ok(out)
}

/// Stand-alone module for one shader with default bindings (group 0: `vs_c`
/// / `ps_c` arrays at 0 / 1, samplers `s<n>` texture at `2 + 2n`, sampler at
/// `3 + 2n`; vertex-shader samplers at `40 + 2n` / `41 + 2n`; vertex inputs
/// at location = register). For validation and the `mgrr-tool shader`
/// command.
pub fn translate_standalone(shader: &Shader) -> Result<String> {
    let info = ShaderInfo::of(shader);
    let mut prelude = String::new();
    let (arr, binding, base) = match shader.stage {
        Stage::Vertex => ("vs_c", 0, 40),
        Stage::Pixel => ("ps_c", 1, 2),
    };
    let _ = writeln!(prelude, "@group(0) @binding({binding}) var<uniform> {arr}: array<vec4<f32>, 256>;");
    let mut b = StageBindings { constants: arr.into(), ..Default::default() };
    for &(n, ty) in &info.samplers {
        let tty = match ty {
            TextureType::Cube => "texture_cube<f32>",
            TextureType::Volume => "texture_3d<f32>",
            _ => "texture_2d<f32>",
        };
        let _ = writeln!(prelude, "@group(0) @binding({}) var s{n}_t: {tty};", base + 2 * n);
        let _ = writeln!(prelude, "@group(0) @binding({}) var s{n}_s: sampler;", base + 2 * n + 1);
        b.samplers.insert(n, (format!("s{n}_t"), format!("s{n}_s")));
    }
    let regs: BTreeMap<(Usage, u32), u32> = info.inputs.iter().map(|&(r, u, i, _)| ((u, i), r)).collect();
    let input = move |u: Usage, i: u32| regs.get(&(u, i)).map(|&r| VertexInput { location: r, uint: false });
    let opts = PairOptions {
        vs: b.clone(),
        ps: b,
        vertex_input: &input,
        instance_index: false,
        color_targets: if info.color_outputs.is_empty() { 1 } else { info.color_outputs.iter().next_back().unwrap() + 1 },
        half_pixel: None,
        alpha_test: None,
        depth_output: true,
        color_transform: None,
        point_sprite: None,
        d3d_depth: false,
    };
    match shader.stage {
        Stage::Vertex => translate(Some(shader), None, &prelude, &opts),
        Stage::Pixel => translate(None, Some(shader), &prelude, &opts),
    }
}
