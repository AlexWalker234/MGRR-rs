//! Object base (`cObj` / `Behavior`) members in 0x00A90970..0x00A936D0
//! (`Blade engine: Object base`): the 256-byte formatter, the attack-record
//! copy, the tagged free stack, the attached-object list walks, the model
//! work, the `BehaviorAppBase` init (cloth works), room / transform
//! accessors, the class data work, the hit-volume list at +0x7A8 and the
//! effect-attr list at +0x7A4.
//!
//! Fields keep their exe offsets ([`Fields`] for init-heavy members). Every
//! engine call that is not ported goes through [`A9bEngine`], one method per
//! exe callee, named in its doc comment.
#![allow(dead_code)]

use std::collections::BTreeMap;

use bevy::prelude::Vec3;

use crate::camera_core::{euler5, transform_normal, Mat};
use crate::obj_base_a9::AttachRecord;

/// Opaque engine handle (a pointer in the exe; 0 = none).
pub type Handle = u32;

/// The words of an object by exe offset (only the ones a member touches).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fields(pub BTreeMap<u32, u32>);

impl Fields {
    pub fn get(&self, off: u32) -> u32 {
        self.0.get(&off).copied().unwrap_or(0)
    }
    pub fn set(&mut self, off: u32, v: u32) {
        self.0.insert(off, v);
    }
    pub fn f(&self, off: u32) -> f32 {
        f32::from_bits(self.get(off))
    }
    pub fn setf(&mut self, off: u32, v: f32) {
        self.set(off, v.to_bits());
    }
    pub fn seti(&mut self, off: u32, v: i32) {
        self.set(off, v as u32);
    }
}

/// Engine calls used by this module (one per exe callee).
pub trait A9bEngine {
    /// `0x00A81330`: resolve an attach handle (0 = gone).
    fn resolve(&mut self, handle: Handle) -> Handle;
    /// `0x00A805F0`: end an object.
    fn obj_end(&mut self, obj: Handle);
    /// `0x00A7C800` +0x4C0: the object's flag word.
    fn obj_flags_4c0(&mut self, obj: Handle) -> &mut u32;
    /// `0x00C6FCB0`: release a navigation work.
    fn nav_release(&mut self, work: Handle);
    /// `DAT_01BE9BF4` vfunc +0xC: a new model work.
    fn model_work_new(&mut self) -> Handle;
    /// `DAT_01BE9BF4` vfunc +0: the motion work of a model work.
    fn motion_work(&mut self, model: Handle) -> Handle;
    /// Vfunc +0x1D4 / +0x1F0 / +0x1EC of the object (`BehaviorAppBase`).
    fn vt_1d4(&mut self, v: u32);
    fn vt_1f0(&mut self, v: u32);
    fn vt_1ec(&mut self);
    /// `0x00DE4550(name, 0)`: a file of the object's DAT (0 = none).
    fn dat_file(&mut self, name: &str) -> Handle;
    /// `0x00DD3500(0xBE0)` + `0x009FAD80`: a new cloth work (0 = no memory).
    fn cloth_new(&mut self) -> Handle;
    /// `0x00A04230(file, model, obj, 0.5)`: cloth init.
    fn cloth_init(&mut self, cloth: Handle, file: Handle, stiffness: f32) -> bool;
    /// `0x00A01300` + `0x00DD4920`: cloth destroy and free.
    fn cloth_free(&mut self, cloth: Handle);
    /// `0x00A04490`: cloth wind (`clw`) data.
    fn cloth_wind(&mut self, cloth: Handle, file: Handle);
    /// `0x00A04420`: cloth hit (`clh`) data.
    fn cloth_hit(&mut self, cloth: Handle, file: Handle);
    /// `0x00DD5650`: warning log.
    fn log(&mut self, msg: &str);
    /// `0x009F8AB0`: the base room set.
    fn base_set_room(&mut self, room: u32);
    /// `0x008E26E0`: the collision work's room.
    fn coll_set_room(&mut self, room: u32);
    /// Proxy +0x7B0 vfunc +0x114: its room.
    fn proxy_set_room(&mut self, room: u32);
    /// `0x00D72970` vfunc +4 / +8: class data work get / release by id.
    fn class_data_get(&mut self, id: u32, name_494: u32) -> Handle;
    fn class_data_release(&mut self, id: u32);
    /// `0x00950640`: item rate table release by id.
    fn item_rate_release(&mut self, id: u32);
    /// `0x008F0EA0`: proxy add.
    fn proxy_add(&mut self);
    /// `0x00912890(DAT_01885D20)`: body add to the world.
    fn body_add(&mut self);
    /// `0x00DD7270` (+ `0x00DD4920`): release / free the lock +0x638.
    fn lock_release(&mut self, lock: Handle);
    fn lock_free(&mut self, lock: Handle);
    /// Vfunc 0 (delete, flag 1) of a heap object.
    fn delete(&mut self, obj: Handle);
    /// `0x00A7C890` model, `0x00E33E50(0)` its motion, the object's vfunc +0x64.
    fn model_motion_playing(&mut self) -> bool;
    fn vt_64(&mut self);
    /// `0x00A17AA0` plain pose update, `0x00A17A40` full one.
    fn pose_plain(&mut self);
    fn pose_full(&mut self);
    /// `0x00D82650`: sound work +0x7CC destroy (then freed).
    fn sound_work_free(&mut self, work: Handle);
    /// Vfunc +4 (flag 1) of a sound object (+0x7D4 / +0x7D0).
    fn release(&mut self, obj: Handle);
    /// `0x00D7B0F0` + `0x00D773C0` vfunc +0x10 / +0x14: unregister an effect
    /// attribute / a hit volume.
    fn effect_attr_unregister(&mut self, e: Handle);
    fn hit_volume_unregister(&mut self, v: Handle);
}

