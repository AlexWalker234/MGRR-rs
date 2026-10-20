//! Object base (`Behavior`) members in 0x00A9D130..0x00A9F710 (`Blade
//! engine: Object base`): the work teardown, the pre / post update hooks,
//! the effect-attr removals (+0x7A4), the attach-list wrappers (+0x7C4),
//! the motion name map (+0x774) and the motion play variants (by name,
//! another object's motion, "Direct", by file id, blend children).
//!
//! Engine calls that are not ported go through host traits, one method per
//! exe callee (named in the doc comment). 0x00A17A40 is the pose update
//! (Ghidra shows it as `switchD_0080dbae::default`).
#![allow(dead_code)]

use crate::obj_base_a9b::Handle;
use crate::obj_base_a9f::{attach_set_bones, attach_set_late, AttachRec50};

// ---------------------------------------------------------------------------
// 0x00A9D130 teardown
// ---------------------------------------------------------------------------

/// The works a `Behavior` owns and 0x00A9D130 frees (0 = none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OwnedWorks {
    /// +0x774 motion name map (deleting destructor 1).
    pub motion_map_774: Handle,
    /// +0x75C item-rate registration, +0x754 class data registration.
    pub item_rate_75c: Handle,
    pub class_data_754: Handle,
    /// +0x584 / +0x588 the shared model work pair.
    pub shared_584: Handle,
    pub shared_588: Handle,
    /// +0x808 set work, +0x7D8 navigation work.
    pub set_work_808: Handle,
    pub nav_7d8: Handle,
    /// +0x638 signal work, +0x63C instruction list.
    pub signal_638: Handle,
    pub instr_63c: Handle,
    /// +0x7C4 attach list.
    pub attach_7c4: Handle,
    /// +0x770 / +0x76C cloth works, +0x788 raw block.
    pub cloth_770: Handle,
    pub cloth_76c: Handle,
    pub raw_788: Handle,
}

/// Engine calls of the teardown.
pub trait TeardownHost {
    /// Vfunc 0 (1): the deleting destructor of a work.
    fn delete(&mut self, w: Handle);
    /// `0x008D7570()` vfunc +8 (object id +0x4B4).
    fn item_rate_release(&mut self, id: u32);
    /// `0x00D72970()` vfunc +8 (object id +0x4B4).
    fn class_data_release(&mut self, id: u32);
    /// `DAT_01BE9BF4` vfunc +0x10 (+0x584, +0x588).
    fn shared_release(&mut self, a: Handle, b: Handle);
    /// `0x00DD4920`: free a block.
    fn free(&mut self, w: Handle);
    /// `0x00DD4940`: free a raw block.
    fn free_raw(&mut self, w: Handle);
    /// `0x00C730C0` then the two member destructors `0x00905CE0` of the
    /// navigation work.
    fn nav_dtor(&mut self, w: Handle);
    /// `0x00A8C820`: free the effect controllers.
    fn effect_controllers_free(&mut self);
    /// `0x00DD7270`: the signal work destructor.
    fn signal_dtor(&mut self, w: Handle);
    /// `0x00A91A00`: end every attached object.
    fn attach_end_all(&mut self);
    /// `0x00A01300`: cloth work destructor.
    fn cloth_dtor(&mut self, w: Handle);
}

fn take(h: &mut Handle) -> Option<Handle> {
    let v = std::mem::take(h);
    (v != 0).then_some(v)
}

/// Original: 0x00A9D130 (free the owned works). The signal work's destructor
/// runs twice when it exists (once alone, once before its free), as in the exe.
pub fn free_works(w: &mut OwnedWorks, obj_id_4b4: u32, h: &mut dyn TeardownHost) {
    if let Some(m) = take(&mut w.motion_map_774) {
        h.delete(m);
    }
    if take(&mut w.item_rate_75c).is_some() {
        h.item_rate_release(obj_id_4b4);
    }
    if take(&mut w.class_data_754).is_some() {
        h.class_data_release(obj_id_4b4);
    }
    if w.shared_584 != 0 {
        h.shared_release(w.shared_584, w.shared_588);
    }
    w.shared_584 = 0;
    w.shared_588 = 0;
    if let Some(s) = take(&mut w.set_work_808) {
        h.free(s);
    }
    if let Some(n) = take(&mut w.nav_7d8) {
        h.nav_dtor(n);
        h.free(n);
    }
    h.effect_controllers_free();
    if w.signal_638 != 0 {
        h.signal_dtor(w.signal_638);
    }
    if let Some(s) = take(&mut w.signal_638) {
        h.signal_dtor(s);
        h.free(s);
    }
    if let Some(i) = take(&mut w.instr_63c) {
        h.delete(i);
    }
    if w.attach_7c4 != 0 {
        h.attach_end_all();
    }
    if let Some(a) = take(&mut w.attach_7c4) {
        h.free(a);
    }
    for c in [&mut w.cloth_770, &mut w.cloth_76c] {
        if let Some(v) = take(c) {
            h.cloth_dtor(v);
            h.free(v);
        }
    }
    if let Some(r) = take(&mut w.raw_788) {
        h.free_raw(r);
    }
}

