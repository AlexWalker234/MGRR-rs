//! The effect system's frame hooks (`0x009D5EA0`, `0x009D5F00`,
//! `0x009D5F80`), the pack kill hook (`0x009E02A0`), the small
//! `cEspControler` / `EspControllerBullet` members (`0x009D4780`,
//! `0x009D6140`), the instance request fill (`0x00EC7DB0`) and the effect
//! part of a scene setup (`0x008DCE10`).
//!
//! The callees the exe makes that are not modelled here go through the
//! `FrameHooks` trait, named by their addresses only.

use super::object_ops::{kill_matching, LiveObject};
use super::request::Mat;
use super::Effects;

/// `DAT_01BEA09C` bit 0x8000000: the effect system's frame hooks do nothing.
pub const SYS_FX_OFF: u32 = 0x0800_0000;
/// `DAT_01BEA084` bit 0x40000: mirrors `DAT_01B78868 != 0` each frame.
pub const F084_B78868: u32 = 0x4_0000;
/// `DAT_01BEA084` bit 0x200: mirrors the result of `0x00F40F60` each frame.
pub const F084_F40F60: u32 = 0x200;
/// `DAT_01BEA090` bits set by the scene setup `0x008DCE10`.
pub const F090_SCENE_SETUP: u32 = 0x68_0000;
/// The effect pools `DAT_01B7A9A0` .. `0x01B7AF70`, 0x7C bytes each.
pub const POOL_COUNT: usize = (0x01B7_AF70 - 0x01B7_A9A0) / 0x7C;

/// The global flag words the frame hooks read and write.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrameGlobals {
    /// `DAT_01BEA084`.
    pub f084: u32,
    /// `DAT_01BEA09C`.
    pub f09c: u32,
}

/// The callees of the frame hooks (not modelled; named by address).
pub trait FrameHooks {
    /// `0x00EC8050` (texture LOD estimate of the waiting effect textures).
    fn ec8050(&mut self);
    /// `0x00F40EF0(arg)` (manager wrapper on the system `+0x1E70`).
    fn f40ef0(&mut self, arg: u32);
    /// `0x00F416F0` (the manager's per-frame camera block).
    fn f416f0(&mut self);
    /// `0x00F40F60` (manager wrapper; its result as a truth value).
    fn f40f60(&mut self) -> bool;
    /// `0x00EC6FF0` (the frame's effect light requests).
    fn ec6ff0(&mut self);
    /// `0x00F40F20` (manager wrapper).
    fn f40f20(&mut self);
    /// `0x00F80F10` (generic effect shader reset).
    fn f80f10(&mut self);
    /// Vtable `+0x10` of effect pool `i` (`DAT_01B7A9A0 + i * 0x7C`): the
    /// pools are 12 `EspModelShaderSetting` objects (vftable `0x016596C4`,
    /// built by the static initialiser `0x015ECD30` → `0x009DCC20`, which
    /// also tears them down to `cShaderSetting`); slot `+0x10` is
    /// `0x009DCBC0` (not ported). `0x009D5EA0` runs it on all 12 after
    /// `0x00F80F10`; `0x009EC9A0` picks pool `+0xA0` (or the second bank at
    /// `0x01B7AC88` when `+8` is set).
    fn pool_slot4(&mut self, i: usize);
}

/// The words of the effect manager's `EspListThread` (`+0x1E70`, built by
/// `0x00F44140`, vftable `0x016DFCC8`) the frame hooks read and write.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EspListThread {
    /// `+0xC8` (`0x00F40EF0`).
    pub c8: u32,
    /// `+0xCC`: objects the enable test counted (`0x00F40F40`).
    pub cc: u32,
}

impl EspListThread {
    /// Original: 0x00F40EF0 (`+0xC8` = arg)
    pub fn set_c8(&mut self, v: u32) {
        self.c8 = v;
    }
    /// Original: 0x00F40F60 (`+0xCC`)
    pub fn counted(&self) -> u32 {
        self.cc
    }
    /// The enable test's count (`+0x34` bit 0x800000 objects;
    /// interlocked in the exe).
    ///
    /// Original: 0x00F40F40
    pub fn count(&mut self, n: u32) {
        self.cc = self.cc.wrapping_add(n);
    }
    /// The start of the object update, vtable `+0x14` (called by the
    /// camera block `0x00F416F0`): `+0xCC` = 0, then the live list is
    /// split into five buckets for the update job (`LAB_00F41530`).
    ///
    /// Original: 0x00F42220 (the counter reset; the job is `sim::step`)
    pub fn begin_update(&mut self) {
        self.cc = 0;
    }
}

