use anyhow::Result;
use clap::{Parser, Subcommand};
use mgrr_formats::dat::Dat;
use mgrr_formats::dds::Dds;
use mgrr_formats::mot::Mot;
use mgrr_formats::wmb::Wmb;
use mgrr_formats::wta::{Texture, TextureSet};
use mgrr_vfs::object::ObjectFiles;
use mgrr_vfs::Vfs;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(about = "Inspect the retail MGR:R install. Extracted files stay on this PC.")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List every file in the mounted CPKs (optionally filtered by substring).
    Ls { filter: Option<String> },
    /// Print summary counts per extension.
    Stats,
    /// Count the members of every DAT/DTT in the install per extension
    /// (with the first 4 bytes seen), optionally listing paths for one extension.
    MemberStats { ext: Option<String> },
    /// Extract every member with extension `ext` from all DATs (recursing into
    /// nested DATs such as `.eff`) to `out/<vfs path>/<nested>/<name>`.
    /// Keep the output under re/ — it is game content.
    ExtractMembers { ext: String, out: PathBuf },
    /// Extract a file from the VFS to a local path.
    Extract { path: String, out: PathBuf },
    /// Extract every VFS file whose path matches a regex-free filter
    /// (substring; `^` prefix anchors at the start) into `out/<path>`.
    /// Keep the output under re/ — it is game content.
    ExtractAll { filter: String, out: PathBuf },
    /// List the members of a DAT/DTT container inside the VFS.
    Dat { path: String },
    /// Summarise the WMB4 model (+ textures) inside an object .dat.
    Model {
        path: String,
        /// Also print every material's parameter values (pixel constants from c40).
        #[arg(long)]
        params: bool,
    },
    /// Scan every WMB in the install for materials whose shader name contains
    /// `text` (case-insensitive): DAT, WMB, material index, shader, whether a
    /// mesh uses it, the slot textures and parameters (e.g. `css` cut surfaces).
    Materials { text: String },
    /// Write the bind pose of an object's model as OBJ (+ MTL and DDS files
    /// next to it). Keep the output under re/ — it is game content.
    ExportObj { path: String, out: PathBuf },
    /// Decode an object's textures (top mip, RGBA) to PNG files <id>.png.
    /// Keep the output under re/ — it is game content.
    Textures { path: String, out: PathBuf },
    /// Decode the textures of every `.wtb` inside a DAT/DTT (or a loose
    /// `.wtb`) to RGBA PNGs `<wtb>_<index>_<id>.png`.
    /// Keep the output under re/ — it is game content.
    Wtb { path: String, out: PathBuf },
    /// UI layouts of a UI DAT (e.g. `ui/ui_hud_black.dat`): one line per
    /// `.uid`, or every node of one (`hud_black0022.uid`) with its draw data,
    /// curves and states. Atlas names come from the DAT's `.uvd`.
    Uid { path: String, member: Option<String> },
    /// Messages of an MCD (DAT path + optional member, default the DAT's
    /// first `.mcd`) decoded to text; `filter` keeps messages containing it.
    Mcd { path: String, member: Option<String>, #[arg(long)] filter: Option<String> },
    /// A phase's triggers (`pha/pa50.dat`: `pa50.trg` + `.tgs`): sub-phase
    /// window, delay, condition and action trees with their parameters;
    /// sub-phase hashes printed by name from the phase's `_sub.bxm`.
    Trg { path: String },
    /// Chunk/stream summary of a movie under GameData (`movie_ui/Title_Alpha.usm`).
    Usm { path: String },
    /// Print an object's skeleton: local index, global id, parent, positions.
    Bones { path: String },
    /// List the motions (.mot) inside a DAT, or dump one motion's records.
    Mot { path: String, name: Option<String> },
    /// List the effect pack (`.eff` + `.eft`) of a DAT: EST tables with
    /// their records, texture files, models. `core` = core/coreeff.dat.
    Eff { path: String, est: Option<u32> },
    /// PART type survey: records per primitive type (`PART+0`) in the
    /// effect packs of the given DATs (comma separated; `core` =
    /// core/coreeff.dat; `all` = every DAT in the install), with the EST ids
    /// that use each type.
    EffKinds { paths: String },
    /// Field survey: histogram of one field (`fmt` b u8, c i8, h u16, s i16,
    /// u u32 hex, f f32) at byte `offset` of block slot `slot` (0 PART, 1
    /// MOVE, 2 EMIF, 3 TEX, 7 FVWK, 8 FWK, 15 MJSG ...) over the records of
    /// PART type `kind` in `paths` (`all`, `core`, comma separated DATs),
    /// with example `pack:est:record`s; kind -1000 = every type.
    EstSurvey {
        kind: i16,
        slot: usize,
        offset: usize,
        fmt: char,
        #[arg(default_value = "all")]
        paths: String,
    },
    /// Run an effect (`core:006`, `sta/ra00.dat:002`) for `frames` steps at
    /// the origin (seed `seed`) and print every object's state each `every`
    /// frames: the translated runtime's numbers (`mgrr_fx::esp`).
    FxSim {
        spec: String,
        #[arg(default_value_t = 30)]
        frames: u32,
        #[arg(long, default_value_t = 1)]
        every: u32,
        #[arg(long, default_value_t = 1)]
        seed: u32,
    },
    /// Draw types (shaders) the records of the given packs select
    /// (`0x00F5E080`): `core`, `sta/ra00.dat`, comma separated.
    FxDrawTypes { paths: String },
    /// Decode the frames of an effect texture file to PNGs (rgb + _a alpha).
    /// Keep the output under re/ — it is game content.
    EffTextures { path: String, id: u32, out: PathBuf },
    /// Print a binary XML file (.bxm / XML\0 like .gad) as text. `path` is a
    /// VFS file, or a DAT with `member` naming the file inside it.
    Bxm { path: String, member: Option<String> },
    /// List the map models of a room's `.scr` (placement, size, shaders) and
    /// the object instances of its `.ly2` (e.g. `sta/ra01.dat`).
    Room { path: String },
    /// List a loose CPK under GameData (e.g. `sound/stream.cpk`): id, offset,
    /// size and the first bytes of each entry.
    Cpk { path: String, limit: Option<usize> },
    /// Summarise the Wwise banks of a DAT (or a loose bank under GameData,
    /// e.g. `sound/Init.bnk`): media, HIRC objects by type, events with names
    /// from the Debug/sound cue lists.
    Bnk {
        path: String,
        /// Print one object (decimal id or name) in full.
        id: Option<String>,
    },
    /// Find which banks (DAT members) define events whose name contains `text`.
    BnkFind { text: String },
    /// A D3D9 shader from `GameData/shader*.dat`: constant table + disassembly
    /// (`--wgsl`: the translated WGSL). A name without an exact match lists
    /// the members containing it. Output is for local debugging only.
    Shader {
        name: String,
        #[arg(long)]
        wgsl: bool,
    },
    /// Print the interactive-music hierarchy of a bank as a tree (switches,
    /// playlists, segments with tempo/cues, tracks with clips and state
    /// layers). `root` = event or object (name or id); default: all roots.
    Music { path: String, root: Option<String> },
    /// Render an event offline to a WAV (48 kHz stereo). `banks` = comma
    /// separated DATs whose banks to load (Init.bnk is always loaded).
    /// Keep the output under re/ — it is game content.
    SoundWav {
        banks: String,
        event: String,
        out: PathBuf,
        #[arg(long, default_value_t = 4.0)]
        seconds: f32,
        /// Switch/state assignments `group=value` (names or ids).
        #[arg(long, value_delimiter = ',')]
        set: Vec<String>,
        /// Timed actions `seconds:group=value` (switch + state) or
        /// `seconds:event` (posted), e.g. `--at 10:bgm_High_Low=High`.
        #[arg(long)]
        at: Vec<String>,
        /// Events posted before `event` (e.g. `bgm_init,bgm_pstart`).
        #[arg(long, value_delimiter = ',')]
        pre: Vec<String>,
    },
}

fn bank_bytes(vfs: &Vfs, path: &str) -> Result<Vec<(String, Vec<u8>)>> {
    if path.ends_with(".bnk") {
        return Ok(vec![(path.to_string(), vfs.read_any(path)?)]);
    }
    let d = vfs.read(path)?;
    let dat = Dat::parse(&d)?;
    Ok(dat
        .entries
        .iter()
        .filter(|e| e.name.ends_with(".bnk"))
        .filter_map(|e| Some((e.name.clone(), dat.bytes(e)?.to_vec())))
        .collect())
}

/// Reads `path` from the VFS, or `member` from inside the DAT at `path`.
fn read_member(vfs: &Vfs, path: &str, member: Option<&str>) -> Result<Vec<u8>> {
    let d = vfs.read(path)?;
    Ok(match member {
        None => d,
        Some(m) => Dat::parse(&d)?.get(m).ok_or_else(|| anyhow::anyhow!("{m} not in {path}"))?.to_vec(),
    })
}

