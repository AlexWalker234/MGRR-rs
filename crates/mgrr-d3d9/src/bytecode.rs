//! Direct3D 9 shader bytecode (the token stream `D3DXCompileShader` emits).
//!
//! ```text
//! version token   0xFFFE_MMmm (vertex) / 0xFFFF_MMmm (pixel)
//! comment         opcode 0xFFFE, bits 16..30 = length in DWORDs ("CTAB", creator, ...)
//! instruction     bits 0..15 opcode, 16..23 controls (comparison / texld variant),
//!                 24..27 length in tokens (SM2+), 28 predicated
//!   dst token     bits 0..10 number, 11..12 + 28..30 register type, 13 relative,
//!                 16..19 write mask, 20..23 result modifier, 24..27 shift
//!   [pred token]  source token of p0 (predicated instructions, after dst)
//!   src tokens    bits 0..10 number, type as above, 13 relative, 16..23 swizzle,
//!                 24..27 source modifier; relative addressing is followed by one
//!                 token naming the address register (a0 / aL) and its component
//! end token       0x0000FFFF
//! ```
//!
//! Format reference: the public D3D9 DDK / `d3d9types.h` token definitions.

use crate::{Error, Result};

/// Shader stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stage {
    Vertex,
    Pixel,
}

/// D3DSHADER_PARAM_REGISTER_TYPE.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RegType {
    Temp,
    Input,
    Const,
    /// `a0` in vertex shaders, `t#` in ps_1_x / ps_2_0.
    AddrOrTexture,
    /// `oPos` (0), `oFog` (1), `oPts` (2) — vs_2_x.
    RastOut,
    /// `oD#` — vs_2_x.
    AttrOut,
    /// `oT#` (vs_2_x) / `o#` (vs_3_0).
    Output,
    ConstInt,
    ColorOut,
    DepthOut,
    Sampler,
    Const2,
    Const3,
    Const4,
    ConstBool,
    /// `aL`.
    Loop,
    TempFloat16,
    /// `vPos` (0) / `vFace` (1).
    MiscType,
    Label,
    Predicate,
    Unknown(u8),
}

impl RegType {
    fn from_bits(v: u32) -> Self {
        use RegType::*;
        match v {
            0 => Temp,
            1 => Input,
            2 => Const,
            3 => AddrOrTexture,
            4 => RastOut,
            5 => AttrOut,
            6 => Output,
            7 => ConstInt,
            8 => ColorOut,
            9 => DepthOut,
            10 => Sampler,
            11 => Const2,
            12 => Const3,
            13 => Const4,
            14 => ConstBool,
            15 => Loop,
            16 => TempFloat16,
            17 => MiscType,
            18 => Label,
            19 => Predicate,
            x => Unknown(x as u8),
        }
    }
}

/// A register reference (type + number).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Register {
    pub kind: RegType,
    pub num: u32,
}

impl Register {
    /// Constant register number in the unified float bank (`c`, `c2048..`).
    pub fn float_const_index(&self) -> Option<u32> {
        match self.kind {
            RegType::Const => Some(self.num),
            RegType::Const2 => Some(self.num + 2048),
            RegType::Const3 => Some(self.num + 4096),
            RegType::Const4 => Some(self.num + 6144),
            _ => None,
        }
    }
}

/// Source modifier (D3DSPSM_*).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SrcMod {
    None,
    Neg,
    Bias,
    BiasNeg,
    Sign,
    SignNeg,
    Comp,
    X2,
    X2Neg,
    Dz,
    Dw,
    Abs,
    AbsNeg,
    Not,
    Unknown(u8),
}

impl SrcMod {
    fn from_bits(v: u32) -> Self {
        use SrcMod::*;
        match v {
            0 => None,
            1 => Neg,
            2 => Bias,
            3 => BiasNeg,
            4 => Sign,
            5 => SignNeg,
            6 => Comp,
            7 => X2,
            8 => X2Neg,
            9 => Dz,
            10 => Dw,
            11 => Abs,
            12 => AbsNeg,
            13 => Not,
            x => Unknown(x as u8),
        }
    }
}

/// Relative addressing: `[a0.x + n]` / `[aL + n]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RelAddr {
    pub reg: Register,
    /// Component of the address register (0..3).
    pub component: u8,
}

