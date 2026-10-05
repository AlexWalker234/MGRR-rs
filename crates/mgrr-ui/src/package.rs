//! UI packages: one `ui/ui_<name>[_us].dat` (+ `.dtt`) with its layouts,
//! atlas, messages and textures, plus the shared MessCommon font
//! (`core/coreui.dat`) — and their GPU textures.

use anyhow::{anyhow, Context, Result};
use mgrr_formats::dat::Dat;
use mgrr_formats::dds::Dds;
use mgrr_formats::mcd::{Mcd, McdGlyph};
use mgrr_formats::uid::Uid;
use mgrr_formats::uvd::Uvd;
use mgrr_formats::wta::TextureSet;
use mgrr_render::ui::{UiPass, UiTexture};
use mgrr_render::Renderer;
use mgrr_vfs::Vfs;
use std::collections::{BTreeMap, HashMap};

/// Message language suffix of the localized DATs (`_us` = English).
pub const LANGUAGE: &str = "us";

/// The layouts, atlas, messages and textures of one UI DAT.
#[derive(Debug, Default)]
pub struct UiPackage {
    /// Short name as UIDs reference it (`hud_black`, `title`, `core`).
    pub name: String,
    /// VFS path the package was loaded from.
    pub source: String,
    /// Layouts by id (`hud_black0022.uid` = 0x22).
    pub layouts: BTreeMap<u32, Uid>,
    pub uvd: Uvd,
    pub mcd: Option<Mcd>,
    /// DDS files by WTB texture id.
    pub textures: HashMap<u32, Vec<u8>>,
}

/// All WTB textures inside a DAT/DTT, by id.
pub fn wtb_textures(dat: &Dat) -> HashMap<u32, Vec<u8>> {
    let mut out = HashMap::new();
    for e in dat.entries.iter().filter(|e| e.name.ends_with(".wtb")) {
        let Some(bytes) = dat.bytes(e) else { continue };
        match TextureSet::from_wtb(bytes) {
            Ok(set) => {
                for t in set.textures {
                    out.insert(t.id, t.dds.to_vec());
                }
            }
            Err(err) => log::warn!("{}: {err}", e.name),
        }
    }
    out
}

impl UiPackage {
    /// Loads `ui/ui_<name>_us.dat` (falling back to `ui/ui_<name>.dat`) and
    /// the matching `.dtt`.
    pub fn load(vfs: &Vfs, name: &str) -> Result<UiPackage> {
        let candidates = [format!("ui/ui_{name}_{LANGUAGE}"), format!("ui/ui_{name}")];
        let stem = candidates
            .iter()
            .find(|s| vfs.exists(&format!("{s}.dat")))
            .ok_or_else(|| anyhow!("no UI package ui/ui_{name}[_{LANGUAGE}].dat"))?;
        let dat_path = format!("{stem}.dat");
        let dat_bytes = vfs.read(&dat_path)?;
        let dtt_bytes = candidates.iter().map(|s| format!("{s}.dtt")).find(|p| vfs.exists(p)).map(|p| vfs.read(&p)).transpose()?;
        let mut pkg = UiPackage::from_dats(name, &dat_bytes, dtt_bytes.as_deref()).with_context(|| format!("loading {dat_path}"))?;
        pkg.source = dat_path;
        Ok(pkg)
    }

    pub fn from_dats(name: &str, dat: &[u8], dtt: Option<&[u8]>) -> Result<UiPackage> {
        let d = Dat::parse(dat)?;
        let mut pkg = UiPackage { name: name.to_string(), ..Default::default() };
        for e in &d.entries {
            let Some(bytes) = d.bytes(e) else { continue };
            if let Some(stem) = e.name.strip_suffix(".uid") {
                // `<name><id %04x>.uid`
                let digits = &stem[stem.len().saturating_sub(4)..];
                let id = u32::from_str_radix(digits, 16).with_context(|| format!("layout name {}", e.name))?;
                pkg.layouts.insert(id, Uid::parse(bytes).with_context(|| e.name.clone())?);
            } else if e.name.ends_with(".uvd") {
                pkg.uvd = Uvd::parse(bytes)?;
            } else if e.name.ends_with(".mcd") {
                pkg.mcd = Some(Mcd::parse(bytes).with_context(|| e.name.clone())?);
            }
        }
        pkg.textures = wtb_textures(&d);
        if let Some(t) = dtt {
            pkg.textures.extend(wtb_textures(&Dat::parse(t)?));
        }
        Ok(pkg)
    }

