//! Object resources (`Engine: Loaders and resources`, `0x009FE180`–
//! `0x00A01170`): an object id's file names and the request / release /
//! ready / loaded fan-out over its dependencies (the creation table at
//! `0x01890208`), its language variant and its linked second object, all
//! through the object read system (`obj_read`).

use crate::obj_id::{id_to_name, remap_alias, CLASS_PREFIXES, DLC_PREFIXES};
use crate::obj_read::{ObjReadSystem, ReadHooks};
use std::sync::atomic::{AtomicBool, Ordering};

/// `DAT_01BEA064` bit 15: no `_us` suffix on language-variant files.
pub static NO_LANG_SUFFIX: AtomicBool = AtomicBool::new(false);

/// Ids the read system never loads (always resident), `0x0189E7B8`.
pub const ALWAYS_LOADED: [u32; 56] = [
    0x50000, 0x50001, 0x40006, 0x40007, 0x40009, 0x4000a, 0x4000b, 0x44000, 0x44010, 0x44020, 0x42000,
    0x42001, 0x42002, 0x42003, 0x42004, 0x42005, 0x42006, 0x4200f, 0x4200b, 0x4200e, 0x42110, 0x42111,
    0x42113, 0x42114, 0x42115, 0x42118, 0x42119, 0x42200, 0x42220, 0x42300, 0x42320, 0x42380, 0x42381,
    0x423a0, 0x42415, 0x42310, 0x43000, 0x20122, 0x2e012, 0x1ffff, 0x400fd, 0x41000, 0x41001, 0x41002,
    0x41003, 0x41004, 0x41005, 0x41006, 0x41007, 0x41008, 0x3f000, 0x3f001, 0xaf000, 0x42130, 0x42131,
    0x700000,
];

/// One record of the language table `0x0189EAB8`: the object, its language
/// variant and its linked second object (−1 none).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LangEntry {
    pub id: u32,
    pub lang: u32,
    pub second: u32,
}

const fn le(id: u32, lang: u32, second: u32) -> LangEntry {
    LangEntry { id, lang, second }
}
const N: u32 = 0xFFFF_FFFF;
const Z: LangEntry = le(0, 0, 0);

/// `0x0189EAB8` (0x40 records of 12 bytes; the tail is zero).
pub const LANG_TABLE: [LangEntry; 64] = [
    le(0x10010, 0x1e010, 0x1ffff), le(0x20010, 0x2e010, 0x2e012), le(0x20020, 0x2e020, N),
    le(0x20110, 0x2e110, N), le(0x20140, 0x2e140, 0x2e012), le(0x20142, 0x2e142, 0x2e012),
    le(0x20144, 0x2e144, 0x2e012), le(0x20150, 0x2e150, 0x2e012), le(0x20152, 0x2e152, 0x2e012),
    le(0x20160, 0x2e160, 0x2e012), le(0x20170, 0x2e170, 0x2e012), le(0x20220, 0x2e220, N),
    le(0x20221, 0x2e221, N), le(0x20310, 0x2e310, N), le(0x20312, 0x2e312, N), le(0x2031b, 0x2e312, N),
    le(0x201a0, 0x2e1a0, N), le(0x20700, 0x2e700, N), le(0x2070a, 0x2e700, N), le(0x20600, 0x2e600, N),
    le(0x20130, 0x2e130, N), le(0x2c010, 0x2e010, 0x2e012), le(0x2c110, 0x2e110, N),
    le(0x2c140, 0x2e140, 0x2e012), le(0x2c142, 0x2e142, 0x2e012), le(0x2c144, 0x2e144, 0x2e012),
    le(0x2c150, 0x2e150, 0x2e012), le(0x2c152, 0x2e152, 0x2e012), le(0x2c160, 0x2e160, 0x2e012),
    le(0x2c170, 0x2e170, 0x2e012), le(0x2c220, 0x2e220, N), le(0x2c221, 0x2e221, N),
    le(0x2c310, 0x2e310, N), le(0x2c312, 0x2e312, N), le(0x2c31b, 0x2e312, N), le(0x2c1a0, 0x2e1a0, N),
    le(0x2c700, 0x2e702, N), le(0x2c70a, 0x2e702, N), le(0x2c600, 0x2e600, N),
    le(0x28010, 0x2e010, 0x2e012), le(0x28110, 0x2e110, N), le(0x28140, 0x2e140, 0x2e012),
    le(0x28142, 0x2e142, 0x2e012), le(0x28144, 0x2e144, 0x2e012), le(0x28150, 0x2e150, 0x2e012),
    le(0x28152, 0x2e152, 0x2e012), le(0x28160, 0x2e160, 0x2e012), le(0x28170, 0x2e170, 0x2e012),
    le(0x28220, 0x2e220, N), le(0x28221, 0x2e221, N), Z, Z, Z, Z, Z, Z, Z, Z, Z, Z, Z, Z, Z, Z,
];

