//! Raiden's reset and release helpers around the Blade Mode work (`+0x7D0`),
//! the "Pl0000 ViewRay" hit filter, the weapon mesh bits, the missile-run
//! blocked counter and two small shared helpers.
//!
//! The exe bodies are mostly sequences of engine calls. Each engine call is
//! a method of [`RaidenHost`], called in the exe's order; the state the
//! functions write themselves lives in the plain structs below.

use crate::player::raiden_b13::{missile_input_3e, MissileHandles};

/// Engine calls made by the ports in this module. Names give the exe
/// address; the comments say what the exe does there.
pub trait RaidenHost {
    /// `0x00D82980(0x44)`: Raiden is in Blade Mode.
    fn in_blade_mode(&self) -> bool;
    /// `0x00D82DE0(+0x7D0)`: the work's state machine reset.
    fn reset_work_machine(&mut self);
    /// The work at `+0x7D0` exists and casts to `StateMachineContextPl0010`
    /// (`DAT_01BE9EF4`, `0x00DD6D80`).
    fn work_ok(&self) -> bool;
    /// `0x00A81330` non-zero and `0x00A7C8A0` non-null: the held handle.
    fn has_partner(&self) -> bool;
    /// The held object casts to class `DAT_01BE9CA8`.
    fn partner_is_9ca8(&self) -> bool;
    /// The held object's `+0x4E4`.
    fn partner_busy(&self) -> bool;
    /// The held object's vtable `+0x70`.
    fn partner_vcall_70(&mut self);
    /// `0x00A8CAF0(id, 0, 0, 0)`: action request.
    fn request_action(&mut self, id: u32);
    /// `0x008E4780(r)`: proxy radius.
    fn set_proxy_radius(&mut self, r: f32);
    /// `0x008E6D00`: the proxy call made when `+0x764` is set.
    fn proxy_8e6d00(&mut self);
    /// `0x00A7C950`: handle clear.
    fn handle_clear(&mut self);
    /// `0x00A7C960(0x00A7C7F0())`: handle re-set from the current one.
    fn handle_reassign(&mut self);
    /// `0x00B7AA80`.
    fn call_b7aa80(&mut self);
    /// `0x00ACE4A0(0x6F, self)`.
    fn call_ace4a0(&mut self, id: u32);
    /// `0x0093BDD0(+0x4F0, obj[0x21F], obj[0x221])`.
    fn call_93bdd0(&mut self);
    /// `0x00A8C110` (base hard reset).
    fn base_reset_a8c110(&mut self);
    /// `0x00A8C180` (base slot 64).
    fn base_a8c180(&mut self);
    /// `0x00B7FA30(0)`.
    fn call_b7fa30(&mut self, arg: u32);
    /// `0x00CBC9C0(1, 0)`.
    fn call_cbc9c0(&mut self, a: u32, b: u32);
    /// `0x00932720`: the current phase id.
    fn phase(&self) -> u32;
    /// Raiden's vtable `+0x320(dt)`.
    fn vcall_320(&mut self, dt: f32);
    /// Raiden's vtable `+0x388(arg)`.
    fn vcall_388(&mut self, arg: u32);
    /// Raiden's vtable `+0x394`.
    fn vcall_394(&mut self);
    /// Raiden's vtable `+0x3EC` (free run).
    fn vcall_3ec(&mut self) -> bool;
    /// Raiden's vtable `+0x3F0`.
    fn vcall_3f0(&mut self);
    /// `0x00BEC070(1)`: the missile run's next target (`+0x3EF0`).
    fn missile_next(&mut self) -> Option<u32>;
    /// The missile's object exists and its `+0x4E4` is clear.
    fn missile_live(&self, h: u32) -> bool;
    /// The "Ray Missile Run" sphere cast (`0x0090E820`, radius 0.3) from
    /// Raiden (`+0x40`) to missile `h`'s `+0x40`: number of hits.
    fn missile_cast_hits(&self, h: u32) -> i32;
}

/// Logic tick used by the exe's fixed-step calls (`0.016666668`).
pub const TICK: f32 = 1.0 / 60.0;

