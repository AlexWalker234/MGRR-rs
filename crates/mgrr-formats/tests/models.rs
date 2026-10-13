//! Model / texture tests against the retail install. They need the game, so
//! they are `#[ignore]`d; run with `cargo test -- --include-ignored`.

use mgrr_formats::dat::Dat;
use mgrr_formats::dds::{Dds, DdsFormat};
use mgrr_formats::wmb::Wmb;
use mgrr_formats::wta::TextureSet;
use mgrr_vfs::Vfs;
use std::collections::{BTreeMap, HashSet};

fn vfs() -> Vfs {
    Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)")
}

#[test]
#[ignore = "needs the retail game install"]
fn raiden_pl0100() {
    let vfs = vfs();
    let dat_bytes = vfs.read("pl/pl0100.dat").unwrap();
    let dtt_bytes = vfs.read("pl/pl0100.dtt").unwrap();
    let dat = Dat::parse(&dat_bytes).unwrap();
    let dtt = Dat::parse(&dtt_bytes).unwrap();
    let wmb = Wmb::parse(dat.get("pl0100.wmb").unwrap()).unwrap();
    let tex = TextureSet::from_wta_wtp(dat.get("pl0100.wta").unwrap(), dtt.get("pl0100.wtp").unwrap()).unwrap();

    assert_eq!(wmb.vertex_format, 0x10337);
    assert!(wmb.vertex_count() > 0);
    assert_eq!(wmb.vertex_groups.len(), 1);
    assert_eq!(wmb.vertex_groups[0].vertices.len(), 16786);
    assert_eq!(wmb.vertex_groups[0].indices.len(), 75687);
    assert_eq!(wmb.batches.len(), 25);
    assert_eq!(wmb.bones.len(), 95);
    assert_eq!(wmb.materials.len(), 15);
    assert_eq!(wmb.meshes.len(), 15);
    assert_eq!(wmb.meshes[0].name, "body");
    assert_eq!(wmb.materials[0].shader_name, "ois00_xbxeX");
    assert_eq!(tex.textures.len(), 45);
    let problems = wmb.validate();
    assert!(problems.is_empty(), "{problems:#?}");

    // Indices are relative to the batch's first vertex and stay in range.
    for b in &wmb.batches {
        let ix = wmb.batch_indices(b).unwrap();
        assert_eq!(*ix.iter().min().unwrap(), 0);
        assert_eq!(*ix.iter().max().unwrap(), b.vertex_count - 1);
        assert_eq!(wmb.batch_vertices(b).unwrap().len(), b.vertex_count as usize);
    }
    // Bone parents come before children; ids resolve through the table.
    for (i, b) in wmb.bones.iter().enumerate() {
        assert!(b.parent < i as i16);
        assert_eq!(wmb.bone_by_id(b.id), Some(i), "bone {i} id {:#x}", b.id);
    }
    // Skin weights are normalised and normals unit length.
    for v in &wmb.vertex_groups[0].vertices {
        let s: f32 = v.bone_weights.iter().sum();
        assert!((s - 1.0).abs() < 0.02, "weights sum {s}");
        let n = v.normal;
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        assert!((l - 1.0).abs() < 0.05, "normal length {l}");
    }
    // Every texture the materials use resolves in the WTA, except the ones
    // flagged as external (shared textures from other files).
    for m in &wmb.materials {
        for t in &m.textures {
            let r = wmb.textures[t.texture as usize];
            if r.flags & 0x60 != 0x60 {
                assert!(tex.get(r.id).is_some(), "material {} texture {:#x} missing", m.shader_name, r.id);
            }
        }
    }
    for t in &tex.textures {
        let d = t.parse_dds().unwrap();
        assert!(d.width > 0 && d.height > 0);
        assert!(matches!(d.format, DdsFormat::Dxt1 | DdsFormat::Dxt5));
        assert!(d.level(d.mip_count - 1).is_some());
        assert_eq!(d.decode_rgba8().unwrap().len(), (d.width * d.height * 4) as usize);
    }
}