/// The `.eff` member of `path` (`core` = core/coreeff.dat) and the `.eft`
/// of the matching `.dtt`.
fn eff_pack_bytes(vfs: &Vfs, path: &str) -> Result<(Vec<u8>, Option<Vec<u8>>)> {
    let path = if path == "core" { "core/coreeff.dat" } else { path };
    let d = vfs.read(path)?;
    let dat = Dat::parse(&d)?;
    let e = dat.find_ext("eff").ok_or_else(|| anyhow::anyhow!("{path} has no .eff"))?;
    let eff = dat.bytes(e).unwrap_or(&[]).to_vec();
    let dtt = [path.replace(".dat", ".dtt"), path.replace("_us.dat", ".dtt")].into_iter().find(|p| vfs.exists(p));
    let eft = match dtt {
        // An empty `.dtt` (`pl000f.dtt`) is not a DAT: no `.eft` then.
        Some(p) => {
            let b = vfs.read(&p)?;
            Dat::parse(&b).ok().and_then(|d| d.get(&e.name.replace(".eff", ".eft")).map(<[u8]>::to_vec))
        }
        None => None,
    };
    Ok((eff, eft))
}

fn print_mot(m: &Mot) {
    use mgrr_formats::mot::Curve;
    println!(
        "{}: version {:#x} flags {:#x} {} frames ({:.2} s) {} records, +0x14 {:#x}",
        m.name,
        m.version,
        m.flags,
        m.frame_count,
        m.duration_secs(),
        m.records.len(),
        m.unknown_14
    );
    for r in &m.records {
        let c = match &r.curve {
            Curve::Constant(v) => format!("const {v:.5}"),
            Curve::Frames(v) => format!("{} frames, first {:.5} last {:.5}", v.len(), v[0], v[v.len() - 1]),
            Curve::Hermite(k) => format!(
                "{} keys @{:?} values {:?}",
                k.len(),
                k.iter().map(|k| k.frame).collect::<Vec<_>>(),
                k.iter().map(|k| (k.value * 1000.0).round() / 1000.0).collect::<Vec<_>>()
            ),
        };
        println!("  bone {:#06x} track {} enc {}  {c}", r.bone, r.track, r.encoding);
    }
}

fn dds_desc(t: &Texture) -> String {
    match Dds::parse(t.dds) {
        Ok(d) => format!("{}x{} {:?} mips={}{}", d.width, d.height, d.format, d.mip_count, if d.cubemap { " cube" } else { "" }),
        Err(_) => "not a DDS".into(),
    }
}

fn print_model(wmb: &Wmb, tex: &TextureSet, show_params: bool) {
    println!("vertex format {:#x}  layout main={:?} extra={:?}", wmb.vertex_format, wmb.layout.main, wmb.layout.extra);
    for (i, g) in wmb.vertex_groups.iter().enumerate() {
        println!("vertex group {i}: {} vertices, {} indices", g.vertices.len(), g.indices.len());
    }
    let tris: u32 = wmb.batches.iter().map(|b| b.index_count / 3).sum();
    println!(
        "{} batches ({tris} triangles), batch-data groups {:?}",
        wmb.batches.len(),
        wmb.batch_data.iter().map(|g| g.len()).collect::<Vec<_>>()
    );
    println!("\n{} meshes:", wmb.meshes.len());
    for (i, m) in wmb.meshes.iter().enumerate() {
        let verts: u32 = m
            .batch_lists
            .iter()
            .enumerate()
            .flat_map(|(g, l)| l.iter().map(move |&e| (g, e)))
            .filter_map(|(g, e)| wmb.batch_data[g].get(e as usize))
            .filter_map(|d| wmb.batches.get(d.batch as usize))
            .map(|b| b.vertex_count)
            .sum();
        println!(
            "  {i:>3} {:<24} batches/group {:?}  materials {:?}  {verts} verts",
            m.name,
            m.batch_lists.iter().map(|l| l.len()).collect::<Vec<_>>(),
            m.materials
        );
    }
    let roots = wmb.bones.iter().filter(|b| b.parent < 0).count();
    println!("\n{} bones ({roots} roots), {} bone sets (sizes {:?})", wmb.bones.len(), wmb.bone_sets.len(),
        wmb.bone_sets.iter().map(|s| s.len()).collect::<Vec<_>>());
    println!("\n{} materials:", wmb.materials.len());
    for (i, m) in wmb.materials.iter().enumerate() {
        let slots: Vec<String> = m
            .textures
            .iter()
            .map(|t| {
                let r = wmb.textures.get(t.texture as usize);
                let id = r.map_or(0, |r| r.id);
                let found = if tex.get(id).is_some() { "" } else { "(ext)" };
                format!("s{}={id:08x}{found}", t.slot)
            })
            .collect();
        println!("  {i:>3} {:<14} {} params  {}", m.shader_name, m.parameters.len(), slots.join(" "));
        if show_params {
            for (r, c) in m.parameters.chunks(4).enumerate() {
                println!("        c{:<3} {c:?}", 40 + r);
            }
        }
    }
    println!("\n{} WMB texture refs, {} textures in WTA:", wmb.textures.len(), tex.textures.len());
    let mut bytes = 0usize;
    for t in &tex.textures {
        bytes += t.dds.len();
        println!("  {:08x} flags {:08x} {:>9} bytes  {}", t.id, t.flags, t.dds.len(), dds_desc(t));
    }
    println!("  total {} KiB", bytes / 1024);
    let problems = wmb.validate();
    if !problems.is_empty() {
        println!("\nvalidation problems:");
        for p in problems {
            println!("  {p}");
        }
    }
}

fn export_obj(wmb: &Wmb, tex: &TextureSet, out: &Path) -> Result<()> {
    use std::fmt::Write as _;
    let dir = out.parent().unwrap_or(Path::new("."));
    let stem = out.file_stem().unwrap().to_string_lossy().into_owned();
    let mtl_name = format!("{stem}.mtl");
    let mut obj = String::new();
    let mut mtl = String::new();
    writeln!(obj, "# MGRR-rs export (bind pose)\nmtllib {mtl_name}")?;
    // All vertex groups, back to back; `bases[g]` = first OBJ vertex of group g.
    let mut bases = Vec::new();
    let mut n = 0usize;
    for g in &wmb.vertex_groups {
        bases.push(n);
        n += g.vertices.len();
        for v in &g.vertices {
            let [x, y, z] = v.position;
            writeln!(obj, "v {x} {y} {z}")?;
        }
        for v in &g.vertices {
            writeln!(obj, "vt {} {}", v.uv[0], 1.0 - v.uv[1])?;
        }
        for v in &g.vertices {
            let [x, y, z] = v.normal;
            writeln!(obj, "vn {x} {y} {z}")?;
        }
    }
    let mut written = std::collections::HashSet::new();
    for (mi, m) in wmb.materials.iter().enumerate() {
        writeln!(mtl, "newmtl mat{mi}_{}", m.shader_name)?;
        for t in &m.textures {
            let Some(r) = wmb.textures.get(t.texture as usize) else { continue };
            let Some(tx) = tex.get(r.id) else { continue };
            let file = format!("{stem}_{:08x}.dds", r.id);
            if written.insert(r.id) {
                std::fs::write(dir.join(&file), tx.dds)?;
            }
            match t.slot {
                0 => writeln!(mtl, "map_Kd {file}")?,
                2 => writeln!(mtl, "map_Bump {file}")?,
                _ => writeln!(mtl, "# slot {} {file}", t.slot)?,
            }
        }
    }
    let mut faces = 0usize;
    for m in &wmb.meshes {
        for (g, list) in m.batch_lists.iter().enumerate() {
            if list.is_empty() {
                continue;
            }
            writeln!(obj, "o {}_g{g}", m.name)?;
            for &e in list {
                let Some(d) = wmb.batch_data[g].get(e as usize) else { continue };
                let Some(b) = wmb.batches.get(d.batch as usize) else { continue };
                let Some(ix) = wmb.batch_indices(b) else { continue };
                let shader = wmb.materials.get(d.material as usize).map_or("", |m| m.shader_name.as_str());
                writeln!(obj, "usemtl mat{}_{shader}", d.material)?;
                let base = bases[b.vertex_group as usize] + b.vertex_start as usize + 1;
                for t in ix.as_chunks::<3>().0 {
                    let [a, b2, c] = [t[0], t[1], t[2]].map(|i| i as usize + base);
                    writeln!(obj, "f {a}/{a}/{a} {b2}/{b2}/{b2} {c}/{c}/{c}")?;
                    faces += 1;
                }
            }
        }
    }
    std::fs::write(out, obj)?;
    std::fs::write(dir.join(&mtl_name), mtl)?;
    println!("wrote {} ({n} vertices, {faces} triangles, {} textures)", out.display(), written.len());
    Ok(())
}

