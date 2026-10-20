//! Effect pack loading order (`0x00F4B9A0` and the three loaders it
//! calls: textures `0x00F4B160`, models `0x00F4B330`, EST/SST tables
//! `0x00F498F0`; per-entry `0x00F4AA90` / `0x00F4AB60` / `0x00F4AC40`).
//!
//! An effect pack is a DAT; without a header section the loaders probe
//! numbered file names, with one they walk the header's index lists.  The
//! file lookups (0x00DE3D80 into DAT part 0 or 1) and the per-entry
//! registration are supplied by the caller through [`PackSource`].
//! Pool / record handling is in `resources.rs`.

/// Original: 0x016D4768.. ("est", "sst", "wtb", "dat", "dtt").
pub const EXT_EST: &str = "est";
pub const EXT_SST: &str = "sst";

/// Number of numbered tables probed without a header (0x00F498F0).
pub const TABLE_PROBES: u32 = 2000;
/// Number of texture ids probed without a header (0x00F4B160).
pub const TEXTURE_PROBES: u32 = 0xFF;
/// Number of model ids probed without a header (0x00F4B330).
pub const MODEL_PROBES: u32 = 0x255;

/// Original: 0x00F498F0 file name for probe `i` (`"%03d"` of `i % 1000`
/// from the string table at 0x016CACF0, then `.est` below 1000 and `.sst`
/// from 1000 on).
pub fn table_name(i: u32) -> String {
    let ext = if i / 1000 == 0 { EXT_EST } else { EXT_SST };
    format!("{:03}.{}", i % 1000, ext)
}

/// The header's attributes read by [`table_entry`] (`DAT_016D477C`,
/// `DAT_016D4780`).
pub const ATTR_ID: &str = "id";
pub const ATTR_SST: &str = "sst";

/// Original: 0x00EC7680 (header section 0, entry `index`): with the pack's
/// `header.bxm` loaded (vtable `+8`), the root's (`+4`) first child
/// (`+0x14(root, 0)`) is section 0 and its child `index` the entry; the
/// entry must have an `id` attribute (`+0x9C`, value by `+0xD8`, default
/// 0); `sst` (`0x009CA8A0`, default 0) equal to 1 adds 1000. The number
/// then names the file as [`table_name`] does (`ldiv` by 1000: the three
/// digits of the remainder from `0x016CACF0`, the extension by the
/// quotient from `0x016D4768`) and it is looked up in DAT part 0
/// (`0x00DE3D80`). Returns (number, file) when found (the exe's 1 with
/// both out-parameters written), else `None` (0, nothing written).
///
/// `id` / `sst` are the entry's attribute values (`None` = missing; a
/// missing entry is `id` = `None`).
/// inferred: numbers outside 0..1999 are `None` (the exe would index past
/// the two extension words it was checked with).
pub fn table_entry(id: Option<i32>, sst: Option<i32>, find: impl Fn(u32, &str) -> Option<u32>) -> Option<(u32, u32)> {
    let mut n = id?;
    if sst.unwrap_or(0) == 1 {
        n += 1000;
    }
    let n = u32::try_from(n).ok().filter(|&n| n < 2000)?;
    find(0, &table_name(n)).map(|f| (n, f))
}

/// Original: 0x00F4B160 names for texture id `id`: `NNN.wta` (part 0),
/// `NNN.wtp` and `NNN.wtb` (part 1).
pub fn texture_names(id: u32) -> [String; 3] {
    [format!("{id:03}.wta"), format!("{id:03}.wtp"), format!("{id:03}.wtb")]
}

/// Original: 0x00F4B330 names for model id `id`: `xxxx.dat` (part 0) and
/// `xxxx.dtt` (part 1), four lowercase hex digits.
pub fn model_names(id: u32) -> [String; 2] {
    [format!("{id:04x}.dat"), format!("{id:04x}.dtt")]
}

/// The DAT and the engine-side registration hooks of one pack.
pub trait PackSource {
    /// 0x00DE3D80: find a file in DAT part 0 or 1 (`None` = missing).
    fn find(&self, part: u32, name: &str) -> Option<u32>;
    /// Header section index lists (`None` = no header, vtable+8 == 0).
    fn header(&self) -> Option<&PackHeader>;
    /// 0x00F4AB60 (texture from a wta/wtp pair; `wta` may be absent).
    fn add_texture_pair(&mut self, id: u32, wta: Option<u32>, wtp: u32) -> bool;
    /// 0x00F4AA90 (texture from a wtb).
    fn add_texture_wtb(&mut self, id: u32, wtb: u32) -> bool;
    /// 0x00F4AC40 (model from dat + dtt).
    fn add_model(&mut self, id: u32, dat: u32, dtt: Option<u32>) -> bool;
    /// 0x00F5A5C0 (register one EST/SST table).
    fn add_table(&mut self, file: u32);
}

/// One texture entry of header section 1 (0x00EC78F0 or 0x00EC77E0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureEntry {
    Pair { id: u32, wta: Option<u32>, wtp: u32 },
    Wtb { id: u32, wtb: u32 },
}

/// The header index lists the three loaders read.
#[derive(Debug, Clone, Default)]
pub struct PackHeader {
    /// Section 0 (0x00EC7680).
    pub tables: Vec<Option<u32>>,
    /// Section 1: each entry is tried as a pair first, then as a wtb.
    pub textures: Vec<(Option<TextureEntry>, Option<TextureEntry>)>,
    /// Section 2 (0x00EC7A30): (id, dat, dtt).
    pub models: Vec<Option<(u32, u32, Option<u32>)>>,
}

