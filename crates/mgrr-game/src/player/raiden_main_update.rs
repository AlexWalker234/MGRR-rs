//! Raiden main-update pieces (`0x00C05D50` QTE area scan, `0x00C063C0` face-mesh hide,
//! `0x00C064C0` per-frame update), functions.md raiden pass.
//!
//! The per-frame update is mostly engine calls; only its self-contained data rules (the
//! cut-arm toggle, timers, contact classification, decaying velocities, knockback windows)
//! are ported here. functions.md lists what is still missing.

/// Global bit (`DAT_01BEA090`) that blocks the QTE scan and selects the cut-arm state.
pub const GLOBAL_ARM_CUT: u32 = 0x10;
/// Action that never scans QTE areas.
pub const ACTION_NO_QTE: u32 = 0x77;
/// Action in which a kind-2 area is not prompted.
pub const ACTION_NO_KIND2_PROMPT: u32 = 0x76;
/// Most areas `0x00C66140` returns.
pub const MAX_AREAS: usize = 32;

/// Inputs of [`qte_scan`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QteScanInput {
    /// `+0x618` current action.
    pub action: u32,
    /// `vtable +0x32C` blocks the scan.
    pub vt_32c: bool,
    /// `DAT_01BEA090`.
    pub global_flags: u32,
    /// `+0x4E4`.
    pub w_4e4: u32,
    /// `vtable +0x1FC` blocks the scan.
    pub vt_1fc: bool,
    /// `+0x870` life.
    pub life: i32,
    /// `+0xF4C` from the previous frame.
    pub prev_in_area: bool,
    /// Areas from `0x00C66140(pos, yaw, 1.0, 2.0)` in scan order: (accepts the player and
    /// starts, in reach).
    pub areas: Vec<(bool, bool)>,
    /// `+0x58` (kind) of the first area after the `0x00C594F0` sort.
    pub sorted_first_kind: Option<u32>,
}

/// Outputs of [`qte_scan`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QteScan {
    /// `+0xF4C` in an area.
    pub in_area: bool,
    /// `+0xF50` (set every frame).
    pub scanned: bool,
    /// `+0xF54` entered an area this frame.
    pub entered: bool,
    /// Index of the area that started (`DAT_018B56B4` = 1, `0x005F5330`).
    pub started: Option<usize>,
    /// The first sorted area is prompted (`0x00BC8C50`).
    pub prompt: bool,
}

/// Original: 0x00C05D50
///
/// The QTE area scan. The gate (action `0x77`, `vtable +0x32C`, global bit 4, `+0x4E4`,
/// `vtable +0x1FC`, life < 1) clears the area flags. Otherwise the first area that accepts
/// starts and ends the scan; reaching any area sets `+0xF4C` and, on the frame it was not
/// set before, `+0xF54`. The first sorted area is prompted unless it is kind 2 during
/// action `0x76`. The `0x00C15320` / `0x00C59380` brackets stay in the engine.
#[allow(dead_code)] // tested pure port; the QTE areas are not loaded yet
pub fn qte_scan(i: &QteScanInput) -> QteScan {
    let mut out = QteScan { scanned: true, ..Default::default() };
    if i.action == ACTION_NO_QTE
        || i.vt_32c
        || i.global_flags & GLOBAL_ARM_CUT != 0
        || i.w_4e4 != 0
        || i.vt_1fc
        || i.life < 1
    {
        return out;
    }
    let areas = &i.areas[..i.areas.len().min(MAX_AREAS)];
    let mut reach = false;
    for (n, &(accepts, in_reach)) in areas.iter().enumerate() {
        if accepts {
            out.started = Some(n);
            reach = true;
            break;
        }
        reach |= in_reach;
    }
    if reach {
        out.entered = !i.prev_in_area;
        out.in_area = true;
    }
    if !areas.is_empty() {
        out.prompt = !(i.sorted_first_kind == Some(2) && i.action == ACTION_NO_KIND2_PROMPT);
    }
    out
}

