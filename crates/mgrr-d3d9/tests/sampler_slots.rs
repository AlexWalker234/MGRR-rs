//! Correlates the sampler names of each material's pixel shader (CTAB) with
//! the WMB texture slots the materials using it carry. Run:
//! `cargo test -p mgrr-d3d9 --test sampler_slots -- --ignored --nocapture`.
//! Feeds the slot → sampler table in docs/re/shaders.md.

use mgrr_d3d9::ctab::{ConstantTable, RegisterSet};
use mgrr_d3d9::Shader;
use mgrr_formats::bxm::Bxm;
use mgrr_formats::dat::Dat;
use mgrr_formats::wmb::Wmb;
use mgrr_vfs::Vfs;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[test]
#[ignore = "needs the game install"]
fn sampler_slots() {
    let vfs = Vfs::open_default().unwrap();
    let data = vfs.read_any("shader.dat").unwrap();
    let dat = Dat::parse(&data).unwrap();
    let mut ps: HashMap<String, Vec<(String, u32)>> = HashMap::new();
    for e in &dat.entries {
        if !e.name.to_ascii_lowercase().ends_with(".pso") {
            continue;
        }
        let sh = Shader::parse(dat.bytes(e).unwrap()).unwrap();
        let t = ConstantTable::parse(sh.ctab_bytes().unwrap()).unwrap();
        let s = t.constants.iter().filter(|c| c.set == RegisterSet::Sampler).map(|c| (c.name.clone(), c.register)).collect();
        ps.insert(e.name.to_ascii_lowercase(), s);
    }
    // shadersetting.bxm: shader_name -> use_psoname -> shader_pso
    let sb = vfs.read("shadersetting.bxm").unwrap();
    let bxm = Bxm::parse(&sb).unwrap();
    let works: Vec<BTreeMap<String, String>> = bxm
        .root
        .children_named("Work")
        .map(|w| w.children.iter().map(|c| (c.name.clone(), c.text().to_string())).collect())
        .collect();
    let pso_of: HashMap<String, String> = works
        .iter()
        .filter_map(|w| Some((w.get("shader_name")?.to_ascii_lowercase(), w.get("shader_pso")?.to_ascii_lowercase())))
        .filter(|(_, p)| !p.is_empty())
        .collect();
    let use_ps: HashMap<String, String> =
        works.iter().filter_map(|w| Some((w.get("shader_name")?.to_ascii_lowercase(), w.get("use_psoname")?.to_ascii_lowercase()))).collect();
    // sampler name -> (slot -> count, materials)
    let mut stats: BTreeMap<String, (BTreeMap<u32, usize>, usize)> = BTreeMap::new();
    let mut missing = BTreeSet::new();
    let paths: Vec<String> = vfs.files().map(|(p, _, _)| p.to_string()).filter(|p| p.ends_with(".dat")).collect();
    for p in &paths {
        let Ok(d) = vfs.read(p) else { continue };
        let Ok(dat) = Dat::parse(&d) else { continue };
        for e in dat.entries.iter().filter(|e| e.name.ends_with(".wmb")) {
            let Ok(wmb) = Wmb::parse(dat.bytes(e).unwrap()) else { continue };
            for m in &wmb.materials {
                let name = m.shader_name.to_ascii_lowercase();
                let Some(pso) = use_ps.get(&name).and_then(|u| pso_of.get(u)) else {
                    missing.insert(name);
                    continue;
                };
                let Some(samplers) = ps.get(pso) else {
                    missing.insert(format!("{name} -> {pso}"));
                    continue;
                };
                let slots: BTreeSet<u32> = m.textures.iter().map(|t| t.slot).collect();
                for (s, _) in samplers {
                    let st = stats.entry(s.clone()).or_default();
                    st.1 += 1;
                    for sl in &slots {
                        *st.0.entry(*sl).or_default() += 1;
                    }
                }
            }
        }
    }
    for (name, (slots, n)) in &stats {
        println!("{name:<28} {n:>5} materials  slots {slots:?}");
    }
    println!("unresolved: {missing:?}");
}