/// Original: 0x00F4B160 (load the pack's textures).  Stops at the first
/// id with no usable file or a failed registration.
pub fn load_textures(src: &mut dyn PackSource) {
    if let Some(h) = src.header().cloned() {
        for (pair, wtb) in h.textures {
            if let Some(TextureEntry::Pair { id, wta, wtp }) = pair {
                if src.add_texture_pair(id, wta, wtp) {
                    continue;
                }
            }
            match wtb {
                Some(TextureEntry::Wtb { id, wtb }) if src.add_texture_wtb(id, wtb) => {}
                _ => return,
            }
        }
        return;
    }
    for id in 0..TEXTURE_PROBES {
        let [wta, wtp, wtb] = texture_names(id);
        let wta = src.find(0, &wta);
        if let Some(wtp) = src.find(1, &wtp) {
            if src.add_texture_pair(id, wta, wtp) {
                continue;
            }
        }
        match src.find(1, &wtb) {
            Some(f) if src.add_texture_wtb(id, f) => {}
            _ => return,
        }
    }
}

/// Original: 0x00F4B330 (load the pack's models).  Without a header a
/// missing `.dat` is skipped and a failed registration stops the loop;
/// with one, any failure stops it.
pub fn load_models(src: &mut dyn PackSource) {
    if let Some(h) = src.header().cloned() {
        for m in h.models {
            match m {
                Some((id, dat, dtt)) if src.add_model(id, dat, dtt) => {}
                _ => return,
            }
        }
        return;
    }
    for id in 0..MODEL_PROBES {
        let [dat, dtt] = model_names(id);
        let dtt = src.find(1, &dtt);
        if let Some(dat) = src.find(0, &dat) {
            if !src.add_model(id, dat, dtt) {
                return;
            }
        }
    }
}

/// Original: 0x00F498F0 (register the pack's EST/SST tables).  Missing
/// files are skipped.
pub fn load_tables(src: &mut dyn PackSource) {
    if let Some(h) = src.header().cloned() {
        for f in h.tables.into_iter().flatten() {
            src.add_table(f);
        }
        return;
    }
    for i in 0..TABLE_PROBES {
        if let Some(f) = src.find(0, &table_name(i)) {
            src.add_table(f);
        }
    }
}

/// Pack name storage at +0x2C (16 bytes, 0x00F4B9A0).
pub const PACK_NAME_LEN: usize = 16;

/// Result of 0x00F4B9A0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackLoad {
    /// +0x2C; `None` when the name did not fit (the exe warns
    /// "[Fw::StringCopy] len + 1 < size" and leaves the field).
    pub name: Option<String>,
    /// +0x3C.
    pub loaded: bool,
}

/// Original: 0x00F4B9A0 (open a pack: `opened` is the 0x00EC4720 result;
/// on failure the exe asserts and returns 0).  Then the name, textures,
/// models and tables, in that order.
pub fn load_pack(src: &mut dyn PackSource, opened: bool, name: &str) -> Option<PackLoad> {
    if !opened {
        return None;
    }
    let name = (name.len() + 1 < PACK_NAME_LEN).then(|| name.to_string());
    load_textures(src);
    load_models(src);
    load_tables(src);
    Some(PackLoad { name, loaded: true })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Fake {
        files: HashMap<(u32, String), u32>,
        log: Vec<String>,
        fail_model: Option<u32>,
    }

    impl PackSource for Fake {
        fn find(&self, part: u32, name: &str) -> Option<u32> {
            self.files.get(&(part, name.to_string())).copied()
        }
        fn header(&self) -> Option<&PackHeader> {
            None
        }
        fn add_texture_pair(&mut self, id: u32, _: Option<u32>, _: u32) -> bool {
            self.log.push(format!("pair {id}"));
            true
        }
        fn add_texture_wtb(&mut self, id: u32, _: u32) -> bool {
            self.log.push(format!("wtb {id}"));
            true
        }
        fn add_model(&mut self, id: u32, _: u32, _: Option<u32>) -> bool {
            self.log.push(format!("model {id:x}"));
            self.fail_model != Some(id)
        }
        fn add_table(&mut self, f: u32) {
            self.log.push(format!("table {f}"));
        }
    }

    #[test]
    fn section0_entry() {
        let find = |part: u32, n: &str| (part == 0 && (n == "012.sst" || n == "007.est")).then_some(5);
        assert_eq!(table_entry(Some(12), Some(1), find), Some((1012, 5)));
        assert_eq!(table_entry(Some(7), None, find), Some((7, 5)));
        assert_eq!(table_entry(Some(12), Some(0), find), None);
        assert_eq!(table_entry(None, Some(1), find), None);
    }

    #[test]
    fn names() {
        assert_eq!(table_name(7), "007.est");
        assert_eq!(table_name(1007), "007.sst");
        assert_eq!(model_names(10)[0], "000a.dat");
        assert_eq!(texture_names(5), ["005.wta", "005.wtp", "005.wtb"]);
    }

    #[test]
    fn probe_order_and_stops() {
        let mut f = Fake::default();
        f.files.insert((1, "000.wtp".into()), 1);
        f.files.insert((1, "001.wtb".into()), 2);
        f.files.insert((1, "003.wtb".into()), 3); // after the gap at 002: never reached
        f.files.insert((0, "0001.dat".into()), 4);
        f.files.insert((0, "0003.dat".into()), 5);
        f.files.insert((0, "0004.dat".into()), 6);
        f.files.insert((0, "002.sst".into()), 8);
        f.fail_model = Some(3);
        let r = load_pack(&mut f, true, "ef0123456789abcd").unwrap();
        assert_eq!(r.name, None);
        assert_eq!(f.log, ["pair 0", "wtb 1", "model 1", "model 3", "table 8"]);
        assert_eq!(load_pack(&mut Fake::default(), false, "x"), None);
    }
}