/// Original: 0x00C063C0 (name test)
///
/// A mesh is hidden when its name contains `"face"` (`DAT_0163EF94`) or `"eye_blow"`.
pub fn face_mesh_hidden(name: &str) -> bool {
    name.contains("face") || name.contains("eye_blow")
}

/// Original: 0x00C063C0
///
/// Clears bit 0 (visible) of `+0x38` on every mesh whose name matches
/// [`face_mesh_hidden`], over the `+0x320` table (count at `+0x324`, stride `0x70`, name at
/// `[+0x60] + 0x40`; unnamed meshes are skipped). Before it the exe calls `0x00A93130` and
/// the attachment's `vtable +0x104`, and after it the QTE scan ([`qte_scan`]).
#[allow(dead_code)] // tested pure port; the costume hide lives in mgrr-stage
pub fn hide_face_meshes(meshes: &mut [(Option<&str>, u32)]) {
    for (name, flags) in meshes.iter_mut() {
        if name.is_some_and(face_mesh_hidden) {
            *flags &= !1;
        }
    }
}

/// What [`cut_arm_toggle`] asks the engine to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmToggle {
    /// Set bit 0 on the `cut-L-arm` meshes, `0x00EAA6E0(1.0, 0)`, `0x00B7B440`; `+0xCF0` = 0.
    Hide,
    /// Clear bit 0, `0x00B7B440`, `vtable +0x3E0(0x1BD, +0xC40)`; `+0xCF0` = 1.
    Show,
}

/// Original: 0x00C064C0 (cut-arm toggle)
///
/// Runs only while global bit 31 is set: the arm swap follows global bit 4 against
/// `+0xCF0`. Returns the toggle and the new `+0xCF0`.
#[allow(dead_code)] // tested pure port; 0x00C064C0 is partial
pub fn cut_arm_toggle(global: u32, cf0: u32) -> (Option<ArmToggle>, u32) {
    if global & 0x8000_0000 == 0 {
        return (None, cf0);
    }
    let cut = global & GLOBAL_ARM_CUT != 0;
    if !cut && cf0 != 0 {
        (Some(ArmToggle::Hide), 0)
    } else if cut && cf0 == 0 {
        (Some(ArmToggle::Show), 1)
    } else {
        (None, cf0)
    }
}

/// Timers of the start of `0x00C064C0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EarlyTimers {
    /// `+0x41A8`.
    pub t_41a8: f32,
    /// `+0x405C`.
    pub t_405c: f32,
    /// `+0x4194`.
    pub t_4194: f32,
    /// `+0x4198`.
    pub t_4198: f32,
}

/// Original: 0x00C064C0 (early timers)
///
/// Skipped by the caller while `DAT_01BEA070` bit 30 is set. `fdt` is `0x00A93060`,
/// `prev_dt` is `+0x910`. Returns true when `+0x41A8` ran out (fires `0x00D89E60`).
/// The `+0x40B8` clear (`0x008E2740`) and the clears of `+0x2694`, `+0x269C`, `+0x26A0`,
/// `+0x3B64` stay with the caller.
#[allow(dead_code)] // tested pure port; 0x00C064C0 is partial
pub fn early_timers(t: &mut EarlyTimers, fdt: f32, prev_dt: f32) -> bool {
    let mut fired = false;
    if t.t_41a8 > 0.0 {
        t.t_41a8 -= fdt;
        if t.t_41a8 <= 0.0 {
            t.t_41a8 = 0.0;
            fired = true;
        }
    }
    t.t_405c -= prev_dt;
    if t.t_405c < 0.0 {
        t.t_405c = 0.0;
    }
    for v in [&mut t.t_4194, &mut t.t_4198] {
        *v -= fdt;
        if *v <= 0.0 {
            *v = 0.0;
        }
    }
    fired
}

/// Squared yaw delta past which a wall contact sets `+0x2694` (`5.5516524`).
pub const WALL_TURN2: f32 = 5.551_652_4;
/// Squared yaw delta under which a climbable wall sets `+0x26A0` (`0.6168503`).
pub const WALL_FACE2: f32 = 0.616_850_3;
/// Material bits that set `+0x3B64`.
pub const MAT_PUSH_OUT: u32 = 0x3000_0000;

