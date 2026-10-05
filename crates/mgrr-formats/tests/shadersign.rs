//! `ShaderSign.dat` against the retail install: one record per
//! `shadersetting.bxm` `<Work>` row, and the traced bits on the families
//! R-00 draws. Needs the game:
//! `cargo test -p mgrr-formats --test shadersign -- --include-ignored --nocapture`.

use mgrr_formats::bxm::Bxm;
use mgrr_formats::shadersign;
use mgrr_vfs::Vfs;

#[test]
#[ignore = "needs the retail game install"]
fn one_record_per_shader_setting() {
    let vfs = Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
    let signs = shadersign::parse(&vfs.read("ShaderSign.dat").unwrap()).unwrap();
    let bxm = Bxm::parse(&vfs.read("shadersetting.bxm").unwrap()).unwrap();
    let names: Vec<String> = bxm.root.children_named("Work").map(|w| w.child_text("shader_name").unwrap_or("").trim().to_string()).collect();
    assert_eq!(signs.len(), names.len());
    let mut by_pass = std::collections::BTreeMap::new();
    for (n, s) in names.iter().zip(&signs) {
        let fam = n.get(..3).unwrap_or("").to_ascii_lowercase();
        let e = by_pass.entry((fam, s.pass(), s.scale4(), s.scale5(), s.light_map_shadow(), s.casts_shadow(), s.in_zmap(false), s.nuki() || s.nuki2())).or_insert(0);
        *e += 1;
    }
    for (k, v) in &by_pass {
        println!("{k:?}: {v}");
    }
    // Stage light-mapped shaders: siv / sis with the m_LightMapShadowPow ambient.
    let siv = names.iter().zip(&signs).find(|(n, _)| n.eq_ignore_ascii_case("siv00_sxmvx")).map(|x| x.1).unwrap();
    println!("siv00_sxmvx: {:02x?}", siv.bytes);
}