/// Original: 0x00A90970 (`vsprintf_s` into a 256-byte buffer). The text is
/// formatted by the caller; `vsprintf_s` leaves an empty string when it does
/// not fit (255 characters + NUL).
/// DEVIATION: Rust formatting instead of the C varargs.
pub fn format256(text: &str) -> String {
    if text.len() >= 0x100 {
        String::new()
    } else {
        text.to_owned()
    }
}

/// An attack record (17 words): word 0, the handles at words 1 and 2, words
/// 3..=5 and 8..=16. Words 6 / 7 are not copied by 0x00A90A70.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttackRecord(pub [u32; 17]);

impl AttackRecord {
    /// Original: 0x00A90A70 (copy an attack record). `assign` is the handle
    /// copy `0x00A7C940` (`dst` slot, source value).
    pub fn copy_from(&mut self, src: &AttackRecord, mut assign: impl FnMut(&mut u32, u32)) {
        self.0[0] = src.0[0];
        assign(&mut self.0[1], src.0[1]);
        assign(&mut self.0[2], src.0[2]);
        for i in (3..=5).chain(8..=16) {
            self.0[i] = src.0[i];
        }
    }
}

/// The tagged free stack of 0x00A90D80 / 0x00A90DD0: head, a 32-bit tag
/// bumped on every pop, and a count at +8. Nodes link through their +0x10.
/// DEVIATION: single-threaded; the exe uses `LOCK CMPXCHG(8B)`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TaggedStack {
    pub nodes: Vec<Handle>,
    pub tag: u32,
    pub count: i32,
}

impl TaggedStack {
    /// Original: 0x00A90D80 (push, count + 1).
    pub fn push(&mut self, node: Handle) {
        self.nodes.push(node);
        self.count += 1;
    }

    /// Original: 0x00A90DD0 (pop): the node (`None` when empty) and the tag
    /// returned in EDX; a successful pop bumps the tag and drops the count.
    pub fn pop(&mut self, tag_in: u32) -> (Option<Handle>, u32) {
        match self.nodes.pop() {
            None => (None, tag_in),
            Some(n) => {
                self.tag = self.tag.wrapping_add(1);
                self.count -= 1;
                (Some(n), self.tag)
            }
        }
    }
}

/// Original: 0x00A91A00 (end every attached object, then delete the list).
pub fn attach_end_all(list: &mut Option<Vec<AttachRecord>>, e: &mut dyn A9bEngine) {
    if let Some(recs) = list.as_ref() {
        for r in recs {
            let o = e.resolve(r.handle);
            if o != 0 {
                e.obj_end(o);
            }
        }
        *list = None;
    }
}

fn attach_flag(list: &Option<Vec<AttachRecord>>, e: &mut dyn A9bEngine, hide: bool) {
    for r in list.iter().flatten() {
        let o = e.resolve(r.handle);
        if o != 0 {
            let f = e.obj_flags_4c0(o);
            if hide {
                *f |= 4;
            } else {
                *f &= !4;
            }
        }
    }
}

/// Original: 0x00A91B20 (hide every attached object: bit 2 of +0x4C0).
pub fn attach_hide_all(list: &Option<Vec<AttachRecord>>, e: &mut dyn A9bEngine) {
    attach_flag(list, e, true);
}

/// Original: 0x00A91B80 (show every attached object).
pub fn attach_show_all(list: &Option<Vec<AttachRecord>>, e: &mut dyn A9bEngine) {
    attach_flag(list, e, false);
}

/// Original: 0x00A91BE0 (the record of an object): its index, or the list
/// length (the end pointer) when none resolves to `obj`.
pub fn attach_index_of(recs: &[AttachRecord], obj: Handle, e: &mut dyn A9bEngine) -> usize {
    recs.iter().position(|r| e.resolve(r.handle) == obj).unwrap_or(recs.len())
}

/// Original: 0x00A91C40 / 0x00A91C60 (release the navigation work +0x81C /
/// +0x820, `0x00C6FCB0`).
pub fn nav_release_81c(f: &Fields, e: &mut dyn A9bEngine) {
    e.nav_release(f.get(0x81C));
}
pub fn nav_release_820(f: &Fields, e: &mut dyn A9bEngine) {
    e.nav_release(f.get(0x820));
}

/// The small record built by 0x00A91CA0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmallRecord {
    /// +0 (u16) 0, +2 (u16) 0xFFFF, +4 (u8) 0, +5 (unaligned u32) -1.
    pub w0: u16,
    pub w2: u16,
    pub b4: u8,
    pub d5: i32,
    /// +0xC 0.
    pub d_c: u32,
    /// +0x14 scale 1 (written as the word 1).
    pub d_14: u32,
}

/// Original: 0x00A91CA0 (small record constructor). The two handle inits
/// `0x00A7C930` / `0x00A7C950` are the caller's.
pub fn small_record_new(mut init_a: impl FnMut(), mut init_b: impl FnMut()) -> SmallRecord {
    init_a();
    init_b();
    SmallRecord { w0: 0, w2: 0xFFFF, b4: 0, d5: -1, d_c: 0, d_14: 1 }
}

/// A shared model work: refcount +4, its critical section used when +0x20
/// is set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SharedModelWork {
    pub handle: Handle,
    pub refs: i32,
    pub locked: bool,
}

