//! Pure decision logic shared by the Zangeki event-QTE execute states
//! (0x00BF8E60..0x00BFE5E0). Engine calls (camera, HUD, time scale, child
//! state placement) are not expressed here.
//!
//! Also the event-QTE set-ups `0x00BB4C70`..`0x00BB5510` (event types
//! 0x1B..0x22 of the table in `docs/re/functions.md`), the Datsu release
//! `0x00BB56A0` and the pieces of the `Et0006` placement follow `0x00BB5830` that are plain
//! values. R-00 only raises events 8 and 0x24 (`controller/event_arm.rs`), so
//! none of these set-ups has a caller in the port yet.

/// Inputs for the "target still present" test at the top of each execute.
#[derive(Clone, Copy, Debug, Default)]
pub struct TargetCheck {
    /// FUN_00a81330() != 0
    pub target_valid: bool,
    /// state+0x30 != 0
    pub has_target: bool,
    /// target+0x87C
    pub target_gone_flag: i32,
}

/// Original: 0x00BF8E60 (event-QTE execute, shared alive test)
/// True while the target exists and is not flagged gone (+0x87C == 0).
pub fn target_alive(c: TargetCheck) -> bool {
    c.target_valid && c.has_target && c.target_gone_flag == 0
}

/// Counters read from the player ctx by the continue test.
#[derive(Clone, Copy, Debug, Default)]
pub struct ContinueParams {
    /// ctx+0x2F4, +0x2F8, +0x2FC, +0x300
    pub c2f4: i32,
    pub c2f8: i32,
    pub c2fc: i32,
    pub c300: i32,
    /// ctx+0x304
    pub c304: i32,
    /// ctx+0x5D8
    pub f5d8: f32,
    /// FUN_00a81330 && state+0x30 != 0
    pub has_target: bool,
    /// target+0x87C
    pub target_gone_flag: i32,
}

/// Original: 0x00BF90C0 (event-QTE execute, end test)
/// True when the sequence must end (all counters idle and the target is gone).
pub fn should_end(p: ContinueParams) -> bool {
    p.c2f4 == 0
        && p.c2f8 == 0
        && p.c2fc == 0
        && p.c300 == 0
        && p.c304 < 1
        && p.f5d8 <= 0.0
        && (!p.has_target || p.target_gone_flag != 0)
}

/// Whether the per-frame "no 0x2F4 work" branch calls FUN_00bbb050.
/// Original: 0x00BF8E60 / 0x00BF90C0 tail
pub fn calls_default_tail(c2f4: i32) -> bool {
    c2f4 == 0
}

// ---- Set-ups (`0x00BB4C70`..`0x00BB5510`) ----
//
// Every set-up starts with the same prologue as `0x00BB4A90` (event 0x24):
// state `+0x30` = the target handle when it resolves (refreshed when set), the
// proxy unpinned (`0x008E0B70(0)`), cleared (`0x008E3C10`) and sub-layer 0x1F.
// The values below are what each one sets after that. The set-ups that do only
// the prologue (`0x00BB3700`..`0x00BB55E0`) are [`setup_plain`] / [`setup_keep_yaw`].

/// The sub-layer every set-up's prologue selects.
#[allow(dead_code)] // tested pure port; events 0x1B..0x22 are not raised in R-00
pub const SETUP_SUB_LAYER: u32 = 0x1F;

/// The effect scale (`0x005CA330`) a set-up gives an Et0006 target
/// (class `DAT_01B35260`); `None` for any other target class.
#[allow(dead_code)] // tested pure port; events 0x1B..0x22 are not raised in R-00
fn et0006_scale(target_is_et0006: bool, scale: f32) -> Option<f32> {
    target_is_et0006.then_some(scale)
}

/// Original: 0x00BB4C70 (event 0x1B / 0x1C set-up)
///
/// Sets the global `_DAT_01BEA9A0` to 1 and, for an Et0006 target, scale 2.
#[allow(dead_code)] // tested pure port; events 0x1B..0x22 are not raised in R-00
pub fn setup_1b_scale(target_is_et0006: bool) -> Option<f32> {
    et0006_scale(target_is_et0006, 2.0)
}