/// The frame hooks over the parts the port has: the `EspListThread`
/// words, and the count of this frame's object update (which the exe runs
/// inside `0x00F416F0` through vtable `+0x14`). Not modelled (no state in
/// the port): `0x00EC8050`'s texture list (`tex_lod::update_tex_lod` has no
/// registered textures), the camera block of `0x00F416F0`
/// (`tex_lod::CameraBlock`), the light records of `0x00EC6FF0` (the sims
/// emit their lights directly), vtable `+0x18` (`0x00F436C0`: each live
/// object's `+0x2C` sound list posted through `0x009327A0` unless
/// `DAT_01BEA060 & 0x10000000`; the sims hand their cues to the sound queue
/// instead), the 12 pools' slot `+0x10` and the generic shader reset
/// `0x00F80F10` (replaced: the port has no D3D9 shader objects).
pub struct SystemHooks<'a> {
    pub list: &'a mut EspListThread,
    /// `+0x34` bit 0x800000 objects the update counted.
    pub counted: u32,
}

impl FrameHooks for SystemHooks<'_> {
    fn ec8050(&mut self) {}
    fn f40ef0(&mut self, arg: u32) {
        self.list.set_c8(arg);
    }
    fn f416f0(&mut self) {
        self.list.begin_update();
        self.list.count(self.counted);
    }
    fn f40f60(&mut self) -> bool {
        self.list.counted() != 0
    }
    fn ec6ff0(&mut self) {}
    fn f40f20(&mut self) {}
    fn f80f10(&mut self) {}
    fn pool_slot4(&mut self, _i: usize) {}
}

/// Effect pools per-frame step: the shader reset, then slot `+0x10` of each
/// of the 12 pools in address order (two runs of six).
///
/// Original: 0x009D5EA0
pub fn pools_step<H: FrameHooks>(h: &mut H) {
    h.f80f10();
    for i in 0..POOL_COUNT {
        h.pool_slot4(i);
    }
}

/// Effect system frame start: bit 0x40000 of `DAT_01BEA084` follows
/// `b78868 != 0` (`DAT_01B78868`, always); unless the system is off
/// (`SYS_FX_OFF`): the texture LOD, `0x00F40EF0(1)`, the camera block,
/// bit 0x200 from `0x00F40F60`, then the light requests.
///
/// Original: 0x009D5F00
pub fn frame_start<H: FrameHooks>(g: &mut FrameGlobals, b78868: u32, h: &mut H) {
    if b78868 != 0 {
        g.f084 |= F084_B78868;
    } else {
        g.f084 &= !F084_B78868;
    }
    if g.f09c & SYS_FX_OFF != 0 {
        return;
    }
    h.ec8050();
    h.f40ef0(1);
    h.f416f0();
    if h.f40f60() {
        g.f084 |= F084_F40F60;
    } else {
        g.f084 &= !F084_F40F60;
    }
    h.ec6ff0();
}

/// Effect system frame end: `0x00F40F20` unless the system is off.
///
/// Original: 0x009D5F80
pub fn frame_end<H: FrameHooks>(g: &FrameGlobals, h: &mut H) {
    if g.f09c & SYS_FX_OFF == 0 {
        h.f40f20();
    }
}

/// The pack kill hook (`0x00F4A4A0` on a pack's last release): with bit 0
/// of `DAT_01B7A738` (`b7a738`), every live object matching `arg` is killed
/// (`0x00F42F70`, `kill_matching`).
///
/// Original: 0x009E02A0
#[allow(dead_code)] // tested pure port; the live list is not this trait's yet
pub fn pack_kill_hook<T: LiveObject>(b7a738: u32, live: &mut [T], arg: u32) {
    if b7a738 & 1 != 0 {
        kill_matching(live, arg);
    }
}

/// The `cEspControler` words the small members touch (named by offset).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EspControlerWords {
    /// `+0x68`.
    pub f_68: u32,
}