/// Original: 0x00A91E10 (`Behavior` +0x118: the model work +0x584 and its
/// motion work +0x588). Without a shared work a new one comes from
/// `DAT_01BE9BF4`; a shared one gets a reference. True when the motion work
/// is non-null.
pub fn model_work_get(f: &mut Fields, shared: Option<&mut SharedModelWork>, e: &mut dyn A9bEngine) -> bool {
    let model = match shared {
        None => e.model_work_new(),
        Some(s) => {
            // The refcount is bumped under the work's critical section when
            // +0x20 is set.
            s.refs += 1;
            s.handle
        }
    };
    f.set(0x584, model);
    let m = e.motion_work(model);
    f.set(0x588, m);
    m != 0
}

/// Load one cloth set (`_0_N_clp/clw/clh.bxm`) into `slot` (+0x76C or
/// +0x770). `Err(())` = out of memory (the init fails), `Ok(None)` = no
/// `clp` file, `Ok(Some(ok))` = the `clp` file was there and init gave `ok`.
fn load_cloth(f: &mut Fields, slot: u32, set: u32, e: &mut dyn A9bEngine) -> Result<Option<bool>, ()> {
    let clp = e.dat_file(&format!("_0_{set}_clp.bxm"));
    if clp == 0 {
        return Ok(None);
    }
    let c = e.cloth_new();
    f.set(slot, c);
    if c == 0 {
        e.log(&format!("cloth: no memory ({:#x})", f.get(0x4B0)));
        return Err(());
    }
    if !e.cloth_init(c, clp, 0.5) {
        e.cloth_free(c);
        f.set(slot, 0);
        e.log(&format!("cloth: init failed ({:#x} {:#x})", f.get(0x4B4), f.get(0x4B0)));
        return Ok(Some(false));
    }
    let w = e.dat_file(&format!("_0_{set}_clw.bxm"));
    if w != 0 {
        e.cloth_wind(c, w);
    }
    let h = e.dat_file(&format!("_0_{set}_clh.bxm"));
    if h != 0 {
        e.cloth_hit(c, h);
    }
    Ok(Some(true))
}

/// Original: 0x00A91E90 (`BehaviorAppBase` init, ~ every object's startup).
/// Resets the base words, loads the cloth works (`_0_1_*` for ids 0x60330 /
/// 0x60332, else `_0_0_*`, plus `_0_1_*` into +0x770 for 0x20110) and sets
/// +0x768 when a cloth set was found, then the tail defaults. False only
/// when a cloth work cannot be allocated.
pub fn app_base_init(f: &mut Fields, e: &mut dyn A9bEngine) -> bool {
    for o in [0x560, 0x564, 0x568, 0x56C] {
        f.set(o, 0);
    }
    f.setf(0x600, 0.1);
    for o in [0x778, 0x77C, 0x780, 0x754, 0x63C, 0x638, 0x7C8, 0x640] {
        f.set(o, 0);
    }
    e.vt_1d4(0);
    f.seti(0x6C4, -1);
    for o in [0x6D0, 0x6D4, 0x6D8] {
        f.set(o, 0);
    }
    // inferred: +0x6DC takes a stack word the decompile leaves uninitialised;
    // modelled as 0.
    f.set(0x6DC, 0);
    f.seti(0x6E4, -1);
    f.seti(0x6E0, -1);
    f.setf(0x6E8, 1.0);
    f.setf(0x738, 1.0);
    for o in [0x6EC, 0x730, 0x734, 0x73C, 0x748, 0x6C0, 0x674, 0x80C, 0x690, 0x710, 0x768, 0x800] {
        f.set(o, 0);
    }
    // +0x6B0 and +0x590 are bytes.
    f.set(0x6B0, f.get(0x6B0) & !0xFF);
    f.set(0x590, f.get(0x590) & !0xFF);
    let id = f.get(0x4B0);
    if id == 0x60330 || id == 0x60332 {
        match load_cloth(f, 0x76C, 1, e) {
            Err(()) => return false,
            Ok(Some(true)) => f.set(0x768, 1),
            _ => {}
        }
    } else {
        match load_cloth(f, 0x76C, 0, e) {
            Err(()) => return false,
            Ok(None) => {}
            Ok(Some(_)) => {
                if id == 0x20110 && load_cloth(f, 0x770, 1, e).is_err() {
                    return false;
                }
                f.set(0x768, 1);
            }
        }
    }
    f.set(0x6BC, 0);
    e.vt_1f0(1);
    f.setf(0x784, 1.0);
    f.seti(0x814, -1);
    f.set(0x810, 0);
    e.vt_1ec();
    f.set(0x83C, f.get(0x51C));
    f.set(0x840, 1);
    f.set(0x844, 1);
    true
}

/// Original: 0x00A924A0 (`BehaviorAppBase` +0x3C set room): the base
/// (`0x009F8AB0`), every hit volume's +0x370, the collision work +0x764
/// and the proxy +0x7B0.
pub fn set_room(f: &Fields, volumes_370: &mut [u32], room: u32, e: &mut dyn A9bEngine) {
    e.base_set_room(room);
    for v in volumes_370.iter_mut() {
        *v = room;
    }
    if f.get(0x764) != 0 {
        e.coll_set_room(room);
    }
    if f.get(0x7B0) != 0 {
        e.proxy_set_room(room);
    }
}

/// Original: 0x00A92640 (right axis): (1, 0, 0) turned by the rotation +0x90
/// (order 5) and the frame +0xB0, plus +0xE0.
pub fn right_axis(rot_90: Vec3, frame_b0: &Mat, plus_e0: Vec3) -> Vec3 {
    transform_normal(transform_normal(Vec3::X, &euler5(rot_90)), frame_b0) + plus_e0
}

