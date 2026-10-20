//! The per-entry adders of an effect pack record (`EffectResourceManager`):
//! a texture from a wtb (`0x00F4AA90`), from a wta/wtp pair
//! (`0x00F4AB60`) and a model from dat + dtt (`0x00F4AC40`). Each takes a
//! record from its pool, tags it with the pack's id (`+8` of the pack
//! record) and the entry id, loads it, registers it and links it into the
//! pack's list (`+0x4C` textures, `+0x50` models).
//!
//! The engine side (pools, loaders, the registries, warnings) goes through
//! [`EntryEngine`], named by address. `fx::pack_loader::PackSource` calls
//! these through its `add_*` methods.
#![allow(dead_code)] // tested pure ports; the live loader builds `mgrr_fx` packs directly

/// What the adders need from the engine.
pub trait EntryEngine {
    /// The texture manager is up (`0x00A46E50()` `+0x18`).
    fn textures_ready(&self) -> bool;
    /// The model manager is up (`0x00F405C0()` `+0x18`).
    fn models_ready(&self) -> bool;
    /// `0x00F4CB30` / `0x00F4CC20`: a texture / model record from the pool.
    fn alloc_texture(&mut self) -> Option<u32>;
    fn alloc_model(&mut self) -> Option<u32>;
    /// `0x00FA25D0(wtb)` / `0x00FA4D00(wta, wtp)` into the record.
    fn load_wtb(&mut self, rec: u32, wtb: u32) -> bool;
    fn load_pair(&mut self, rec: u32, wta: u32, wtp: u32) -> bool;
    /// `0x00F49AB0(dat, dtt, id)` (no result is checked).
    fn load_model(&mut self, rec: u32, dat: u32, dtt: u32, id: u32);
    /// `0x00F4E050`: a texture record back to the pool.
    fn free_texture(&mut self, rec: u32);
    /// `0x00F4CFD0` / `0x00F4D0D0`: register the record with its manager.
    fn register_texture(&mut self, rec: u32);
    fn register_model(&mut self, rec: u32);
    /// `0x00DD5650` with the pack name `+0x2C` and the entry id.
    fn warn(&mut self, what: EntryWarning, id: u32);
}

/// The warnings the adders print (by string address).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryWarning {
    /// `0x016DFF70` / `0x016DFFF8` / `0x016DFF34`: no manager or no record.
    NoRecord,
    /// `0x016DFFB0` / `0x016E0038`: the texture did not load.
    LoadFailed,
}

/// One registered entry: the pack id (`+0`) and the entry id (`+4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub rec: u32,
    pub pack: u32,
    pub id: u32,
}

/// A pack record's entry lists: `+0x4C` textures, `+0x50` models. The
/// first entry becomes the head with its links (`+0x24` / `+0x28`, models
/// `+0xA0` / `+0xA4`) cleared; later ones are inserted by `0x00F4C4A0` /
/// `0x00F4C520`, kept here in insertion order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackEntries {
    /// `+8`.
    pub pack: u32,
    pub textures: Vec<Entry>,
    pub models: Vec<Entry>,
}

impl PackEntries {
    /// A texture from a wtb file: a failed load gives the record back and
    /// warns.
    /// Original: 0x00F4AA90
    pub fn add_texture_wtb(&mut self, eng: &mut impl EntryEngine, id: u32, wtb: u32) -> bool {
        self.texture(eng, id, |e, rec| e.load_wtb(rec, wtb))
    }

    /// A texture from a wta/wtp pair (`wta` 0 = load the wtp as a wtb).
    /// Original: 0x00F4AB60
    pub fn add_texture_pair(&mut self, eng: &mut impl EntryEngine, id: u32, wta: u32, wtp: u32) -> bool {
        self.texture(eng, id, |e, rec| if wta == 0 { e.load_wtb(rec, wtp) } else { e.load_pair(rec, wta, wtp) })
    }