// ---------------------------------------------------------------------------
// 0x00A9D2F0 / 0x00A9D380 / 0x00A9D3E0 update hooks
// ---------------------------------------------------------------------------

/// The per-frame words the update hooks touch.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UpdateState {
    /// +0x64C cleared every pre-update.
    pub w64c: u32,
    /// +0x7CC body flag, +0x7D0 body work (its +8 = the step).
    pub body_7cc: u32,
    pub body_7d0: Handle,
    pub body_step: f32,
    /// +0x7D8 navigation work.
    pub nav_7d8: Handle,
    /// +0x860..+0x86C a quaternion reset to identity.
    pub quat_860: [f32; 4],
    /// +0x768 cloth enable, +0x76C / +0x770 the two cloth works.
    pub cloth_768: u32,
    pub cloth_76c: Handle,
    pub cloth_770: Handle,
    /// +0x7C4 attach list present.
    pub attach_7c4: bool,
}

/// Engine calls of the update hooks.
pub trait UpdateHost {
    /// `0x00E049B0` on the model's time (`0x00A7C910`): the time scale.
    fn time_scale(&mut self) -> f32;
    /// `0x00D82DF0(+0x7D0)`: body pre-step.
    fn body_pre(&mut self, w: Handle);
    /// `0x00D829E0(+0x7D0)`: body post-step.
    fn body_post(&mut self, w: Handle);
    /// `0x00C73380`: navigation step.
    fn nav_step(&mut self, w: Handle);
    /// `0x00A17A40`: pose update.
    fn pose(&mut self);
    /// `0x00A96F60`: riding.
    fn riding(&mut self);
    /// Model flag +0x94 bit 0 (model present).
    fn model_motion_on(&mut self) -> bool;
    /// `0x00E30490` / `0x00E304B0` on the model.
    fn model_pre(&mut self);
    /// `0x00A9CCB0` / `0x00A9CEF0`: the attach follow passes.
    fn attach_follow(&mut self, late: bool);
    /// Vfunc +0x244: cloth active.
    fn cloth_active(&mut self) -> bool;
    /// `0x00A01350(dt, 0)` on a cloth work: [`crate::cloth_step::step`].
    fn cloth_step(&mut self, w: Handle, dt: f32);
}

/// Original: 0x00A9D2F0 (`Behavior` pre-update): +0x64C = 0, the body step
/// = time scale / 60, body pre-step, navigation step, +0x860 = (0, 0, 0, 1).
pub fn pre_update(s: &mut UpdateState, h: &mut dyn UpdateHost) {
    s.w64c = 0;
    if s.body_7d0 != 0 {
        s.body_step = h.time_scale() * 0.016_666_668;
    }
    if s.body_7cc != 0 && s.body_7d0 != 0 {
        h.body_pre(s.body_7d0);
    }
    if s.nav_7d8 != 0 {
        h.nav_step(s.nav_7d8);
    }
    s.quat_860 = [0.0, 0.0, 0.0, 1.0];
}

/// Original: 0x00A9D380 (`Behavior` +0x50 post-update) and 0x00AA1CE0
/// (`BehaviorWeapon` +0x50, same body): body post-step, the pose update for
/// objects with cloth, riding.
pub fn post_update(s: &UpdateState, h: &mut dyn UpdateHost) {
    if s.body_7cc != 0 && s.body_7d0 != 0 {
        h.body_post(s.body_7d0);
    }
    if (s.cloth_76c != 0 || s.cloth_770 != 0) && s.cloth_768 != 0 {
        h.pose();
    }
    h.riding();
}