impl EspControlerWords {
    /// `cEspControler` vtable `+0xC` (thunk of `0x00EA9EB0`): `+0x68` = 0.
    ///
    /// The body itself is `0x00EA9EB0` (the same single store).
    ///
    /// Original: 0x009D4780
    /// Original: 0x00EA9EB0
    #[allow(dead_code)] // tested pure port; no controller object carries +0x68 yet
    pub fn clear_68(&mut self) {
        self.f_68 = 0;
    }
}

/// `EspControllerBullet` scalar deleting destructor: the vftable is set
/// back to the bullet's, the base body `0x00EAAB00` (the HitStrip vtable
/// store, then `cEspControler`'s destructor `0x00EAA9B0`) runs, and with
/// bit 1 of `flags` the object is freed (`0x00DD4920`).
///
/// Original: 0x009D6140
#[allow(dead_code)] // tested pure port; no bullet controller object exists yet
pub fn bullet_delete(host: &mut impl super::esp_controller::EspControlerHost, flags: u8) {
    super::esp_controller::hitstrip_dtor(host);
    if flags & 1 != 0 {
        host.free_self();
    }
}

/// The instance request words `0x00EC7DB0` writes (named by offset).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct InstanceRequest {
    pub w_00: u32,
    pub w_04: u32,
    pub w_08: u32,
    pub w_0c: u32,
    pub w_10: u32,
    pub w_14: u32,
    pub w_18: u32,
    /// `+0x1C`: a counted reference (`0x00E08600`).
    pub r_1c: u32,
    pub w_24: u32,
    pub w_28: u32,
    /// `+0x2C`: a handle copied as is (`0x00A7C960`).
    pub h_2c: u32,
    /// `+0x44`: a float argument (kept as its bits).
    pub w_44: u32,
    /// `+0x50`: the 0x40-byte matrix (when one is given).
    pub mat_50: Mat,
    /// `+0x90`: the u16 after the given matrix (source `+0x40`).
    pub h_90: u16,
}

/// The arguments of `0x00EC7DB0` the record keeps, by argument number
/// (`p2` is the first after `this`). `p8` is a counted reference
/// (`0x00E08600`), `p12` a handle (`0x00A7C960`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FillArgs {
    pub p2: u32,
    pub p3: u32,
    pub p4: u32,
    pub p5: u32,
    pub p6: u32,
    pub p7: u32,
    pub p8: u32,
    pub p9: u32,
    pub p11: u32,
    pub p12: u32,
    pub p13: u32,
    pub p14: u32,
}

/// The reference-count moves of `0x00E08600` (`+8` of the referenced
/// object): taking a non-zero reference releases the old one (if any) and
/// counts the new; a zero reference changes nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RefMoves {
    pub released: Option<u32>,
    pub acquired: Option<u32>,
}

/// `0x00E08600`: assigns the counted reference `src` to `slot`.
/// Original: 0x00E08600
pub fn assign_counted(slot: &mut u32, src: u32) -> RefMoves {
    if src == 0 {
        return RefMoves::default();
    }
    let released = (*slot != 0).then_some(*slot);
    *slot = src;
    RefMoves { released, acquired: Some(src) }
}

/// Fills the instance request (`0x00F41B10`'s call): the plain words from
/// the arguments, the counted reference `+0x1C` (`0x00E08600`), the handle
/// `+0x2C`, then, with a source block, its matrix to `+0x50` and its u16
/// `+0x40` to `+0x90` (unchanged without one). Returns the reference-count
/// moves for the caller to apply.
///
/// Original: 0x00EC7DB0
#[allow(dead_code)] // tested pure port; `0x00F41B10` builds `fx::Live` directly
pub fn fill_instance_request(r: &mut InstanceRequest, a: &FillArgs, src: Option<(&Mat, u16)>) -> RefMoves {
    r.w_04 = a.p3;
    r.w_00 = a.p2;
    r.w_10 = a.p14;
    r.w_08 = a.p4;
    r.w_0c = a.p5;
    r.w_14 = a.p6;
    r.w_18 = a.p7;
    let moves = assign_counted(&mut r.r_1c, a.p8);
    r.w_44 = a.p11;
    r.w_24 = a.p9;
    r.h_2c = a.p12;
    r.w_28 = a.p13;
    if let Some((m, h)) = src {
        r.mat_50 = *m;
        r.h_90 = h;
    }
    moves
}

