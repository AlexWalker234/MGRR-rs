//! Facts about model orientation that the renderer relies on, checked on the
//! retail pl0100 (needs the install: `cargo test -p mgrr-render -- --ignored`).

use mgrr_vfs::object::ObjectFiles;
use mgrr_vfs::Vfs;

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[test]
#[ignore = "needs the game install"]
fn pl0100_winding_and_handedness() {
    let vfs = Vfs::open_default().unwrap();
    let files = ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap();
    let (wmb, _) = files.model().unwrap();
    // Winding: compare the (b-a)x(c-a) face normal with the stored vertex normals.
    let (mut agree, mut disagree) = (0usize, 0usize);
    for b in &wmb.batches {
        let v = wmb.batch_vertices(b).unwrap();
        for t in wmb.batch_indices(b).unwrap().as_chunks::<3>().0 {
            let [a, b2, c] = [t[0], t[1], t[2]].map(|i| v[i as usize]);
            let n = cross(sub(b2.position, a.position), sub(c.position, a.position));
            let vn = [0, 1, 2].map(|k| a.normal[k] + b2.normal[k] + c.normal[k]);
            if dot(n, vn) >= 0.0 {
                agree += 1;
            } else {
                disagree += 1;
            }
        }
    }
    println!("cross(b-a, c-a) agrees with vertex normals: {agree}, disagrees: {disagree}");
    // Handedness: where is the left arm?
    for m in &wmb.meshes {
        println!("{:<24} centre {:?}", m.name, &m.bounds[..3]);
    }
    // Tangent frame: does cross(N, T) * w point along +V or -V of the UVs?
    let (mut pos, mut neg) = (0usize, 0usize);
    for b in &wmb.batches {
        let v = wmb.batch_vertices(b).unwrap();
        for t in wmb.batch_indices(b).unwrap().as_chunks::<3>().0 {
            let [a, b2, c] = [t[0], t[1], t[2]].map(|i| v[i as usize]);
            let (e1, e2) = (sub(b2.position, a.position), sub(c.position, a.position));
            let (du1, dv1) = (b2.uv[0] - a.uv[0], b2.uv[1] - a.uv[1]);
            let (du2, dv2) = (c.uv[0] - a.uv[0], c.uv[1] - a.uv[1]);
            let r = du1 * dv2 - du2 * dv1;
            if r.abs() < 1e-12 {
                continue;
            }
            // dP/dv
            let bt = [0, 1, 2].map(|k| (e2[k] * du1 - e1[k] * du2) / r);
            let tg = [a.tangent[0], a.tangent[1], a.tangent[2]];
            let bn = cross(a.normal, tg).map(|x| x * a.tangent[3].signum());
            if dot(bn, bt) >= 0.0 {
                pos += 1;
            } else {
                neg += 1;
            }
        }
    }
    println!("cross(N,T)*w along +dP/dv: {pos}, against: {neg}");
    // Tangent vs dP/du
    let (mut tp, mut tn) = (0usize, 0usize);
    for b in &wmb.batches {
        let v = wmb.batch_vertices(b).unwrap();
        for t in wmb.batch_indices(b).unwrap().as_chunks::<3>().0 {
            let [a, b2, c] = [t[0], t[1], t[2]].map(|i| v[i as usize]);
            let (e1, e2) = (sub(b2.position, a.position), sub(c.position, a.position));
            let (du1, dv1) = (b2.uv[0] - a.uv[0], b2.uv[1] - a.uv[1]);
            let (du2, dv2) = (c.uv[0] - a.uv[0], c.uv[1] - a.uv[1]);
            let r = du1 * dv2 - du2 * dv1;
            if r.abs() < 1e-12 {
                continue;
            }
            let tu = [0, 1, 2].map(|k| (e1[k] * dv2 - e2[k] * dv1) / r);
            if dot(tu, [a.tangent[0], a.tangent[1], a.tangent[2]]) >= 0.0 {
                tp += 1;
            } else {
                tn += 1;
            }
        }
    }
    println!("T along +dP/du: {tp}, against: {tn}");
    for (g, l) in wmb.batch_data.iter().enumerate() {
        for d in l {
            println!("group {g}: batch {} mesh {} mat {} bs {} unk {:#x}", d.batch, d.mesh, d.material, d.bone_set, d.unknown);
        }
    }
    // Front faces are clockwise (renderer uses FrontFace::Cw) ...
    assert!(disagree > agree * 100);
    // ... and the data is right-handed: the character faces +Z, left arm at +X.
    let l_arm = wmb.meshes.iter().find(|m| m.name == "cut-L-arm").unwrap();
    assert!(l_arm.bounds[0] > 0.3);
    // Tangent frame matches the UV derivatives (no flips needed).
    assert!(pos > neg * 10 && tp > tn * 10);
}

#[test]
#[ignore = "needs the game install"]
fn pl0100_material_params() {
    let vfs = Vfs::open_default().unwrap();
    let files = ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap();
    let (wmb, _) = files.model().unwrap();
    for (i, m) in wmb.materials.iter().enumerate() {
        println!("{i:>2} {:<12} a={:#x} b={:#x} c={:#x} {:?}", m.shader_name, m.unknown_a, m.unknown_b, m.unknown_c, m.parameters);
    }
}
