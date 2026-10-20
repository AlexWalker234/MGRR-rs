//! Raiden's small engine-call wrappers of the `raiden pass` (`0x00B804F0` ..
//! `0x00B88D30`): weapon slot 16, the entry-list hooks, the global
//! registration, the handle cues, the attach layers, the reserve-and-clear
//! initialisers and the tunnelling guard (`0x00B84BF0`).
//!
//! Each engine call is a method of [`RaidenCalls`], made in the exe's order;
//! the fields the functions write themselves are plain arguments.

use super::gates_b86::{AttachTarget, BootFields, HandleRecord, BONE_710_POS, BONE_710_ROT};
use super::weapons_targeting::{tunnel_guard, TunnelGuard};

/// `DAT_01BEA1D0`: the identity frame `0x00B84B90` points `+0x2320` at.
pub const FRAME_1BEA1D0: u32 = 0x01BE_A1D0;
/// `DAT_01B7BD48`: the entry table `0x00B88C50` / `0x00B88D30` reserve 0x10
/// entries of.
pub const TABLE_1B7BD48: u32 = 0x01B7_BD48;
/// `DAT_0163B5F4`: the cue `0x00B88400` plays.
pub const CUE_163B5F4: u32 = 0x0163_B5F4;
/// The ray `0x00B84BF0` casts: name, flags; its kind word is
/// `0x009F8B40() << 16 | 6`.
pub const NUKE_RAY: &str = "Nuke ";
pub const NUKE_FLAGS: u32 = 0x80;

/// Engine calls of the wrappers.
pub trait RaidenCalls {
    /// `0x00A999C0`.
    fn a999c0(&mut self) -> bool;
    /// `0x00A92FB0(1)` then `0x00E08640(1)`.
    fn a92fb0(&mut self, a: u32);
    fn e08640(&mut self, a: u32);
    /// `0x00AA4980(&{1, 1, 1})`.
    fn aa4980(&mut self, v: [u32; 3]) -> bool;
    /// `0x00AA9D00` then the object's vtable `+0x64`.
    fn aa9d00(&mut self);
    fn vcall_64(&mut self);
    /// `0x00905E50(+0xDD4)`, `0x00A8C820`, `0x00AA1C50`.
    fn list_dd4_905e50(&mut self);
    fn a8c820(&mut self);
    fn aa1c50(&mut self);
    /// `0x00A92550` / `0x00A92520` and `0x00B849E0` / `0x00B84980`.
    fn a92550(&mut self);
    fn a92520(&mut self);
    fn b849e0(&mut self);
    fn b84980(&mut self);
    /// `0x00DB8150(+0x4F0)` after `+0x2320` was set to `frame`.
    fn db8150(&mut self, frame: u32);
    /// `0x00A81330` (the `+0x1370` handle is held) and `0x00A7C8A0`
    /// (it resolves to an object).
    fn handle_held(&mut self) -> bool;
    fn handle_object(&mut self) -> bool;
    /// `0x00C13920` vtable `+0x68`: the sub-weapon kind.
    fn mode(&mut self) -> i32;
    /// `0x00A9E290(cue, 0, 0, 1.0, 0, -1.0, 1.0)`.
    fn a9e290(&mut self, cue: u32);
    /// `0x00A9F3C0(obj + 0x494, 0, 0, 0, 1.0, 0x8000000, -1.0, 1.0)`.
    fn a9f3c0_held(&mut self);
    /// `0x00A12210(0x710)`: bone 0x710 exists; its `+0x50..` / `+0x90..`
    /// are written.
    fn set_bone_710(&mut self, pos: [f32; 3], rot: [f32; 3]) -> bool;
    /// `0x00E00900` and `0x00E03080(object, layer)`.
    fn e00900(&mut self);
    fn e03080(&mut self, t: AttachTarget, layer: u32);
    /// `0x00B84230(n, table)` / `0x00B842F0(n, table)`.
    fn b84230(&mut self, n: u32, table: u32);
    fn b842f0(&mut self, n: u32, table: u32);
    /// `0x00A12210(0) + 0x40`: the model root.
    fn root(&mut self) -> [f32; 4];
    /// `0x0090B130`: the "Nuke " ray from `from` to `to`: a hit.
    fn nuke_ray(&mut self, from: [f32; 4], to: [f32; 4]) -> bool;
    /// `0x00A12310(&delta)`.
    fn a12310(&mut self, delta: [f32; 4]);
    /// Raiden's `+0x40` (position) and `+0x50` (next position).
    fn pos(&mut self) -> [f32; 4];
    fn set_next(&mut self, p: [f32; 4]);
    /// The proxy (`+0x764`): `0x008E6C60(0)`, `0x008E4580(pos, 1)`,
    /// `0x008E6C60(1)`.
    fn proxy_teleport(&mut self, pos: [f32; 4]);
}