/// What `0x00BB4D80` (event 0x1D) writes.
#[allow(dead_code)] // tested pure port; events 0x1B..0x22 are not raised in R-00
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setup1d {
    /// Et0006 only: the scale and the two vectors (`0x005CA1F0`, `0x005CA220`).
    pub et0006: Option<(f32, [f32; 3], [f32; 3])>,
    /// Work `+0x3A0..+0x3A8` (the cut plane's up).
    pub work_3a0: [f32; 3],
    /// Work `+0x3B0..+0x3B8` (the cut plane's rotation, radians).
    pub work_3b0: [f32; 3],
    /// Raiden `+0xB74` = 1.
    pub raiden_b74: u32,
    /// The argument of `0x00A9E060`, and the attach `0x00A8C5F0(4, .., 0x700, 0)`
    /// made when the target resolves.
    pub attach_slot: u32,
    pub attach_bone: u32,
}

/// Original: 0x00BB4D80 (event 0x1D set-up)
#[allow(dead_code)] // tested pure port; events 0x1B..0x22 are not raised in R-00
pub fn setup_1d(target_is_et0006: bool) -> Setup1d {
    let up = [0.0, 1.0, 0.0];
    let rot = [-(5.0f32).to_radians(), 0.0, 0.0];
    Setup1d {
        et0006: target_is_et0006.then_some((20.0, up, rot)),
        work_3a0: up,
        work_3b0: rot,
        raiden_b74: 1,
        attach_slot: 4,
        attach_bone: 0x700,
    }
}

/// Original: 0x00BB4F80 (event 0x1E set-up), 0x00BB50E0 (event 0x1F, identical)
///
/// The yaw the target is turned to (vtable `+0x7C(raiden_pos, (0, yaw, 0))`):
/// atan2 of the x and z differences from Raiden to the target position (its
/// `+0x40/+0x48`, or Raiden's position plus the `0x00A925A0` offset when no
/// target resolves).
#[allow(dead_code)] // tested pure port; events 0x1B..0x22 are not raised in R-00
pub fn face_target_yaw(raiden_xz: (f32, f32), target_xz: (f32, f32)) -> f32 {
    (target_xz.0 - raiden_xz.0).atan2(target_xz.1 - raiden_xz.1)
}

/// Original: 0x00BB53D0 (event 0x21 set-up)
///
/// Et0006 scale 7, then `0x00DA8810(0)`, `0x00DB3E80(0, 1, &DAT_01BEA1D0)` and
/// `0x00DC1270(0, 0)` (engine calls, not expressed).
#[allow(dead_code)] // tested pure port; events 0x1B..0x22 are not raised in R-00
pub fn setup_21_scale(target_is_et0006: bool) -> Option<f32> {
    et0006_scale(target_is_et0006, 7.0)
}

/// Original: 0x00BB5510 (event 0x22 set-up)
///
/// State `(+0x60, +0x64)`: -17 and 10 degrees, in radians.
#[allow(dead_code)] // tested pure port; events 0x1B..0x22 are not raised in R-00
pub fn setup_22_angles() -> (f32, f32) {
    (-(17.0f32).to_radians(), (10.0f32).to_radians())
}

/// The release `0x00BB56A0` performs when the target is gone.
#[allow(dead_code)] // tested pure port; event type 1 has no execute in the port
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DatsuRelease {
    /// The layer set back (6).
    pub layer: u32,
    /// The proxy heights set in order, then its radius.
    pub heights: [f32; 2],
    pub radius: f32,
    /// The state requested (`0x00D82510`): 0xB Fall, priority 100.
    pub state: u32,
    pub priority: u32,
}

/// Original: 0x00BB56A0 (event type 1 execute, the Datsu release)
///
/// Every frame calls `0x00A92F90`, `0x00E26E90`, `0x00E22F10(0)`; when the
/// target is not alive (`target_alive`) it restores the proxy (`0x00B7AA80`,
/// `0x008E0B70(1)`, `0x008E0AF0(1)`, teleport to Raiden `+0x40`, `0x008E6D00`),
/// requests Fall and sets work `+0x324` = `+0x328`, `+0x32C` = 1.
#[allow(dead_code)] // tested pure port; event type 1 has no execute in the port
pub fn datsu_release(c: TargetCheck, work_324: &mut u32, work_328: u32, work_32c: &mut u32) -> Option<DatsuRelease> {
    if target_alive(c) {
        return None;
    }
    *work_324 = work_328;
    *work_32c = 1;
    Some(DatsuRelease { layer: 6, heights: [1.5, 1.8], radius: 0.35, state: 0xB, priority: 100 })
}

/// Original: 0x00BB5830 (Et0006 placement follow, the look-ahead)
///
/// The placement sits 1.5 m (`DAT_018A9664`) along the root matrix's view.
/// The matrix decomposition (`0x00A12210`, `0x00DDBAA0`, `0x00DB6410`), the
/// cut-angle rotation and the `Et0006` writes (vtable `+0x6C` position /
/// `+0x88` angles) are not ported.
#[allow(dead_code)] // tested pure port; only the plain values of 0x00BB5830 are ported
pub const EVENT_CAM_AHEAD: f32 = 1.5;

