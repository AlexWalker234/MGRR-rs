//! Survey of material shader names over every WMB4 in the install, with the
//! pipeline we pick and whether the matching D3D9 pixel shader exists in
//! `GameData/shader.dat`. Run: `cargo test -p mgrr-render --test
//! shader_survey -- --ignored --nocapture`. Feeds docs/render.md.

use mgrr_formats::dat::Dat;
use mgrr_formats::wmb::Wmb;
use mgrr_render::material::{classify, ShaderName};
use mgrr_vfs::Vfs;
use std::collections::{BTreeMap, HashSet};

#[test]
#[ignore = "needs the game install"]
fn shader_survey() {
    let vfs = Vfs::open_default().unwrap();
    let shader_dat = std::fs::read(vfs.root.join("GameData/shader.dat")).unwrap();
    let pso: HashSet<String> = Dat::parse(&shader_dat).unwrap().entries.iter().map(|e| e.name.to_ascii_lowercase()).collect();
    // shader name -> (materials, files)
    let mut names: BTreeMap<String, (usize, HashSet<String>)> = BTreeMap::new();
    let paths: Vec<String> = vfs.files().map(|(p, _, _)| p.to_string()).filter(|p| p.ends_with(".dat")).collect();
    for p in &paths {
        let Ok(data) = vfs.read(p) else { continue };
        let Ok(dat) = Dat::parse(&data) else { continue };
        for e in dat.entries.iter().filter(|e| e.name.ends_with(".wmb")) {
            let Some(b) = dat.bytes(e) else { continue };
            let Ok(wmb) = Wmb::parse(b) else { continue };
            for m in &wmb.materials {
                let n = names.entry(m.shader_name.clone()).or_default();
                n.0 += 1;
                n.1.insert(p.clone());
            }
        }
    }
    let mut families: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();
    let (mut found, mut total) = (0, 0);
    for (name, (count, files)) in &names {
        let s = classify(name);
        let parsed = ShaderName::parse(name);
        let file = parsed.as_ref().map(|s| s.d3d9_pixel_shader());
        let ok = file.as_ref().is_some_and(|f| pso.contains(f));
        total += 1;
        found += ok as usize;
        let fam = parsed.map_or("?".to_string(), |s| s.family);
        let f = families.entry(fam).or_default();
        f.0 += 1;
        f.1 += count;
        f.2 += ok as usize;
        println!(
            "{name:<14} {count:>5} mats {:>4} files  {:?}{}  {}",
            files.len(),
            s.pipeline,
            if s.known { "" } else { " (unknown family)" },
            match (&file, ok) {
                (Some(f), true) => f.clone(),
                (Some(f), false) => format!("{f} MISSING"),
                (None, _) => "unparsed".into(),
            }
        );
    }
    println!("\nfamily  names  materials  pso-found");
    for (k, (n, m, ok)) in &families {
        println!("{k:<6} {n:>6} {m:>10} {ok:>10}");
    }
    println!("\n{total} distinct shader names, {found} resolve to a modelshader*.pso in shader.dat");
    assert!(total > 0);
}