fn print_rules(ind: &str, rules: &[mgrr_formats::bnk::TransitionRule]) {
    for r in rules {
        println!(
            "{ind}  rule {} -> {}: sync {} fade out {}ms@{} post-exit {} | in {}ms@{} entry {} pre-entry {} jump {}{}",
            r.src as i32,
            r.dst as i32,
            r.src_rule.sync_type,
            r.src_rule.fade.time_ms,
            r.src_rule.fade.offset_ms,
            r.src_rule.play_post_exit,
            r.dst_rule.fade.time_ms,
            r.dst_rule.fade.offset_ms,
            r.dst_rule.entry_type,
            r.dst_rule.play_pre_entry,
            r.dst_rule.jump_to,
            r.transition.as_ref().map_or(String::new(), |t| format!(" via {}", t.segment))
        );
    }
}

fn print_music(objs: &std::collections::HashMap<u32, &mgrr_formats::bnk::HircObject>, names: &mgrr_audio::Names, id: u32, depth: usize) {
    use mgrr_formats::bnk::{HircKind, PlaylistItem};
    let ind = "  ".repeat(depth);
    let Some(o) = objs.get(&id) else {
        println!("{ind}{} (not in this bank)", names.label(id));
        return;
    };
    let states = |n: &mgrr_formats::bnk::NodeBase| {
        n.state_groups
            .iter()
            .flat_map(|g| {
                g.states.iter().map(move |(s, inst)| {
                    let v = match objs.get(inst).map(|o| &o.kind) {
                        Some(HircKind::State(p)) => p.iter().map(|p| format!("p{}={}", p.id, p.f32())).collect::<Vec<_>>().join(","),
                        _ => "?".into(),
                    };
                    format!("{}={}:{v}(sync {})", names.label(g.group_id), names.label(*s), g.sync_type)
                })
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let vol = |n: &mgrr_formats::bnk::NodeBase| n.prop(mgrr_formats::bnk::prop::VOLUME).unwrap_or(0.0);
    match &o.kind {
        HircKind::MusicSwitch(s) => {
            let m = &s.music.meter;
            println!(
                "{ind}switch {id} on {} {} (default {}) tempo {} {}/{} vol {:+} {} stingers {} rules",
                if s.group_type == 1 { "state" } else { "switch" },
                names.label(s.group_id),
                names.label(s.default_switch),
                m.tempo,
                m.beats_per_bar,
                m.beat_value,
                vol(&s.music.node),
                s.music.stingers.len(),
                s.rules.len()
            );
            print_rules(&ind, &s.rules);
            for (sw, child) in &s.switches {
                println!("{ind}  [{}]", names.label(*sw));
                print_music(objs, names, *child, depth + 2);
            }
        }
        HircKind::MusicRanSeq(s) => {
            println!("{ind}playlist {id} vol {:+} {} rules", vol(&s.music.node), s.rules.len());
            print_rules(&ind, &s.rules);
            fn item(objs: &std::collections::HashMap<u32, &mgrr_formats::bnk::HircObject>, names: &mgrr_audio::Names, it: &PlaylistItem, depth: usize) {
                let ind = "  ".repeat(depth);
                if it.children.is_empty() {
                    println!("{ind}item {} loop {} weight {}", it.id, it.loop_count, it.weight);
                    print_music(objs, names, it.segment, depth + 1);
                } else {
                    println!("{ind}group {} type {} loop {} ({} children)", it.id, it.rs_type, it.loop_count, it.children.len());
                    for c in &it.children {
                        item(objs, names, c, depth + 1);
                    }
                }
            }
            item(objs, names, &s.playlist, depth + 1);
        }
        HircKind::MusicSegment(s) => {
            let m = &s.music.meter;
            println!(
                "{ind}segment {id} {:.0} ms, cues {:?}, tempo {} {}/{}{} vol {:+}",
                s.duration_ms,
                s.markers.iter().map(|k| k.position_ms.round()).collect::<Vec<_>>(),
                m.tempo,
                m.beats_per_bar,
                m.beat_value,
                if s.music.meter_override { "" } else { " (inherited)" },
                vol(&s.music.node)
            );
            for c in &s.music.children {
                print_music(objs, names, *c, depth + 1);
            }
        }
        HircKind::MusicTrack(t) => {
            let src: Vec<String> = t.sources.iter().map(|s| format!("{} st{} file {} mem {}", names.label(s.source_id), s.stream_type, s.file_id, s.in_memory_size)).collect();
            println!("{ind}track {id} type {} vol {:+} sources [{}] {}", t.track_type, vol(&t.node), src.join(", "), states(&t.node));
            for c in &t.clips {
                println!(
                    "{ind}  clip sub {} src {} at {:.0} trim {:.0}/{:.0} dur {:.0} -> {:.0}..{:.0} ms",
                    c.sub_track,
                    c.source_id,
                    c.play_at_ms,
                    c.begin_trim_ms,
                    c.end_trim_ms,
                    c.source_duration_ms,
                    c.start_ms(),
                    c.end_ms()
                );
            }
            for a in &t.automation {
                println!("{ind}  automation clip {} kind {} {:?}", a.clip, a.kind, a.points.iter().map(|p| (p.from, p.to)).collect::<Vec<_>>());
            }
        }
        _ => println!("{ind}{} type {}", names.label(id), o.type_id()),
    }
}

/// `mgrr-tool uid`: layouts of a UI DAT, or one layout in full.
fn cmd_uid(vfs: &Vfs, path: &str, member: Option<&str>) -> Result<()> {
    use mgrr_formats::uid::{Uid, UidDraw};
    let d = vfs.read(path)?;
    let dat = Dat::parse(&d)?;
    let uvd = dat.find_ext("uvd").and_then(|e| mgrr_formats::uvd::Uvd::parse(dat.bytes(e)?).ok()).unwrap_or_default();
    let uv_name = |id: u32| uvd.entry(id).map_or_else(|| format!("{id:08x}"), |e| e.name.clone());
    let fmt3 = |v: [f32; 3]| format!("({:.1} {:.1} {:.1})", v[0], v[1], v[2]);
    let fmt4 = |v: [f32; 4]| format!("({:.2} {:.2} {:.2} {:.2})", v[0], v[1], v[2], v[3]);
    let draw = |n: &UidDraw| -> String {
        match n {
            UidDraw::None => String::new(),
            UidDraw::Locator(l) => format!("-> {}{:04x}.uid param {}", l.layout, l.uid, l.param),
            UidDraw::Image(i) => format!(
                "{} {}x{} align {:?} blend {} tex {} crop {:?}{}",
                uv_name(i.uv),
                i.size[0],
                i.size[1],
                i.align,
                i.blend,
                i.tex_mode,
                i.crop,
                if i.use_uv_size { " uv-size" } else { "" }
            ),
            UidDraw::NineGrid(g) | UidDraw::ThreeGrid(g) => format!(
                "{} {}x{} border {:?} align {:?} blend {} tex {}",
                uv_name(g.uv),
                g.size[0],
                g.size[1],
                g.border,
                g.align,
                g.blend,
                g.tex_mode
            ),
            UidDraw::Message(m) => format!(
                "mess{}.mcd {} {:08x} align {:?} spacing {}{} bytes {:?} passes (mode, blend, size, colour) {:?} shadow {:?}",
                m.layout,
                if m.by_event { "event" } else { "seq" },
                m.message,
                m.align,
                m.spacing,
                if m.animate_params { " (animated)" } else { "" },
                m.bytes,
                m.effects.iter().map(|e| (e.mode, e.kind, e.size, e.color)).collect::<Vec<_>>(),
                mgrr_formats::uid::shadow_offset(m.tail)
            ),
            UidDraw::Text(t) => format!(
                "font {} align {:?} spacing {} passes (mode, blend, size, colour) {:?} shadow {:?}",
                t.font,
                t.align,
                t.spacing,
                t.effects.iter().map(|e| (e.mode, e.kind, e.size, e.color)).collect::<Vec<_>>(),
                mgrr_formats::uid::shadow_offset(t.tail)
            ),
            UidDraw::Mask { mode, values } => format!("mask {mode:?} {values:x?}"),
            UidDraw::Hit(v) => format!("hit {v:x?}"),
        }
    };
    for e in dat.entries.iter().filter(|e| e.name.ends_with(".uid")) {
        if member.is_some_and(|m| m != e.name) {
            continue;
        }
        let u = Uid::parse(dat.bytes(e).unwrap_or(&[]))?;
        if member.is_none() {
            let roots: Vec<String> = u
                .nodes
                .iter()
                .filter(|n| n.parent < 0)
                .map(|n| format!("({:.0},{:.0})", n.position[0], n.position[1]))
                .collect();
            println!("{:<20} {:>3} nodes {:>2} states, roots at {}", e.name, u.nodes.len(), u.states.len(), roots.join(" "));
            continue;
        }
        println!("{}: {} nodes, frame time {:.4}, timeline {:.2} s", e.name, u.nodes.len(), u.frame_time, u.duration());
        for (i, n) in u.nodes.iter().enumerate() {
            println!(
                "{:indent$}{i:>3} {:<8} id {:>3} parent {:>3}{} pos {} rot {} scale {} color {} color2 {} grad {} layer {} u54 {} noise {} ext {} {}",
                "",
                n.draw.kind_name(),
                n.id,
                n.parent,
                if n.visible { "" } else { " hidden" },
                fmt3(n.position),
                fmt3(n.rotation),
                fmt3(n.scale),
                fmt4(n.color),
                fmt4(n.color2),
                n.gradient,
                n.layer,
                n.unknown_54,
                n.noise.iter().enumerate().filter(|(_, z)| z.is_active()).map(|(k, z)| format!("{k}:{:.2}s/{}x{:.2}", z.duration, z.steps, z.amplitude)).collect::<Vec<_>>().join(","),
                if n.extension != 0 { format!("{} {:?}", n.extension, n.extension_data) } else { "0".into() },
                draw(&n.draw),
                indent = n.depth as usize * 2
            );
            for c in &n.curves {
                let (a, b) = (c.keys.first().map_or(0.0, |k| k.0), c.keys.last().map_or(0.0, |k| k.0));
                println!(
                    "{:indent$}      curve ch {:>2}: {} keys {a:.3}..{b:.3} s, {:.3} -> {:.3}{}",
                    "",
                    c.channel,
                    c.keys.len(),
                    c.sample(a).unwrap_or(0.0),
                    c.sample(b).unwrap_or(0.0),
                    if c.looped { " loop" } else { "" },
                    indent = n.depth as usize * 2
                );
                // MGRR_UID_SAMPLES=1: the curve every 50 ms over its keys.
                if std::env::var_os("MGRR_UID_SAMPLES").is_some() && b > a {
                    let s: Vec<String> = (0..=((b - a) / 0.05).ceil() as usize).map(|i| a + i as f32 * 0.05).map(|t| format!("{t:.2}:{:.2}", c.sample(t).unwrap_or(0.0))).collect();
                    println!("{:indent$}        {}", "", s.join(" "), indent = n.depth as usize * 2);
                }
            }
        }
        for s in &u.states {
            println!("state {:>2}: {:.3}..{:.3} s{} nodes {:?}", s.index, s.start, s.end, if s.looped { " loop" } else { "" }, s.nodes);
        }
    }
    Ok(())
}

/// `mgrr-tool shader`: CTAB + disassembly (+ WGSL) of one shader member.
fn shader_cmd(vfs: &Vfs, name: &str, wgsl: bool) -> Result<()> {
    use mgrr_d3d9::{ConstantTable, Shader};
    let want = name.to_ascii_lowercase();
    let mut matches = Vec::new();
    for file in ["shader.dat", "shader2.dat", "shadereff.dat"] {
        let data = vfs.read_any(file)?;
        let dat = Dat::parse(&data)?;
        for e in &dat.entries {
            let n = e.name.to_ascii_lowercase();
            if n == want || n.rsplit_once('.').is_some_and(|(stem, _)| stem == want) {
                let bytes = dat.bytes(e).ok_or_else(|| anyhow::anyhow!("bad entry"))?;
                let sh = Shader::parse(bytes)?;
                println!("// {file}/{} ({} bytes, {})", e.name, bytes.len(), sh.profile());
                if let Some(c) = sh.ctab_bytes() {
                    let t = ConstantTable::parse(c)?;
                    println!("// creator {:?} target {:?}", t.creator, t.target);
                    for k in &t.constants {
                        println!(
                            "//   {:<28} {:?} {}..{} ({:?} {}x{} [{}]){}",
                            k.name,
                            k.set,
                            k.register,
                            k.register + k.count,
                            k.class,
                            k.rows,
                            k.columns,
                            k.elements,
                            k.default.as_ref().map(|d| format!(" default {d:?}")).unwrap_or_default()
                        );
                    }
                }
                print!("{}", mgrr_d3d9::disasm::disassemble(&sh));
                if wgsl {
                    match mgrr_d3d9::wgsl::translate_standalone(&sh) {
                        Ok(s) => println!("{s}"),
                        Err(err) => println!("// WGSL translation failed: {err}"),
                    }
                }
                return Ok(());
            }
            if n.contains(&want) {
                matches.push(format!("{file}/{}", e.name));
            }
        }
    }
    for m in &matches {
        println!("{m}");
    }
    if matches.is_empty() {
        anyhow::bail!("no shader member matches {name}");
    }
    Ok(())
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let cli = Cli::parse();
    let vfs = Vfs::open_default()?;
    match cli.cmd {
        Cmd::Shader { name, wgsl } => shader_cmd(&vfs, &name, wgsl)?,
        Cmd::Ls { filter } => {
            for (p, a, e) in vfs.files() {
                if filter.as_deref().is_none_or(|f| p.contains(f)) {
                    println!(
                        "{p}\t{}\t{}{}",
                        e.extract_size,
                        a.file_name().unwrap().to_string_lossy(),
                        if e.is_compressed() { "\tz" } else { "" }
                    );
                }
            }
        }
        Cmd::Bnk { path, id } => {
            use mgrr_formats::bnk::{Bank, HircKind};
            let names = mgrr_audio::Names::load(&vfs);
            for (name, bytes) in bank_bytes(&vfs, &path)? {
                let bank = Bank::parse(&bytes)?;
                let h = &bank.header;
                println!("{name}: version {} id {:#x} language {} | {} media, {} HIRC objects", h.version, h.id, h.language, bank.media.len(), bank.hirc.len());
                if let Some(q) = &id {
                    let want = names.resolve(q);
                    for o in bank.hirc.iter().filter(|o| o.id == want) {
                        println!("{} = {:#?}", names.label(o.id), o);
                    }
                    continue;
                }
                let mut types = std::collections::BTreeMap::<u8, usize>::new();
                for o in &bank.hirc {
                    *types.entry(o.type_id()).or_default() += 1;
                }
                println!("  objects by type {types:?}");
                let mut modes = std::collections::BTreeMap::<(u8, u8, bool, bool), usize>::new();
                for o in &bank.hirc {
                    if let HircKind::RanSeq(c) = &o.kind {
                        *modes.entry((c.mode, c.random_mode, c.continuous, c.reset_playlist_at_each_play)).or_default() += 1;
                    }
                }
                println!("  random/sequence containers by (mode, random mode, continuous, reset playlist): {modes:?}");
                let obj = |id: u32| bank.hirc.iter().find(|o| o.id == id);
                for o in &bank.hirc {
                    let HircKind::Event(actions) = &o.kind else { continue };
                    let mut desc = Vec::new();
                    for a in actions {
                        if let Some(HircKind::Action(act)) = obj(*a).map(|o| &o.kind) {
                            let t = obj(act.target).map_or("ext".to_string(), |t| format!("type {}", t.type_id()));
                            desc.push(format!("{:#06x}->{} ({t})", act.kind, names.label(act.target)));
                        }
                    }
                    println!("  event {:>10} {:<44} {}", o.id, names.name(o.id).unwrap_or("?"), desc.join(", "));
                }
            }
        }
        Cmd::Music { path, root } => {
            use mgrr_formats::bnk::{Bank, HircKind};
            let names = mgrr_audio::Names::load(&vfs);
            for (name, bytes) in bank_bytes(&vfs, &path)? {
                let bank = Bank::parse(&bytes)?;
                let objs: std::collections::HashMap<u32, &mgrr_formats::bnk::HircObject> = bank.hirc.iter().map(|o| (o.id, o)).collect();
                println!("{name}");
                let roots: Vec<u32> = match &root {
                    Some(r) => {
                        let id = names.resolve(r);
                        match objs.get(&id).map(|o| &o.kind) {
                            Some(HircKind::Event(actions)) => actions
                                .iter()
                                .filter_map(|a| match objs.get(a).map(|o| &o.kind) {
                                    Some(HircKind::Action(act)) => {
                                        if let Some((g, v)) = act.group_value() {
                                            println!("  action {:#06x} {} = {}", act.kind, names.label(g), names.label(v));
                                        } else {
                                            println!("  action {:#06x} -> {} props {:?} params {:02x?}", act.kind, names.label(act.target), act.props, act.params);
                                        }
                                        (act.kind == 0x0403).then_some(act.target)
                                    }
                                    _ => None,
                                })
                                .collect(),
                            _ => vec![id],
                        }
                    }
                    None => bank
                        .hirc
                        .iter()
                        .filter(|o| o.music().is_some() && !objs.contains_key(&o.music().unwrap().node.parent))
                        .map(|o| o.id)
                        .collect(),
                };
                for r in roots {
                    print_music(&objs, &names, r, 1);
                }
            }
        }
        Cmd::BnkFind { text } => {
            use mgrr_formats::bnk::{Bank, HircKind};
            let names = mgrr_audio::Names::load(&vfs);
            let paths: Vec<String> = vfs.files().map(|f| f.0.to_string()).filter(|p| p.ends_with(".dat")).collect();
            for p in paths {
                let Ok(banks) = bank_bytes(&vfs, &p) else { continue };
                for (bn, b) in banks {
                    let Ok(bank) = Bank::parse(&b) else { continue };
                    for o in &bank.hirc {
                        if matches!(o.kind, HircKind::Event(_)) {
                            if let Some(n) = names.name(o.id).filter(|n| n.contains(&text)) {
                                println!("{p}/{bn}\t{}\t{n}", o.id);
                            }
                        }
                    }
                }
            }
        }
        Cmd::SoundWav { banks, event, out, seconds, set, at, pre } => {
            let mut e = mgrr_audio::SoundEngine::from_install(&vfs)?;
            e.verbose = true;
            for b in banks.split(',').filter(|s| !s.is_empty()) {
                if b.ends_with(".bnk") {
                    e.load_bank(b, vfs.read_any(b)?)?;
                } else {
                    e.load_dat_banks(&vfs, b)?;
                }
            }
            for s in &set {
                let (g, v) = s.split_once('=').ok_or_else(|| anyhow::anyhow!("--set group=value"))?;
                let (g, v) = (e.names.resolve(g), e.names.resolve(v));
                e.set_switch(0, g, v);
                e.set_state(g, v);
            }
            for p in &pre {
                e.post_event_name(p, 0);
            }
            if !e.post_event_name(&event, 0) {
                anyhow::bail!("event {event} not found in {:?}", e.bank_names());
            }
            let mut timed: Vec<(f32, String)> = at
                .iter()
                .map(|a| {
                    let (t, what) = a.split_once(':').ok_or_else(|| anyhow::anyhow!("--at seconds:what"))?;
                    Ok((t.parse::<f32>()?, what.to_string()))
                })
                .collect::<Result<_>>()?;
            timed.sort_by(|a, b| a.0.total_cmp(&b.0));
            let ticks = (seconds * 60.0).ceil() as usize;
            let mut buf = Vec::with_capacity(ticks * mgrr_audio::FRAMES_PER_TICK * 2);
            let mut k = 0;
            for tick in 0..ticks {
                let t = tick as f32 / 60.0;
                while k < timed.len() && timed[k].0 <= t {
                    let what = &timed[k].1;
                    if let Some((g, v)) = what.split_once('=') {
                        let (g, v) = (e.names.resolve(g), e.names.resolve(v));
                        e.set_switch(0, g, v);
                        e.set_state(g, v);
                    } else {
                        e.post_event_name(what, 0);
                    }
                    k += 1;
                }
                buf.extend(e.render_ticks(1));
            }
            for m in e.music_log() {
                println!("  {:7.3}s {}", m.at as f64 / mgrr_audio::OUTPUT_RATE as f64, m.what);
            }
            let rms = (buf.iter().map(|s| s * s).sum::<f32>() / buf.len().max(1) as f32).sqrt();
            let peak = buf.iter().fold(0.0f32, |a, s| a.max(s.abs()));
            mgrr_audio::wav::write_wav(&out, mgrr_audio::OUTPUT_RATE, 2, &buf)?;
            println!("wrote {} ({seconds} s, rms {rms:.4}, peak {peak:.3}); {:?}", out.display(), e.stats);
        }
        Cmd::Cpk { path, limit } => {
            let c = vfs.open_loose_cpk(&path)?;
            println!("{} entries", c.cpk.entries.len());
            for e in c.cpk.entries.iter().take(limit.unwrap_or(usize::MAX)) {
                let d = c.read_entry(e)?;
                let head: String = d.iter().take(16).map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ");
                println!("{}\t{}\t{:#x}\t{}\t{head}", e.path, e.id, e.offset, e.size);
            }
        }
        Cmd::Stats => {
            let mut m = std::collections::BTreeMap::<String, (usize, u64)>::new();
            for (p, _, e) in vfs.files() {
                let ext = p.rsplit_once('.').map(|x| x.1).unwrap_or("").to_string();
                let s = m.entry(ext).or_default();
                s.0 += 1;
                s.1 += e.extract_size;
            }
            for (k, (n, sz)) in m {
                println!("{k:>8} {n:>6} files {:>10} KiB", sz / 1024);
            }
        }
        Cmd::MemberStats { ext } => {
            let mut m = std::collections::BTreeMap::<String, (usize, u64, std::collections::BTreeSet<String>)>::new();
            for (p, _, _) in vfs.files() {
                if !(p.ends_with(".dat") || p.ends_with(".dtt") || p.ends_with(".eff") || p.ends_with(".evn")) {
                    continue;
                }
                let Ok(d) = vfs.read(p) else { continue };
                let Ok(dat) = Dat::parse(&d) else { continue };
                for e in &dat.entries {
                    let x = e.name.rsplit_once('.').map(|x| x.1).unwrap_or("").to_string();
                    let b = dat.bytes(e).unwrap_or(&[]);
                    if ext.as_deref() == Some(x.as_str()) {
                        println!("{p}\t{}\t{}", e.name, e.size);
                    }
                    let s = m.entry(x).or_default();
                    s.0 += 1;
                    s.1 += e.size as u64;
                    if s.2.len() < 4 {
                        let magic: String = b.iter().take(4).map(|&c| if c.is_ascii_graphic() { c as char } else { '.' }).collect();
                        s.2.insert(magic);
                    }
                }
            }
            if ext.is_none() {
                for (k, (n, sz, magics)) in m {
                    println!("{k:>12} {n:>6} members {:>10} KiB  {:?}", sz / 1024, magics);
                }
            }
        }
        Cmd::Materials { text } => {
            let needle = text.to_ascii_lowercase();
            let mut hits = 0usize;
            for (p, _, _) in vfs.files() {
                if !p.ends_with(".dat") {
                    continue;
                }
                let Ok(d) = vfs.read(p) else { continue };
                let Ok(dat) = Dat::parse(&d) else { continue };
                for e in dat.entries.iter().filter(|e| e.name.ends_with(".wmb")) {
                    let Some(b) = dat.bytes(e) else { continue };
                    let Ok(wmb) = mgrr_formats::wmb::Wmb::parse(b) else { continue };
                    for (i, m) in wmb.materials.iter().enumerate() {
                        if !m.shader_name.to_ascii_lowercase().contains(&needle) {
                            continue;
                        }
                        hits += 1;
                        let used = wmb.meshes.iter().any(|me| me.materials.iter().any(|&x| x as usize == i));
                        let slots: Vec<String> = m
                            .textures
                            .iter()
                            .map(|t| format!("s{}={:08x}", t.slot, wmb.textures.get(t.texture as usize).map_or(0, |r| r.id)))
                            .collect();
                        println!(
                            "{p}\t{}\tmat {i}/{}\t{}\t{}\t{}\t{:?}",
                            e.name,
                            wmb.materials.len(),
                            m.shader_name,
                            if used { "used" } else { "unused" },
                            slots.join(" "),
                            m.parameters
                        );
                    }
                }
            }
            println!("{hits} materials");
        }
        Cmd::ExtractMembers { ext, out } => {
            fn walk(d: &[u8], dir: &Path, ext: &str, n: &mut usize) -> Result<()> {
                let Ok(dat) = Dat::parse(d) else { return Ok(()) };
                for e in &dat.entries {
                    let b = dat.bytes(e).unwrap_or(&[]);
                    if e.name.rsplit_once('.').is_some_and(|x| x.1 == ext) {
                        std::fs::create_dir_all(dir)?;
                        std::fs::write(dir.join(&e.name), b)?;
                        *n += 1;
                    } else if b.starts_with(b"DAT\0") {
                        walk(b, &dir.join(&e.name), ext, n)?;
                    }
                }
                Ok(())
            }
            let mut n = 0;
            let paths: Vec<String> = vfs.files().map(|(p, _, _)| p.to_string()).collect();
            for p in paths {
                if p.ends_with(".dat") || p.ends_with(".dtt") || p.ends_with(".eff") || p.ends_with(".evn") {
                    let d = vfs.read(&p)?;
                    walk(&d, &out.join(&p), &ext, &mut n)?;
                }
            }
            println!("extracted {n} .{ext} members to {}", out.display());
        }
        Cmd::FxDrawTypes { paths } => {
            let mut lib = mgrr_fx::EffectLibrary::load_core(&vfs)?;
            let mut counts: std::collections::BTreeMap<(u16, i16), (u32, Vec<String>)> = Default::default();
            for p in paths.split(',') {
                let pid = if p == "core" { mgrr_fx::CORE_PACK } else { lib.add_dat(&vfs, p)?.ok_or_else(|| anyhow::anyhow!("{p}: no effects"))? };
                for d in &lib.packs[pid].effects {
                    for (i, r) in d.records.iter().enumerate() {
                        let b = mgrr_fx::esp::Blocks::object(&r.raw);
                        let s = mgrr_fx::esp::Spawn { matrix: glam::Mat4::IDENTITY, seed: 1, bone: -2, bone_matrix: None, frames: r.frames as u32, inst_scale: 1.0 };
                        let o = mgrr_fx::esp::Esp::init(&b, &s);
                        let e = counts.entry((o.draw_type, r.part.kind)).or_default();
                        e.0 += 1;
                        if e.1.len() < 4 {
                            e.1.push(format!("{p}:{:03}/{i}", d.id));
                        }
                    }
                }
            }
            for ((t, k), (n, ex)) in counts {
                let name = mgrr_fx::esp::DRAW_SHADERS.get(t as usize).copied().unwrap_or("?");
                println!("draw {t:#04x} {name:<40} kind {k:>3}: {n:>5}  e.g. {}", ex.join(" "));
            }
        }
        Cmd::FxSim { spec, frames, every, seed } => {
            let mut lib = mgrr_fx::EffectLibrary::load_core(&vfs)?;
            let (pack, id) = lib.resolve(&vfs, &spec)?;
            let mut fx = mgrr_fx::EffectInstance::new(&lib, pack, id, glam::Mat4::IDENTITY, seed).ok_or_else(|| anyhow::anyhow!("no effect"))?;
            let view = mgrr_fx::ViewInfo {
                view_proj: glam::Mat4::IDENTITY,
                eye: glam::Vec3::new(0.0, 1.0, 6.0),
                forward: glam::Vec3::new(0.0, 0.0, -1.0),
                right: glam::Vec3::X,
                up: glam::Vec3::Y,
                sun: None,
            };
            for f in 0..frames {
                fx.step(&lib, 1.0, Some(&view));
                if f % every == 0 {
                    println!("== frame {f}");
                    print!("{}", fx.debug_dump());
                }
            }
        }
        Cmd::Eff { path, est } => {
            let (eff, eft) = eff_pack_bytes(&vfs, &path)?;
            let pack = mgrr_formats::eff::EffPack::parse(&eff, eft.as_deref())?;
            println!(
                "{path}: {} EST/SST, {} texture files, {} models (header lists {:?})",
                pack.ests.len(),
                pack.textures.len(),
                pack.models.len(),
                pack.header_counts
            );
            for e in &pack.ests {
                if est.is_some_and(|id| id != e.id) {
                    continue;
                }
                let t = mgrr_formats::est::Est::parse(e.data)?;
                let kinds: Vec<i16> = t.records.iter().filter_map(|r| r.part().map(|p| p.kind)).collect();
                println!("  {:03}.{} {} records, PART types {kinds:?}", e.id, if e.sst { "sst" } else { "est" }, t.records.len());
                if est.is_some() {
                    for (i, r) in t.records.iter().enumerate() {
                        let tags: Vec<String> = r.blocks.iter().map(|b| String::from_utf8_lossy(&b.tag).trim().to_string()).collect();
                        println!("    {i:>2} {:?}", r.part());
                        println!("       {:?}", r.texture());
                        println!("       {:?}", r.emitter());
                        if std::env::var_os("MGRR_EFF_FULL").is_some() {
                            println!("       {:?}", r.movement());
                            println!("       FWK {:?} FVWK {:?}", r.free_work().map(|f| f.shorts), r.free_vec_work().map(|v| v[..8].to_vec()));
                        }
                        if std::env::var_os("MGRR_EFF_MOVE").is_some() {
                            println!("       {:?}", r.movement());
                            for b in &r.blocks {
                                if matches!(&b.tag, b"RTSA" | b"PSSA" | b"SZSA" | b"FVWK" | b"FWK ") {
                                    let f: Vec<String> = b.data.as_chunks::<4>().0.iter().map(|w| {
                                        let v = f32::from_le_bytes(*w);
                                        let u = u32::from_le_bytes(*w);
                                        if v.is_finite() && (v == 0.0 || v.abs() > 1e-6 && v.abs() < 1e7) { format!("{v}") } else { format!("{u:#x}") }
                                    }).collect();
                                    println!("       {} {}", String::from_utf8_lossy(&b.tag), f.join(" "));
                                }
                            }
                        }
                        println!("       blocks {tags:?}");
                    }
                }
            }
            for t in &pack.textures {
                let n = mgrr_formats::wta::Wta::parse(t.wta).map(|w| w.entries.len()).unwrap_or(0);
                println!("  tex {:03}: {n} frames, wtp {} bytes", t.id, t.wtp.map_or(0, <[u8]>::len));
            }
            for m in &pack.models {
                let members: Vec<String> = mgrr_formats::dat::Dat::parse(m.dat).map(|d| d.entries.iter().map(|e| e.name.clone()).collect()).unwrap_or_default();
                println!("  model {:04x}: dat {} bytes, dtt {} bytes, members {members:?}", m.id, m.dat.len(), m.dtt.map_or(0, <[u8]>::len));
                // Batches (the jack module's index range, `0x009F6260`) and
                // their materials' shaders.
                if let Some(wmb) = mgrr_formats::dat::Dat::parse(m.dat).ok().and_then(|d| d.find_ext("wmb").and_then(|e| d.bytes(e)).and_then(|b| mgrr_formats::wmb::Wmb::parse(b).ok())) {
                    for (i, b) in wmb.batches.iter().enumerate() {
                        println!("        batch {i}: {b:?}");
                    }
                    for (i, mat) in wmb.materials.iter().enumerate() {
                        println!("        material {i}: {} {:?}", mat.shader_name, mat.textures);
                    }
                }
                let file = mgrr_fx::ModelFile { id: m.id, dat: m.dat.to_vec(), dtt: m.dtt.unwrap_or(&[]).to_vec() };
                if let Some(mesh) = file.mesh() {
                    let (lo, hi) = mesh.positions.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([lo[0].min(p[0]), lo[1].min(p[1]), lo[2].min(p[2])], [hi[0].max(p[0]), hi[1].max(p[1]), hi[2].max(p[2])]));
                    let (ul, uh) = mesh.uvs.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]));
                    println!("        {} verts {} tris, bounds {lo:.2?}..{hi:.2?}, uv {ul:.2?}..{uh:.2?}", mesh.positions.len(), mesh.indices.len() / 3);
                    if std::env::var_os("MGRR_EFF_FULL").is_some() {
                        for i in (0..mesh.positions.len()).step_by((mesh.positions.len() / 12).max(1)) {
                            println!("          v{i}: pos {:.2?} uv {:.2?} col {:.2?}", mesh.positions[i], mesh.uvs[i], mesh.colors[i]);
                        }
                    }
                }
            }
        }
        Cmd::EffKinds { paths } => {
            use std::collections::BTreeMap;
            let list: Vec<String> = if paths == "all" {
                vfs.files().map(|f| f.0.to_string()).filter(|p| p.ends_with(".dat")).collect()
            } else {
                paths.split(',').map(str::to_string).collect()
            };
            let mut total = BTreeMap::<i16, usize>::new();
            for path in &list {
                let Ok((eff, eft)) = eff_pack_bytes(&vfs, path) else { continue };
                if eff.is_empty() {
                    continue;
                }
                let Ok(pack) = mgrr_formats::eff::EffPack::parse(&eff, eft.as_deref()) else { continue };
                let mut kinds = BTreeMap::<i16, (usize, Vec<String>)>::new();
                for e in &pack.ests {
                    let Ok(t) = mgrr_formats::est::Est::parse(e.data) else { continue };
                    for r in &t.records {
                        let Some(p) = r.part() else { continue };
                        let k = kinds.entry(p.kind).or_default();
                        k.0 += 1;
                        let id = format!("{:03}{}", e.id, if e.sst { "s" } else { "" });
                        if !k.1.contains(&id) {
                            k.1.push(id);
                        }
                        *total.entry(p.kind).or_default() += 1;
                    }
                }
                if paths != "all" {
                    println!("{path}:");
                    for (k, (n, ids)) in &kinds {
                        println!("  type {k:>4}: {n:>5} records in {}", ids.join(" "));
                    }
                }
            }
            let mut ranked: Vec<(i16, usize)> = total.into_iter().collect();
            ranked.sort_by_key(|r| std::cmp::Reverse(r.1));
            println!("total: {}", ranked.iter().map(|(k, n)| format!("{k}:{n}")).collect::<Vec<_>>().join(" "));
        }
        Cmd::EstSurvey { kind, slot, offset, fmt, paths } => {
            use std::collections::BTreeMap;
            let list: Vec<String> = if paths == "all" {
                vfs.files().map(|f| f.0.to_string()).filter(|p| p.ends_with(".dat")).collect()
            } else {
                paths.split(',').map(str::to_string).collect()
            };
            let mut hist = BTreeMap::<String, (usize, Vec<String>)>::new();
            let mut absent = 0usize;
            for path in &list {
                let Ok((eff, eft)) = eff_pack_bytes(&vfs, path) else { continue };
                if eff.is_empty() {
                    continue;
                }
                let Ok(pack) = mgrr_formats::eff::EffPack::parse(&eff, eft.as_deref()) else { continue };
                for e in &pack.ests {
                    let Ok(t) = mgrr_formats::est::Est::parse(e.data) else { continue };
                    for (i, r) in t.records.iter().enumerate() {
                        if r.part().is_none_or(|p| kind != -1000 && p.kind != kind) {
                            continue;
                        }
                        let Some(b) = r.block(slot) else {
                            absent += 1;
                            continue;
                        };
                        let g = |n: usize| b.get(offset..offset + n);
                        let v = match fmt {
                            'b' => g(1).map(|x| format!("{}", x[0])),
                            'c' => g(1).map(|x| format!("{}", x[0] as i8)),
                            'h' => g(2).map(|x| format!("{}", u16::from_le_bytes([x[0], x[1]]))),
                            's' => g(2).map(|x| format!("{}", i16::from_le_bytes([x[0], x[1]]))),
                            'u' => g(4).map(|x| format!("{:#010x}", u32::from_le_bytes([x[0], x[1], x[2], x[3]]))),
                            _ => g(4).map(|x| format!("{}", f32::from_le_bytes([x[0], x[1], x[2], x[3]]))),
                        };
                        let Some(v) = v else {
                            absent += 1;
                            continue;
                        };
                        let h = hist.entry(v).or_default();
                        h.0 += 1;
                        if h.1.len() < 4 {
                            h.1.push(format!("{}:{:03}:{i}", path.trim_end_matches(".dat"), e.id));
                        }
                    }
                }
            }
            let mut rows: Vec<_> = hist.into_iter().collect();
            rows.sort_by_key(|r| std::cmp::Reverse(r.1 .0));
            for (v, (n, ex)) in rows {
                println!("{v:>14}: {n:>6}  {}", ex.join(" "));
            }
            println!("block absent / short: {absent}");
        }
        Cmd::EffTextures { path, id, out } => {
            let (eff, eft) = eff_pack_bytes(&vfs, &path)?;
            let pack = mgrr_formats::eff::EffPack::parse(&eff, eft.as_deref())?;
            let t = pack.texture(id).ok_or_else(|| anyhow::anyhow!("no texture file {id:03} in {path}"))?;
            let set = TextureSet::from_wta_wtp(t.wta, t.wtp.unwrap_or(&[]))?;
            std::fs::create_dir_all(&out)?;
            for (i, tex) in set.textures.iter().enumerate() {
                let Ok(d) = Dds::parse(tex.dds) else { continue };
                let Some(rgba) = d.decode_rgba8() else { continue };
                let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
                let a: Vec<u8> = rgba.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
                image::save_buffer(out.join(format!("{id:03}_{i:02}.png")), &rgb, d.width, d.height, image::ExtendedColorType::Rgb8)?;
                image::save_buffer(out.join(format!("{id:03}_{i:02}_a.png")), &a, d.width, d.height, image::ExtendedColorType::L8)?;
                println!("{id:03}_{i:02}: {}x{} {:?}", d.width, d.height, d.format);
            }
        }
        Cmd::Extract { path, out } => {
            let d = vfs.read(&path)?;
            std::fs::write(&out, &d)?;
            println!("wrote {} bytes to {}", d.len(), out.display());
        }
        Cmd::ExtractAll { filter, out } => {
            let paths: Vec<String> = vfs
                .files()
                .map(|(p, _, _)| p.to_string())
                .filter(|p| match filter.strip_prefix('^') {
                    Some(f) => p.starts_with(f),
                    None => p.contains(&filter),
                })
                .collect();
            for p in &paths {
                let dst = out.join(p);
                if let Some(d) = dst.parent() {
                    std::fs::create_dir_all(d)?;
                }
                std::fs::write(&dst, vfs.read(p)?)?;
            }
            println!("extracted {} files to {}", paths.len(), out.display());
        }
        Cmd::Dat { path } => {
            // Loose files next to the CPKs (e.g. GameData/shader.dat) are read
            // directly from the install (read-only).
            let loose = vfs.root.join(&path);
            let d = if !vfs.exists(&path) && loose.is_file() { std::fs::read(&loose)? } else { vfs.read(&path)? };
            let dat = Dat::parse(&d)?;
            for e in &dat.entries {
                println!("{:<32} {:>10} @ {:#x}", e.name, e.size, e.offset);
            }
        }
        Cmd::Model { path, params } => {
            let files = ObjectFiles::load(&vfs, &path)?;
            let (wmb, tex) = files.model()?;
            print_model(&wmb, &tex, params);
        }
        Cmd::ExportObj { path, out } => {
            let files = ObjectFiles::load(&vfs, &path)?;
            let (wmb, tex) = files.model()?;
            if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir)?;
            }
            export_obj(&wmb, &tex, &out)?;
        }
        Cmd::Bones { path } => {
            let files = ObjectFiles::load(&vfs, &path)?;
            let (wmb, _) = files.model()?;
            for (i, b) in wmb.bones.iter().enumerate() {
                let [lx, ly, lz] = b.local_position;
                let [wx, wy, wz] = b.world_position;
                println!(
                    "{i:>3} id {:#05x} u {:>3} parent {:>3}  local ({lx:7.3} {ly:7.3} {lz:7.3})  world ({wx:7.3} {wy:7.3} {wz:7.3})",
                    b.id, b.unknown_index, b.parent
                );
            }
        }
        Cmd::Mot { path, name } => {
            let d = vfs.read(&path)?;
            let dat = Dat::parse(&d)?;
            for e in dat.entries.iter().filter(|e| e.name.ends_with(".mot")) {
                if name.as_deref().is_some_and(|n| !e.name.starts_with(n)) {
                    continue;
                }
                let m = Mot::parse(dat.bytes(e).unwrap_or(&[]))?;
                if name.is_some() {
                    print_mot(&m);
                } else {
                    println!("{:<24} {:>5} frames {:>6.2} s flags {:#x} {} records", e.name, m.frame_count, m.duration_secs(), m.flags, m.records.len());
                }
            }
        }
        Cmd::Room { path } => {
            let d = vfs.read(&path)?;
            let dat = Dat::parse(&d)?;
            for e in &dat.entries {
                let bytes = dat.bytes(e).unwrap_or(&[]);
                if e.name.ends_with(".scr") {
                    let scr = mgrr_formats::scr::Scr::parse(bytes)?;
                    println!("{}: version {} {} models", e.name, scr.version, scr.models.len());
                    for m in &scr.models {
                        let w = Wmb::parse(m.wmb)?;
                        let tris: u32 = w.batches.iter().map(|b| b.index_count / 3).sum();
                        let mut shaders: Vec<&str> = w.materials.iter().map(|m| m.shader_name.as_str()).collect();
                        shaders.sort_unstable();
                        shaders.dedup();
                        let b = w.bounds;
                        println!(
                            "  {:<44} pos ({:8.2} {:7.2} {:8.2}) rot ({:5.2} {:5.2} {:5.2}) scale ({:.2} {:.2} {:.2}) params {:?}",
                            m.name, m.position[0], m.position[1], m.position[2], m.rotation[0], m.rotation[1], m.rotation[2],
                            m.scale[0], m.scale[1], m.scale[2], &m.params[..2]
                        );
                        println!(
                            "      {} meshes {tris} tris, bounds centre ({:.1} {:.1} {:.1}) half ({:.1} {:.1} {:.1}), {}",
                            w.meshes.len(), b[0], b[1], b[2], b[3], b[4], b[5], shaders.join(" ")
                        );
                    }
                } else if e.name.ends_with(".ly2") {
                    let l = mgrr_formats::ly2::Ly2::parse(bytes)?;
                    println!("{}: {} groups, {} instances, {} extra", e.name, l.groups.len(), l.instance_count(), l.extra.len());
                    for g in &l.groups {
                        for i in &g.instances {
                            let r = i.rotation.map(f32::to_degrees);
                            println!(
                                "  {} pos ({:8.2} {:7.2} {:8.2}) rot ({:6.1} {:6.1} {:6.1}) scale ({:.2} {:.2} {:.2}) id {:08x} link {}",
                                g.object_id(), i.position[0], i.position[1], i.position[2], r[0], r[1], r[2],
                                i.scale[0], i.scale[1], i.scale[2], i.id, i.link
                            );
                        }
                    }
                }
            }
        }
        Cmd::Bxm { path, member } => {
            let d = read_member(&vfs, &path, member.as_deref())?;
            print!("{}", mgrr_formats::bxm::Bxm::parse(&d)?.to_text());
        }
        Cmd::Uid { path, member } => cmd_uid(&vfs, &path, member.as_deref())?,
        Cmd::Trg { path } => cmd_trg(&vfs, &path)?,
        Cmd::Mcd { path, member, filter } => {
            let d = vfs.read(&path)?;
            let dat = Dat::parse(&d)?;
            let name = match member {
                Some(m) => m,
                None => dat.find_ext("mcd").map(|e| e.name.clone()).ok_or_else(|| anyhow::anyhow!("no .mcd in {path}"))?,
            };
            let mcd = mgrr_formats::mcd::Mcd::parse(dat.get(&name).ok_or_else(|| anyhow::anyhow!("{name} not in {path}"))?)?;
            let core = vfs.read("core/coreui.dat")?;
            let common = mgrr_formats::mcd::Mcd::parse(Dat::parse(&core)?.get("MessCommon.mcd").unwrap_or(&[]))?;
            let dec = mgrr_formats::mcd::TextDecoder::new(&mcd, Some(&common));
            println!(
                "{name}: {} messages, {} symbols, {} glyphs, fonts {:?}",
                mcd.messages.len(),
                mcd.symbols.len(),
                mcd.glyphs.len(),
                mcd.fonts.iter().map(|f| (f.id, f.width, f.height)).collect::<Vec<_>>()
            );
            for m in &mcd.messages {
                for p in &m.paragraphs {
                    let text = dec.paragraph(p);
                    if filter.as_deref().is_some_and(|f| !text.to_lowercase().contains(&f.to_lowercase())) {
                        continue;
                    }
                    println!("{:>5} {:08x} [{} font {}] {}", m.seq, m.event, p.variant, p.font, text.replace('\n', " / "));
                }
            }
        }
        Cmd::Usm { path } => {
            use std::io::{Read, Seek, SeekFrom};
            let p = vfs.root.join("GameData").join(&path);
            let mut f = std::fs::File::open(&p)?;
            let len = f.metadata()?.len();
            let mut pos = 0u64;
            let mut header = [0u8; mgrr_formats::usm::CHUNK_HEADER];
            let mut streams = std::collections::BTreeMap::<(String, u8), (usize, u64, f64)>::new();
            while pos + header.len() as u64 <= len {
                f.seek(SeekFrom::Start(pos))?;
                f.read_exact(&mut header)?;
                let h = mgrr_formats::usm::UsmChunkHeader::parse(&header)?;
                let key = (String::from_utf8_lossy(&h.stream).into_owned(), h.kind);
                if h.kind == 1 {
                    let mut body = vec![0u8; h.total_len()];
                    f.seek(SeekFrom::Start(pos))?;
                    f.read_exact(&mut body)?;
                    let payload = &body[h.payload_range()];
                    match &h.stream {
                        b"@SFV" | b"@ALP" => println!("{}: {:?}", key.0, mgrr_formats::usm::video_info(payload)?),
                        _ => {
                            if let Ok(t) = mgrr_formats::utf::UtfTable::parse(payload) {
                                println!("{} table {}: {} rows", key.0, t.name, t.rows.len());
                            }
                        }
                    }
                }
                let e = streams.entry(key).or_default();
                e.0 += 1;
                e.1 += h.payload_range().len() as u64;
                e.2 = e.2.max(h.seconds());
                pos += h.total_len() as u64;
            }
            for ((s, kind), (n, bytes, t)) in streams {
                println!("{s} kind {kind}: {n} chunks, {bytes} payload bytes, last time {t:.2} s");
            }
        }
        Cmd::Wtb { path, out } => {
            let d = vfs.read(&path)?;
            let wtbs: Vec<(String, Vec<u8>)> = if path.ends_with(".wtb") {
                vec![(path.rsplit('/').next().unwrap_or(&path).to_string(), d)]
            } else {
                let dat = Dat::parse(&d)?;
                dat.entries
                    .iter()
                    .filter(|e| e.name.ends_with(".wtb"))
                    .filter_map(|e| Some((e.name.clone(), dat.bytes(e)?.to_vec())))
                    .collect()
            };
            std::fs::create_dir_all(&out)?;
            for (name, bytes) in &wtbs {
                let set = TextureSet::from_wtb(bytes)?;
                for (i, t) in set.textures.iter().enumerate() {
                    let Ok(dds) = Dds::parse(t.dds) else { continue };
                    let Some(rgba) = dds.decode_rgba8() else { continue };
                    let p = out.join(format!("{}_{i:02}_{:08x}.png", name.trim_end_matches(".wtb"), t.id));
                    image::save_buffer(&p, &rgba, dds.width, dds.height, image::ExtendedColorType::Rgba8)?;
                    println!("{} {}x{} {:?}", p.display(), dds.width, dds.height, dds.format);
                }
            }
        }
        Cmd::Textures { path, out } => {
            let files = ObjectFiles::load(&vfs, &path)?;
            let (_, tex) = files.model()?;
            std::fs::create_dir_all(&out)?;
            for t in &tex.textures {
                let Ok(d) = Dds::parse(t.dds) else { continue };
                let Some(rgba) = d.decode_rgba8() else {
                    println!("{:08x}: {:?} not decodable", t.id, d.format);
                    continue;
                };
                // Colour and alpha separately: alpha is often a mask, not opacity.
                let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
                let a: Vec<u8> = rgba.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
                let p = out.join(format!("{:08x}.png", t.id));
                image::save_buffer(&p, &rgb, d.width, d.height, image::ExtendedColorType::Rgb8)?;
                image::save_buffer(out.join(format!("{:08x}_a.png", t.id)), &a, d.width, d.height, image::ExtendedColorType::L8)?;
                println!("{}", p.display());
            }
        }
    }
    Ok(())
}