/// The phase in which `0x00B94D20` skips the `+0x388` call.
pub const PHASE_SKIP_388: u32 = 0x370;

/// Raiden's fields the resets write.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ResetFields {
    /// `+0x3BCC`.
    pub f3bcc: u32,
    /// `+0x40C8`.
    pub f40c8: u32,
    /// `+0x5074`.
    pub f5074: u32,
    /// `+0x416C`.
    pub f416c: u32,
    /// `+0x5080`.
    pub f5080: u32,
    /// `+0x26D4`.
    pub f26d4: u32,
    /// `+0x764`.
    pub f764: bool,
}

/// Globals the resets write.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ResetGlobals {
    /// `DAT_01BEA060` (bit 22 cleared by the free-run reset).
    pub flags_060: u32,
    /// `_DAT_01BEA9A4`.
    pub g9a4: u32,
    /// `_DAT_01D61AB0`.
    pub g61ab0: u32,
    /// `DAT_01DC08D4`, `DAT_01DC08BC`, `DAT_01DC08C8`.
    pub dc08: [u32; 3],
}

/// One rotation / vector pair of the work's reset block: xyz, w, then the
/// second vector with its w (identity: zero rotation axis, w = 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuatPair {
    pub a: [f32; 4],
    pub b: [f32; 4],
}

impl QuatPair {
    pub const IDENTITY: Self = Self { a: [0.0, 0.0, 0.0, 1.0], b: [0.0, 0.0, 0.0, 1.0] };
}

/// The part of the work (`StateMachineContextPl0010`) these helpers write,
/// by word index.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkBlock {
    /// 0x62.
    pub w062: u32,
    /// 0xFB, 0xFC.
    pub w0fb: u32,
    pub w0fc: u32,
    /// 0xBC (`+0x2F0`): the Blade Mode hold flag `0x00B8A040` / `0x00B8A140`
    /// raise and `0x00B89E20` / `0x00B89F80` drop once LT is let go.
    pub w0bc: u32,
    /// 0x102, 0x103.
    pub w102: i32,
    pub w103: i32,
    /// 0x104..0x10B, 0x10C..0x113, 0x114..0x11B.
    pub pairs: [QuatPair; 3],
    /// 0x11C, 0x11D, 0x11E.
    pub w11c: u32,
    pub w11d: u32,
    pub w11e: u32,
    /// 0x11F..0x121.
    pub w11f: [u32; 3],
    /// 0x124..0x127.
    pub v124: [f32; 4],
}

impl Default for WorkBlock {
    fn default() -> Self {
        Self {
            w062: 0,
            w0fb: 0,
            w0fc: 0,
            w0bc: 0,
            w102: 0,
            w103: 0,
            pairs: [QuatPair { a: [0.0; 4], b: [0.0; 4] }; 3],
            w11c: 0,
            w11d: 0,
            w11e: 0,
            w11f: [0; 3],
            v124: [0.0; 4],
        }
    }
}

/// Original: 0x00B89800 (held object's vtable `+0x70` through the work).
pub fn partner_notify(h: &mut impl RaidenHost) {
    if h.work_ok() && h.has_partner() {
        h.partner_vcall_70();
    }
}

/// Original: 0x00B8A1D0 (Blade Mode work reset). Only with a valid work.
pub fn reset_work(h: &mut impl RaidenHost, w: &mut WorkBlock, f: &ResetFields, g: &mut ResetGlobals) {
    if !h.work_ok() {
        return;
    }
    h.handle_clear();
    let f764 = reset_work_fields(w, f, g);
    if f764 {
        h.proxy_8e6d00();
    }
}