/// Dependencies of `(id, sub)` from the creation table (`0x009F9ED0`, the
/// words at `+8` of the record; zero-terminated, at most 48 used).
pub type DepsFn<'a> = &'a dyn Fn(u32, u32) -> Option<Vec<u32>>;

const MAX_DEPS: usize = 0x30;

fn deps_of(deps: DepsFn, id: u32, sub: u32) -> Option<Vec<u32>> {
    deps(id, sub).map(|d| d.into_iter().take(MAX_DEPS).take_while(|&x| x != 0).collect())
}

/// The language suffix of an id: `_us` for any id named in the language
/// table's variant or second column (zero rows included) and four extra
/// ids, unless `DAT_01BEA064` bit 15.
fn lang_suffix(id: u32) -> &'static str {
    let listed = LANG_TABLE.iter().any(|e| e.lang == id)
        || LANG_TABLE.iter().any(|e| e.second == id)
        || matches!(id, 0x1e012 | 0x1fff2 | 0x1e013 | 0x1fff3);
    if listed && !NO_LANG_SUFFIX.load(Ordering::Relaxed) {
        "_us"
    } else {
        ""
    }
}

fn path_with(id: u32, ext: &str) -> Option<String> {
    let lang = lang_suffix(id);
    let serial = id & 0xFFFF;
    if id & 0xFF00_0000 == 0 {
        let (_, p) = CLASS_PREFIXES.iter().find(|(k, _)| *k == id & 0xFFFF_0000)?;
        return Some(format!("{p}\\{p}{serial:04x}{lang}{ext}"));
    }
    let (_, pack) = DLC_PREFIXES.iter().find(|(k, _)| *k == id & 0xFF00_0000)?;
    let (_, p) = CLASS_PREFIXES.iter().find(|(k, _)| *k == id & 0xF0000)?;
    Some(format!("{pack}\\{p}{serial:04x}{lang}{ext}"))
}

/// Original: 0x009FE180 (object file path `<dir>\<prefix><id %04x><lang>
/// <ext>`, e.g. `pl\pl0010.dat`; DLC ids use the pack name as the folder;
/// `dtt` picks `.dtt` over `.dat`). `None` when no prefix matches.
pub fn object_path(id: u32, dtt: bool) -> Option<String> {
    path_with(id, if dtt { ".dtt" } else { ".dat" })
}

/// Original: 0x009FE410 (the language-table record of an object whose
/// variant file exists).
pub fn lang_record(h: &mut dyn ReadHooks, id: u32) -> Option<LangEntry> {
    let e = *LANG_TABLE.iter().find(|e| e.id != 0 && e.id == id)?;
    // The exe tests an unset buffer when no prefix matches; treated as missing.
    let p = path_with(e.lang, ".dat")?;
    h.exists(&p).then_some(e)
}

/// Original: 0x009FE620 (the record of an object whose linked second object
/// exists).
pub fn second_record(h: &mut dyn ReadHooks, id: u32) -> Option<LangEntry> {
    let e = *LANG_TABLE.iter().find(|e| e.id != 0 && e.id == id && e.second != N)?;
    let p = object_path(e.second, false)?;
    h.exists(&p).then_some(e)
}

/// Always-resident id (`0x0189E7B8`).
pub fn always_loaded(id: u32) -> bool {
    ALWAYS_LOADED.contains(&id)
}

/// Neither always resident nor an `0x9xxxx` (scene) id.
fn managed(id: u32) -> bool {
    !always_loaded(id) && id & 0xFFFF_0000 != 0x90000
}

/// Original: 0x009FE6B0 (an object's data is present: the pair in `out`).
/// Always-resident and scene ids give an empty pair and false.
pub fn object_present(sys: &ObjReadSystem, id: u32, out: &mut [Option<u32>; 2]) -> bool {
    if !managed(id) {
        *out = [None; 2];
        return false;
    }
    sys.object_data(remap_alias(id), out)
}

/// Original: 0x009FE710 (use an object: second reference on its files, its
/// dependencies (by the aliased id), its language variant and second object).
pub fn use_object_res(sys: &mut ObjReadSystem, h: &mut dyn ReadHooks, deps: DepsFn, id: u32, sub: u32) {
    for_use(sys, h, deps, id, sub, ObjReadSystem::use_object);
}

/// Original: 0x009FE7D0 (drop the uses taken by `0x009FE710`).
pub fn unuse_object_res(sys: &mut ObjReadSystem, h: &mut dyn ReadHooks, deps: DepsFn, id: u32, sub: u32) {
    for_use(sys, h, deps, id, sub, ObjReadSystem::unuse_object);
}

fn for_use(
    sys: &mut ObjReadSystem,
    h: &mut dyn ReadHooks,
    deps: DepsFn,
    id: u32,
    sub: u32,
    f: fn(&mut ObjReadSystem, u32),
) {
    if !managed(id) {
        return;
    }
    let u = remap_alias(id);
    f(sys, u);
    for d in deps_of(deps, u, sub).unwrap_or_default() {
        f(sys, remap_alias(d));
    }
    if let Some(e) = lang_record(h, u) {
        f(sys, e.lang);
    }
    if let Some(e) = second_record(h, u) {
        f(sys, e.second);
    }
}