/// Original: 0x00BB5830 (Et0006 placement follow, the distance)
///
/// The work at Raiden `+2000` (class `DAT_01BE9EF4`): its `+0x374`, halved
/// (`DAT_0163B5E4`) for event 0x1D.
#[allow(dead_code)] // tested pure port; only the plain values of 0x00BB5830 are ported
pub fn event_cam_distance(work_374: f32, event_type: i32) -> f32 {
    if event_type == 0x1D {
        work_374 * 0.5
    } else {
        work_374
    }
}

/// The engine calls of the prologue-only event set-ups (`0x00BB3700`..`0x00BB55E0`).
#[allow(dead_code)] // tested pure port; these event types are not raised in R-00
pub trait EventSetupEngine {
    /// The event's owner object (`param+0xC`) is present.
    fn has_owner(&self) -> bool;
    /// Owner `vtable +4` with the type key `DAT_01BE9DB8`, then `0x00DD6D80`
    /// (the cast result is unused).
    fn owner_type_query(&mut self);
    /// `0x00A81330` + `0x00A7C8A0`: the target handle, when it resolves.
    fn resolve_target(&mut self) -> Option<u32>;
    /// `0x00A7C7F0` + `0x00A7C960`: refresh the stored handle.
    fn refresh(&mut self, handle: u32);
    /// `0x008E0B70(v)` (proxy `+0x1C0`).
    fn proxy_1c0(&mut self, v: u32);
    /// `0x008E3C10`.
    fn proxy_clear(&mut self);
    /// `0x008E5C50(layer)`.
    fn sub_layer(&mut self, layer: u32);
    /// The owner's `vtable +0x84` vector, its `y`.
    fn owner_yaw(&mut self) -> f32;
}

/// The set-up state fields these set-ups write.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[allow(dead_code)] // tested pure port; these event types are not raised in R-00
pub struct EventSetupState {
    /// `+0x30` the target handle (0 = none).
    pub target: u32,
    /// `+0x1B4` the yaw kept from the owner.
    pub yaw_1b4: f32,
}

#[allow(dead_code)] // tested pure port
fn setup_target(s: &mut EventSetupState, e: &mut impl EventSetupEngine) {
    if let Some(h) = e.resolve_target() {
        s.target = h;
    }
    if s.target != 0 {
        e.refresh(s.target);
    }
}

/// Original: 0x00BB3700 (event 0x23 set-up)
/// Original: 0x00BB3A90 (event 0xA set-up)
/// Original: 0x00BB43B0 (event 0x12 set-up)
/// Original: 0x00BB5240 (event 0x20 set-up)
/// Original: 0x00BB55E0 (default event set-up)
///
/// The five have identical bodies: the owner type query when an owner is
/// present, the target resolved into `+0x30`, then `0x008E0B70(0)`, the proxy
/// clear and sub-layer 0x1F.
#[allow(dead_code)] // tested pure port; these event types are not raised in R-00
pub fn setup_plain(s: &mut EventSetupState, e: &mut impl EventSetupEngine) {
    if e.has_owner() {
        e.owner_type_query();
    }
    setup_target(s, e);
    e.proxy_1c0(0);
    e.proxy_clear();
    e.sub_layer(SETUP_SUB_LAYER);
}