/// Original: 0x00A9D3E0 (`Behavior` pre-motion / cloth step): the model
/// pre-step when its motion flag is set, the early attach follow, the cloth
/// works stepped by the time scale while cloth is active, the late follow.
pub fn motion_hook(s: &UpdateState, has_model: bool, h: &mut dyn UpdateHost) {
    if has_model && h.model_motion_on() {
        h.model_pre();
    }
    if s.attach_7c4 {
        h.attach_follow(false);
    }
    if s.cloth_768 != 0 && h.cloth_active() {
        for w in [s.cloth_76c, s.cloth_770] {
            if w != 0 {
                let dt = h.time_scale();
                h.cloth_step(w, dt);
            }
        }
    }
    if s.attach_7c4 {
        h.attach_follow(true);
    }
}

// ---------------------------------------------------------------------------
// 0x00A9D8A0 .. 0x00A9DD90 hit volumes / effect attrs
// ---------------------------------------------------------------------------

/// Engine calls of 0x00A9D8A0.
pub trait HitFreeHost {
    /// `0x00A934C0` / `0x00A933E0` / `0x00A93450`: free the hit volumes, the
    /// effect attrs and the +0x7AC list.
    fn free_lists(&mut self);
    /// Vfunc 0 (1) on the hit work.
    fn delete(&mut self, w: Handle);
}

/// Original: 0x00A9D8A0 (free the hit lists and the hit work +0x7B8).
pub fn free_hit_lists(hit_work_7b8: &mut Handle, h: &mut dyn HitFreeHost) {
    h.free_lists();
    if let Some(w) = take(hit_work_7b8) {
        h.delete(w);
    }
}

/// Original: 0x00A9D9A0 (+0x7A4) and 0x00AA3A90 (+0x7A8): rebuild a pointer
/// list from its own items (`0x00A9C270`).
pub fn rebuild_list(list: Option<&mut Vec<Handle>>, push: impl FnMut(Handle) -> bool) -> bool {
    match list {
        Some(l) => {
            let items = std::mem::take(l);
            crate::obj_base_a9f::rebuild_from(true, &mut 0, &items, push)
        }
        None => false,
    }
}

/// One effect-attr entry of +0x7A4.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectAttr {
    pub handle: Handle,
    /// +0x354 group, +0x360 kind, +0x380 id.
    pub group_354: u32,
    pub kind_360: i32,
    pub id_380: u32,
}

impl EffectAttr {
    /// Kinds 0, 2 and 3 are removable (below 4 and not 1).
    pub fn removable(&self) -> bool {
        self.kind_360 < 4 && self.kind_360 != 1
    }
}

/// Engine calls of the effect-attr removals.
pub trait AttrHost {
    /// `0x00D7B0F0` on the entry.
    fn stop(&mut self, e: Handle);
    /// `0x00D773C0()` vfunc +0x10 (entry): unregister.
    fn unregister(&mut self, e: Handle);
}

fn remove_attrs(list: Option<&mut Vec<EffectAttr>>, hit: impl Fn(&EffectAttr) -> bool, h: &mut dyn AttrHost) {
    let Some(l) = list else { return };
    let mut i = 0;
    while i < l.len() {
        let e = l[i];
        if hit(&e) && e.removable() {
            h.stop(e.handle);
            l.remove(i);
            h.unregister(e.handle);
        } else {
            i += 1;
        }
    }
}

/// Original: 0x00A9DAC0 (remove the removable entries of a group).
pub fn remove_attrs_of_group(list: Option<&mut Vec<EffectAttr>>, group_354: u32, h: &mut dyn AttrHost) {
    remove_attrs(list, |e| e.group_354 == group_354, h);
}

/// Original: 0x00A9DD90 (remove the removable entries with an id).
pub fn remove_attrs_by_id(list: Option<&mut Vec<EffectAttr>>, id: u32, h: &mut dyn AttrHost) {
    remove_attrs(list, |e| e.id_380 == id, h);
}

// ---------------------------------------------------------------------------
// 0x00A9E060 .. 0x00A9E160 attach list (+0x7C4)
// ---------------------------------------------------------------------------

/// Original: 0x00A9E060 (`0x004BDF70` on the attach list when it exists).
pub fn attach_helper(list: Option<&mut Vec<AttachRec50>>, f: impl FnOnce(&mut Vec<AttachRec50>)) {
    if let Some(l) = list {
        f(l);
    }
}