/// Original: 0x00B804F0 (`cPl0000Weapon` slot 16) -- true and `+0x8C0` = 1,
/// `+0x8C4` = 0 when both engine steps pass.
pub fn weapon_slot16(h: &mut impl RaidenCalls, f8c0: &mut u32, f8c4: &mut u32) -> bool {
    if !h.a999c0() {
        return false;
    }
    h.a92fb0(1);
    h.e08640(1);
    if !h.aa4980([1, 1, 1]) {
        return false;
    }
    *f8c0 = 1;
    *f8c4 = 0;
    true
}

/// Original: 0x00B80560 (`0x00AA9D00`, then vtable `+0x64`).
pub fn slot_b80560(h: &mut impl RaidenCalls) {
    h.aa9d00();
    h.vcall_64();
}

/// Original: 0x00B80580 (`0x00905E50(+0xDD4)`, `0x00A8C820`, `0x00AA1C50`).
pub fn slot_b80580(h: &mut impl RaidenCalls) {
    h.list_dd4_905e50();
    h.a8c820();
    h.aa1c50();
}

/// Original: 0x00B866C0 (entry list hook: `0x00A92550`, then `0x00B849E0`
/// with `+0x7C4`).
pub fn entry_hook_a(h: &mut impl RaidenCalls, v7c4: u32) {
    h.a92550();
    if super::gates_b86::entry_list_follows(v7c4) {
        h.b849e0();
    }
}

/// Original: 0x00B866E0 (entry list hook: `0x00A92520`, then `0x00B84980`
/// with `+0x7C4`).
pub fn entry_hook_b(h: &mut impl RaidenCalls, v7c4: u32) {
    h.a92520();
    if super::gates_b86::entry_list_follows(v7c4) {
        h.b84980();
    }
}

/// Raiden's global registration (`DAT_01BE8E54` / `DAT_01BE8E58`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Registered<P> {
    pub player: Option<P>,
    pub model: Option<P>,
}

/// Original: 0x00B84B90 (registers Raiden globally) -- `+0x2320` = 0 and
/// `0x00DB8150`, then `+0x2320` = `DAT_01BEA1D0` and `0x00DB8150` again;
/// the globals take Raiden and his model.
pub fn register<P>(h: &mut impl RaidenCalls, f2320: &mut u32, me: P, model: P, g: &mut Registered<P>) {
    *f2320 = 0;
    h.db8150(*f2320);
    *f2320 = FRAME_1BEA1D0;
    h.db8150(*f2320);
    g.player = Some(me);
    g.model = Some(model);
}

/// Original: 0x00B88400 (mode-2 cue) -- with the handle resolved and the
/// sub-weapon kind 2.
pub fn mode2_cue(h: &mut impl RaidenCalls) {
    if h.handle_held() && h.handle_object() && h.mode() == 2 {
        h.a9e290(CUE_163B5F4);
    }
}

/// Original: 0x00B88710 (held object's `+0x494` motion and the bone-0x710
/// offset) -- only while the handle is held.
pub fn held_pose_710(h: &mut impl RaidenCalls) {
    if !h.handle_held() {
        return;
    }
    if h.handle_object() {
        h.a9f3c0_held();
    }
    let _ = h.set_bone_710(BONE_710_POS, BONE_710_ROT);
}

/// Original: 0x00B88960 (attach layers) -- each block starts with
/// `0x00E00900`; the pairs are [`super::gates_b86::attach_layers`]'s.
pub fn attach_layers(h: &mut impl RaidenCalls) {
    use AttachTarget::*;
    h.e00900();
    h.e03080(Model, 0);
    let weapon = h.handle_held();
    if weapon {
        h.e00900();
        h.e03080(Model, 0);
        h.e03080(Weapon, 1);
    }
    if h.handle_held() && h.handle_object() {
        h.e00900();
        h.e03080(Model, 0);
        if weapon {
            h.e03080(Weapon, 1);
        }
        h.e03080(Body, 2);
    }
}

/// Original: 0x00B88C50 (reserve 0x10 of `DAT_01B7BD48`, `+0x2970` /
/// `+0x2974` = 0).
pub fn init_2970(h: &mut impl RaidenCalls, f: &mut BootFields) {
    h.b84230(0x10, TABLE_1B7BD48);
    f.init_2970();
}

/// Original: 0x00B88D30 (reserve 0x10 of `DAT_01B7BD48` through
/// `0x00B842F0`, `+0x2BAC` = −1, `+0x2BA0..+0x2BA8` = 0).
pub fn init_2ba0(h: &mut impl RaidenCalls, f: &mut BootFields) {
    h.b842f0(0x10, TABLE_1B7BD48);
    f.init_2ba0();
}

