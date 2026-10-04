//! Every CTAB constant name of the model shaders (`modelshader*`, `vs_*`)
//! with its registers and how many shaders declare it. Run:
//! `cargo test -p mgrr-d3d9 --test ctab_names -- --ignored --nocapture`.

use mgrr_d3d9::ctab::ConstantTable;
use mgrr_d3d9::Shader;
use mgrr_formats::dat::Dat;
use mgrr_vfs::Vfs;
use std::collections::{BTreeMap, BTreeSet};

#[test]
#[ignore = "needs the game install"]
fn ctab_names() {
    let vfs = Vfs::open_default().unwrap();
    let prefix = std::env::var("MGRR_CTAB_PREFIX").unwrap_or_else(|_| "modelshader,vs_".into());
    let prefixes: Vec<&str> = prefix.split(',').collect();
    let mut names: BTreeMap<(String, String), (usize, BTreeSet<String>)> = BTreeMap::new();
    for file in ["shader.dat", "shader2.dat", "shadereff.dat"] {
        let data = vfs.read_any(file).unwrap();
        let dat = Dat::parse(&data).unwrap();
        for e in &dat.entries {
            let n = e.name.to_ascii_lowercase();
            if !prefixes.iter().any(|p| n.starts_with(p)) {
                continue;
            }
            let sh = Shader::parse(dat.bytes(e).unwrap()).unwrap();
            let Some(c) = sh.ctab_bytes() else { continue };
            let t = ConstantTable::parse(c).unwrap();
            let stage = if n.ends_with(".vso") { "vs" } else { "ps" };
            for k in &t.constants {
                let v = names.entry((stage.to_string(), k.name.clone())).or_default();
                v.0 += 1;
                v.1.insert(format!("{:?}{}+{}", k.set, k.register, k.count));
            }
        }
    }
    for ((stage, name), (n, regs)) in &names {
        println!("{stage} {name:<28} {n:>5}  {}", regs.iter().cloned().collect::<Vec<_>>().join(" "));
    }
}