/// Original: 0x00A00A60 (request an object's data, its dependencies, its
/// language variant and second object). A failure releases the object and
/// the dependencies requested so far (in reverse) and returns false.
pub fn request_object_res(sys: &mut ObjReadSystem, h: &mut dyn ReadHooks, deps: DepsFn, id: u32, sub: u32) -> bool {
    if !managed(id) {
        return true;
    }
    if !sys.request_object(h, remap_alias(id)) {
        return false;
    }
    let list = deps_of(deps, id, sub).unwrap_or_default();
    let mut done = 0;
    let mut ok = true;
    for &d in &list {
        if !sys.request_object(h, remap_alias(d)) {
            ok = false;
            break;
        }
        done += 1;
    }
    if ok {
        if let Some(e) = lang_record(h, id) {
            ok = sys.request_object(h, remap_alias(e.lang));
        }
    }
    if ok {
        if let Some(e) = second_record(h, id) {
            ok = sys.request_object(h, remap_alias(e.second));
        }
    }
    if ok {
        return true;
    }
    sys.release_object(remap_alias(id));
    for &d in list[..done].iter().rev() {
        sys.release_object(remap_alias(d));
    }
    false
}

/// Original: 0x00A00BD0 (release what `0x00A00A60` requested).
pub fn release_object_res(sys: &mut ObjReadSystem, h: &mut dyn ReadHooks, deps: DepsFn, id: u32, sub: u32) {
    if !managed(id) {
        return;
    }
    sys.release_object(remap_alias(id));
    for d in deps_of(deps, id, sub).unwrap_or_default() {
        sys.release_object(remap_alias(d));
    }
    if let Some(e) = lang_record(h, id) {
        sys.release_object(remap_alias(e.lang));
    }
    if let Some(e) = second_record(h, id) {
        sys.release_object(remap_alias(e.second));
    }
}

fn all_of(
    sys: &ObjReadSystem,
    h: &mut dyn ReadHooks,
    deps: DepsFn,
    id: u32,
    sub: u32,
    f: fn(&ObjReadSystem, u32) -> bool,
) -> bool {
    if !managed(id) {
        return true;
    }
    if !f(sys, remap_alias(id)) {
        return false;
    }
    if deps_of(deps, id, sub).unwrap_or_default().into_iter().any(|d| !f(sys, remap_alias(d))) {
        return false;
    }
    if let Some(e) = lang_record(h, id) {
        if !f(sys, remap_alias(e.lang)) {
            return false;
        }
    }
    if let Some(e) = second_record(h, id) {
        if !f(sys, remap_alias(e.second)) {
            return false;
        }
    }
    true
}

/// Original: 0x00A00CA0 (object data and everything it needs is ready, i.e.
/// not loading).
pub fn object_res_ready(sys: &ObjReadSystem, h: &mut dyn ReadHooks, deps: DepsFn, id: u32, sub: u32) -> bool {
    all_of(sys, h, deps, id, sub, ObjReadSystem::object_ready)
}

/// Original: 0x00A00F80 (object data and everything it needs is loaded).
pub fn object_res_loaded(sys: &ObjReadSystem, h: &mut dyn ReadHooks, deps: DepsFn, id: u32, sub: u32) -> bool {
    all_of(sys, h, deps, id, sub, ObjReadSystem::object_loaded)
}

/// The handle `0x00A01170` fills in (`{id, sub, 0}`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ObjResHandle {
    pub id: u32,
    pub sub: u32,
    pub extra: u32,
}

/// Original: 0x00A01170 (create-or-get an object's data synchronously):
/// resident / scene ids → empty pair, true; present → true; else request,
/// set watchdog mask bit 1 (`0x00E9C100(1)`), wait for the reads
/// (`0x00A4A6B0`: `DAT_01BEA060 |= 0x4000` then `0x00DD8570(1)`, given here
/// as `wait`), check (a warning naming the object when it is still missing)
/// and drop the request again.
pub fn load_object_sync(
    sys: &mut ObjReadSystem,
    h: &mut dyn ReadHooks,
    deps: DepsFn,
    handle: &mut ObjResHandle,
    out: &mut [Option<u32>; 2],
    id: u32,
    sub: u32,
    wait: &mut dyn FnMut(&mut ObjReadSystem, &mut dyn ReadHooks),
) -> bool {
    if !managed(id) {
        *out = [None; 2];
        return true;
    }
    if object_present(sys, id, out) {
        return true;
    }
    if request_object_res(sys, h, deps, id, sub) {
        *handle = ObjResHandle { id, sub, extra: 0 };
        sys.set_mask(1);
        wait(sys, h);
        if object_present(sys, id, out) {
            release_object_res(sys, h, deps, id, sub);
            return true;
        }
        log::debug!("object {} failed to load", id_to_name(id, false).0);
        release_object_res(sys, h, deps, id, sub);
    }
    *out = [None; 2];
    false
}