/// Original: 0x00B88C90 (copy constructor) -- the base (`0x0043E160`) and
/// the `+0x100` handle (`0x00A7C960`) through the closures, then the fields.
pub fn copy_record(dst: &mut HandleRecord, src: &HandleRecord, base: impl FnOnce(), copy_handle: impl FnOnce(&mut u32, u32)) {
    base();
    let mut handle = dst.handle;
    copy_handle(&mut handle, src.handle);
    dst.copy_from(src);
    dst.handle = handle;
}

/// The tunnelling guard's fields: `+0x3B94` timer, `+0x3B70` the stored
/// model root, `+0x3B80` the stored position; `+0x764` the proxy is present.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TunnelFields {
    pub timer: f32,
    pub old_root: [f32; 4],
    pub old_pos: [f32; 4],
    pub proxy: bool,
}

/// Original: 0x00B84BF0 (tunnelling guard) -- the timer drops by `dt`
/// (`+0x910`); once it is out, with none of `DAT_01BEA060` 0x400 /
/// 0x40000000 / 0x8000000 / 0x2000000 and the model root ≥ 1 m from the
/// stored one, the "Nuke " ray from the stored root to the new one; on a hit
/// `0x00A12310(stored position − position)`, then `+0x50` takes `+0x40`
/// and the proxy is put there. The root and `+0x40` are stored for the next
/// frame.
pub fn tunnel_guard_run(h: &mut impl RaidenCalls, f: &mut TunnelFields, dt: f32, flags_060: u32) {
    let root = h.root();
    let old = [f.old_root[0], f.old_root[1], f.old_root[2]];
    if tunnel_guard(&mut f.timer, dt, flags_060, old, [root[0], root[1], root[2]]) == TunnelGuard::CastRay && h.nuke_ray(f.old_root, root) {
        let pos = h.pos();
        h.a12310([0, 1, 2, 3].map(|i| f.old_pos[i] - pos[i]));
        let pos = h.pos();
        h.set_next(pos);
        if f.proxy {
            h.proxy_teleport(pos);
        }
    }
    f.old_root = h.root();
    f.old_pos = h.pos();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct M {
        log: Vec<String>,
        ok: [bool; 2],
        held: bool,
        obj: bool,
        mode: i32,
        roots: Vec<[f32; 4]>,
        hit: bool,
        pos: [f32; 4],
    }

    impl RaidenCalls for M {
        fn a999c0(&mut self) -> bool { self.ok[0] }
        fn a92fb0(&mut self, a: u32) { self.log.push(format!("a92fb0:{a}")) }
        fn e08640(&mut self, a: u32) { self.log.push(format!("e08640:{a}")) }
        fn aa4980(&mut self, _: [u32; 3]) -> bool { self.ok[1] }
        fn aa9d00(&mut self) { self.log.push("aa9d00".into()) }
        fn vcall_64(&mut self) { self.log.push("v64".into()) }
        fn list_dd4_905e50(&mut self) { self.log.push("905e50".into()) }
        fn a8c820(&mut self) { self.log.push("a8c820".into()) }
        fn aa1c50(&mut self) { self.log.push("aa1c50".into()) }
        fn a92550(&mut self) { self.log.push("a92550".into()) }
        fn a92520(&mut self) { self.log.push("a92520".into()) }
        fn b849e0(&mut self) { self.log.push("b849e0".into()) }
        fn b84980(&mut self) { self.log.push("b84980".into()) }
        fn db8150(&mut self, f: u32) { self.log.push(format!("db8150:{f:X}")) }
        fn handle_held(&mut self) -> bool { self.held }
        fn handle_object(&mut self) -> bool { self.obj }
        fn mode(&mut self) -> i32 { self.mode }
        fn a9e290(&mut self, c: u32) { self.log.push(format!("cue:{c:X}")) }
        fn a9f3c0_held(&mut self) { self.log.push("a9f3c0".into()) }
        fn set_bone_710(&mut self, p: [f32; 3], _: [f32; 3]) -> bool {
            self.log.push(format!("bone710:{}", p[2]));
            true
        }
        fn e00900(&mut self) { self.log.push("e00900".into()) }
        fn e03080(&mut self, t: AttachTarget, l: u32) { self.log.push(format!("{t:?}{l}")) }
        fn b84230(&mut self, n: u32, t: u32) { self.log.push(format!("b84230:{n}:{t:X}")) }
        fn b842f0(&mut self, n: u32, t: u32) { self.log.push(format!("b842f0:{n}:{t:X}")) }
        fn root(&mut self) -> [f32; 4] { self.roots.remove(0) }
        fn nuke_ray(&mut self, _: [f32; 4], _: [f32; 4]) -> bool {
            self.log.push("ray".into());
            self.hit
        }
        fn a12310(&mut self, d: [f32; 4]) {
            self.log.push(format!("move:{}", d[0]));
            self.pos[0] += d[0];
        }
        fn pos(&mut self) -> [f32; 4] { self.pos }
        fn set_next(&mut self, p: [f32; 4]) { self.log.push(format!("next:{}", p[0])) }
        fn proxy_teleport(&mut self, p: [f32; 4]) { self.log.push(format!("tp:{}", p[0])) }
    }

    #[test]
    fn weapon_slot() {
        let (mut a, mut b) = (0, 5);
        let mut m = M { ok: [true, true], ..Default::default() };
        assert!(weapon_slot16(&mut m, &mut a, &mut b));
        assert_eq!((a, b), (1, 0));
        assert_eq!(m.log, ["a92fb0:1", "e08640:1"]);
        let mut m = M { ok: [true, false], ..Default::default() };
        let (mut a, mut b) = (0, 5);
        assert!(!weapon_slot16(&mut m, &mut a, &mut b));
        assert_eq!((a, b), (0, 5));
    }

    #[test]
    fn hooks_and_registration() {
        let mut m = M::default();
        entry_hook_a(&mut m, 1);
        entry_hook_b(&mut m, 0);
        slot_b80560(&mut m);
        slot_b80580(&mut m);
        assert_eq!(m.log, ["a92550", "b849e0", "a92520", "aa9d00", "v64", "905e50", "a8c820", "aa1c50"]);
        let mut m = M::default();
        let (mut f2320, mut g) = (7, Registered::default());
        register(&mut m, &mut f2320, 1u32, 2u32, &mut g);
        assert_eq!(m.log, ["db8150:0", "db8150:1BEA1D0"]);
        assert_eq!((f2320, g.player, g.model), (FRAME_1BEA1D0, Some(1), Some(2)));
    }

    #[test]
    fn handle_cues_and_layers() {
        let mut m = M { held: true, obj: true, mode: 2, ..Default::default() };
        mode2_cue(&mut m);
        held_pose_710(&mut m);
        assert_eq!(m.log, ["cue:163B5F4", "a9f3c0", "bone710:-0.2008"]);
        let mut m = M { held: true, obj: true, ..Default::default() };
        attach_layers(&mut m);
        assert_eq!(m.log, ["e00900", "Model0", "e00900", "Model0", "Weapon1", "e00900", "Model0", "Weapon1", "Body2"]);
        let mut m = M::default();
        held_pose_710(&mut m);
        attach_layers(&mut m);
        assert_eq!(m.log, ["e00900", "Model0"]);
    }

    #[test]
    fn inits_and_copy() {
        let mut m = M::default();
        let mut f = BootFields { v2970: 1, v2bac: 3.0, v2ba4: 2, ..Default::default() };
        init_2970(&mut m, &mut f);
        init_2ba0(&mut m, &mut f);
        assert_eq!(m.log, ["b84230:16:1B7BD48", "b842f0:16:1B7BD48"]);
        assert_eq!((f.v2970, f.v2bac, f.v2ba4), (0, -1.0, 0));
        let mut dst = HandleRecord { v108: 9, ..Default::default() };
        let src = HandleRecord { handle: 4, v104: 5, v108: 1, v110: 6, ..Default::default() };
        let mut based = false;
        copy_record(&mut dst, &src, || based = true, |d, s| *d = s + 100);
        assert!(based);
        assert_eq!((dst.handle, dst.v104, dst.v108, dst.v110), (104, 5, 9, 6));
    }

    #[test]
    fn tunnel_guard_pulls_back() {
        let mut m = M { hit: true, pos: [3.0, 0.0, 0.0, 1.0], roots: vec![[2.0, 0.0, 0.0, 1.0], [0.5, 0.0, 0.0, 1.0]], ..Default::default() };
        let mut f = TunnelFields { old_pos: [1.0, 0.0, 0.0, 1.0], proxy: true, ..Default::default() };
        tunnel_guard_run(&mut m, &mut f, 1.0, 0);
        assert_eq!(m.log, ["ray", "move:-2", "next:1", "tp:1"]);
        assert_eq!((f.old_pos[0], f.old_root[0]), (1.0, 0.5));
        // Under a metre (or with the timer running) no ray.
        let mut m = M { hit: true, roots: vec![[0.5, 0.0, 0.0, 1.0], [0.5, 0.0, 0.0, 1.0]], ..Default::default() };
        tunnel_guard_run(&mut m, &mut f, 1.0, 0);
        assert!(m.log.is_empty());
        let mut f = TunnelFields { timer: 5.0, ..Default::default() };
        let mut m = M { hit: true, roots: vec![[9.0, 0.0, 0.0, 1.0], [9.0, 0.0, 0.0, 1.0]], ..Default::default() };
        tunnel_guard_run(&mut m, &mut f, 1.0, 0);
        assert!(m.log.is_empty());
        assert_eq!(f.timer, 4.0);
    }
}
