//! UI format tests (UID layouts, UVD atlases, MCD messages, USM movies)
//! against the retail install. They need the game, so they are `#[ignore]`d;
//! run with `cargo test -- --include-ignored`.

use mgrr_formats::dat::Dat;
use mgrr_formats::mcd::{Mcd, McdChar, TextDecoder, COMMON_BASE};
use mgrr_formats::uid::{Uid, UidDraw};
use mgrr_formats::usm;
use mgrr_formats::uvd::Uvd;
use mgrr_vfs::Vfs;
use std::collections::{BTreeMap, HashSet};

fn vfs() -> Vfs {
    Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)")
}

/// Every DAT/DTT member with extension `ext` (nested DATs are not UI files).
fn members(vfs: &Vfs, ext: &str, mut f: impl FnMut(&str, &str, &[u8])) {
    let paths: Vec<String> = vfs.files().map(|p| p.0.to_string()).filter(|p| p.ends_with(".dat") || p.ends_with(".dtt")).collect();
    for p in &paths {
        let Ok(bytes) = vfs.read(p) else { continue };
        let Ok(dat) = Dat::parse(&bytes) else { continue };
        for e in dat.entries.iter().filter(|e| e.name.ends_with(ext)) {
            f(p, &e.name, dat.bytes(e).unwrap_or(&[]));
        }
    }
}

fn common(vfs: &Vfs) -> Mcd {
    let d = vfs.read("core/coreui.dat").unwrap();
    Mcd::parse(Dat::parse(&d).unwrap().get("MessCommon.mcd").unwrap()).unwrap()
}

#[test]
#[ignore = "needs the retail game install"]
fn all_uid_and_uvd_parse() {
    let vfs = vfs();
    let (mut ok, mut total, mut nodes, mut curves) = (0usize, 0usize, 0usize, 0usize);
    let mut kinds = BTreeMap::<&'static str, usize>::new();
    let mut ext = BTreeMap::<u32, usize>::new();
    let mut failures = Vec::new();
    // UV / texture ids per DAT (stem without language), to check references.
    let mut uv_ids = BTreeMap::<String, HashSet<u32>>::new();
    let mut uvd = (0usize, 0usize, 0usize);
    members(&vfs, ".uvd", |p, n, d| {
        uvd.1 += 1;
        match Uvd::parse(d) {
            Ok(u) => {
                uvd.0 += 1;
                uvd.2 += u.entries.len();
                uv_ids.entry(p.to_string()).or_default().extend(u.entries.iter().map(|e| e.id));
            }
            Err(e) => failures.push(format!("{p}/{n}: {e}")),
        }
    });
    let all_uv: HashSet<u32> = uv_ids.values().flatten().copied().collect();
    let (mut uv_refs, mut uv_own, mut uv_any) = (0usize, 0usize, 0usize);
    members(&vfs, ".uid", |p, n, d| {
        total += 1;
        match Uid::parse(d) {
            Ok(u) => {
                ok += 1;
                nodes += u.nodes.len();
                for node in &u.nodes {
                    curves += node.curves.len();
                    *kinds.entry(node.draw.kind_name()).or_default() += 1;
                    *ext.entry(node.extension).or_default() += 1;
                    let uv = match &node.draw {
                        UidDraw::Image(i) => i.uv,
                        UidDraw::NineGrid(g) | UidDraw::ThreeGrid(g) => g.uv,
                        _ => 0,
                    };
                    if uv != 0 {
                        uv_refs += 1;
                        uv_own += uv_ids.get(p).is_some_and(|s| s.contains(&uv)) as usize;
                        uv_any += all_uv.contains(&uv) as usize;
                    }
                }
            }
            Err(e) => failures.push(format!("{p}/{n}: {e}")),
        }
    });
    for f in failures.iter().take(30) {
        eprintln!("FAIL {f}");
    }
    eprintln!("UVD parse: {}/{} ({} entries)", uvd.0, uvd.1, uvd.2);
    eprintln!("UID parse: {ok}/{total}: {nodes} nodes, {curves} curves; draw kinds {kinds:?}; extensions {ext:?}");
    eprintln!("UV refs: {uv_refs}, in the same DAT's UVD {uv_own}, in any UVD {uv_any}");
    assert!(total > 8000 && uvd.1 > 600);
    assert!(failures.is_empty(), "{} failures", failures.len());
}