/// One contact of the proxy at `+0x764` (stride `0x30`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Contact {
    /// `+4`.
    pub y: f32,
    /// `+0x10` / `+0x14` / `+0x18`.
    pub normal: [f32; 3],
    /// Material flags of the object at `+0x28`.
    pub material: u32,
    /// The owner is null or its `+8` lacks bit 16.
    pub owner_ok: bool,
    /// The hit object (`0x008F7780`) has byte `+0x4C0` bit 5.
    pub climbable: bool,
}

/// Contact results of `0x00C064C0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ContactFlags {
    /// `+0x3B64`.
    pub push_out: bool,
    /// `+0x2694`.
    pub turn: bool,
    /// `+0x2698` wall yaw.
    pub wall_yaw: Option<f32>,
    /// `+0x269C`.
    pub climbable: bool,
    /// `+0x26A0`.
    pub facing: bool,
}

/// Original: 0x00C064C0 (contacts)
///
/// A contact at or below `pos_y + 0.5`, or with `ny²` ≥ 0.25, is floor; else it is wall,
/// with yaw `atan2(nx, nz)`. `delta` is the wrapped yaw difference the exe squares; its
/// operand is not shown in the decompile, so the caller passes it.
#[allow(dead_code)] // tested pure port; 0x00C064C0 is partial
pub fn classify_contact(f: &mut ContactFlags, c: &Contact, pos_y: f32, delta: f32) {
    if c.material & MAT_PUSH_OUT != 0 {
        f.push_out = true;
    }
    let [nx, ny, nz] = c.normal;
    if c.y <= pos_y + 0.5 || ny * ny >= 0.25 {
        return;
    }
    let yaw = nx.atan2(nz);
    if !c.owner_ok || c.material & 0x10 != 0 {
        return;
    }
    f.wall_yaw = Some(yaw);
    let d2 = delta * delta;
    if d2 > WALL_TURN2 {
        f.turn = true;
    }
    if c.climbable {
        f.climbable = true;
        if d2 < WALL_FACE2 {
            f.facing = true;
        }
    }
}

/// Timers near the end of `0x00C064C0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LateTimers {
    /// `+0x2C5C`.
    pub t_2c5c: f32,
    /// `+0xBB4`.
    pub t_bb4: f32,
    /// `+0xBB8`.
    pub t_bb8: f32,
}

/// Original: 0x00C064C0 (late timers)
///
/// Each runs down by `dt` while ≥ 0 (NaN stays). Returns (`+0xBB4` > 0: set
/// `DAT_01DC1300` and `DAT_01DC12FC`, `+0xBB8` > 0: `0x00CBC8F0(+0xBBC, 1)`). The caller
/// also zeroes `+0x2C40` and `+0x27E8`.
#[allow(dead_code)] // tested pure port; 0x00C064C0 is partial
pub fn late_timers(t: &mut LateTimers, dt: f32) -> (bool, bool) {
    for v in [&mut t.t_2c5c, &mut t.t_bb4, &mut t.t_bb8] {
        if *v >= 0.0 {
            *v -= dt;
        }
    }
    (t.t_bb4 > 0.0, t.t_bb8 > 0.0)
}

/// Original: 0x00C064C0 (extra velocity)
///
/// `pos += vel * dt`, then `vel *= decay` (`decay` is `0x00FDC1F0`'s result, an input).
#[allow(dead_code)] // tested pure port; 0x00C064C0 is partial
pub fn apply_decaying(pos: &mut [f32; 3], vel: &mut [f32; 3], dt: f32, decay: f32) {
    for k in 0..3 {
        pos[k] += vel[k] * dt;
        vel[k] *= decay;
    }
}

/// Original: 0x00C064C0 (knockback window)
///
/// The `+0x10C0` timer after its decrement moves the player by `+0x10B0..` in
/// `[11, 13)`, `[7, 9)` and `(0, 5)`.
pub fn knockback_moves(t: f32) -> bool {
    (11.0..13.0).contains(&t) || (7.0..9.0).contains(&t) || (t > 0.0 && t < 5.0)
}

