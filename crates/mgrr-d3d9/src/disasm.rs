//! Text disassembly in the familiar `fxc /dumpbin` style (for debugging;
//! never stored in the repository).

use crate::bytecode::*;
use std::fmt::Write;

const COMP: [char; 4] = ['x', 'y', 'z', 'w'];

fn reg_name(r: &Register, stage: Stage, major: u8) -> String {
    use RegType::*;
    match r.kind {
        Temp => format!("r{}", r.num),
        Input => format!("v{}", r.num),
        Const => format!("c{}", r.num),
        Const2 => format!("c{}", r.num + 2048),
        Const3 => format!("c{}", r.num + 4096),
        Const4 => format!("c{}", r.num + 6144),
        AddrOrTexture => {
            if stage == Stage::Vertex {
                format!("a{}", r.num)
            } else {
                format!("t{}", r.num)
            }
        }
        RastOut => ["oPos", "oFog", "oPts"].get(r.num as usize).unwrap_or(&"oRast?").to_string(),
        AttrOut => format!("oD{}", r.num),
        Output => {
            if major >= 3 {
                format!("o{}", r.num)
            } else {
                format!("oT{}", r.num)
            }
        }
        ConstInt => format!("i{}", r.num),
        ColorOut => format!("oC{}", r.num),
        DepthOut => "oDepth".into(),
        Sampler => format!("s{}", r.num),
        ConstBool => format!("b{}", r.num),
        Loop => "aL".into(),
        TempFloat16 => format!("h{}", r.num),
        MiscType => ["vPos", "vFace"].get(r.num as usize).unwrap_or(&"vMisc?").to_string(),
        Label => format!("l{}", r.num),
        Predicate => format!("p{}", r.num),
        Unknown(k) => format!("?{k}_{}", r.num),
    }
}

fn rel_text(r: &Option<RelAddr>, stage: Stage, major: u8) -> String {
    match r {
        None => String::new(),
        Some(a) => {
            let n = reg_name(&a.reg, stage, major);
            if a.reg.kind == RegType::Loop {
                n
            } else {
                format!("{n}.{}", COMP[a.component as usize & 3])
            }
        }
    }
}

fn reg_with_rel(r: &Register, rel: &Option<RelAddr>, stage: Stage, major: u8) -> String {
    let base = reg_name(r, stage, major);
    match rel {
        None => base,
        Some(_) => {
            let prefix: String = base.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
            format!("{prefix}[{} + {}]", rel_text(rel, stage, major), r.num)
        }
    }
}

pub fn src_text(s: &Src, stage: Stage, major: u8) -> String {
    let mut r = reg_with_rel(&s.reg, &s.rel, stage, major);
    if !s.is_identity_swizzle() {
        r.push('.');
        let sw: Vec<char> = s.swizzle.iter().map(|&c| COMP[c as usize]).collect();
        if sw.iter().all(|c| *c == sw[0]) {
            r.push(sw[0]);
        } else {
            r.extend(sw);
        }
    }
    use SrcMod::*;
    match s.modifier {
        None => r,
        Neg => format!("-{r}"),
        Bias => format!("{r}_bias"),
        BiasNeg => format!("-{r}_bias"),
        Sign => format!("{r}_bx2"),
        SignNeg => format!("-{r}_bx2"),
        Comp => format!("1 - {r}"),
        X2 => format!("{r}_x2"),
        X2Neg => format!("-{r}_x2"),
        Dz => format!("{r}_dz"),
        Dw => format!("{r}_dw"),
        Abs => format!("{r}_abs"),
        AbsNeg => format!("-{r}_abs"),
        Not => format!("!{r}"),
        Unknown(k) => format!("{r}_mod{k}"),
    }
}

pub fn dst_text(d: &Dst, stage: Stage, major: u8) -> String {
    let mut r = reg_with_rel(&d.reg, &d.rel, stage, major);
    if d.mask != 0xF {
        r.push('.');
        for (i, c) in COMP.iter().enumerate() {
            if d.mask & (1 << i) != 0 {
                r.push(*c);
            }
        }
    }
    r
}

fn mnemonic(ins: &Instruction, shader: &Shader) -> String {
    use Opcode::*;
    let base = match ins.opcode {
        Tex => match (shader.major >= 2, ins.tex_variant()) {
            (true, 1) => "texldp".to_string(),
            (true, 2) => "texldb".to_string(),
            (true, _) => "texld".to_string(),
            _ => "tex".to_string(),
        },
        Ifc => format!("if_{}", ins.comparison().map_or("?", |c| c.suffix())),
        BreakC => format!("break_{}", ins.comparison().map_or("?", |c| c.suffix())),
        SetP => format!("setp_{}", ins.comparison().map_or("?", |c| c.suffix())),
        Dcl => match ins.decl {
            Some(Decl::Semantic { usage, index }) => {
                if index == 0 {
                    format!("dcl_{}", usage.name())
                } else {
                    format!("dcl_{}{}", usage.name(), index)
                }
            }
            Some(Decl::Sampler(t)) => match t {
                TextureType::Tex2d => "dcl_2d".into(),
                TextureType::Cube => "dcl_cube".into(),
                TextureType::Volume => "dcl_volume".into(),
                TextureType::Unknown => "dcl_unknown".into(),
            },
            _ => "dcl".into(),
        },
        op => format!("{op:?}").to_ascii_lowercase(),
    };
    let mut m = base;
    if let Some(d) = &ins.dst {
        if d.saturate {
            m.push_str("_sat");
        }
        if d.partial_precision {
            m.push_str("_pp");
        }
        if d.centroid {
            m.push_str("_centroid");
        }
    }
    m
}

/// One line per instruction, with the version line first.
pub fn disassemble(shader: &Shader) -> String {
    let mut out = String::new();
    let (stage, major) = (shader.stage, shader.major);
    let _ = writeln!(out, "    {}", shader.profile());
    let mut indent = 1usize;
    for ins in &shader.instructions {
        use Opcode::*;
        if matches!(ins.opcode, Else | EndIf | EndRep | EndLoop) {
            indent = indent.saturating_sub(1);
        }
        let mut line = "    ".repeat(indent);
        if let Some(p) = &ins.predicate {
            let _ = write!(line, "({}) ", src_text(p, stage, major));
        }
        line.push_str(&mnemonic(ins, shader));
        let mut ops = Vec::new();
        if let Some(d) = &ins.dst {
            ops.push(dst_text(d, stage, major));
        }
        match ins.opcode {
            Def => ops.extend(ins.def_floats().iter().map(|f| format!("{f:?}"))),
            DefI => ops.extend(ins.imm.iter().map(|i| format!("{}", *i as i32))),
            DefB => ops.push(if ins.imm.first().copied().unwrap_or(0) != 0 { "true".into() } else { "false".into() }),
            _ => ops.extend(ins.src.iter().map(|s| src_text(s, stage, major))),
        }
        if !ops.is_empty() {
            line.push(' ');
            line.push_str(&ops.join(", "));
        }
        let _ = writeln!(out, "{line}");
        if matches!(ins.opcode, If | Ifc | Else | Rep | Loop) {
            indent += 1;
        }
    }
    out
}