/// Original: 0x00A9E0D0 (detach: the record of `obj` (`0x00A91BE0`) is
/// erased, `0x004B53D0` / `0x004BDE80`). True when one was erased.
pub fn attach_remove(list: Option<&mut Vec<AttachRec50>>, obj: u32) -> bool {
    let Some(l) = list else { return false };
    match l.iter().position(|r| r.key == obj) {
        Some(i) => {
            l.remove(i);
            true
        }
        None => false,
    }
}

/// Original: 0x00A9E120 (`0x00A9CBA0` when the list exists).
pub fn attach_bones(list: Option<&mut Vec<AttachRec50>>, obj: u32, a: i32, b: i32) {
    attach_set_bones(list, obj, a, b);
}

/// Original: 0x00A9E140 (`0x00A9CC10` when the list exists).
pub fn attach_late(list: Option<&mut Vec<AttachRec50>>, obj: u32, v: u32) {
    attach_set_late(list, obj, v);
}

/// Original: 0x00A9E160 (the record of `obj`; none when absent).
pub fn attach_record(list: Option<&Vec<AttachRec50>>, obj: u32) -> Option<&AttachRec50> {
    list?.iter().find(|r| r.key == obj)
}

// ---------------------------------------------------------------------------
// 0x00A9E1E0 motion name map (+0x774)
// ---------------------------------------------------------------------------

/// One 0x30-byte motion name entry: +0 the play key, +4 (-1 on add), +8 the
/// name (31 characters), +0x28 the last frame, +0x2C the missing flag.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NamedEntry {
    pub key: i32,
    pub w4: i32,
    pub name: String,
    pub frame_28: f32,
    pub missing_2c: bool,
}

fn name31(s: &str) -> String {
    s.chars().take(0x1F).collect()
}

/// Original: 0x00A9E1E0 (set an entry's name, or add a new one). The exe
/// copies with `strcpy_s(.., 0x20, ..)`; longer names are cut here at 31
/// characters (DEVIATION: the exe raises the CRT invalid-parameter handler).
pub fn map_set_name(map: &mut Vec<NamedEntry>, key: i32, name: &str) {
    if let Some(e) = map.iter_mut().find(|e| e.key == key) {
        e.frame_28 = 0.0;
        e.name = name31(name);
        return;
    }
    map.push(NamedEntry { key, w4: -1, name: name31(name), frame_28: 0.0, missing_2c: false });
}

// ---------------------------------------------------------------------------
// 0x00A9E290 .. 0x00A9F710 motion play variants
// ---------------------------------------------------------------------------

/// The play arguments passed through unchanged (the exe's stack words).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayArgs {
    pub a: u32,
    pub b: u32,
    pub c: u32,
    pub flags: u32,
    pub d: u32,
    pub e: u32,
}

/// Engine calls of the play variants (one object; `other` calls go to the
/// other object's host).
pub trait PlayVarHost {
    /// +0x4F0 set and `0x00A7C890` non-null.
    fn has_model(&self) -> bool;
    /// `0x00E26E90` non-null.
    fn has_player(&self) -> bool;
    /// `0x00E3FF90(name, ..)`: play by name.
    fn play_name(&mut self, name: &str, p: &PlayArgs) -> i32;
    /// `0x00E3FD90(motion, name, ..)`: play a loaded motion.
    fn play_motion(&mut self, motion: Handle, name: &str, p: &PlayArgs) -> i32;
    /// `0x00E355E0(name)`: the model's motion of a name.
    fn find_motion(&mut self, name: &str) -> Handle;
    /// `0x00D466F0`: seq binding enabled.
    fn seq_enabled(&mut self) -> bool;
    /// Vfunc +0x98(0): the object id for the seq name.
    fn seq_owner(&mut self) -> u32;
    /// `0x009F8EA0`: an object id as its name (`pl0010`).
    fn id_name(&mut self, id: u32) -> String;
    /// `0x00DE3530` (called after the name is built).
    fn de3530(&mut self);
    /// Vfunc +0x9C(name): seq BXM by name.
    fn seq_bxm(&mut self, name: &str) -> Handle;
    /// Vfunc +0x94: seq file index.
    fn seq_index(&mut self) -> i32;
    /// `0x00DE4500(name)` / `0x00DE4550(name, 0)`: a loaded file by name.
    fn file(&mut self, name: &str) -> Handle;
    fn file_any(&mut self, name: &str) -> Handle;
    /// `0x00E3FA90(bxm, name, a)`: bind the seq.
    fn seq_bind(&mut self, bxm: Handle, name: &str, a: u32);
    /// Model +0xE4..+0xEC = 1.0 and +0x90 bit 0 cleared.
    fn model_reset(&mut self);
    /// Vfunc +0x24C(name).
    fn on_play(&mut self, name: &str);
    /// `0x00E33270(name)`: slot of a playing motion name (-1 none).
    fn slot_of_name(&mut self, name: &str) -> i32;
    /// `0x00E33E50(slot)`: slot playing.
    fn slot_playing(&mut self, slot: i32) -> bool;
    /// `0x00A94CE0(slot)`: motion of a slot finished (-1 = current).
    fn finished(&mut self, slot: i32) -> bool;
    /// `0x00E36390` / `0x00E36450(model +0x98, w, name, -1, a, b)`: add a
    /// 1-D / gear blend child.
    fn blend_child(&mut self, kind2: bool, w: u32, name: &str, a: u32, b: u32) -> i32;
    /// `0x00DE4130(".mot", id)`: file index of a motion id (-1 none).
    fn mot_index(&mut self, id: u32) -> i32;
    /// `0x00DE38D0(idx)`: the file name.
    fn file_name(&mut self, idx: i32) -> String;
}