    fn texture<E: EntryEngine>(&mut self, eng: &mut E, id: u32, load: impl FnOnce(&mut E, u32) -> bool) -> bool {
        let rec = if eng.textures_ready() { eng.alloc_texture() } else { None };
        let Some(rec) = rec else {
            eng.warn(EntryWarning::NoRecord, id);
            return false;
        };
        if !load(eng, rec) {
            eng.free_texture(rec);
            eng.warn(EntryWarning::LoadFailed, id);
            return false;
        }
        eng.register_texture(rec);
        self.textures.push(Entry { rec, pack: self.pack, id });
        true
    }

    /// A model from a dat (+ dtt): its load is not checked.
    /// Original: 0x00F4AC40
    pub fn add_model(&mut self, eng: &mut impl EntryEngine, id: u32, dat: u32, dtt: u32) -> bool {
        let rec = if eng.models_ready() { eng.alloc_model() } else { None };
        let Some(rec) = rec else {
            eng.warn(EntryWarning::NoRecord, id);
            return false;
        };
        eng.load_model(rec, dat, dtt, id);
        eng.register_model(rec);
        self.models.push(Entry { rec, pack: self.pack, id });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Eng {
        ready: bool,
        next: u32,
        fail_load: bool,
        log: Vec<String>,
    }

    impl EntryEngine for Eng {
        fn textures_ready(&self) -> bool {
            self.ready
        }
        fn models_ready(&self) -> bool {
            self.ready
        }
        fn alloc_texture(&mut self) -> Option<u32> {
            self.next += 1;
            Some(self.next)
        }
        fn alloc_model(&mut self) -> Option<u32> {
            self.next += 1;
            Some(self.next)
        }
        fn load_wtb(&mut self, rec: u32, wtb: u32) -> bool {
            self.log.push(format!("wtb {rec} {wtb}"));
            !self.fail_load
        }
        fn load_pair(&mut self, rec: u32, wta: u32, wtp: u32) -> bool {
            self.log.push(format!("pair {rec} {wta} {wtp}"));
            !self.fail_load
        }
        fn load_model(&mut self, rec: u32, dat: u32, dtt: u32, id: u32) {
            self.log.push(format!("model {rec} {dat} {dtt} {id}"));
        }
        fn free_texture(&mut self, rec: u32) {
            self.log.push(format!("free {rec}"));
        }
        fn register_texture(&mut self, rec: u32) {
            self.log.push(format!("reg {rec}"));
        }
        fn register_model(&mut self, rec: u32) {
            self.log.push(format!("regm {rec}"));
        }
        fn warn(&mut self, what: EntryWarning, id: u32) {
            self.log.push(format!("warn {what:?} {id}"));
        }
    }

    #[test]
    fn adders_load_register_and_link() {
        let mut p = PackEntries { pack: 0x2A, ..Default::default() };
        let mut e = Eng::default();
        assert!(!p.add_texture_wtb(&mut e, 5, 100));
        assert_eq!(e.log, ["warn NoRecord 5"]);
        e.ready = true;
        e.log.clear();
        assert!(p.add_texture_pair(&mut e, 6, 0, 101));
        assert!(p.add_texture_pair(&mut e, 7, 102, 103));
        assert!(p.add_model(&mut e, 8, 104, 0));
        assert_eq!(e.log, ["wtb 1 101", "reg 1", "pair 2 102 103", "reg 2", "model 3 104 0 8", "regm 3"]);
        assert_eq!(p.textures, [Entry { rec: 1, pack: 0x2A, id: 6 }, Entry { rec: 2, pack: 0x2A, id: 7 }]);
        assert_eq!(p.models, [Entry { rec: 3, pack: 0x2A, id: 8 }]);
        e.fail_load = true;
        e.log.clear();
        assert!(!p.add_texture_wtb(&mut e, 9, 105));
        assert_eq!(e.log, ["wtb 4 105", "free 4", "warn LoadFailed 9"]);
        assert_eq!(p.textures.len(), 2);
    }
}