/// The model transform accessors of `Behavior` (+0x68 .. +0x90): through
/// the model (`0x00A7C8B0` / `8D0` / `8F0`, setters `0x00A7CE90` / `CEC0` /
/// `CF00` / `CF90`) when +0x4F0 is set; position and rotation default to
/// `DAT_01BE9C00` (zero), scale to `DAT_018A4F80` (1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelXform {
    pub pos: Vec3,
    pub rot: Vec3,
    pub scale: Vec3,
}

/// Original: 0x00A92780 / 0x00A92950 / 0x00A92990 (position / rotation /
/// scale getters).
pub fn xform_get(model: Option<&ModelXform>) -> ModelXform {
    model.copied().unwrap_or(ModelXform { pos: Vec3::ZERO, rot: Vec3::ZERO, scale: Vec3::ONE })
}

impl ModelXform {
    /// Original: 0x00A927A0 (set position).
    pub fn set_pos(m: Option<&mut ModelXform>, p: Vec3) {
        if let Some(m) = m {
            m.pos = p;
        }
    }
    /// Original: 0x00A927C0 (move by, `0x00A7CEC0`).
    pub fn move_by(m: Option<&mut ModelXform>, d: Vec3) {
        if let Some(m) = m {
            m.pos += d;
        }
    }
    /// Original: 0x00A927E0 (move up by a height: (0, h, 0) through
    /// `0x00A7CEC0`).
    pub fn move_up(m: Option<&mut ModelXform>, h: f32) {
        Self::move_by(m, Vec3::new(0.0, h, 0.0));
    }
    /// Original: 0x00A92970 (set rotation).
    pub fn set_rot(m: Option<&mut ModelXform>, r: Vec3) {
        if let Some(m) = m {
            m.rot = r;
        }
    }
    /// Original: 0x00A929B0 (set scale).
    pub fn set_scale(m: Option<&mut ModelXform>, s: Vec3) {
        if let Some(m) = m {
            m.scale = s;
        }
    }
}

/// Warp callbacks of 0x00A928B0.
pub trait WarpHost {
    /// `0x00A7CE90` / `0x00A7CF00` / `0x00A7CF90`: model position, rotation,
    /// scale.
    fn set_xform(&mut self, pos: Vec3, rot: Vec3, scale: Vec3);
    /// `0x00A17A40`: the full pose update.
    fn pose_full(&mut self);
    /// `0x008E6C60(on)` / `0x008E4580(pos, 1)`: collision physics, teleport.
    fn coll_physics(&mut self, on: bool);
    fn coll_teleport(&mut self, pos: Vec3);
    /// `0x008F3CB0(obj)`: the proxy follows.
    fn proxy_sync(&mut self);
    /// `0x009FB990`: a cloth work follows (+0x76C / +0x770).
    fn cloth_sync(&mut self, slot: u32);
}

/// Original: 0x00A928B0 (`BehaviorAppBase` +0x78 warp).
pub fn warp(f: &Fields, pos: Vec3, rot: Vec3, scale: Vec3, h: &mut dyn WarpHost) {
    h.set_xform(pos, rot, scale);
    h.pose_full();
    if f.get(0x764) != 0 {
        h.coll_physics(false);
        h.coll_teleport(pos);
        h.coll_physics(true);
    }
    if f.get(0x7B0) != 0 {
        h.proxy_sync();
    }
    for s in [0x76C, 0x770] {
        if f.get(s) != 0 {
            h.cloth_sync(s);
        }
    }
}

/// Original: 0x00A929D0 (class data work +0x754 by the id +0x4B4).
pub fn class_data_get(f: &mut Fields, e: &mut dyn A9bEngine) {
    let w = e.class_data_get(f.get(0x4B4), 0x494);
    f.set(0x754, w);
}

/// Original: 0x00A92A00 (release the class data work).
pub fn class_data_release(f: &mut Fields, e: &mut dyn A9bEngine) {
    if f.get(0x754) != 0 {
        e.class_data_release(f.get(0x4B4));
    }
    f.set(0x754, 0);
}

/// The id handed to `0x00950640` by 0x00A92A90: -1 means the object's id,
/// 0x20071 / 0x20081 share the tables of 0x20070 / 0x20080.
pub fn item_rate_id(arg: i32, obj_id: u32) -> u32 {
    let id = if arg == -1 { obj_id } else { arg as u32 };
    match id {
        0x20071 => 0x20070,
        0x20081 => 0x20080,
        x => x,
    }
}

/// Original: 0x00A92A90 (release the item rate table +0x758).
pub fn item_rate_release(f: &mut Fields, arg: i32, e: &mut dyn A9bEngine) {
    if f.get(0x758) != 0 {
        e.item_rate_release(item_rate_id(arg, f.get(0x4B4)));
        f.set(0x758, 0);
    }
}

/// Original: 0x00A92AE0 (`Behavior` +0xC0 add physics): the proxy +0x7B0
/// (`0x008F0EA0`) and the body +0x7B4 into the world.
pub fn add_physics(f: &Fields, e: &mut dyn A9bEngine) {
    if f.get(0x7B0) != 0 {
        e.proxy_add();
    }
    if f.get(0x7B4) != 0 {
        e.body_add();
    }
}