/// Source parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Src {
    pub reg: Register,
    /// Component selected for each of x, y, z, w (0..3).
    pub swizzle: [u8; 4],
    pub modifier: SrcMod,
    pub rel: Option<RelAddr>,
}

impl Src {
    pub fn is_identity_swizzle(&self) -> bool {
        self.swizzle == [0, 1, 2, 3]
    }
}

/// Destination parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Dst {
    pub reg: Register,
    /// Bit i = component i written.
    pub mask: u8,
    pub saturate: bool,
    pub partial_precision: bool,
    pub centroid: bool,
    /// ps_1_x result shift (signed 4 bits); 0 in SM2+.
    pub shift: i8,
    pub rel: Option<RelAddr>,
}

/// Comparison of `ifc` / `breakc` / `setp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Comparison {
    Gt,
    Eq,
    Ge,
    Lt,
    Ne,
    Le,
}

impl Comparison {
    fn from_bits(v: u32) -> Option<Self> {
        Some(match v {
            1 => Comparison::Gt,
            2 => Comparison::Eq,
            3 => Comparison::Ge,
            4 => Comparison::Lt,
            5 => Comparison::Ne,
            6 => Comparison::Le,
            _ => return None,
        })
    }

    pub fn suffix(self) -> &'static str {
        match self {
            Comparison::Gt => "gt",
            Comparison::Eq => "eq",
            Comparison::Ge => "ge",
            Comparison::Lt => "lt",
            Comparison::Ne => "ne",
            Comparison::Le => "le",
        }
    }
}

/// D3DDECLUSAGE.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Usage {
    Position,
    BlendWeight,
    BlendIndices,
    Normal,
    PSize,
    TexCoord,
    Tangent,
    Binormal,
    TessFactor,
    PositionT,
    Color,
    Fog,
    Depth,
    Sample,
    Unknown(u8),
}

impl Usage {
    pub fn from_bits(v: u32) -> Self {
        use Usage::*;
        match v {
            0 => Position,
            1 => BlendWeight,
            2 => BlendIndices,
            3 => Normal,
            4 => PSize,
            5 => TexCoord,
            6 => Tangent,
            7 => Binormal,
            8 => TessFactor,
            9 => PositionT,
            10 => Color,
            11 => Fog,
            12 => Depth,
            13 => Sample,
            x => Unknown(x as u8),
        }
    }

    pub fn name(self) -> &'static str {
        use Usage::*;
        match self {
            Position => "position",
            BlendWeight => "blendweight",
            BlendIndices => "blendindices",
            Normal => "normal",
            PSize => "psize",
            TexCoord => "texcoord",
            Tangent => "tangent",
            Binormal => "binormal",
            TessFactor => "tessfactor",
            PositionT => "positiont",
            Color => "color",
            Fog => "fog",
            Depth => "depth",
            Sample => "sample",
            Unknown(_) => "unknown",
        }
    }
}

/// Sampler texture type of `dcl_2d` / `dcl_cube` / `dcl_volume`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureType {
    Unknown,
    Tex2d,
    Cube,
    Volume,
}

/// Declaration payload of a `dcl` instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Decl {
    /// Input / output register with usage and usage index.
    Semantic { usage: Usage, index: u32 },
    Sampler(TextureType),
    /// `dcl vPos` / `dcl vFace` / ps_2_x `dcl t#` without semantic.
    Plain,
}