/// The words of the object the play variants write.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayState {
    /// +0x774 name map.
    pub map: Vec<NamedEntry>,
    /// +0x778 "played this frame".
    pub played_778: u32,
}

fn cut63(mut s: String) -> String {
    if s.len() > 0x3F {
        s.truncate(0x3F);
    }
    s
}

fn finish_play(st: &mut PlayState, r: i32, name: &str, h: &mut dyn PlayVarHost) {
    map_set_name(&mut st.map, r, name);
    h.model_reset();
}

/// Original: 0x00A9E290 (play a motion by name): -1 without a model; with
/// seq binding on, `<owner>_<name>` names the seq BXM (bound unless flag
/// 0x400); then the name map, the model reset, vfunc +0x24C, +0x778 = 1.
pub fn play_named(st: &mut PlayState, name: &str, p: &PlayArgs, h: &mut dyn PlayVarHost) -> i32 {
    if !h.has_model() {
        return -1;
    }
    let r = h.play_name(name, p);
    if h.seq_enabled() {
        let owner = h.seq_owner();
        let seq = cut63(format!("{}_{}", h.id_name(owner), name));
        h.de3530();
        if p.flags & 0x400 == 0 {
            let bxm = h.seq_bxm(&seq);
            if h.has_player() {
                h.seq_bind(bxm, &seq, p.a);
            }
        }
    }
    finish_play(st, r, name, h);
    h.on_play(name);
    st.played_778 = 1;
    r
}

/// Original: 0x00A9F2B0 (0x00A9E290 with flag 0x8000000).
pub fn play_named_8(st: &mut PlayState, name: &str, p: &PlayArgs, h: &mut dyn PlayVarHost) -> i32 {
    let q = PlayArgs { flags: p.flags | 0x800_0000, ..*p };
    play_named(st, name, &q, h)
}

/// The id used for another object's motion names (0x10100 plays as 0x10010).
pub fn other_motion_id(id_4b0: u32) -> u32 {
    if id_4b0 == 0x10100 {
        0x10010
    } else {
        id_4b0
    }
}

/// Original: 0x00A9E440 (`id` = this object's +0x4B0 through
/// [`other_motion_id`]) and 0x00A9E6A0 (`id` given): play the motion
/// `<id>_<name>` of another object's model on this one (always with 0x400),
/// the `<id>_<name>_<n>_seq.bxm` seq bound unless the caller's flags have
/// 0x400. -1 unless both models exist.
pub fn play_other(
    st: &mut PlayState,
    other: &mut dyn PlayVarHost,
    id: u32,
    name: &str,
    p: &PlayArgs,
    h: &mut dyn PlayVarHost,
) -> i32 {
    if !other.has_model() || !h.has_model() {
        return -1;
    }
    let full = cut63(format!("{}_{}", h.id_name(id), name));
    let mot = other.find_motion(&full);
    let q = PlayArgs { flags: p.flags | 0x400, ..*p };
    let r = h.play_motion(mot, name, &q);
    h.de3530();
    if p.flags & 0x400 == 0 {
        let n = h.seq_index();
        let seq = cut63(format!("{}_{}_seq.bxm", full, n));
        let bxm = h.file(&seq);
        if h.has_player() {
            h.seq_bind(bxm, &full, p.a);
        }
    }
    finish_play(st, r, name, h);
    st.played_778 = 1;
    r
}