/// Ground contact state of 0x00A92B10 (`+0x594` / `+0x598` in Raiden's
/// GroundTest).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroundHit {
    /// The hit point (4 words).
    pub point: [f32; 4],
    /// The body of the hit shape, when asked for.
    pub body: u32,
    /// The surface attribute (`0x00915990(9)`) when the shape has one.
    pub surface: Option<u8>,
}

/// Original: 0x00A92B10, the result half (`Behavior::updateGroundSupportForParts`):
/// no hit clears the state (and the body); a hit farther than +0x600 from
/// `center` clears it; else the point becomes relative to `base` and the
/// state steps 0 → 1 → 2. Returns the stored point and the surface byte for
/// +0x590. The cast itself (a 0.15 sphere along the object's up, layer
/// mask `0x009F8B60 << 16 | 0x1E`, `0x0090FA30` / `0x00907640`) is the caller's.
pub fn ground_support_step(
    hit: Option<GroundHit>,
    center: Vec3,
    base: [f32; 4],
    radius_600: f32,
    state: &mut i32,
    body: Option<&mut u32>,
) -> Option<([f32; 4], Option<u8>)> {
    let Some(h) = hit else {
        *state = 0;
        if let Some(b) = body {
            *b = 0;
        }
        return None;
    };
    if let Some(b) = body {
        *b = h.body;
    }
    let p = Vec3::new(h.point[0], h.point[1], h.point[2]);
    if radius_600 <= (p - center).length() {
        *state = 0;
        return Some((h.point, h.surface));
    }
    let rel = [h.point[0] - base[0], h.point[1] - base[1], h.point[2] - base[2], h.point[3] - base[3]];
    if *state == 1 {
        *state = 2;
    } else if *state == 0 {
        *state = 1;
    }
    Some((rel, h.surface))
}

/// Original: 0x00A92EF0 (free the lock +0x638 and the work +0x63C).
pub fn free_lock_work(f: &mut Fields, e: &mut dyn A9bEngine) {
    let l = f.get(0x638);
    if l != 0 {
        e.lock_release(l);
        e.lock_release(l);
        e.lock_free(l);
        f.set(0x638, 0);
    }
    let w = f.get(0x63C);
    if w != 0 {
        e.delete(w);
        f.set(0x63C, 0);
    }
}

/// Original: 0x00A93130: with a model (+0x4F0) whose motion plays, the
/// object's vfunc +0x64.
pub fn motion_vt64(f: &Fields, e: &mut dyn A9bEngine) {
    if f.get(0x4F0) != 0 && e.model_motion_playing() {
        e.vt_64();
    }
}

/// Original: 0x00A93170 (pose update): the plain one without collision
/// +0x764, proxy +0x7B0, cloth +0x76C / +0x770 and rider +0x65C.
pub fn pose_update(f: &Fields, e: &mut dyn A9bEngine) {
    if [0x764, 0x7B0, 0x76C, 0x770, 0x65C].iter().all(|&o| f.get(o) == 0) {
        e.pose_plain();
    } else {
        e.pose_full();
    }
}

/// Original: 0x00A931B0 (free the sound works +0x7D4, +0x7CC, +0x7D0).
pub fn free_sound_works(f: &mut Fields, e: &mut dyn A9bEngine) {
    if f.get(0x7D4) != 0 {
        e.release(f.get(0x7D4));
        f.set(0x7D4, 0);
    }
    let w = f.get(0x7CC);
    if w != 0 {
        e.sound_work_free(w);
        f.set(0x7CC, 0);
    }
    if f.get(0x7D0) != 0 {
        e.release(f.get(0x7D0));
        f.set(0x7D0, 0);
    }
}

/// A hit volume as 0x00A93220.. see it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HitVolume {
    pub handle: Handle,
    /// +0x360 kind (0 = attack).
    pub kind_360: i32,
    /// +0x370 room.
    pub room_370: u32,
    /// +0x374 the owner's set value.
    pub set_374: u32,
    /// +0x380 id.
    pub id_380: u32,
    /// +0x3F0 the creating object's model (+0x4F0).
    pub model_3f0: u32,
    /// +0x394 name (32 bytes).
    pub name_394: String,
    /// +0x3F4 owner process (0 = none) and the owner object (`0x00A7C8A0`).
    pub owner_3f4: Handle,
    pub owner_obj: Handle,
    /// +0x368 +0x80: world position.
    pub pos: Vec3,
    /// +0x378 +8: the attack data: its id word and the flag words from +0x8C.
    pub attack: Option<(u32, Vec<u32>)>,
    /// Enabled (`0x00D7B890` / `0x00D7ACC0`).
    pub enabled: bool,
}

/// Original: 0x00A93220 (collect attack volumes around the object): kind-0
/// volumes owned by another object, attack id not 0 / 1 / 2 / 0x1B0 / 0x147,
/// flag bit `flag` set (bit 31 first per word; 0 = any), within `radius`
/// of `center` and within `max_angle` of `dir_yaw` (`yaw_of` = `0x009F8C60`,
/// wrapped by `0x00DDBA30`). `center` is the object's model position
/// (inferred: the decompile's distance base is a stack slot set from
/// `0x00A7C8A0`).
pub fn collect_attacks_near(
    vols: &[HitVolume],
    me: Handle,
    center: Vec3,
    dir_yaw: f32,
    max_angle: f32,
    radius: f32,
    flag: u32,
    yaw_of: impl Fn(Vec3) -> f32,
) -> Vec<Handle> {
    let mut out = Vec::new();
    for v in vols {
        if v.kind_360 != 0 || v.owner_3f4 == 0 || v.owner_obj == me {
            continue;
        }
        let Some((id, flags)) = v.attack.as_ref() else { continue };
        if matches!(*id, 0 | 1 | 2 | 0x1B0 | 0x147) {
            continue;
        }
        if flag != 0 {
            let w = flags.get((flag >> 5) as usize).copied().unwrap_or(0);
            if w & (0x8000_0000u32 >> (flag & 31)) == 0 {
                continue;
            }
        }
        if (v.pos - center).length_squared() > radius * radius {
            continue;
        }
        let d = crate::boss::lookat::wrap(yaw_of(v.pos) - dir_yaw);
        if d.abs() <= max_angle {
            out.push(v.owner_3f4);
        }
    }
    out
}