/// Original: 0x00C064C0 (knockback)
///
/// `+0x10C0` runs down while ≥ 0; inside [`knockback_moves`] it applies `+0x10B0..+0x10BC`
/// like [`apply_decaying`].
pub fn knockback(timer: &mut f32, pos: &mut [f32; 3], vel: &mut [f32; 3], dt: f32, decay: f32) {
    if *timer >= 0.0 {
        *timer -= dt;
    }
    if knockback_moves(*timer) {
        for k in 0..3 {
            pos[k] += vel[k] * dt;
        }
    }
    // The decay runs every frame, also outside the windows.
    for v in vel.iter_mut() {
        *v *= decay;
    }
}

/// Decay bases of `0x00C064C0`'s `0x00FDC1F0` (`_CIpow(base, dt)`, `dt` = `+0x910`): the
/// extra velocity `+0x1020` (`DAT_0163DEB0`, the double of 0.7f) and the knockback
/// `+0x10B0` (`DAT_01640848`, 0.96f).
pub const EXTRA_VEL_DECAY_BASE: f64 = 0.7f32 as f64;
pub const KNOCKBACK_DECAY_BASE: f64 = 0.96f32 as f64;

/// Original: 0x00C064C0 (decay factor) -- `base ^ dt` (`0x00FDC1F0`).
pub fn decay_factor(base: f64, dt: f32) -> f32 {
    base.powf(dt as f64) as f32
}

/// Original: 0x00C064C0 (debug hit stops) -- motion flags 0xE / 0xF / 0x10 (`0x00A8C760`)
/// each call `0x00B7AB80(2.0, rate)` with 0.01 / 0.05 / 0.1, in that order. Returns the
/// calls made.
pub fn debug_hit_stops(flag: impl Fn(u32) -> bool) -> Vec<(f32, f32)> {
    [(0xE, 0.01), (0xF, 0.05), (0x10, 0.1)].into_iter().filter(|(f, _)| flag(*f)).map(|(_, r)| (2.0, r)).collect()
}

/// The proxy sweeps of [`push_out`] (`0x008EAF70(delta, pos, 1, 0, 0.01)` on the
/// character proxy `+0x764`): `Some(end)` when the sweep moved without a hit.
pub trait ProxySweep {
    /// `0x008EAF70`: sweep from `pos` by `delta`; non-zero result = clear, with the end.
    fn sweep(&mut self, delta: [f32; 4], pos: [f32; 4], radius: f32) -> Option<[f32; 4]>;
    /// `0x008E4580(pos, 1)`: put the proxy at `pos`.
    fn place(&mut self, pos: [f32; 4]);
    /// Proxy `+0x124` = 0.
    fn clear_124(&mut self);
}

/// Sweep tolerance (`DAT_0163CCE0`) and the drop probe (`DAT_0163D300`).
pub const PUSH_OUT_TOL: f32 = 0.01;
pub const PUSH_OUT_DROP: f32 = -0.2;

