//! Translates every `.pso` / `.vso` of the install's shader DATs to WGSL and
//! validates the result with naga (the same front end wgpu uses). Run:
//! `cargo test -p mgrr-d3d9 --test translate -- --ignored --nocapture`.

use mgrr_d3d9::wgsl::translate_standalone;
use mgrr_d3d9::Shader;
use mgrr_formats::dat::Dat;
use mgrr_vfs::Vfs;
use std::collections::BTreeMap;

fn validate(src: &str) -> Result<(), String> {
    let module = naga::front::wgsl::parse_str(src).map_err(|e| e.emit_to_string(src))?;
    let mut v = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all());
    v.validate(&module).map_err(|e| e.emit_to_string(src))?;
    Ok(())
}

#[test]
#[ignore = "needs the game install"]
fn translate_all() {
    let vfs = Vfs::open_default().unwrap();
    let (mut ok, mut total) = (0usize, 0usize);
    let mut failures: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for file in ["shader.dat", "shader2.dat", "shadereff.dat"] {
        let data = vfs.read_any(file).unwrap();
        let dat = Dat::parse(&data).unwrap();
        for e in &dat.entries {
            total += 1;
            let sh = Shader::parse(dat.bytes(e).unwrap()).unwrap();
            let res = translate_standalone(&sh).map_err(|e| format!("translate: {e}")).and_then(|w| validate(&w).map_err(|e| format!("naga: {e}")));
            match res {
                Ok(()) => ok += 1,
                Err(err) => {
                    let key: String = err.lines().take(3).collect::<Vec<_>>().join(" | ");
                    let key = key.chars().take(200).collect::<String>();
                    failures.entry(key).or_default().push(format!("{file}/{}", e.name));
                }
            }
        }
    }
    for (k, v) in &failures {
        println!("{} x {k}\n    e.g. {}", v.len(), v.iter().take(3).cloned().collect::<Vec<_>>().join(", "));
    }
    println!("{ok}/{total} shaders translate to WGSL that naga validates");
    assert_eq!(ok, total);
}