/// The field part of [`reset_work`] (the work is the Zangeki context
/// itself, Raiden's `+0x7D0`): `+0x47C..+0x484` = 0, `+0x408` / `+0x40C`
/// = −1, the three rotation pairs `+0x410..+0x46C` identity, `+0x470` /
/// `+0x474` = 0, `+0x478` = 1, `+0x490..+0x49C` identity,
/// `_DAT_01BEA9A4` = 0, `_DAT_01D61AB0` = 0. Returns Raiden's `+0x764`
/// (the caller then runs `0x008E6D00`); the handle clear (`0x00A7C950`)
/// is the caller's.
/// Original: 0x00B8A1D0 (the fields)
pub fn reset_work_fields(w: &mut WorkBlock, f: &ResetFields, g: &mut ResetGlobals) -> bool {
    w.w11f = [0; 3];
    w.w102 = -1;
    w.w103 = -1;
    w.pairs = [QuatPair::IDENTITY; 3];
    w.w11c = 0;
    w.w11e = 1;
    w.w11d = 0;
    w.v124 = [0.0, 0.0, 0.0, 1.0];
    g.g9a4 = 0;
    g.g61ab0 = 0;
    f.f764
}

/// The free-run part shared by `0x00B8A620` and `0x00B94C10`.
fn leave_free_run(h: &mut impl RaidenHost, f: &mut ResetFields, g: &mut ResetGlobals) {
    h.set_proxy_radius(0.35);
    f.f5074 = 0;
    f.f416c = 0;
    f.f5080 = 1;
    h.reset_work_machine();
    g.flags_060 &= !0x0040_0000;
}

/// Original: 0x00B8A620 (leave free run: proxy radius 0.35, `+0x5074` /
/// `+0x416C` = 0, `+0x5080` = 1, work machine reset, `DAT_01BEA060` bit 22
/// cleared).
pub fn reset_free_run(h: &mut impl RaidenHost, f: &mut ResetFields, g: &mut ResetGlobals) {
    leave_free_run(h, f, g);
}

/// The Blade Mode part shared by `0x00B8C170` and `0x00B94C10`.
fn leave_blade_mode(h: &mut impl RaidenHost, w: &mut WorkBlock, f: &mut ResetFields) {
    if h.in_blade_mode() {
        h.reset_work_machine();
        if h.work_ok() {
            w.w0fb = 0;
            w.w0fc = 0;
            w.w062 = 0;
        }
        f.f40c8 = 0;
    }
}

/// Original: 0x00B8C170 (force action 0xD9).
pub fn cancel_to_d9(h: &mut impl RaidenHost, w: &mut WorkBlock, f: &mut ResetFields) {
    // DEVIATION: the exe holds Raiden's lock (`+0xBC0`, when `+0xBD8` is
    // set) around the body; the Rust caller owns the player through `&mut`.
    f.f3bcc = 0;
    leave_blade_mode(h, w, f);
    h.request_action(0xD9);
}

/// Original: 0x00B8C2B0 (release a held object of class `DAT_01BE9CA8`).
pub fn release_held(h: &mut impl RaidenHost) {
    if h.work_ok() && h.has_partner() && h.partner_is_9ca8() {
        h.call_ace4a0(0x6F);
        h.call_93bdd0();
        h.handle_clear();
        h.call_b7aa80();
    }
}

/// Original: 0x00B8C600 and 0x00B8C630 (same body): vtable `+0x320` with
/// one logic tick, then `+0x3F0`.
pub fn tick_and_3f0(h: &mut impl RaidenHost) {
    h.vcall_320(TICK);
    h.vcall_3f0();
}

/// Original: 0x00B94C10 (`Pl0000` slot 63, hard reset).
pub fn hard_reset(h: &mut impl RaidenHost, w: &mut WorkBlock, f: &mut ResetFields, g: &mut ResetGlobals) {
    h.base_reset_a8c110();
    h.call_b7fa30(0);
    h.call_b7aa80();
    g.dc08 = [0; 3];
    h.call_cbc9c0(1, 0);
    h.vcall_394();
    f.f3bcc = 0;
    leave_blade_mode(h, w, f);
    if h.vcall_3ec() {
        leave_free_run(h, f, g);
    }
    f.f26d4 = 0;
}