/// Original: 0x00C064C0 (push-out sweep) -- with `+0x3B64` and `+0x3B68` set: the move
/// from the last position `+0x900` to `pos` is swept; when blocked (result 0), the proxy
/// is placed at `pos` and a 0.2 m drop is swept from there, whose end's y becomes the
/// position's y (and proxy `+0x124` = 0). `+0x3B68` is cleared afterwards either way.
pub fn push_out(pos: &mut [f32; 4], last: [f32; 4], f3b64: u32, f3b68: &mut u32, p: &mut impl ProxySweep) {
    if f3b64 != 0 && *f3b68 != 0 {
        let delta = std::array::from_fn(|k| pos[k] - last[k]);
        if p.sweep(delta, *pos, PUSH_OUT_TOL).is_none() {
            p.place(*pos);
            if let Some(end) = p.sweep([0.0, PUSH_OUT_DROP, 0.0, 0.0], *pos, PUSH_OUT_TOL) {
                pos[1] = end[1];
                p.clear_124();
            }
        }
    }
    *f3b68 = 0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b13_decay_debug_push_out() {
        assert!((decay_factor(EXTRA_VEL_DECAY_BASE, 1.0) - 0.7).abs() < 1e-6);
        assert!((decay_factor(KNOCKBACK_DECAY_BASE, 1.0) - 0.96).abs() < 1e-6);
        assert_eq!(debug_hit_stops(|f| f != 0xF), vec![(2.0, 0.01), (2.0, 0.1)]);
        let (mut t, mut p, mut v) = (20.0, [0.0; 3], [1.0; 3]);
        knockback(&mut t, &mut p, &mut v, 1.0, 0.5);
        assert_eq!((p, v), ([0.0; 3], [0.5; 3]));
        struct S(Vec<&'static str>);
        impl ProxySweep for S {
            fn sweep(&mut self, d: [f32; 4], _: [f32; 4], _: f32) -> Option<[f32; 4]> {
                self.0.push("sweep");
                (d[1] < 0.0).then_some([0.0, 0.8, 0.0, 0.0])
            }
            fn place(&mut self, _: [f32; 4]) {
                self.0.push("place");
            }
            fn clear_124(&mut self) {
                self.0.push("clear");
            }
        }
        let (mut s, mut pos, mut f68) = (S(vec![]), [1.0, 1.0, 0.0, 1.0], 1);
        push_out(&mut pos, [0.0; 4], 1, &mut f68, &mut s);
        assert_eq!((pos[1], f68, s.0), (0.8, 0, vec!["sweep", "place", "sweep", "clear"]));
    }

    fn scan_input() -> QteScanInput {
        QteScanInput { action: 1, life: 10, ..Default::default() }
    }

    #[test]
    fn qte_scan_gate() {
        let gated = QteScan { scanned: true, ..Default::default() };
        for i in [
            QteScanInput { action: ACTION_NO_QTE, ..scan_input() },
            QteScanInput { vt_32c: true, ..scan_input() },
            QteScanInput { global_flags: 0x10, ..scan_input() },
            QteScanInput { w_4e4: 1, ..scan_input() },
            QteScanInput { vt_1fc: true, ..scan_input() },
            QteScanInput { life: 0, ..scan_input() },
        ] {
            let i = QteScanInput { areas: vec![(true, true)], ..i };
            assert_eq!(qte_scan(&i), gated);
        }
        // Empty list: no area, no prompt.
        assert_eq!(qte_scan(&QteScanInput { prev_in_area: true, ..scan_input() }), gated);
    }

    #[test]
    fn qte_scan_reach_start_prompt() {
        let i = QteScanInput { areas: vec![(false, false), (false, true), (true, false), (true, true)], ..scan_input() };
        let s = qte_scan(&i);
        assert_eq!(s, QteScan { in_area: true, scanned: true, entered: true, started: Some(2), prompt: true });
        let s = qte_scan(&QteScanInput { prev_in_area: true, areas: vec![(false, true)], ..scan_input() });
        assert!(s.in_area && !s.entered && s.started.is_none());
        let s = qte_scan(&QteScanInput { areas: vec![(false, false)], ..scan_input() });
        assert!(!s.in_area && s.prompt);
        let k2 = QteScanInput {
            action: ACTION_NO_KIND2_PROMPT,
            sorted_first_kind: Some(2),
            areas: vec![(false, false)],
            ..scan_input()
        };
        assert!(!qte_scan(&k2).prompt);
        assert!(qte_scan(&QteScanInput { sorted_first_kind: Some(1), ..k2 }).prompt);
        // Only the first 32 areas are scanned.
        let mut areas = vec![(false, false); 32];
        areas.push((true, true));
        assert!(!qte_scan(&QteScanInput { areas, ..scan_input() }).in_area);
    }

    #[test]
    fn face_meshes() {
        assert!(face_mesh_hidden("pl0100_face01"));
        assert!(face_mesh_hidden("eye_blow_L"));
        assert!(!face_mesh_hidden("body"));
        let mut m = [(Some("face"), 3), (Some("eye_blow"), 1), (Some("arm"), 1), (None, 1)];
        hide_face_meshes(&mut m);
        assert_eq!(m.map(|x| x.1), [2, 0, 1, 1]);
    }

    #[test]
    fn arm_toggle() {
        assert_eq!(cut_arm_toggle(0x10, 0), (None, 0));
        assert_eq!(cut_arm_toggle(0x8000_0000, 1), (Some(ArmToggle::Hide), 0));
        assert_eq!(cut_arm_toggle(0x8000_0010, 0), (Some(ArmToggle::Show), 1));
        assert_eq!(cut_arm_toggle(0x8000_0010, 1), (None, 1));
        assert_eq!(cut_arm_toggle(0x8000_0000, 0), (None, 0));
    }

    #[test]
    fn early_timer_rules() {
        let mut t = EarlyTimers { t_41a8: 0.01, t_405c: 0.5, t_4194: 1.0, t_4198: 0.0 };
        assert!(early_timers(&mut t, 0.02, 0.1));
        assert_eq!(t, EarlyTimers { t_41a8: 0.0, t_405c: 0.4, t_4194: 0.98, t_4198: 0.0 });
        assert!(!early_timers(&mut t, 0.02, 1.0));
        assert_eq!(t.t_405c, 0.0);
    }

    #[test]
    fn contact_rules() {
        let wall = Contact { y: 2.0, normal: [1.0, 0.0, 0.0], owner_ok: true, climbable: true, ..Default::default() };
        let mut f = ContactFlags::default();
        classify_contact(&mut f, &wall, 0.0, 0.5);
        assert_eq!(f.wall_yaw, Some(std::f32::consts::FRAC_PI_2));
        assert!(f.climbable && f.facing && !f.turn && !f.push_out);
        let mut f = ContactFlags::default();
        classify_contact(&mut f, &wall, 0.0, 2.4);
        assert!(f.turn && f.climbable && !f.facing);
        // Floor: low contact or steep normal y (0.5² = 0.25).
        let mut f = ContactFlags::default();
        classify_contact(&mut f, &Contact { y: 0.5, material: 0x1000_0000, ..wall }, 0.0, 3.0);
        assert_eq!(f, ContactFlags { push_out: true, ..Default::default() });
        let mut f = ContactFlags::default();
        classify_contact(&mut f, &Contact { normal: [0.8, 0.5, 0.0], ..wall }, 0.0, 3.0);
        assert_eq!(f, ContactFlags::default());
        // Material bit 4 or a flagged owner: no wall data.
        let mut f = ContactFlags::default();
        classify_contact(&mut f, &Contact { material: 0x10, ..wall }, 0.0, 3.0);
        assert_eq!(f, ContactFlags::default());
        assert!(WALL_TURN2.sqrt() > 2.356 && WALL_TURN2.sqrt() < 2.357); // ≈ 135°
        assert!(WALL_FACE2.sqrt() > 0.785 && WALL_FACE2.sqrt() < 0.786); // ≈ 45°
    }

    #[test]
    fn late_timer_rules() {
        let mut t = LateTimers { t_2c5c: -1.0, t_bb4: 0.5, t_bb8: 0.01 };
        assert_eq!(late_timers(&mut t, 0.1), (true, false));
        assert_eq!(t.t_2c5c, -1.0);
        assert!((t.t_bb8 + 0.09).abs() < 1e-6);
    }

    #[test]
    fn velocity_and_knockback() {
        let (mut p, mut v) = ([0.0; 3], [10.0, 0.0, -20.0]);
        apply_decaying(&mut p, &mut v, 0.5, 0.5);
        assert_eq!((p, v), ([5.0, 0.0, -10.0], [5.0, 0.0, -10.0]));
        for (t, m) in [(12.0, true), (13.0, false), (10.0, false), (8.0, true), (6.0, false), (4.0, true), (0.0, false)] {
            assert_eq!(knockback_moves(t), m, "{t}");
        }
        let (mut t, mut p, mut v) = (12.5, [0.0; 3], [1.0; 3]);
        knockback(&mut t, &mut p, &mut v, 1.0, 1.0);
        assert_eq!((t, p), (11.5, [1.0; 3]));
        knockback(&mut t, &mut p, &mut v, 1.0, 1.0);
        assert_eq!((t, p), (10.5, [1.0; 3]));
    }
}