#[test]
#[ignore = "needs the retail game install"]
fn all_mcd_parse_and_decode() {
    let vfs = vfs();
    let common = common(&vfs);
    let (mut ok, mut total, mut messages, mut glyphs, mut unresolved) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut controls = BTreeMap::<u16, usize>::new();
    let mut failures = Vec::new();
    members(&vfs, ".mcd", |p, n, d| {
        total += 1;
        match Mcd::parse(d) {
            Ok(m) => {
                ok += 1;
                messages += m.messages.len();
                let local: HashSet<u32> = m.symbols.iter().map(|s| s.glyph).collect();
                let shared: HashSet<u32> = common.symbols.iter().map(|s| s.glyph).collect();
                for c in m.messages.iter().flat_map(|m| &m.paragraphs).flat_map(|p| &p.lines).flat_map(|l| &l.chars) {
                    match *c {
                        McdChar::Glyph { code, .. } => {
                            glyphs += 1;
                            let hit = if code >= COMMON_BASE { shared.contains(&((code - COMMON_BASE) as u32)) } else { local.contains(&(code as u32)) };
                            unresolved += !hit as usize;
                        }
                        McdChar::Control { code, .. } => *controls.entry(code).or_default() += 1,
                        McdChar::Space { .. } => {}
                    }
                }
            }
            Err(e) => failures.push(format!("{p}/{n}: {e}")),
        }
    });
    for f in failures.iter().take(30) {
        eprintln!("FAIL {f}");
    }
    eprintln!("MCD parse: {ok}/{total}: {messages} messages, {glyphs} glyphs ({unresolved} without a symbol), controls {controls:x?}");
    assert!(total > 2000);
    assert!(failures.is_empty(), "{} failures", failures.len());
}

/// English text decodes to the expected strings (title menu, R-00 radio).
#[test]
#[ignore = "needs the retail game install"]
fn english_text() {
    let vfs = vfs();
    let common = common(&vfs);
    let title = vfs.read("ui/ui_title_us.dat").unwrap();
    let title = Mcd::parse(Dat::parse(&title).unwrap().get("messtitle.mcd").unwrap()).unwrap();
    let dec = TextDecoder::new(&title, Some(&common));
    let text = |m: &Mcd, d: &TextDecoder, seq| d.paragraph(&m.message_by_seq(seq).unwrap().paragraphs[0]);
    assert_eq!(text(&title, &dec, 24), "PRESS ANY KEY");
    assert_eq!(text(&title, &dec, 6), "CONTINUE");
    assert_eq!(text(&title, &dec, 28), "EXIT");
    let ck = vfs.read("ckmsg/ckmsg_pa10_us.dat").unwrap();
    let ck = Mcd::parse(Dat::parse(&ck).unwrap().get("ckmsg_pa10.mcd").unwrap()).unwrap();
    let dec = TextDecoder::new(&ck, Some(&common));
    assert_eq!(text(&ck, &dec, 5), "Raiden, the limo is in trouble!");
    // Labels hash with crc32(lowercase) & 0x7FFFFFFF.
    let m = ck.message_by_label("pa10_0000").expect("pa10_0000");
    eprintln!("pa10_0000 = seq {}: {:?}", m.seq, dec.paragraph(&m.paragraphs[0]));
}

#[test]
#[ignore = "needs the retail game install"]
fn all_usm_walk() {
    let vfs = vfs();
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    for dir in ["movie", "movie_ui"] {
        if let Ok(rd) = std::fs::read_dir(vfs.root.join("GameData").join(dir)) {
            files.extend(rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|e| e == "usm")));
        }
    }
    files.sort();
    let mut failures = Vec::new();
    let (mut ok, mut chunks) = (0usize, 0usize);
    let mut streams = BTreeMap::<String, usize>::new();
    for p in &files {
        // Walk chunk headers only (the movies are up to 1.2 GB).
        use std::io::{Read, Seek, SeekFrom};
        let mut f = std::fs::File::open(p).unwrap();
        let len = f.metadata().unwrap().len();
        let mut pos = 0u64;
        let mut header = [0u8; usm::CHUNK_HEADER];
        let mut video = None;
        let r: Result<(), String> = (|| {
            while pos + usm::CHUNK_HEADER as u64 <= len {
                f.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;
                f.read_exact(&mut header).map_err(|e| e.to_string())?;
                let h = usm::UsmChunkHeader::parse(&header).map_err(|e| format!("at {pos:#x}: {e}"))?;
                if &h.stream == b"@SFV" && h.kind == 1 && video.is_none() {
                    let mut body = vec![0u8; h.total_len()];
                    f.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;
                    f.read_exact(&mut body).map_err(|e| e.to_string())?;
                    video = Some(usm::video_info(&body[h.payload_range()]).map_err(|e| e.to_string())?);
                }
                *streams.entry(String::from_utf8_lossy(&h.stream).into_owned()).or_default() += 1;
                chunks += 1;
                pos += h.total_len() as u64;
            }
            if pos != len {
                return Err(format!("trailing {} bytes", len - pos));
            }
            Ok(())
        })();
        match r {
            Ok(()) => {
                ok += 1;
                if let Some(v) = &video {
                    eprintln!("{}: {}x{} codec {} {} frames @ {:.2} fps", p.display(), v.width, v.height, v.codec, v.frames, v.framerate);
                }
            }
            Err(e) => failures.push(format!("{}: {e}", p.display())),
        }
    }
    for f in &failures {
        eprintln!("FAIL {f}");
    }
    eprintln!("USM walk: {ok}/{} files, {chunks} chunks, streams {streams:?}", files.len());
    assert!(!files.is_empty());
    assert!(failures.is_empty(), "{} failures", failures.len());
}