/// Original: 0x00B94D20 (`Pl0000` slot 64).
pub fn slot64(h: &mut impl RaidenHost, f: &ResetFields) {
    h.base_a8c180();
    release_held(h);
    if f.f764 {
        h.proxy_8e6d00();
    }
    if h.phase() != PHASE_SKIP_388 {
        h.vcall_388(0);
    }
}

/// Original: 0x00BF6DA0 (input 0x3E, jumping between missiles), on the resolved
/// handles (`raiden_b13::missile_input_3e`): current `+0x3EE8`, previous `+0x3EEC`,
/// next `+0x3EF0`. `blocked` is `+0x948`; `phase` is `+0x61C`. The requests it makes
/// go out through `0x00A8CAF0` in order.
pub fn missile_run_step(h: &mut impl RaidenHost, handles: &mut MissileHandles<u32>, phase: i32, blocked: &mut i32) {
    let picked = h.missile_next();
    let host = &*h;
    let out = missile_input_3e(handles, phase, blocked, || picked, |x| host.missile_live(x), |x| host.missile_cast_hits(x));
    for id in out {
        h.request_action(id);
    }
}

/// Body kind mask and value of `0x00B8DAA0`'s pass-through bodies
/// (`+0x4B0 & 0xFFFF0`).
pub const VIEWRAY_KIND_MASK: u32 = 0xFFFF0;
pub const VIEWRAY_KIND_PASS: u32 = 0x201A0;

/// Original: 0x00B8DAA0 ("Pl0000 ViewRay", layer 4): the hit filter after
/// the cast. `hit` is the cast result, `a` / `b` the two hit bodies' owners
/// (`0x008F7780`; `None` for a missing body, `Some(None)` for a body
/// without owner), `ignore` the object to look through. `kind` reads an
/// owner's `+0x4B0`. Returns the hit, or `None` when it is filtered.
pub fn viewray_filter<O: PartialEq + Copy, H>(
    hit: Option<H>,
    a: Option<Option<O>>,
    b: Option<Option<O>>,
    ignore: Option<O>,
    kind: impl Fn(O) -> u32,
) -> Option<H> {
    let hit = hit?;
    let Some(ign) = ignore else { return Some(hit) };
    if let Some(oa) = a {
        if oa == Some(ign) {
            return None;
        }
    }
    let Some(ob) = b else { return Some(hit) };
    if ob == Some(ign) {
        return None;
    }
    let Some(ob) = ob else { return Some(hit) };
    let pass = |o: O| kind(o) & VIEWRAY_KIND_MASK == VIEWRAY_KIND_PASS;
    if pass(ob) && pass(ign) {
        None
    } else {
        Some(hit)
    }
}

/// The nine `0x00E26E90` conditions `0x00B8DE70` reads, in call order
/// (three for every weapon, three for type 3, three for type 7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MeshConds {
    pub any: [bool; 3],
    pub t3: [bool; 3],
    pub t7: [bool; 3],
}

/// Original: 0x00B8DE70 (weapon model mesh bits `+0x280`). Only for a
/// weapon model with `+0x94` bit 0; `ty` is the weapon type (`0x00C13920`
/// vtable `+0x58`). The `0x00E26E90` arguments are not resolved, so their
/// results are inputs.
pub fn weapon_mesh_bits(bits: u32, flags_094: u32, ty: u32, c: &MeshConds) -> u32 {
    if flags_094 & 1 == 0 {
        return bits;
    }
    let mut b = bits;
    let apply = |b: &mut u32, on: bool, set: bool, mask: u32| {
        if on {
            if set {
                *b |= mask;
            } else {
                *b &= !mask;
            }
        }
    };
    apply(&mut b, c.any[0], true, 0x200);
    apply(&mut b, c.any[1], false, 0x400);
    apply(&mut b, c.any[2], false, 0x800);
    if ty == 3 {
        apply(&mut b, c.t3[0], false, 0x200);
        apply(&mut b, c.t3[1], true, 0x400);
        apply(&mut b, c.t3[2], false, 0x800);
    }
    if ty == 7 {
        apply(&mut b, c.t7[0], false, 0x200);
        apply(&mut b, c.t7[1], false, 0x400);
        apply(&mut b, c.t7[2], true, 0x800);
    }
    b
}

