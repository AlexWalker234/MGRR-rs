//! Parses every `.pso` / `.vso` in the install's shader DATs and prints what
//! they use (opcodes, register types, declarations). Run:
//! `cargo test -p mgrr-d3d9 --test survey -- --ignored --nocapture`.

use mgrr_d3d9::bytecode::{Decl, RegType};
use mgrr_d3d9::{ConstantTable, Shader};
use mgrr_formats::dat::Dat;
use mgrr_vfs::Vfs;
use std::collections::BTreeMap;

#[test]
#[ignore = "needs the game install"]
fn survey() {
    let vfs = Vfs::open_default().unwrap();
    let mut ops: BTreeMap<String, usize> = BTreeMap::new();
    let mut regs: BTreeMap<String, usize> = BTreeMap::new();
    let mut decls: BTreeMap<String, usize> = BTreeMap::new();
    let mut profiles: BTreeMap<String, usize> = BTreeMap::new();
    let (mut ok, mut total) = (0, 0);
    for file in ["shader.dat", "shader2.dat", "shadereff.dat"] {
        let data = std::fs::read(vfs.root.join("GameData").join(file)).unwrap();
        let dat = Dat::parse(&data).unwrap();
        for e in &dat.entries {
            total += 1;
            let bytes = dat.bytes(e).unwrap();
            let sh = match Shader::parse(bytes) {
                Ok(s) => s,
                Err(err) => {
                    println!("{file}/{}: {err}", e.name);
                    continue;
                }
            };
            if let Some(c) = sh.ctab_bytes() {
                if let Err(err) = ConstantTable::parse(c) {
                    println!("{file}/{}: ctab {err}", e.name);
                    continue;
                }
            }
            ok += 1;
            *profiles.entry(sh.profile()).or_default() += 1;
            for ins in &sh.instructions {
                let mut key = format!("{:?}", ins.opcode);
                if ins.predicate.is_some() {
                    key.push_str(" (pred)");
                }
                if ins.opcode == mgrr_d3d9::Opcode::Tex {
                    key.push_str(&format!(" v{}", ins.tex_variant()));
                }
                *ops.entry(key).or_default() += 1;
                if let Some(d) = &ins.decl {
                    let k = match d {
                        Decl::Semantic { usage, index } => format!("{:?} {:?} {}{}", sh.stage, ins.dst.unwrap().reg.kind, usage.name(), index),
                        Decl::Sampler(t) => format!("sampler {t:?}"),
                        Decl::Plain => format!("{:?} plain {:?}", sh.stage, ins.dst.unwrap().reg),
                    };
                    *decls.entry(k).or_default() += 1;
                }
                let all = ins.dst.iter().map(|d| (d.reg.kind, d.rel.is_some(), "dst")).chain(ins.src.iter().map(|s| (s.reg.kind, s.rel.is_some(), "src")));
                for (k, rel, which) in all {
                    *regs.entry(format!("{:?} {which} {:?}{}", sh.stage, k, if rel { " rel" } else { "" })).or_default() += 1;
                }
                for s in &ins.src {
                    if s.modifier != mgrr_d3d9::bytecode::SrcMod::None {
                        *regs.entry(format!("srcmod {:?}", s.modifier)).or_default() += 1;
                    }
                    if let Some(r) = &s.rel {
                        *regs.entry(format!("rel via {:?}", r.reg.kind)).or_default() += 1;
                    }
                }
                if let Some(d) = &ins.dst {
                    if d.saturate || d.partial_precision || d.centroid {
                        *regs.entry(format!("dstmod sat{} pp{} cen{}", d.saturate, d.partial_precision, d.centroid)).or_default() += 1;
                    }
                    if d.reg.kind == RegType::Temp && d.reg.num > 31 {
                        println!("{file}/{}: r{}", e.name, d.reg.num);
                    }
                }
            }
        }
    }
    println!("profiles {profiles:?}");
    println!("--- opcodes");
    for (k, v) in &ops {
        println!("{k:<24} {v}");
    }
    println!("--- registers");
    for (k, v) in &regs {
        println!("{k:<40} {v}");
    }
    println!("--- declarations");
    for (k, v) in &decls {
        println!("{k:<50} {v}");
    }
    println!("{ok}/{total} shaders parse");
    assert_eq!(ok, total);
}