/// Original: 0x00A9EFB0 (play a loaded motion as "Direct" with its seq).
pub fn play_direct(st: &mut PlayState, mot: Handle, seq: Handle, p: &PlayArgs, h: &mut dyn PlayVarHost) -> i32 {
    if !h.has_model() {
        return -1;
    }
    let q = PlayArgs { flags: p.flags | 0x400, ..*p };
    let r = h.play_motion(mot, "Direct", &q);
    if p.flags & 0x400 == 0 && h.has_player() {
        h.seq_bind(seq, "Direct", p.a);
    }
    finish_play(st, r, "Direct", h);
    st.played_778 = 1;
    r
}

/// Original: 0x00A9F0E0 (play `<name>.mot` with `<name>_<n>_seq.bxm`
/// directly). The exe's first stack argument is unused.
pub fn play_file(st: &mut PlayState, name: &str, p: &PlayArgs, h: &mut dyn PlayVarHost) -> i32 {
    let n = h.seq_index();
    let seq = h.file_any(&format!("{}_{}_seq.bxm", name, n));
    let mot = h.file_any(&format!("{}.mot", name));
    play_direct(st, mot, seq, p, h)
}

/// Original: 0x00A9F3C0 (play a motion file by id): the `.mot` file of the
/// id; its seq is the first 11 characters of the name + `_<n>_seq.bxm`.
/// -1 when the id has no file. The exe's first stack argument is unused.
pub fn play_file_id(st: &mut PlayState, id: u32, p: &PlayArgs, h: &mut dyn PlayVarHost) -> i32 {
    let idx = h.mot_index(id);
    if idx == -1 {
        return -1;
    }
    let src = h.file_name(idx);
    let mot_name = cut63(src.clone());
    let n = h.seq_index();
    let stem: String = src.chars().take(0xB).collect();
    let seq = h.file_any(&cut63(format!("{}_{}_seq.bxm", stem, n)));
    let mot = h.file_any(&mot_name);
    play_direct(st, mot, seq, p, h)
}

/// Original: 0x00A9F2F0 (play unless playing): the slot when `name` already
/// plays; else with `idx` -1 only once the current motion finished (-1
/// otherwise); `idx` is passed as the first play argument.
pub fn play_unless_playing(st: &mut PlayState, name: &str, idx: i32, p: &PlayArgs, h: &mut dyn PlayVarHost) -> i32 {
    if h.has_model() {
        let s = h.slot_of_name(name);
        if s != -1 {
            return s;
        }
    }
    let q = PlayArgs { a: idx as u32, ..*p };
    if idx != -1 {
        return play_named(st, name, &q, h);
    }
    if !h.finished(-1) {
        return -1;
    }
    play_named(st, name, &q, h)
}

/// Original: 0x00A9F4C0 (1-D blend child, `0x00E36390`) and 0x00A9F560
/// (`0x00E36450`). Without a player the name is mapped to -1.
pub fn blend_child(st: &mut PlayState, kind2: bool, name: &str, a: u32, b: u32, w: u32, h: &mut dyn PlayVarHost) -> i32 {
    if !h.has_model() {
        return -1;
    }
    if !h.has_player() {
        map_set_name(&mut st.map, -1, name);
        return -1;
    }
    let r = h.blend_child(kind2, w, name, a, b);
    map_set_name(&mut st.map, r, name);
    r
}

/// Original: 0x00A9F600 (play a mapped motion: the map id goes through
/// `0x008D7D70` before 0x00A94640).
pub fn play_mapped(id: i32, to_index: impl FnOnce(i32) -> u32, play: impl FnOnce(u32) -> i32) -> i32 {
    play(to_index(id))
}

/// Original: 0x00A9F6B0 (slot playing and not finished).
pub fn slot_running(slot: i32, h: &mut dyn PlayVarHost) -> bool {
    h.has_model() && h.slot_playing(slot) && !h.finished(slot)
}