    pub fn layout(&self, id: u32) -> Option<&Uid> {
        self.layouts.get(&id)
    }
}

/// A message source other than a UI package's own MCD (ckmsg subtitles).
#[derive(Debug, Default)]
pub struct MessageBank {
    pub mcd: Mcd,
    pub textures: HashMap<u32, Vec<u8>>,
}

impl MessageBank {
    /// `ckmsg/ckmsg_<phase>_us.dat` (+ `.dtt`): radio / subtitle lines.
    pub fn load_ckmsg(vfs: &Vfs, phase: &str) -> Result<MessageBank> {
        let stem = [format!("ckmsg/ckmsg_{phase}_{LANGUAGE}"), format!("ckmsg/ckmsg_{phase}")]
            .into_iter()
            .find(|s| vfs.exists(&format!("{s}.dat")))
            .ok_or_else(|| anyhow!("no ckmsg/ckmsg_{phase}.dat"))?;
        let d = vfs.read(&format!("{stem}.dat"))?;
        let dat = Dat::parse(&d)?;
        let e = dat.find_ext("mcd").ok_or_else(|| anyhow!("{stem}.dat has no .mcd"))?;
        let mcd = Mcd::parse(dat.bytes(e).unwrap_or(&[]))?;
        let mut textures = wtb_textures(&dat);
        let dtt = format!("{stem}.dtt");
        if vfs.exists(&dtt) {
            textures.extend(wtb_textures(&Dat::parse(&vfs.read(&dtt)?)?));
        }
        Ok(MessageBank { mcd, textures })
    }

    /// `ui/ev%04x_us.dat` (+ `.dtt`): a scene event's (movie or in-engine
    /// cutscene) subtitles, `ev%04x.mcd` + the timing `ev%04x_seq.bxm`
    /// (loader `0x00CE1670` / `0x00CE19B0`; the `_jp` variants are the
    /// Japanese ones). Returns the bank and the timeline.
    pub fn load_event(vfs: &Vfs, event: u32) -> Result<(MessageBank, Vec<crate::subtitle::EventLine>)> {
        let stem = [format!("ui/ev{event:04x}_{LANGUAGE}"), format!("ui/ev{event:04x}")]
            .into_iter()
            .find(|s| vfs.exists(&format!("{s}.dat")))
            .ok_or_else(|| anyhow!("no ui/ev{event:04x}.dat"))?;
        let d = vfs.read(&format!("{stem}.dat"))?;
        let dat = Dat::parse(&d)?;
        let e = dat.find_ext("mcd").ok_or_else(|| anyhow!("{stem}.dat has no .mcd"))?;
        let mcd = Mcd::parse(dat.bytes(e).unwrap_or(&[]))?;
        let lines = dat.get(&format!("ev{event:04x}_seq.bxm")).map(crate::subtitle::EventLine::parse_seq).transpose()?.unwrap_or_default();
        let mut textures = wtb_textures(&dat);
        let dtt = format!("{stem}.dtt");
        if vfs.exists(&dtt) {
            textures.extend(wtb_textures(&Dat::parse(&vfs.read(&dtt)?)?));
        }
        Ok((MessageBank { mcd, textures }, lines))
    }
}

/// Where a `UiLibrary` puts its textures: the GPU side of whichever
/// renderer draws the UI (`mgrr-render`'s `UiPass` in the viewer, Bevy images
/// in `mgrr-game`). Returns the handle the draw lists refer to.
pub trait UiTextureSink {
    /// Uploads one WTB texture (`None` when it cannot be decoded).
    fn add_dds(&mut self, dds: &Dds) -> Option<UiTexture>;
}

/// `mgrr-render`'s UI pass as a texture sink.
pub struct PassSink<'a> {
    pub renderer: &'a Renderer,
    pub pass: &'a mut UiPass,
}

impl UiTextureSink for PassSink<'_> {
    fn add_dds(&mut self, dds: &Dds) -> Option<UiTexture> {
        self.pass.add_dds(self.renderer, dds)
    }
}