/// Parses every WMB inside every DAT in the install and reports the success rate.
#[test]
#[ignore = "needs the retail game install"]
fn all_wmbs_parse() {
    let vfs = vfs();
    let paths: Vec<String> = vfs.files().map(|f| f.0.to_string()).filter(|p| p.ends_with(".dat")).collect();
    let (mut ok, mut total) = (0usize, 0usize);
    let mut failures = Vec::new();
    let mut formats = BTreeMap::<u32, usize>::new();
    let mut other_magic = Vec::new();
    for p in &paths {
        let Ok(bytes) = vfs.read(p) else { continue };
        let Ok(dat) = Dat::parse(&bytes) else { continue };
        for e in dat.entries.iter().filter(|e| e.name.to_ascii_lowercase().ends_with(".wmb")) {
            let Some(d) = dat.bytes(e) else { continue };
            if d.get(..4) != Some(b"WMB4") {
                // e.g. bh/bh2000.dat/em0300.wmb is an older-generation "WMB2" leftover.
                other_magic.push(format!("{p}/{} ({:?})", e.name, String::from_utf8_lossy(&d[..4.min(d.len())])));
                continue;
            }
            total += 1;
            match Wmb::parse(d) {
                Ok(w) => {
                    *formats.entry(w.vertex_format).or_default() += 1;
                    let mut problems = w.validate();
                    for (i, b) in w.bones.iter().enumerate() {
                        if w.bone_by_id(b.id) != Some(i) {
                            problems.push(format!("bone {i} id {:#x} does not translate", b.id));
                            break;
                        }
                    }
                    if problems.is_empty() {
                        ok += 1;
                    } else {
                        failures.push(format!("{p}/{}: {}", e.name, problems[..problems.len().min(3)].join("; ")));
                    }
                }
                Err(err) => failures.push(format!("{p}/{}: {err}", e.name)),
            }
        }
    }
    eprintln!("vertex formats: {formats:x?}");
    for f in &other_magic {
        eprintln!("skipped non-WMB4: {f}");
    }
    for f in &failures {
        eprintln!("FAIL {f}");
    }
    eprintln!("WMB4 parse: {ok}/{total}");
    assert!(total > 0);
    assert!(failures.is_empty(), "{} of {total} WMBs failed", failures.len());
}