/// Original: 0x00A933E0 (free the effect-attr list +0x7A4, unregistering
/// each) and 0x00A93450 (the same for +0x7AC).
pub fn free_effect_attrs(list: &mut Option<Vec<Handle>>, e: &mut dyn A9bEngine) {
    if let Some(l) = list.take() {
        for h in l {
            e.effect_attr_unregister(h);
        }
    }
}

/// Original: 0x00A934C0 (free the hit-volume list +0x7A8).
pub fn free_hit_volumes(list: &mut Option<Vec<HitVolume>>, e: &mut dyn A9bEngine) {
    if let Some(l) = list.take() {
        for v in l {
            e.hit_volume_unregister(v.handle);
        }
    }
}

/// Original: 0x00A93530 (effect-attr entry by id +0x380; 0 when none).
pub fn effect_attr_by_id(list: &[(Handle, u32)], id: u32) -> Handle {
    list.iter().find(|e| e.1 == id).map_or(0, |e| e.0)
}

/// Original: 0x00A93660 (hit volumes by name, `0x00FDBBD0` = equal).
pub fn volumes_by_name<'a>(vols: &'a [HitVolume], name: &str) -> Vec<&'a HitVolume> {
    vols.iter().filter(|v| v.name_394 == name).collect()
}

/// Original: 0x00A936D0 (hit volumes by id +0x380).
pub fn volumes_by_id(vols: &[HitVolume], id: u32) -> Vec<&HitVolume> {
    vols.iter().filter(|v| v.id_380 == id).collect()
}

/// Hit-volume calls of 0x00A93730..0x00A93B70.
pub trait VolumeHost {
    /// `0x00D771D0`: a volume's attribute value.
    fn set_attr(&mut self, v: Handle, value: u32);
    /// `0x00D7ACC0` / `0x00D7B890`: disable / enable.
    fn set_enabled(&mut self, v: Handle, on: bool);
    /// `0x00D77200` + `0x00D77E40(id +0x4B0, set +0x4A0)`: bind to the owner.
    fn bind(&mut self, v: Handle, id: u32, set: u32);
    /// `0x00D773C0` vfunc +0xC: register (false = refused).
    fn register(&mut self, v: Handle) -> bool;
    /// `0x00D77210`: unbind after a refused register.
    fn unbind(&mut self, v: Handle);
    /// `0x00D7E080(data, room, 0)`: a volume from list data (0 = failed).
    fn create(&mut self, data: u32, room: u32) -> Handle;
    /// `0x00D78E50(t)` / `0x00D78E90`: the time source on / off.
    fn set_time(&mut self, v: Handle, t: u32);
    fn clear_time(&mut self, v: Handle);
    /// `0x00D7B0F0`: drop the creation reference.
    fn unref(&mut self, v: Handle);
    /// `0x00DD5650`: warning.
    fn log(&mut self, msg: &str);
}

/// Original: 0x00A93730 (an attribute value on every hit volume).
pub fn volumes_set_attr(vols: &[HitVolume], value: u32, h: &mut dyn VolumeHost) {
    for v in vols {
        h.set_attr(v.handle, value);
    }
}

fn set_where(vols: &mut [HitVolume], on: bool, h: &mut dyn VolumeHost, pick: impl Fn(&HitVolume) -> bool) {
    for v in vols.iter_mut().filter(|v| pick(v)) {
        v.enabled = on;
        h.set_enabled(v.handle, on);
    }
}

/// Original: 0x00A93780 (disable hit volumes by name).
pub fn volumes_disable_named(vols: &mut [HitVolume], name: &str, h: &mut dyn VolumeHost) {
    set_where(vols, false, h, |v| v.name_394 == name);
}
/// Original: 0x00A937E0 (disable every hit volume).
pub fn volumes_disable_all(vols: &mut [HitVolume], h: &mut dyn VolumeHost) {
    set_where(vols, false, h, |_| true);
}
/// Original: 0x00A93820 (enable every hit volume).
pub fn volumes_enable_all(vols: &mut [HitVolume], h: &mut dyn VolumeHost) {
    set_where(vols, true, h, |_| true);
}
/// Original: 0x00A938C0 (disable hit volumes by id +0x380).
pub fn volumes_disable_id(vols: &mut [HitVolume], id: u32, h: &mut dyn VolumeHost) {
    set_where(vols, false, h, |v| v.id_380 == id);
}
/// Original: 0x00A93910 (enable hit volumes by id).
pub fn volumes_enable_id(vols: &mut [HitVolume], id: u32, h: &mut dyn VolumeHost) {
    set_where(vols, true, h, |v| v.id_380 == id);
}

/// Name given to unnamed volumes by 0x00A93A00.
pub const DEFAULT_VOLUME_NAME: &str = "DefenseCol";