/// D3DSIO opcodes (the subset of names; the numeric value is kept for
/// anything else).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u16)]
pub enum Opcode {
    Nop = 0,
    Mov = 1,
    Add = 2,
    Sub = 3,
    Mad = 4,
    Mul = 5,
    Rcp = 6,
    Rsq = 7,
    Dp3 = 8,
    Dp4 = 9,
    Min = 10,
    Max = 11,
    Slt = 12,
    Sge = 13,
    Exp = 14,
    Log = 15,
    Lit = 16,
    Dst = 17,
    Lrp = 18,
    Frc = 19,
    M4x4 = 20,
    M4x3 = 21,
    M3x4 = 22,
    M3x3 = 23,
    M3x2 = 24,
    Call = 25,
    CallNz = 26,
    Loop = 27,
    Ret = 28,
    EndLoop = 29,
    Label = 30,
    Dcl = 31,
    Pow = 32,
    Crs = 33,
    Sgn = 34,
    Abs = 35,
    Nrm = 36,
    SinCos = 37,
    Rep = 38,
    EndRep = 39,
    If = 40,
    Ifc = 41,
    Else = 42,
    EndIf = 43,
    Break = 44,
    BreakC = 45,
    Mova = 46,
    DefB = 47,
    DefI = 48,
    TexCoord = 64,
    TexKill = 65,
    Tex = 66,
    TexBem = 67,
    TexBemL = 68,
    TexReg2Ar = 69,
    TexReg2Gb = 70,
    TexM3x2Pad = 71,
    TexM3x2Tex = 72,
    TexM3x3Pad = 73,
    TexM3x3Tex = 74,
    TexM3x3Spec = 76,
    TexM3x3VSpec = 77,
    ExpP = 78,
    LogP = 79,
    Cnd = 80,
    Def = 81,
    TexReg2Rgb = 82,
    TexDp3Tex = 83,
    TexM3x2Depth = 84,
    TexDp3 = 85,
    TexM3x3 = 86,
    TexDepth = 87,
    Cmp = 88,
    Bem = 89,
    Dp2Add = 90,
    Dsx = 91,
    Dsy = 92,
    TexLdd = 93,
    SetP = 94,
    TexLdl = 95,
    BreakP = 96,
}

impl Opcode {
    pub fn from_u16(v: u16) -> Option<Self> {
        use Opcode::*;
        Some(match v {
            0 => Nop,
            1 => Mov,
            2 => Add,
            3 => Sub,
            4 => Mad,
            5 => Mul,
            6 => Rcp,
            7 => Rsq,
            8 => Dp3,
            9 => Dp4,
            10 => Min,
            11 => Max,
            12 => Slt,
            13 => Sge,
            14 => Exp,
            15 => Log,
            16 => Lit,
            17 => Dst,
            18 => Lrp,
            19 => Frc,
            20 => M4x4,
            21 => M4x3,
            22 => M3x4,
            23 => M3x3,
            24 => M3x2,
            25 => Call,
            26 => CallNz,
            27 => Loop,
            28 => Ret,
            29 => EndLoop,
            30 => Label,
            31 => Dcl,
            32 => Pow,
            33 => Crs,
            34 => Sgn,
            35 => Abs,
            36 => Nrm,
            37 => SinCos,
            38 => Rep,
            39 => EndRep,
            40 => If,
            41 => Ifc,
            42 => Else,
            43 => EndIf,
            44 => Break,
            45 => BreakC,
            46 => Mova,
            47 => DefB,
            48 => DefI,
            64 => TexCoord,
            65 => TexKill,
            66 => Tex,
            67 => TexBem,
            68 => TexBemL,
            69 => TexReg2Ar,
            70 => TexReg2Gb,
            71 => TexM3x2Pad,
            72 => TexM3x2Tex,
            73 => TexM3x3Pad,
            74 => TexM3x3Tex,
            76 => TexM3x3Spec,
            77 => TexM3x3VSpec,
            78 => ExpP,
            79 => LogP,
            80 => Cnd,
            81 => Def,
            82 => TexReg2Rgb,
            83 => TexDp3Tex,
            84 => TexM3x2Depth,
            85 => TexDp3,
            86 => TexM3x3,
            87 => TexDepth,
            88 => Cmp,
            89 => Bem,
            90 => Dp2Add,
            91 => Dsx,
            92 => Dsy,
            93 => TexLdd,
            94 => SetP,
            95 => TexLdl,
            96 => BreakP,
            _ => return None,
        })
    }

    /// (has destination, number of sources) in SM2/SM3 encoding.
    fn operands(self, version_major: u8) -> (bool, usize) {
        use Opcode::*;
        match self {
            Nop | Ret | EndLoop | EndRep | Else | EndIf | Break => (false, 0),
            Mov | Rcp | Rsq | Exp | Log | Lit | Frc | Abs | Nrm | Mova | ExpP | LogP | Dsx | Dsy => (true, 1),
            SinCos => (true, if version_major >= 3 { 1 } else { 3 }),
            Add | Sub | Mul | Dp3 | Dp4 | Min | Max | Slt | Sge | Dst | M4x4 | M4x3 | M3x4 | M3x3 | M3x2 | Pow | Crs | SetP | Bem => {
                (true, 2)
            }
            Mad | Lrp | Sgn | Cnd | Cmp | Dp2Add => (true, 3),
            Tex => (true, if version_major >= 2 { 2 } else { 0 }),
            TexLdl => (true, 2),
            TexLdd => (true, 4),
            TexKill | TexDepth => (true, 0),
            TexCoord => (true, 0),
            Call | Label | Rep | If | BreakP => (false, 1),
            CallNz | Loop | Ifc | BreakC => (false, 2),
            TexBem | TexBemL | TexReg2Ar | TexReg2Gb | TexM3x2Pad | TexM3x2Tex | TexM3x3Pad | TexM3x3Tex | TexM3x3Spec
            | TexM3x3VSpec | TexReg2Rgb | TexDp3Tex | TexM3x2Depth | TexDp3 | TexM3x3 => (true, 1),
            // Handled specially.
            Dcl | Def | DefI | DefB => (true, 0),
        }
    }
}