/// Every WTA (with its WTP) and standalone WTB in the install parses; every
/// texture is a DDS (or, rarely in WTBs, a TGA). Also reports how many WMB
/// texture references resolve in their own WTA vs. anywhere in the install.
#[test]
#[ignore = "needs the retail game install"]
fn all_textures_parse() {
    let vfs = vfs();
    let mut total = 0usize;
    let mut failures = Vec::new();
    let mut formats = BTreeMap::<String, usize>::new();
    let mut ids = HashSet::new();
    // (flags) -> (refs, resolved in own WTA)
    let mut refs = BTreeMap::<u32, (usize, usize)>::new();
    let mut ext_ids = Vec::new();
    let mut orphans = Vec::new();
    let files: Vec<String> = vfs.files().map(|f| f.0.to_string()).collect();
    for p in &files {
        let owned: (Vec<u8>, Vec<u8>);
        let mut sets = Vec::new();
        let mut wmb_bytes: Option<&[u8]> = None;
        if p.ends_with(".wtb") {
            owned = (vfs.read(p).unwrap(), Vec::new());
            match TextureSet::from_wtb(&owned.0) {
                Ok(s) => sets.push(s),
                Err(e) => failures.push(format!("{p}: {e}")),
            }
        } else if let Some(stem) = p.strip_suffix(".dat") {
            let Ok(b) = vfs.read(p) else { continue };
            // The WTP normally lives in <same stem>.dtt. Some DLC copies
            // (wp/wpd003.dat holding wp1003.wta) use the dtt named after the member.
            let own_dtt = format!("{stem}.dtt");
            let member_dtt = Dat::parse(&b)
                .ok()
                .and_then(|d| d.find_ext("wta").map(|e| e.name.trim_end_matches(".wta").to_string()))
                .map(|n| format!("{}/{n}.dtt", stem.rsplit_once('/').map_or("", |x| x.0)));
            let (dtt_path, fallback) = if vfs.exists(&own_dtt) {
                (Some(own_dtt), false)
            } else {
                (member_dtt.filter(|d| vfs.exists(d)), true)
            };
            let dtt = dtt_path.map(|d| vfs.read(&d).unwrap()).unwrap_or_default();
            owned = (b, dtt);
            let Ok(dat) = Dat::parse(&owned.0) else { continue };
            let dtt = Dat::parse(&owned.1).ok();
            for e in dat.entries.iter().filter(|e| e.name.ends_with(".wta")) {
                let wta = dat.bytes(e).unwrap();
                let wtp_name = e.name.replace(".wta", ".wtp");
                let wtp = dtt.as_ref().and_then(|d| d.get(&wtp_name)).or_else(|| dat.get(&wtp_name)).unwrap_or(&[]);
                match TextureSet::from_wta_wtp(wta, wtp) {
                    Ok(s) => sets.push(s),
                    // e.g. pl/pl0800_us.dat: its WTA does not match the only
                    // pl0800.wtp in the install (an unused localized leftover).
                    Err(err) if fallback => orphans.push(format!("{p}/{}: {err}", e.name)),
                    Err(err) => failures.push(format!("{p}/{}: {err}", e.name)),
                }
            }
            wmb_bytes = dat.find_ext("wmb").and_then(|e| dat.bytes(e));
        } else {
            continue;
        }
        for set in &sets {
            for t in &set.textures {
                total += 1;
                ids.insert(t.id);
                let kind = match Dds::parse(t.dds) {
                    Ok(d) => format!("{:?}", d.format),
                    Err(_) if t.dds.get(..3) == Some(&[0, 0, 2]) => "TGA".to_string(),
                    Err(e) => {
                        failures.push(format!("{p} {:#x}: {e}", t.id));
                        continue;
                    }
                };
                *formats.entry(kind).or_default() += 1;
            }
        }
        if let Some(w) = wmb_bytes.and_then(|d| Wmb::parse(d).ok()) {
            for r in &w.textures {
                let e = refs.entry(r.flags).or_default();
                e.0 += 1;
                if sets.iter().any(|s| s.get(r.id).is_some()) {
                    e.1 += 1;
                } else {
                    ext_ids.push(r.id);
                }
            }
        }
    }
    let ext_found = ext_ids.iter().filter(|i| ids.contains(i)).count();
    eprintln!("texture formats: {formats:?}");
    eprintln!("WMB texture refs by flags (count, resolved in own WTA): {refs:x?}");
    eprintln!("unresolved refs found in some other WTA/WTB: {ext_found}/{}", ext_ids.len());
    for f in &orphans {
        eprintln!("orphan WTA (no matching WTP in the install): {f}");
    }
    for f in &failures {
        eprintln!("FAIL {f}");
    }
    eprintln!("textures: {} ok of {total}, {} unique ids", total - failures.len(), ids.len());
    assert!(failures.is_empty());
}


/// `pre_texture.wtb` entry 12: the final pass's `NoiseTexture` (R8G8B8).
#[test]
#[ignore = "needs the retail game install"]
fn pre_texture_noise_is_bgr8() {
    let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found");
    let dtt = vfs.read("core.dtt").unwrap();
    let dat = mgrr_formats::dat::Dat::parse(&dtt).unwrap();
    let set = mgrr_formats::wta::TextureSet::from_wtb(dat.get("pre_texture.wtb").unwrap()).unwrap();
    let t = &set.textures[12];
    assert_eq!(t.id, 0x125dfc87);
    let d = t.parse_dds().unwrap();
    assert_eq!((d.width, d.height, d.format), (128, 128, DdsFormat::Bgr8));
    assert_eq!(d.decode_rgba8().unwrap().len(), 128 * 128 * 4);
}