/// Original: 0x00C1CEE0 (set `+0xE8`).
pub fn set_e8(field_e8: &mut u32, v: u32) {
    *field_e8 = v;
}

/// The 0x3C-byte record `0x00C1D9B0` copies: a handle (copied by
/// `0x00A7C960`), a u16 at 4, two bytes at 6 / 7 and 13 words 8..0x38.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record3C<H> {
    pub handle: H,
    pub w4: u16,
    pub b6: u8,
    pub b7: u8,
    pub words: [u32; 13],
}

impl<H> Record3C<H> {
    /// Original: 0x00C1D9B0 (record copy). `copy_handle` is `0x00A7C960`.
    pub fn assign(&mut self, src: &Self, copy_handle: impl FnOnce(&mut H, &H)) -> &mut Self {
        copy_handle(&mut self.handle, &src.handle);
        self.w4 = src.w4;
        self.b6 = src.b6;
        self.b7 = src.b7;
        self.words = src.words;
        self
    }
}

/// Original: 0x00B2F240 (`CardboardSlashSlot` virtual), 0x00B79DF0 and
/// 0x00B79E00 (`SlashStartSlotPl0010` virtuals): empty bodies.
pub fn empty_slot_event() {}

/// Original: 0x00DA4FF0 (camera direct-view slot clear: the slot word = 0).
pub fn clear_view_slot(slot: &mut u32) {
    *slot = 0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        log: Vec<String>,
        blade: bool,
        work: bool,
        partner: bool,
        c9ca8: bool,
        busy: bool,
        phase: u32,
        free_run: bool,
        hits: i32,
        next: Option<u32>,
        dead: u32,
    }

    impl RaidenHost for Mock {
        fn in_blade_mode(&self) -> bool {
            self.blade
        }
        fn reset_work_machine(&mut self) {
            self.log.push("d82de0".into());
        }
        fn work_ok(&self) -> bool {
            self.work
        }
        fn has_partner(&self) -> bool {
            self.partner
        }
        fn partner_is_9ca8(&self) -> bool {
            self.c9ca8
        }
        fn partner_busy(&self) -> bool {
            self.busy
        }
        fn partner_vcall_70(&mut self) {
            self.log.push("p70".into());
        }
        fn request_action(&mut self, id: u32) {
            self.log.push(format!("act{id:X}"));
        }
        fn set_proxy_radius(&mut self, r: f32) {
            self.log.push(format!("radius{r}"));
        }
        fn proxy_8e6d00(&mut self) {
            self.log.push("8e6d00".into());
        }
        fn handle_clear(&mut self) {
            self.log.push("clear".into());
        }
        fn handle_reassign(&mut self) {
            self.log.push("reassign".into());
        }
        fn call_b7aa80(&mut self) {
            self.log.push("b7aa80".into());
        }
        fn call_ace4a0(&mut self, id: u32) {
            self.log.push(format!("ace4a0:{id:X}"));
        }
        fn call_93bdd0(&mut self) {
            self.log.push("93bdd0".into());
        }
        fn base_reset_a8c110(&mut self) {
            self.log.push("a8c110".into());
        }
        fn base_a8c180(&mut self) {
            self.log.push("a8c180".into());
        }
        fn call_b7fa30(&mut self, arg: u32) {
            self.log.push(format!("b7fa30:{arg}"));
        }
        fn call_cbc9c0(&mut self, a: u32, b: u32) {
            self.log.push(format!("cbc9c0:{a},{b}"));
        }
        fn phase(&self) -> u32 {
            self.phase
        }
        fn vcall_320(&mut self, dt: f32) {
            self.log.push(format!("v320:{}", dt == TICK));
        }
        fn vcall_388(&mut self, arg: u32) {
            self.log.push(format!("v388:{arg}"));
        }
        fn vcall_394(&mut self) {
            self.log.push("v394".into());
        }
        fn vcall_3ec(&mut self) -> bool {
            self.free_run
        }
        fn vcall_3f0(&mut self) {
            self.log.push("v3f0".into());
        }
        fn missile_next(&mut self) -> Option<u32> {
            self.log.push("next".into());
            self.next
        }
        fn missile_live(&self, h: u32) -> bool {
            h != self.dead
        }
        fn missile_cast_hits(&self, _h: u32) -> i32 {
            self.hits
        }
    }

    #[test]
    fn work_reset_needs_work() {
        let mut m = Mock::default();
        let mut w = WorkBlock { w102: 5, ..Default::default() };
        let mut g = ResetGlobals { g9a4: 3, ..Default::default() };
        reset_work(&mut m, &mut w, &ResetFields::default(), &mut g);
        assert_eq!(w.w102, 5);
        assert_eq!(g.g9a4, 3);
        m.work = true;
        let f = ResetFields { f764: true, ..Default::default() };
        g.g61ab0 = 9;
        reset_work(&mut m, &mut w, &f, &mut g);
        assert_eq!((w.w102, w.w103, w.w11e, w.w11d), (-1, -1, 1, 0));
        assert_eq!(w.pairs, [QuatPair::IDENTITY; 3]);
        assert_eq!(w.v124, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!((g.g9a4, g.g61ab0), (0, 0));
        assert_eq!(m.log, ["clear", "8e6d00"]);
    }

    #[test]
    fn free_run_reset() {
        let mut m = Mock::default();
        let mut f = ResetFields { f5074: 4, f416c: 4, ..Default::default() };
        let mut g = ResetGlobals { flags_060: 0xFFFF_FFFF, ..Default::default() };
        reset_free_run(&mut m, &mut f, &mut g);
        assert_eq!((f.f5074, f.f416c, f.f5080), (0, 0, 1));
        assert_eq!(g.flags_060, 0xFFBF_FFFF);
        assert_eq!(m.log, ["radius0.35", "d82de0"]);
    }

    #[test]
    fn cancel_d9() {
        let mut m = Mock { blade: true, work: true, ..Default::default() };
        let mut w = WorkBlock { w062: 1, w0fb: 1, w0fc: 1, ..Default::default() };
        let mut f = ResetFields { f3bcc: 1, f40c8: 1, ..Default::default() };
        cancel_to_d9(&mut m, &mut w, &mut f);
        assert_eq!((w.w062, w.w0fb, w.w0fc, f.f3bcc, f.f40c8), (0, 0, 0, 0, 0));
        assert_eq!(m.log, ["d82de0", "actD9"]);
        let mut m = Mock::default();
        let mut f = ResetFields { f40c8: 1, ..Default::default() };
        cancel_to_d9(&mut m, &mut w, &mut f);
        assert_eq!(f.f40c8, 1);
        assert_eq!(m.log, ["actD9"]);
    }

    #[test]
    fn hard_reset_and_slot64() {
        let mut m = Mock { free_run: true, ..Default::default() };
        let mut w = WorkBlock::default();
        let mut f = ResetFields { f26d4: 7, f764: true, ..Default::default() };
        let mut g = ResetGlobals { dc08: [1, 2, 3], ..Default::default() };
        hard_reset(&mut m, &mut w, &mut f, &mut g);
        assert_eq!(g.dc08, [0; 3]);
        assert_eq!((f.f26d4, f.f5080), (0, 1));
        assert_eq!(
            m.log,
            ["a8c110", "b7fa30:0", "b7aa80", "cbc9c0:1,0", "v394", "radius0.35", "d82de0"]
        );
        let mut m = Mock { work: true, partner: true, c9ca8: true, phase: 0x370, ..Default::default() };
        slot64(&mut m, &f);
        assert_eq!(m.log, ["a8c180", "ace4a0:6F", "93bdd0", "clear", "b7aa80", "8e6d00"]);
        let mut m = Mock::default();
        slot64(&mut m, &ResetFields::default());
        assert_eq!(m.log, ["a8c180", "v388:0"]);
    }

    #[test]
    fn notify_and_tick() {
        let mut m = Mock { work: true, ..Default::default() };
        partner_notify(&mut m);
        assert!(m.log.is_empty());
        m.partner = true;
        partner_notify(&mut m);
        tick_and_3f0(&mut m);
        assert_eq!(m.log, ["p70", "v320:true", "v3f0"]);
    }

    #[test]
    fn missile_blocked_counter() {
        let mut m = Mock { next: Some(3), dead: 99, hits: 1, ..Default::default() };
        let mut hs = MissileHandles { cur: Some(1), prev: Some(0), next: None };
        let mut n = 0;
        missile_run_step(&mut m, &mut hs, 0, &mut n);
        assert_eq!(m.log, ["next"]);
        assert_eq!(hs.next, Some(3));
        for _ in 0..4 {
            missile_run_step(&mut m, &mut hs, 1, &mut n);
        }
        assert_eq!(n, 4);
        assert!(!m.log.iter().any(|s| s == "act3E"));
        missile_run_step(&mut m, &mut hs, 1, &mut n);
        assert_eq!(n, 5);
        assert_eq!(m.log.last().map(String::as_str), Some("act3E"));
        assert_eq!(hs.cur, Some(3));
        // The current one gone and the next alive: retarget at once.
        let mut m = Mock { next: Some(4), dead: 3, ..Default::default() };
        missile_run_step(&mut m, &mut hs, 1, &mut n);
        assert_eq!((hs.cur, hs.prev), (Some(4), None));
        assert_eq!(m.log, ["next", "act3E"]);
    }

    #[test]
    fn viewray() {
        let kind = |o: u32| if o >= 100 { 0x201A5 } else { 0x10 };
        // No hit.
        assert_eq!(viewray_filter::<u32, u8>(None, None, None, Some(1), kind), None);
        // No ignore object: the hit stands.
        assert_eq!(viewray_filter(Some(7u8), Some(Some(1u32)), None, None, kind), Some(7));
        // First body is the ignored object.
        assert_eq!(viewray_filter(Some(7u8), Some(Some(1u32)), None, Some(1), kind), None);
        // Second body is the ignored object.
        assert_eq!(viewray_filter(Some(7u8), None, Some(Some(1u32)), Some(1), kind), None);
        // Second body without owner.
        assert_eq!(viewray_filter(Some(7u8), None, Some(None), Some(1u32), kind), Some(7));
        // Both of the pass-through kind.
        assert_eq!(viewray_filter(Some(7u8), None, Some(Some(100u32)), Some(101), kind), None);
        assert_eq!(viewray_filter(Some(7u8), None, Some(Some(100u32)), Some(1), kind), Some(7));
        assert_eq!(viewray_filter(Some(7u8), None, Some(Some(2u32)), Some(101), kind), Some(7));
    }

    #[test]
    fn mesh_bits() {
        let all = MeshConds { any: [true; 3], t3: [true; 3], t7: [true; 3] };
        assert_eq!(weapon_mesh_bits(0xC00, 0, 0, &all), 0xC00);
        assert_eq!(weapon_mesh_bits(0xC00, 1, 0, &all), 0x200);
        assert_eq!(weapon_mesh_bits(0xA00, 1, 3, &all), 0x400);
        assert_eq!(weapon_mesh_bits(0x600, 1, 7, &all), 0x800);
        let none = MeshConds::default();
        assert_eq!(weapon_mesh_bits(0x600, 1, 7, &none), 0x600);
    }

    #[test]
    fn helpers() {
        let mut v = 0;
        set_e8(&mut v, 9);
        assert_eq!(v, 9);
        clear_view_slot(&mut v);
        assert_eq!(v, 0);
        empty_slot_event();
        let src = Record3C { handle: 5u32, w4: 2, b6: 3, b7: 4, words: [8; 13] };
        let mut dst = Record3C::<u32>::default();
        dst.assign(&src, |d, s| *d = *s + 1);
        assert_eq!(dst.handle, 6);
        assert_eq!((dst.w4, dst.b6, dst.b7, dst.words), (2, 3, 4, [8; 13]));
    }
}
