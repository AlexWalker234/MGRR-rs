//! Translates every vertex / pixel shader pair `shadersetting.bxm` assigns to
//! a material shader name as one module (both entry points, one `Varyings`
//! interface) and validates it with naga. Run:
//! `cargo test -p mgrr-d3d9 --test pairs -- --ignored --nocapture`.

use mgrr_d3d9::bytecode::{TextureType, Usage};
use mgrr_d3d9::wgsl::{translate, PairOptions, ShaderInfo, StageBindings, VertexInput};
use mgrr_d3d9::Shader;
use mgrr_formats::bxm::Bxm;
use mgrr_formats::dat::Dat;
use mgrr_vfs::Vfs;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

fn bindings(info: &ShaderInfo, prefix: &str, group: u32, prelude: &mut String) -> StageBindings {
    let arr = format!("{prefix}_c");
    let _ = writeln!(prelude, "@group({group}) @binding(0) var<uniform> {arr}: array<vec4<f32>, 256>;");
    let mut b = StageBindings { constants: arr, ..Default::default() };
    for &(n, ty) in &info.samplers {
        let t = match ty {
            TextureType::Cube => "texture_cube<f32>",
            TextureType::Volume => "texture_3d<f32>",
            _ => "texture_2d<f32>",
        };
        let _ = writeln!(prelude, "@group({group}) @binding({}) var {prefix}_s{n}_t: {t};", 1 + 2 * n);
        let _ = writeln!(prelude, "@group({group}) @binding({}) var {prefix}_s{n}_s: sampler;", 2 + 2 * n);
        b.samplers.insert(n, (format!("{prefix}_s{n}_t"), format!("{prefix}_s{n}_s")));
    }
    b
}

/// The game crate's attribute locations (`render::d3d::vertex_input`).
fn vertex_input(usage: Usage, index: u32) -> Option<VertexInput> {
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

#[test]
#[ignore = "needs the game install"]
fn translate_material_pairs() {
    let vfs = Vfs::open_default().unwrap();
    let mut members: HashMap<String, Vec<u8>> = HashMap::new();
    for file in ["shader.dat", "shader2.dat", "shadereff.dat"] {
        let data = vfs.read_any(file).unwrap();
        let dat = Dat::parse(&data).unwrap();
        for e in &dat.entries {
            members.entry(e.name.to_ascii_lowercase()).or_insert_with(|| dat.bytes(e).unwrap().to_vec());
        }
    }
    let sb = vfs.read("shadersetting.bxm").unwrap();
    let bxm = Bxm::parse(&sb).unwrap();
    let works: Vec<HashMap<String, String>> =
        bxm.root.children_named("Work").map(|w| w.children.iter().map(|c| (c.name.clone(), c.text().trim().to_string())).collect()).collect();
    let by_name: HashMap<String, &HashMap<String, String>> = works.iter().filter_map(|w| Some((w.get("shader_name")?.to_ascii_lowercase(), w))).collect();
    let mut pairs = BTreeMap::new();
    for w in by_name.values() {
        let (Some(vs), Some(ps)) = (w.get("use_vsoname"), w.get("use_psoname")) else { continue };
        let pso = by_name
            .get(&ps.to_ascii_lowercase())
            .and_then(|p| p.get("shader_pso"))
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_else(|| format!("modelshader{}.pso", ps.to_ascii_lowercase()));
        pairs.insert((format!("{}.vso", vs.to_ascii_lowercase()), pso), ());
    }
    let (mut ok, mut missing) = (0, 0);
    let mut failed = Vec::new();
    for (vs_name, ps_name) in pairs.keys() {
        let (Some(vb), Some(pb)) = (members.get(vs_name), members.get(ps_name)) else {
            missing += 1;
            continue;
        };
        let vs = Shader::parse(vb).unwrap();
        let ps = Shader::parse(pb).unwrap();
        let mut prelude = String::new();
        let vs_b = bindings(&ShaderInfo::of(&vs), "vs", 0, &mut prelude);
        let ps_b = bindings(&ShaderInfo::of(&ps), "ps", 1, &mut prelude);
        let opts = PairOptions {
            vs: vs_b,
            ps: ps_b,
            vertex_input: &vertex_input,
            instance_index: true,
            color_targets: 1,
            half_pixel: Some("vec2<f32>(1.0 / 1920.0, 1.0 / 1080.0)".into()),
            alpha_test: None,
            depth_output: false,
            color_transform: None,
            point_sprite: None,
            d3d_depth: false,
        };
        let res = translate(Some(&vs), Some(&ps), &prelude, &opts).map_err(|e| e.to_string()).and_then(|src| {
            let m = naga::front::wgsl::parse_str(&src).map_err(|e| e.emit_to_string(&src))?;
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
                .validate(&m)
                .map_err(|e| e.emit_to_string(&src))?;
            Ok(())
        });
        match res {
            Ok(()) => ok += 1,
            Err(e) => failed.push(format!("{vs_name} + {ps_name}: {}", e.lines().next().unwrap_or(""))),
        }
    }
    for f in failed.iter().take(20) {
        println!("{f}");
    }
    println!("{ok}/{} material shader pairs translate and validate ({missing} name a missing member)", pairs.len());
    assert!(failed.is_empty());
}