impl Effects {
    /// The effect part of the scene setup `0x008DCE10`: after
    /// `0x00D81E90(0x109, 4, 1)`, EST 10 is stopped everywhere at once
    /// (`0x00DFFCD0(0, 10)`) and `DAT_01BEA090` (`f090`) gets 0x680000;
    /// the rest of the routine (`0x00D89E60(0x24)`, `0x00A00A60(0x40002,
    /// 0)`, the `0x00C1BD10` vtable calls, objects 0xF0033..0xF0036 losing
    /// bit 1 of `+0x364`, the `+0x304` calls) is not modelled. Returns 1.
    ///
    /// The rest, identified (batch 13): `0x00C1BD10` returns `DAT_01BEA188`,
    /// the `NinjaRunEventManagerImplement` (vftable `0x016A710C`, made by
    /// `0x00C647E0` → `0x00C62930`, freed by `0x00C1BCE0` through `+0x94`).
    /// The routine calls its `+0x24` (`0x00C5F1C0`, arg 0), then for two
    /// events (objects `0xF0033` / `0xF0034` looked up by `0x00A7F600`, their
    /// `+0x364` bit 1 cleared, `0x00A7F290` around each): `+0x34`
    /// (`0x00C5F010`: add an event, boxes (9, 4, 22) and (16, 3, 20)),
    /// `+0x4C` (`0x00C1BC30`), `+0x64` (`0x00C2CD70`, args 4, 1), `+0x84`
    /// (`0x00C2CFF0`), `+0x88` (`0x00C2D020`), then `+0x0C` (`0x00C1BBF0`,
    /// arg 0). Object `0xF0035`, when present: bit 1 cleared and its vtable
    /// `+0x304(1, "front")` and `+0x304(1, DAT_0164AC48)`. The first event's
    /// stack arguments are garbled in the decompile; this part feeds the
    /// ninja-run event manager, which the port does not have.
    ///
    /// Original: 0x008DCE10
    #[allow(dead_code)] // tested pure port; the scene setup's other callees are not modelled
    pub fn scene_setup_effects(&mut self, f090: &mut u32) -> u32 {
        self.script_stop(0.0, 10);
        *f090 |= F090_SCENE_SETUP;
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx::controller::EffectRequest;
    use bevy::prelude::Vec3;

    #[derive(Default)]
    struct Log {
        calls: Vec<String>,
        f60: bool,
    }

    impl FrameHooks for Log {
        fn ec8050(&mut self) {
            self.calls.push("ec8050".into());
        }
        fn f40ef0(&mut self, arg: u32) {
            self.calls.push(format!("f40ef0({arg})"));
        }
        fn f416f0(&mut self) {
            self.calls.push("f416f0".into());
        }
        fn f40f60(&mut self) -> bool {
            self.calls.push("f40f60".into());
            self.f60
        }
        fn ec6ff0(&mut self) {
            self.calls.push("ec6ff0".into());
        }
        fn f40f20(&mut self) {
            self.calls.push("f40f20".into());
        }
        fn f80f10(&mut self) {
            self.calls.push("f80f10".into());
        }
        fn pool_slot4(&mut self, i: usize) {
            self.calls.push(format!("pool{i}"));
        }
    }

    #[test]
    fn system_hooks_count_and_flag() {
        let mut list = EspListThread { c8: 0, cc: 7 };
        let mut g = FrameGlobals::default();
        frame_start(&mut g, 0, &mut SystemHooks { list: &mut list, counted: 0 });
        assert_eq!(list, EspListThread { c8: 1, cc: 0 });
        assert_eq!(g.f084 & F084_F40F60, 0);
        frame_start(&mut g, 1, &mut SystemHooks { list: &mut list, counted: 2 });
        assert_eq!(list.cc, 2);
        assert_eq!(g.f084, F084_F40F60 | F084_B78868);
    }

    #[test]
    fn pools_step_order() {
        let mut h = Log::default();
        pools_step(&mut h);
        assert_eq!(POOL_COUNT, 12);
        assert_eq!(h.calls.len(), 13);
        assert_eq!((h.calls[0].as_str(), h.calls[1].as_str(), h.calls[12].as_str()), ("f80f10", "pool0", "pool11"));
    }

    #[test]
    fn frame_start_flags_and_order() {
        let mut g = FrameGlobals { f084: F084_F40F60, f09c: 0 };
        let mut h = Log::default();
        frame_start(&mut g, 5, &mut h);
        assert_eq!(h.calls, ["ec8050", "f40ef0(1)", "f416f0", "f40f60", "ec6ff0"]);
        assert_eq!(g.f084, F084_B78868);
        h.f60 = true;
        frame_start(&mut g, 0, &mut h);
        assert_eq!(g.f084, F084_F40F60);
    }

    /// The system-off bit skips everything but the 0x40000 mirror.
    #[test]
    fn frame_hooks_off() {
        let mut g = FrameGlobals { f084: F084_F40F60, f09c: SYS_FX_OFF };
        let mut h = Log::default();
        frame_start(&mut g, 1, &mut h);
        frame_end(&g, &mut h);
        assert!(h.calls.is_empty());
        assert_eq!(g.f084, F084_F40F60 | F084_B78868);
        g.f09c = 0;
        frame_end(&g, &mut h);
        assert_eq!(h.calls, ["f40f20"]);
    }

    struct Obj {
        flags: u32,
        key: u32,
        finished: bool,
    }

    impl LiveObject for Obj {
        fn flags_30(&self) -> u32 {
            self.flags
        }
        fn set_flags_30(&mut self, v: u32) {
            self.flags = v;
        }
        fn matches(&self, arg: u32) -> bool {
            self.key == arg
        }
        fn finish(&mut self) {
            self.finished = true;
        }
    }

    #[test]
    fn pack_kill_hook_needs_bit_0() {
        let mut live = [Obj { flags: 0, key: 7, finished: false }, Obj { flags: 0, key: 8, finished: false }];
        pack_kill_hook(2, &mut live, 7);
        assert!(!live[0].finished);
        pack_kill_hook(1, &mut live, 7);
        assert!(live[0].finished && !live[1].finished);
        assert_eq!(live[0].flags, 0x8800_0000);
    }

    #[test]
    fn controller_and_bullet_members() {
        let mut c = EspControlerWords { f_68: 9 };
        c.clear_68();
        assert_eq!(c.f_68, 0);
    }

    #[test]
    fn instance_request_fill() {
        let a = FillArgs { p2: 2, p3: 3, p4: 4, p5: 5, p6: 6, p7: 7, p8: 8, p9: 9, p11: 11, p12: 12, p13: 13, p14: 14 };
        let mut r = InstanceRequest { h_90: 0x55, ..Default::default() };
        let mv = fill_instance_request(&mut r, &a, None);
        assert_eq!(mv, RefMoves { released: None, acquired: Some(8) });
        assert_eq!((r.w_00, r.w_04, r.w_08, r.w_0c, r.w_10, r.w_14, r.w_18), (2, 3, 4, 5, 14, 6, 7));
        assert_eq!((r.r_1c, r.w_24, r.w_28, r.h_2c, r.w_44, r.h_90), (8, 9, 13, 12, 11, 0x55));
        let m = super::super::request::IDENTITY;
        // A zero reference keeps the old one; a new one releases it.
        let mv = fill_instance_request(&mut r, &FillArgs { p8: 0, ..a }, Some((&m, 0x1234)));
        assert_eq!((mv, r.r_1c), (RefMoves::default(), 8));
        let mut slot = 8;
        assert_eq!(assign_counted(&mut slot, 5), RefMoves { released: Some(8), acquired: Some(5) });
        assert_eq!((r.mat_50, r.h_90), (m, 0x1234));
    }

    /// The request setters `0x00DFFAD0` .. `0x00DFFBD0`.
    #[test]
    fn request_setters() {
        let r = EffectRequest::default().with_id_tag(4).with_controller(Some(3)).with_value(5).with_bone(7).with_offset(Vec3::new(1.0, 2.0, 3.0));
        assert_eq!((r.id_tag, r.controller, r.value, r.bone, r.offset), (4, Some(3), 5, Some(7), Vec3::new(1.0, 2.0, 3.0)));
        assert_eq!(r.with_bone(0xFFFF).bone, None);
    }

    #[test]
    fn scene_setup_sets_bits() {
        let mut fx = Effects::new(mgrr_fx::EffectLibrary::default());
        let mut f = 1;
        assert_eq!(fx.scene_setup_effects(&mut f), 1);
        assert_eq!(f, 1 | F090_SCENE_SETUP);
    }
}