/// One instruction.
#[derive(Debug, Clone, PartialEq)]
pub struct Instruction {
    pub opcode: Opcode,
    /// Bits 16..23 of the instruction token (comparison, texld variant).
    pub control: u8,
    pub dst: Option<Dst>,
    pub src: Vec<Src>,
    /// Predicate source of a predicated instruction (`(p0.x) mov ...`).
    pub predicate: Option<Src>,
    pub decl: Option<Decl>,
    /// Raw immediate tokens of `def` (4 floats), `defi` (4 ints), `defb` (1 bool).
    pub imm: Vec<u32>,
}

impl Instruction {
    pub fn comparison(&self) -> Option<Comparison> {
        Comparison::from_bits(self.control as u32 & 7)
    }

    /// `texld` variant: 0 plain, 1 projected (`texldp`), 2 biased (`texldb`).
    pub fn tex_variant(&self) -> u8 {
        self.control & 3
    }

    pub fn def_floats(&self) -> [f32; 4] {
        let mut v = [0.0; 4];
        for (i, t) in self.imm.iter().take(4).enumerate() {
            v[i] = f32::from_bits(*t);
        }
        v
    }
}

/// A comment block (e.g. `CTAB`).
#[derive(Debug, Clone, PartialEq)]
pub struct Comment {
    pub data: Vec<u8>,
}

/// A parsed shader.
#[derive(Debug, Clone)]
pub struct Shader {
    pub stage: Stage,
    pub major: u8,
    pub minor: u8,
    pub comments: Vec<Comment>,
    pub instructions: Vec<Instruction>,
}

fn reg_type(token: u32) -> RegType {
    RegType::from_bits(((token >> 28) & 7) | ((token >> 8) & 0x18))
}

fn register(token: u32) -> Register {
    Register { kind: reg_type(token), num: token & 0x7FF }
}

struct Reader<'a> {
    tokens: &'a [u32],
    pos: usize,
}

impl Reader<'_> {
    fn next(&mut self) -> Result<u32> {
        let t = *self.tokens.get(self.pos).ok_or(Error::Truncated(self.pos))?;
        self.pos += 1;
        Ok(t)
    }

    fn rel(&mut self, major: u8, token: u32, stage: Stage) -> Result<Option<RelAddr>> {
        if token & (1 << 13) == 0 {
            return Ok(None);
        }
        // vs_1_1 uses an implicit a0.x; SM2+ (and vs_2_0+) a following token.
        if major < 2 && stage == Stage::Vertex {
            return Ok(Some(RelAddr { reg: Register { kind: RegType::AddrOrTexture, num: 0 }, component: 0 }));
        }
        let t = self.next()?;
        Ok(Some(RelAddr { reg: register(t), component: ((t >> 16) & 3) as u8 }))
    }

    fn src(&mut self, major: u8, stage: Stage) -> Result<Src> {
        let t = self.next()?;
        let sw = (t >> 16) & 0xFF;
        let swizzle = [(sw & 3) as u8, ((sw >> 2) & 3) as u8, ((sw >> 4) & 3) as u8, ((sw >> 6) & 3) as u8];
        let rel = self.rel(major, t, stage)?;
        Ok(Src { reg: register(t), swizzle, modifier: SrcMod::from_bits((t >> 24) & 0xF), rel })
    }

    fn dst(&mut self, major: u8, stage: Stage) -> Result<Dst> {
        let t = self.next()?;
        let m = (t >> 20) & 0xF;
        let shift = ((t >> 24) & 0xF) as i8;
        let rel = self.rel(major, t, stage)?;
        Ok(Dst {
            reg: register(t),
            mask: ((t >> 16) & 0xF) as u8,
            saturate: m & 1 != 0,
            partial_precision: m & 2 != 0,
            centroid: m & 4 != 0,
            shift: if shift >= 8 { shift - 16 } else { shift },
            rel,
        })
    }
}