/// Everything the UI draws from: packages by name, MessCommon, extra
/// message banks, and the GPU handles of all their textures.
pub struct UiLibrary {
    pub packages: HashMap<String, UiPackage>,
    /// `core/coreui.dat` `MessCommon.mcd`: the shared fonts (glyph codes
    /// 0x4000+).
    pub common: Mcd,
    pub banks: HashMap<String, MessageBank>,
    gpu: HashMap<u32, UiTexture>,
    /// Texel size of every uploaded texture, by WTB id.
    sizes: HashMap<u32, [u32; 2]>,
    pub missing_textures: Vec<u32>,
}

/// `core/coreui.dtt` `grid_tex_01.wtb`: the 8×8 scanline grid
/// `uicustomobjshader.pso` tiles per screen pixel (`g_GridScale` = target
/// size / 8; freed with `img_b` / `img_c` by `0x00D385C0`).
pub const GRID_TEXTURE: u32 = 0x17BA_07CF;

impl UiLibrary {
    /// Loads MessCommon and uploads its texture.
    pub fn new(vfs: &Vfs, r: &Renderer, pass: &mut UiPass) -> Result<UiLibrary> {
        Self::with_sink(vfs, &mut PassSink { renderer: r, pass })
    }

    /// `new` for any texture sink.
    pub fn with_sink(vfs: &Vfs, sink: &mut dyn UiTextureSink) -> Result<UiLibrary> {
        let d = vfs.read("core/coreui.dat")?;
        let dat = Dat::parse(&d)?;
        let common = Mcd::parse(dat.get("MessCommon.mcd").ok_or_else(|| anyhow!("core/coreui.dat has no MessCommon.mcd"))?)?;
        let mut lib = UiLibrary { common, ..UiLibrary::empty() };
        let dtt_bytes = vfs.read("core/coreui.dtt")?;
        lib.upload(sink, &wtb_textures(&Dat::parse(&dtt_bytes)?));
        Ok(lib)
    }

    /// A library without MessCommon or GPU textures (tests, headless tools).
    pub fn empty() -> UiLibrary {
        UiLibrary { packages: HashMap::new(), common: Mcd::default(), banks: HashMap::new(), gpu: HashMap::new(), sizes: HashMap::new(), missing_textures: Vec::new() }
    }