/// Original: 0x00A9F710 (motion name running).
pub fn name_running(name: &str, h: &mut dyn PlayVarHost) -> bool {
    if !h.has_model() {
        return false;
    }
    let s = h.slot_of_name(name);
    s != -1 && slot_running(s, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Log(Vec<String>);
    impl TeardownHost for Log {
        fn delete(&mut self, w: Handle) {
            self.0.push(format!("del {w:x}"));
        }
        fn item_rate_release(&mut self, id: u32) {
            self.0.push(format!("rate {id:x}"));
        }
        fn class_data_release(&mut self, id: u32) {
            self.0.push(format!("class {id:x}"));
        }
        fn shared_release(&mut self, a: Handle, b: Handle) {
            self.0.push(format!("shared {a:x} {b:x}"));
        }
        fn free(&mut self, w: Handle) {
            self.0.push(format!("free {w:x}"));
        }
        fn free_raw(&mut self, w: Handle) {
            self.0.push(format!("raw {w:x}"));
        }
        fn nav_dtor(&mut self, w: Handle) {
            self.0.push(format!("nav {w:x}"));
        }
        fn effect_controllers_free(&mut self) {
            self.0.push("fx".into());
        }
        fn signal_dtor(&mut self, w: Handle) {
            self.0.push(format!("sig {w:x}"));
        }
        fn attach_end_all(&mut self) {
            self.0.push("end".into());
        }
        fn cloth_dtor(&mut self, w: Handle) {
            self.0.push(format!("cloth {w:x}"));
        }
    }

    #[test]
    fn teardown_order() {
        let mut w = OwnedWorks { motion_map_774: 1, signal_638: 2, cloth_76c: 3, raw_788: 4, ..Default::default() };
        let mut l = Log::default();
        free_works(&mut w, 0x20, &mut l);
        assert_eq!(l.0, ["del 1", "fx", "sig 2", "sig 2", "free 2", "cloth 3", "free 3", "raw 4"]);
        assert_eq!(w, OwnedWorks::default());
    }

    #[test]
    fn attr_removal_keeps_kind_1_and_4() {
        struct H(Vec<Handle>);
        impl AttrHost for H {
            fn stop(&mut self, _: Handle) {}
            fn unregister(&mut self, e: Handle) {
                self.0.push(e);
            }
        }
        let mk = |h, k| EffectAttr { handle: h, group_354: 7, kind_360: k, id_380: 9 };
        let mut l = vec![mk(1, 0), mk(2, 1), mk(3, 3), mk(4, 4)];
        let mut h = H(vec![]);
        remove_attrs_by_id(Some(&mut l), 9, &mut h);
        assert_eq!(h.0, [1, 3]);
        assert_eq!(l.iter().map(|e| e.handle).collect::<Vec<_>>(), [2, 4]);
    }

    #[test]
    fn name_map() {
        let mut m = vec![];
        map_set_name(&mut m, 3, "Idle");
        map_set_name(&mut m, 3, "Run");
        map_set_name(&mut m, 4, &"x".repeat(40));
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].name, "Run");
        assert_eq!(m[0].w4, -1);
        assert_eq!(m[1].name.len(), 31);
        assert_eq!(other_motion_id(0x10100), 0x10010);
        assert_eq!(other_motion_id(0x20020), 0x20020);
    }

    #[test]
    fn pre_update_resets() {
        struct H;
        impl UpdateHost for H {
            fn time_scale(&mut self) -> f32 {
                2.0
            }
            fn body_pre(&mut self, _: Handle) {}
            fn body_post(&mut self, _: Handle) {}
            fn nav_step(&mut self, _: Handle) {}
            fn pose(&mut self) {}
            fn riding(&mut self) {}
            fn model_motion_on(&mut self) -> bool {
                false
            }
            fn model_pre(&mut self) {}
            fn attach_follow(&mut self, _: bool) {}
            fn cloth_active(&mut self) -> bool {
                false
            }
            fn cloth_step(&mut self, _: Handle, _: f32) {}
        }
        let mut s = UpdateState { w64c: 5, body_7d0: 1, quat_860: [9.0; 4], ..Default::default() };
        pre_update(&mut s, &mut H);
        assert_eq!(s.w64c, 0);
        assert!((s.body_step - 2.0 / 60.0).abs() < 1e-6);
        assert_eq!(s.quat_860, [0.0, 0.0, 0.0, 1.0]);
    }
}