/// Original: 0x00BB4560 (event 0x14 set-up)
/// Original: 0x00BB4630 (event 0x15 set-up)
/// Original: 0x00BB49C0 (event 0x19 set-up)
/// Original: 0x00BB4BA0 (event 0x1A set-up)
///
/// The owner is cast without the type query; after the target the proxy is
/// cleared, sub-layer 0x1F, `0x008E0B70(0)`, then `+0x1B4` = the owner's
/// `vtable +0x84` vector `y`.
#[allow(dead_code)] // tested pure port; these event types are not raised in R-00
pub fn setup_keep_yaw(s: &mut EventSetupState, e: &mut impl EventSetupEngine) {
    setup_target(s, e);
    e.proxy_clear();
    e.sub_layer(SETUP_SUB_LAYER);
    e.proxy_1c0(0);
    s.yaw_1b4 = e.owner_yaw();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        owner: bool,
        target: Option<u32>,
        log: Vec<String>,
    }

    impl EventSetupEngine for Mock {
        fn has_owner(&self) -> bool {
            self.owner
        }
        fn owner_type_query(&mut self) {
            self.log.push("query".into());
        }
        fn resolve_target(&mut self) -> Option<u32> {
            self.target
        }
        fn refresh(&mut self, h: u32) {
            self.log.push(format!("refresh {h}"));
        }
        fn proxy_1c0(&mut self, v: u32) {
            self.log.push(format!("1c0 {v}"));
        }
        fn proxy_clear(&mut self) {
            self.log.push("clear".into());
        }
        fn sub_layer(&mut self, l: u32) {
            self.log.push(format!("layer {l:#x}"));
        }
        fn owner_yaw(&mut self) -> f32 {
            1.25
        }
    }

    #[test]
    fn plain_and_keep_yaw_setups() {
        let mut m = Mock { owner: true, target: Some(7), ..Default::default() };
        let mut s = EventSetupState::default();
        setup_plain(&mut s, &mut m);
        assert_eq!(s.target, 7);
        assert_eq!(m.log, ["query", "refresh 7", "1c0 0", "clear", "layer 0x1f"]);
        // No owner, no new target: the old handle is kept and refreshed.
        let mut m = Mock::default();
        setup_plain(&mut s, &mut m);
        assert_eq!(m.log, ["refresh 7", "1c0 0", "clear", "layer 0x1f"]);
        let mut m = Mock::default();
        let mut s = EventSetupState::default();
        setup_keep_yaw(&mut s, &mut m);
        assert_eq!(m.log, ["clear", "layer 0x1f", "1c0 0"]);
        assert_eq!(s, EventSetupState { target: 0, yaw_1b4: 1.25 });
    }

    #[test]
    fn setup_values() {
        assert_eq!(SETUP_SUB_LAYER, 0x1F);
        assert_eq!(setup_1b_scale(true), Some(2.0));
        assert_eq!(setup_1b_scale(false), None);
        assert_eq!(setup_21_scale(true), Some(7.0));
        let s = setup_1d(true);
        // DAT_0163DEEC = -0.08726646
        assert!((s.work_3b0[0] + 0.087_266_46).abs() < 1e-7);
        assert_eq!(s.work_3a0, [0.0, 1.0, 0.0]);
        assert_eq!(s.et0006.map(|e| e.0), Some(20.0));
        assert_eq!((s.raiden_b74, s.attach_slot, s.attach_bone), (1, 4, 0x700));
        assert_eq!(setup_1d(false).et0006, None);
        let (a60, a64) = setup_22_angles();
        // _DAT_016A2590 = -0.29670596, _DAT_0163D0EC = 0.17453292
        assert!((a60 + 0.296_705_96).abs() < 1e-7 && (a64 - 0.174_532_92).abs() < 1e-7);
        assert!((face_target_yaw((0.0, 0.0), (1.0, 0.0)) - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(face_target_yaw((2.0, 2.0), (2.0, 5.0)), 0.0);
    }

    #[test]
    fn release_and_camera() {
        let alive = TargetCheck { target_valid: true, has_target: true, target_gone_flag: 0 };
        let (mut w324, mut w32c) = (0, 0);
        assert!(datsu_release(alive, &mut w324, 9, &mut w32c).is_none());
        assert_eq!((w324, w32c), (0, 0));
        let r = datsu_release(TargetCheck { target_gone_flag: 1, ..alive }, &mut w324, 9, &mut w32c).unwrap();
        assert_eq!((w324, w32c), (9, 1));
        assert_eq!(r, DatsuRelease { layer: 6, heights: [1.5, 1.8], radius: 0.35, state: 0xB, priority: 100 });
        assert_eq!(EVENT_CAM_AHEAD, 1.5);
        assert_eq!(event_cam_distance(8.0, 0x1D), 4.0);
        assert_eq!(event_cam_distance(8.0, 0x1E), 8.0);
    }

    #[test]
    fn alive() {
        let c = TargetCheck { target_valid: true, has_target: true, target_gone_flag: 0 };
        assert!(target_alive(c));
        assert!(!target_alive(TargetCheck { target_gone_flag: 1, ..c }));
        assert!(!target_alive(TargetCheck { has_target: false, ..c }));
    }

    #[test]
    fn end_test() {
        let p = ContinueParams::default();
        assert!(should_end(p));
        assert!(!should_end(ContinueParams { c304: 1, ..p }));
        assert!(!should_end(ContinueParams { has_target: true, ..p }));
        assert!(should_end(ContinueParams { has_target: true, target_gone_flag: 1, ..p }));
        assert!(calls_default_tail(0) && !calls_default_tail(2));
    }
}