/// Original: 0x00A93A00 (add a hit volume): appended to +0x7A8, bound to
/// the object's id +0x4B0 / set +0x4A0, +0x374 = `value`, an empty name
/// becomes `DefenseCol` (31 characters max), then registered; a refused
/// register unbinds it (it stays in the list) and returns false.
pub fn volume_add(
    list: &mut Vec<HitVolume>,
    mut v: HitVolume,
    value: u32,
    id_4b0: u32,
    set_4a0: u32,
    h: &mut dyn VolumeHost,
) -> bool {
    h.bind(v.handle, id_4b0, set_4a0);
    v.set_374 = value;
    if v.name_394.is_empty() {
        v.name_394 = DEFAULT_VOLUME_NAME.to_owned();
    }
    let handle = v.handle;
    list.push(v);
    if !h.register(handle) {
        h.unbind(handle);
        return false;
    }
    true
}

/// Original: 0x00A93B70 (add hit volumes from a list): needs the time-group
/// 5 value (`0x00A4AF30(5)`, else false); each entry is created in `room`
/// (`0x009F8B60`), takes the model +0x4F0 at +0x3F0, the surface
/// attribute (`0x00915990(9)`) and the time, is added through
/// [`volume_add`] and enabled. A failed create logs and stops (false); a
/// failed add clears the time, drops the reference and stops (false).
#[allow(clippy::too_many_arguments)]
pub fn volumes_add_list(
    list: &mut Vec<HitVolume>,
    entries: &[u32],
    group5: u32,
    room: u32,
    model_4f0: u32,
    surface: u32,
    id_4b0: u32,
    set_4a0: u32,
    value: u32,
    h: &mut dyn VolumeHost,
) -> bool {
    for &data in entries {
        if group5 == 0 {
            return false;
        }
        let v = h.create(data, room);
        if v == 0 {
            h.log("hit volume create failed");
            return false;
        }
        h.set_attr(v, surface);
        h.set_time(v, group5);
        let vol = HitVolume { handle: v, model_3f0: model_4f0, ..Default::default() };
        if !volume_add(list, vol, value, id_4b0, set_4a0, h) {
            h.clear_time(v);
            h.unref(v);
            return false;
        }
        h.unref(v);
        h.set_enabled(v, true);
        if let Some(last) = list.last_mut() {
            last.enabled = true;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct E {
        files: Vec<&'static str>,
        calls: Vec<String>,
        flags: u32,
        cloth_ok: bool,
    }
    impl A9bEngine for E {
        fn resolve(&mut self, h: Handle) -> Handle {
            h
        }
        fn obj_end(&mut self, o: Handle) {
            self.calls.push(format!("end{o}"));
        }
        fn obj_flags_4c0(&mut self, _: Handle) -> &mut u32 {
            &mut self.flags
        }
        fn nav_release(&mut self, _: Handle) {}
        fn model_work_new(&mut self) -> Handle {
            7
        }
        fn motion_work(&mut self, m: Handle) -> Handle {
            m + 1
        }
        fn vt_1d4(&mut self, _: u32) {}
        fn vt_1f0(&mut self, _: u32) {}
        fn vt_1ec(&mut self) {}
        fn dat_file(&mut self, n: &str) -> Handle {
            self.calls.push(n.to_owned());
            self.files.iter().any(|f| *f == n) as u32
        }
        fn cloth_new(&mut self) -> Handle {
            9
        }
        fn cloth_init(&mut self, _: Handle, _: Handle, _: f32) -> bool {
            self.cloth_ok
        }
        fn cloth_free(&mut self, _: Handle) {}
        fn cloth_wind(&mut self, _: Handle, _: Handle) {}
        fn cloth_hit(&mut self, _: Handle, _: Handle) {}
        fn log(&mut self, _: &str) {}
        fn base_set_room(&mut self, _: u32) {}
        fn coll_set_room(&mut self, _: u32) {}
        fn proxy_set_room(&mut self, _: u32) {}
        fn class_data_get(&mut self, id: u32, _: u32) -> Handle {
            id
        }
        fn class_data_release(&mut self, _: u32) {}
        fn item_rate_release(&mut self, id: u32) {
            self.calls.push(format!("{id:x}"));
        }
        fn proxy_add(&mut self) {}
        fn body_add(&mut self) {}
        fn lock_release(&mut self, _: Handle) {}
        fn lock_free(&mut self, _: Handle) {}
        fn delete(&mut self, _: Handle) {}
        fn model_motion_playing(&mut self) -> bool {
            true
        }
        fn vt_64(&mut self) {}
        fn pose_plain(&mut self) {
            self.calls.push("plain".into());
        }
        fn pose_full(&mut self) {
            self.calls.push("full".into());
        }
        fn sound_work_free(&mut self, _: Handle) {}
        fn release(&mut self, _: Handle) {}
        fn effect_attr_unregister(&mut self, _: Handle) {}
        fn hit_volume_unregister(&mut self, _: Handle) {}
    }

    #[test]
    fn formatter_and_records() {
        assert_eq!(format256("abc"), "abc");
        assert_eq!(format256(&"x".repeat(256)), "");
        let mut src = AttackRecord::default();
        for (i, w) in src.0.iter_mut().enumerate() {
            *w = i as u32 + 1;
        }
        let mut d = AttackRecord::default();
        d.copy_from(&src, |s, v| *s = v * 10);
        assert_eq!(d.0[1], 20);
        assert_eq!(d.0[6], 0);
        assert_eq!(d.0[16], 17);
        let mut s = TaggedStack::default();
        s.push(5);
        assert_eq!(s.pop(0), (Some(5), 1));
        assert_eq!(s.pop(1), (None, 1));
        assert_eq!(s.count, 0);
    }

    #[test]
    fn attach_walks() {
        let mut e = E::default();
        let mut l = Some(vec![AttachRecord { key: 1, handle: 3 }, AttachRecord { key: 2, handle: 0 }]);
        attach_hide_all(&l, &mut e);
        assert_eq!(e.flags, 4);
        attach_show_all(&l, &mut e);
        assert_eq!(e.flags, 0);
        assert_eq!(attach_index_of(l.as_ref().unwrap(), 3, &mut e), 0);
        assert_eq!(attach_index_of(l.as_ref().unwrap(), 8, &mut e), 2);
        attach_end_all(&mut l, &mut e);
        assert_eq!(e.calls, ["end3"]);
        assert!(l.is_none());
    }

    #[test]
    fn init_cloth_rules() {
        let mut e = E { files: vec!["_0_0_clp.bxm"], cloth_ok: false, ..Default::default() };
        let mut f = Fields::default();
        assert!(app_base_init(&mut f, &mut e));
        // The `_0_0` branch sets +0x768 even when the init failed.
        assert_eq!(f.get(0x768), 1);
        assert_eq!(f.get(0x76C), 0);
        assert_eq!(f.f(0x600), 0.1);
        assert_eq!(f.get(0x840), 1);
        let mut e = E { files: vec!["_0_1_clp.bxm"], cloth_ok: false, ..Default::default() };
        let mut f = Fields::default();
        f.set(0x4B0, 0x60330);
        assert!(app_base_init(&mut f, &mut e));
        assert_eq!(f.get(0x768), 0);
        let mut m = Fields::default();
        assert!(model_work_get(&mut m, None, &mut e));
        assert_eq!((m.get(0x584), m.get(0x588)), (7, 8));
    }

    #[test]
    fn rates_pose_ground() {
        assert_eq!(item_rate_id(-1, 0x20071), 0x20070);
        assert_eq!(item_rate_id(0x20081, 0), 0x20080);
        let mut e = E::default();
        let mut f = Fields::default();
        pose_update(&f, &mut e);
        f.set(0x65C, 1);
        pose_update(&f, &mut e);
        assert_eq!(e.calls, ["plain", "full"]);
        let mut st = 0;
        let hit = GroundHit { point: [0.0, 0.05, 0.0, 1.0], body: 4, surface: Some(3) };
        let r = ground_support_step(Some(hit), Vec3::ZERO, [0.0; 4], 0.1, &mut st, None);
        assert_eq!(st, 1);
        assert_eq!(r.unwrap().1, Some(3));
        ground_support_step(Some(hit), Vec3::ZERO, [0.0; 4], 0.1, &mut st, None);
        assert_eq!(st, 2);
        ground_support_step(None, Vec3::ZERO, [0.0; 4], 0.1, &mut st, None);
        assert_eq!(st, 0);
        let r = right_axis(Vec3::ZERO, &crate::camera_core::IDENTITY, Vec3::ZERO);
        assert_eq!(r, Vec3::X);
    }

    struct V(Vec<String>);
    impl VolumeHost for V {
        fn set_attr(&mut self, _: Handle, _: u32) {}
        fn set_enabled(&mut self, v: Handle, on: bool) {
            self.0.push(format!("en{v}{on}"));
        }
        fn bind(&mut self, _: Handle, _: u32, _: u32) {}
        fn register(&mut self, v: Handle) -> bool {
            v != 2
        }
        fn unbind(&mut self, v: Handle) {
            self.0.push(format!("unbind{v}"));
        }
        fn create(&mut self, d: u32, _: u32) -> Handle {
            d
        }
        fn set_time(&mut self, _: Handle, _: u32) {}
        fn clear_time(&mut self, _: Handle) {}
        fn unref(&mut self, _: Handle) {}
        fn log(&mut self, _: &str) {}
    }

    #[test]
    fn volume_list_ops() {
        let mut h = V(vec![]);
        let mut l = vec![];
        assert!(volumes_add_list(&mut l, &[1], 5, 0, 0, 0, 0, 0, 0, &mut h));
        assert_eq!(l[0].name_394, DEFAULT_VOLUME_NAME);
        assert!(l[0].enabled);
        assert!(!volumes_add_list(&mut l, &[2], 5, 0, 0, 0, 0, 0, 0, &mut h));
        assert_eq!(l.len(), 2);
        assert!(!volumes_add_list(&mut l, &[3], 0, 0, 0, 0, 0, 0, 0, &mut h));
        l[1].id_380 = 9;
        volumes_disable_id(&mut l, 9, &mut h);
        assert_eq!(h.0.last().unwrap(), "en2false");
    }

    #[test]
    fn attack_filter() {
        let v = HitVolume {
            owner_3f4: 5,
            owner_obj: 2,
            pos: Vec3::new(1.0, 0.0, 0.0),
            attack: Some((0x10, vec![0x4000_0000])),
            ..Default::default()
        };
        let vs = [v.clone()];
        assert_eq!(collect_attacks_near(&vs, 1, Vec3::ZERO, 0.0, 0.5, 2.0, 1, |_| 0.2), [5]);
        assert!(collect_attacks_near(&vs, 1, Vec3::ZERO, 0.0, 0.5, 2.0, 2, |_| 0.2).is_empty());
        assert!(collect_attacks_near(&vs, 2, Vec3::ZERO, 0.0, 0.5, 2.0, 0, |_| 0.2).is_empty());
        assert!(collect_attacks_near(&vs, 1, Vec3::ZERO, 0.0, 0.1, 2.0, 0, |_| 0.2).is_empty());
    }
}