/// `trg`: print a phase's trigger lists.
fn cmd_trg(vfs: &Vfs, path: &str) -> Result<()> {
    use mgrr_formats::trg::{Action, Cond, Trg};
    let bytes = vfs.read(path)?;
    let dat = Dat::parse(&bytes)?;
    // Sub-phase names by hash (and every room event / corps label is a number).
    let mut names = std::collections::HashMap::new();
    for e in dat.entries.iter().filter(|e| e.name.ends_with("_sub.bxm")) {
        let text = mgrr_formats::bxm::Bxm::parse(dat.bytes(e).unwrap_or(&[]))?.to_text();
        for part in text.split("<SubPhase name=\"").skip(1) {
            if let Some(n) = part.split('"').next() {
                names.insert(mgrr_formats::mcd::label_hash(n), n.to_string());
            }
        }
    }
    names.insert(mgrr_formats::mcd::label_hash("@all"), "@all".into());
    let name = |h: u32| names.get(&h).cloned().unwrap_or_else(|| format!("{h:#x}"));
    fn params(p: &[u32]) -> String {
        let text: String = p.iter().flat_map(|w| w.to_le_bytes()).take_while(|&b| b != 0).map(|b| b as char).collect();
        let printable = text.len() >= 3 && text.chars().all(|c| c.is_ascii_graphic() || c == ' ');
        let words: Vec<String> = p.iter().map(|w| {
            let f = f32::from_bits(*w);
            if *w > 0x10000 && f.is_finite() && f.abs() > 1e-4 && f.abs() < 1e6 { format!("{f}") } else { format!("{w:#x}") }
        }).collect();
        if printable { format!("\"{text}\" [{}]", words.join(" ")) } else { format!("[{}]", words.join(" ")) }
    }
    fn cond(c: &Cond, depth: usize, not: bool) {
        println!("{:w$}{}{} {:#x} {}", "", if not { "NOT " } else { "" }, c.name(), c.kind, params(&c.params), w = depth * 2);
        for (child, n) in &c.children {
            cond(child, depth + 1, *n);
        }
    }
    fn action(a: &Action, depth: usize) {
        println!("{:w$}-> {} {:#x} {}", "", a.name(), a.kind, params(&a.params), w = depth * 2);
        for child in &a.children {
            action(child, depth + 1);
        }
    }
    for e in dat.entries.iter().filter(|e| e.name.ends_with(".trg") || e.name.ends_with(".tgs")) {
        let t = Trg::parse(dat.bytes(e).unwrap_or(&[]))?;
        println!("== {} (version {}, {} triggers)", e.name, t.version, t.triggers.len());
        for tr in &t.triggers {
            println!("#{} {}..{} delay {} repeat {}", tr.id, name(tr.from.1), name(tr.to.1), tr.delay, tr.repeat);
            cond(&tr.cond, 1, false);
            action(&tr.action, 1);
        }
    }
    Ok(())
}