impl Shader {
    /// Parses shader bytecode (little-endian DWORD tokens).
    pub fn parse(bytes: &[u8]) -> Result<Shader> {
        if bytes.len() < 8 || !bytes.len().is_multiple_of(4) {
            return Err(Error::Truncated(0));
        }
        let tokens: Vec<u32> = bytes.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
        let version = tokens[0];
        let stage = match version >> 16 {
            0xFFFE => Stage::Vertex,
            0xFFFF => Stage::Pixel,
            _ => return Err(Error::BadVersion(version)),
        };
        let major = ((version >> 8) & 0xFF) as u8;
        let minor = (version & 0xFF) as u8;
        let mut r = Reader { tokens: &tokens, pos: 1 };
        let mut comments = Vec::new();
        let mut instructions = Vec::new();
        loop {
            let at = r.pos;
            let t = r.next()?;
            if t == 0x0000_FFFF {
                break;
            }
            let op = (t & 0xFFFF) as u16;
            if op == 0xFFFE {
                let len = ((t >> 16) & 0x7FFF) as usize;
                let end = r.pos + len;
                let words = tokens.get(r.pos..end).ok_or(Error::Truncated(r.pos))?;
                comments.push(Comment { data: words.iter().flat_map(|w| w.to_le_bytes()).collect() });
                r.pos = end;
                continue;
            }
            if op == 0xFFFD {
                // ps_1_4 phase marker.
                continue;
            }
            let opcode = Opcode::from_u16(op).ok_or(Error::UnknownOpcode(op, at))?;
            let length = ((t >> 24) & 0xF) as usize;
            let end = r.pos + length;
            let control = ((t >> 16) & 0xFF) as u8;
            let predicated = t & (1 << 28) != 0;
            let mut ins = Instruction { opcode, control, dst: None, src: Vec::new(), predicate: None, decl: None, imm: Vec::new() };
            match opcode {
                Opcode::Dcl => {
                    let d = r.next()?;
                    let dst = r.dst(major, stage)?;
                    ins.decl = Some(match dst.reg.kind {
                        RegType::Sampler => Decl::Sampler(match (d >> 27) & 0xF {
                            2 => TextureType::Tex2d,
                            3 => TextureType::Cube,
                            4 => TextureType::Volume,
                            _ => TextureType::Unknown,
                        }),
                        RegType::MiscType => Decl::Plain,
                        RegType::Input | RegType::Output | RegType::AddrOrTexture if major >= 3 || dst.reg.kind == RegType::Input => {
                            Decl::Semantic { usage: Usage::from_bits(d & 0x1F), index: (d >> 16) & 0xF }
                        }
                        _ => Decl::Plain,
                    });
                    ins.dst = Some(dst);
                }
                Opcode::Def | Opcode::DefI => {
                    ins.dst = Some(r.dst(major, stage)?);
                    for _ in 0..4 {
                        ins.imm.push(r.next()?);
                    }
                }
                Opcode::DefB => {
                    ins.dst = Some(r.dst(major, stage)?);
                    ins.imm.push(r.next()?);
                }
                _ => {
                    let (has_dst, n_src) = opcode.operands(major);
                    if has_dst {
                        ins.dst = Some(r.dst(major, stage)?);
                    }
                    if predicated {
                        ins.predicate = Some(r.src(major, stage)?);
                    }
                    for _ in 0..n_src {
                        ins.src.push(r.src(major, stage)?);
                    }
                }
            }
            if major >= 2 && r.pos != end {
                return Err(Error::LengthMismatch { at, expected: length, got: r.pos - at - 1 });
            }
            instructions.push(ins);
        }
        Ok(Shader { stage, major, minor, comments, instructions })
    }

    /// The `CTAB` comment's payload (after the FOURCC), if present.
    pub fn ctab_bytes(&self) -> Option<&[u8]> {
        self.comments.iter().find(|c| c.data.starts_with(b"CTAB")).map(|c| &c.data[4..])
    }

    pub fn profile(&self) -> String {
        format!("{}_{}_{}", if self.stage == Stage::Vertex { "vs" } else { "ps" }, self.major, self.minor)
    }
}
