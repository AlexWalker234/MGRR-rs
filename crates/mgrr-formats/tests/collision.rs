//! Havok collision files (`.hkx`) against the retail install. They need the
//! game, so they are `#[ignore]`d; run with `cargo test -- --include-ignored`.

use mgrr_formats::dat::Dat;
use mgrr_formats::hkx::physics::{convex_triangles, PhysicsScene, Shape, IDENTITY};
use mgrr_formats::hkx::{Container, HkxFile};
use mgrr_vfs::Vfs;
use std::collections::BTreeMap;

fn vfs() -> Vfs {
    Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)")
}

fn for_each_hkx(vfs: &Vfs, mut f: impl FnMut(&str, &[u8])) {
    let paths: Vec<String> = vfs.files().map(|f| f.0.to_string()).collect();
    for p in &paths {
        if !p.ends_with(".dat") {
            continue;
        }
        let Ok(bytes) = vfs.read(p) else { continue };
        let Ok(dat) = Dat::parse(&bytes) else { continue };
        for e in &dat.entries {
            if e.name.ends_with(".hkx") {
                if let Some(d) = dat.bytes(e) {
                    f(&format!("{p}/{}", e.name), d);
                }
            }
        }
    }
}

/// Every `.hkx` member: container parse, rigid bodies and shape kinds.
#[test]
#[ignore = "needs the retail game install"]
fn all_hkx_parse() {
    let vfs = vfs();
    let mut stats = BTreeMap::<String, usize>::new();
    let mut shapes = BTreeMap::<String, usize>::new();
    let (mut total, mut ok, mut bodies, mut tris) = (0usize, 0usize, 0usize, 0usize);
    let mut failures = Vec::new();
    for_each_hkx(&vfs, |name, d| {
        total += 1;
        let file = match HkxFile::parse(d) {
            Ok(f) => f,
            Err(e) => {
                failures.push(format!("{name}: {e}"));
                return;
            }
        };
        *stats.entry(format!("{:?}", file.container)).or_default() += 1;
        match PhysicsScene::from_file(&file) {
            Ok(scene) => {
                ok += 1;
                for b in &scene.bodies {
                    bodies += 1;
                    b.shape.visit_leaves(IDENTITY, &mut |s, _| {
                        *shapes.entry(s.kind().to_string()).or_default() += 1;
                        match s {
                            Shape::ConvexVertices { vertices, planes, .. } => tris += convex_triangles(vertices, planes).len(),
                            Shape::Mesh { triangles } => tris += triangles.len(),
                            _ => {}
                        }
                    });
                }
            }
            Err(e) => failures.push(format!("{name}: {e}")),
        }
    });
    for f in failures.iter().take(20) {
        eprintln!("FAIL {f}");
    }
    eprintln!("containers {stats:?}");
    eprintln!("leaf shapes {shapes:?}");
    eprintln!("HKX: {ok}/{total} parse, {bodies} rigid bodies, {tris} triangles");
    assert!(total > 1200);
    // One tagfile (st2 r207_2_col) uses a tag this reader does not know.
    assert!(failures.len() <= 1, "{failures:?}");
}

/// R-00's rooms: the terrain mesh of ra01 decodes inside its bounds
/// (x 48.4..159.0, y 9.99..13.30, z -164.9..-97.6) and the player start
/// (37.7, 10, -100) has a floor slab under it.
#[test]
#[ignore = "needs the retail game install"]
fn pa10_rooms_have_ground() {
    let vfs = vfs();
    let bytes = vfs.read("sta/ra01.dat").unwrap();
    let dat = Dat::parse(&bytes).unwrap();
    let scene = PhysicsScene::parse(dat.get("ra01_0_col.hkx").unwrap()).unwrap();
    assert_eq!(scene.bodies.len(), 7);
    let mut mesh = Vec::new();
    let mut convex = Vec::new();
    for b in &scene.bodies {
        b.shape.visit_leaves(b.transform, &mut |s, _| match s {
            Shape::Mesh { triangles } => mesh.extend(triangles.iter().copied()),
            Shape::ConvexVertices { vertices, planes, .. } => convex.extend(convex_triangles(vertices, planes)),
            _ => {}
        });
    }
    assert!(mesh.len() > 100, "compressed mesh triangles: {}", mesh.len());
    for p in mesh.iter().flatten() {
        assert!((48.4..=159.1).contains(&p[0]) && (9.98..=13.31).contains(&p[1]) && (-165.0..=-97.5).contains(&p[2]), "{p:?}");
    }
    // A horizontal face near y = 10 covering the start's xz.
    let under = convex.iter().any(|t| {
        let flat = t.iter().all(|p| (p[1] - t[0][1]).abs() < 0.05 && (9.5..10.6).contains(&p[1]));
        let (x, z) = (37.7f32, -100.0f32);
        let s = |a: &[f32; 3], b: &[f32; 3]| (b[0] - a[0]) * (z - a[2]) - (b[2] - a[2]) * (x - a[0]);
        let (d0, d1, d2) = (s(&t[0], &t[1]), s(&t[1], &t[2]), s(&t[2], &t[0]));
        flat && ((d0 >= 0.0 && d1 >= 0.0 && d2 >= 0.0) || (d0 <= 0.0 && d1 <= 0.0 && d2 <= 0.0))
    });
    assert!(under, "no floor under the player start");
    let file = HkxFile::parse(dat.get("ra01_0_col.hkx").unwrap()).unwrap();
    assert_eq!(file.container, Container::Tagfile);
}

/// `pl0010_col.hkx` (packfile): Raiden's 15 body hulls.
#[test]
#[ignore = "needs the retail game install"]
fn player_packfile() {
    let vfs = vfs();
    let bytes = vfs.read("pl/pl0010.dat").unwrap();
    let dat = Dat::parse(&bytes).unwrap();
    let file = HkxFile::parse(dat.get("pl0010_col.hkx").unwrap()).unwrap();
    assert_eq!(file.container, Container::Packfile);
    assert_eq!(file.version, "hk_2010.2.0-r1");
    let scene = PhysicsScene::from_file(&file).unwrap();
    assert_eq!(scene.bodies.len(), 15);
    assert!(scene.bodies.iter().all(|b| matches!(b.shape, Shape::ConvexVertices { .. })));
    assert_eq!(scene.bodies[0].name, "pl0010_COL._000");
    // Hip hull at 1.065 m.
    assert!((scene.bodies[0].transform[13] - 1.065).abs() < 1e-3);
}