    fn upload(&mut self, sink: &mut dyn UiTextureSink, textures: &HashMap<u32, Vec<u8>>) {
        // Sorted, so texture handles come out the same on every run.
        let mut ids: Vec<u32> = textures.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            if self.gpu.contains_key(&id) {
                continue;
            }
            let dds = Dds::parse(&textures[&id]).ok();
            match dds.as_ref().and_then(|d| sink.add_dds(d)) {
                Some(t) => {
                    self.gpu.insert(id, t);
                    if let Some(d) = &dds {
                        self.sizes.insert(id, [d.width, d.height]);
                    }
                }
                None => log::warn!("UI texture {id:08x} could not be uploaded"),
            }
        }
    }

    /// Loads (once) and uploads the package `name`.
    pub fn load_package(&mut self, vfs: &Vfs, r: &Renderer, pass: &mut UiPass, name: &str) -> Result<&UiPackage> {
        self.load_package_with(vfs, &mut PassSink { renderer: r, pass }, name)
    }

    /// `load_package` for any texture sink.
    pub fn load_package_with(&mut self, vfs: &Vfs, sink: &mut dyn UiTextureSink, name: &str) -> Result<&UiPackage> {
        if !self.packages.contains_key(name) {
            let pkg = UiPackage::load(vfs, name)?;
            self.upload(sink, &pkg.textures);
            log::info!("UI package {name}: {} layouts, {} atlas entries, {} textures", pkg.layouts.len(), pkg.uvd.entries.len(), pkg.textures.len());
            self.packages.insert(name.to_string(), pkg);
        }
        Ok(&self.packages[name])
    }

    /// Loads (once) a ckmsg message bank under `ckmsg_<phase>`.
    pub fn load_ckmsg(&mut self, vfs: &Vfs, r: &Renderer, pass: &mut UiPass, phase: &str) -> Result<&MessageBank> {
        self.load_ckmsg_with(vfs, &mut PassSink { renderer: r, pass }, phase)
    }

    /// Loads (once) a scene event's subtitle bank under `ev%04x`; returns the
    /// bank name and the timeline.
    pub fn load_event_with(&mut self, vfs: &Vfs, sink: &mut dyn UiTextureSink, event: u32) -> Result<(String, Vec<crate::subtitle::EventLine>)> {
        let key = format!("ev{event:04x}");
        let (bank, lines) = MessageBank::load_event(vfs, event)?;
        if !self.banks.contains_key(&key) {
            self.upload(sink, &bank.textures);
            self.banks.insert(key.clone(), bank);
        }
        Ok((key, lines))
    }

    /// `load_ckmsg` for any texture sink.
    pub fn load_ckmsg_with(&mut self, vfs: &Vfs, sink: &mut dyn UiTextureSink, phase: &str) -> Result<&MessageBank> {
        let key = format!("ckmsg_{phase}");
        if !self.banks.contains_key(&key) {
            let bank = MessageBank::load_ckmsg(vfs, phase)?;
            self.upload(sink, &bank.textures);
            self.banks.insert(key.clone(), bank);
        }
        Ok(&self.banks[&key])
    }

    pub fn package(&self, name: &str) -> Option<&UiPackage> {
        self.packages.get(name)
    }

    pub fn texture(&self, id: u32) -> Option<UiTexture> {
        self.gpu.get(&id).copied()
    }

    /// Texel size of an uploaded texture.
    pub fn texture_size(&self, id: u32) -> Option<[u32; 2]> {
        self.sizes.get(&id).copied()
    }

    /// Atlas entry `uv` searched in `package` first, then in every loaded
    /// package (layouts borrow atlases: hud_black uses hud's `hud_parts_*`).
    pub fn uv_entry(&self, package: &str, uv: u32) -> Option<&mgrr_formats::uvd::UvdEntry> {
        if let Some(e) = self.packages.get(package).and_then(|p| p.uvd.entry(uv)) {
            return Some(e);
        }
        self.packages.values().find_map(|p| p.uvd.entry(uv))
    }

    /// The button icon of a text's `0x8003 n` code as a glyph quad of the
    /// `core` atlas and the extra advance after it (`0x00CF8890`: ids
    /// 100..128 index the table `0x018B41C8` by the input device — column 0,
    /// the pad — giving an icon of the table `0x018B3CF8`: atlas entry id and
    /// advance). DEVIATION: the keyboard / mouse key names and the
    /// key-config remaps are not reproduced; the pad's icons are drawn.
    pub fn button_icon(&self, id: u16) -> Option<(McdGlyph, f32)> {
        let icon = *BUTTON_ICON.get(id.checked_sub(100)? as usize)?;
        let &(entry, advance) = ICONS.get(icon as usize)?;
        let e = self.uv_entry("core", entry)?;
        let [x, y, w, h] = e.rect;
        let [tw, th] = e.texture_size;
        if tw <= 0.0 || th <= 0.0 {
            return None;
        }
        let glyph = McdGlyph { texture: e.texture, uv: [x / tw, y / th, (x + w) / tw, (y + h) / th], width: w, height: h, above: 0.0, below: 0.0, horizontal: 0.0 };
        Some((glyph, advance))
    }
}

/// `0x018B41C8` column 0: icon of the button ids 100..128.
const BUTTON_ICON: [u8; 29] = [7, 5, 6, 4, 17, 15, 3, 2, 1, 0, 30, 2, 0, 15, 15, 15, 3, 2, 5, 17, 17, 17, 17, 2, 16, 11, 18, 17, 5];
/// `0x018B3CF8` (style 0): `core` atlas entry id and advance of icons 0..18.
const ICONS: [(u32, f32); 19] = [
    (0x0E69_C8E4, 6.0),
    (0x1760_995E, 6.0),
    (0x6067_A9C8, 6.0),
    (0x7E03_3C6B, 6.0),
    (0x0904_0CFD, 6.0),
    (0x100D_5D47, 6.0),
    (0x670A_6DD1, 6.0),
    (0x77B5_7040, 6.0),
    (0x00B2_40D6, -6.0),
    (0x6075_C933, -6.0),
    (0x1772_F9A5, -6.0),
    (0x0E7B_A81F, -6.0),
    (0x797C_9889, -6.0),
    (0x6718_0D2A, -6.0),
    (0x101F_3DBC, -6.0),
    (0x0916_6C06, 4.0),
    (0x7E11_5C90, 4.0),
    (0x6EAE_4101, 4.0),
    (0x19A9_7197, 4.0),
];
