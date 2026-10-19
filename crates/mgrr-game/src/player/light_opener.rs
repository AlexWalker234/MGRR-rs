//! Raiden's light-attack opener choice (`0x00BF4E00`): picks the attack
//! target into `+0x2640`, casts the "Xcombo Low Check" ray at it and chooses
//! the opening action (`0x61`, `0x62`, `0x66`, `0x6F`, `0x70`) from the
//! target's angle and distance. Engine calls go through [`OpenerEngine`].

use std::f32::consts::{FRAC_PI_2, PI};

/// Stick magnitude² (`+0xD28`) at or below which the near search is used.
pub const STICK_DEADZONE_SQ: f32 = 90_000.0;
/// Near search radius (`0x00C4DF80`) and the wide cone search radius.
pub const NEAR_RADIUS: f32 = 10.0;
/// Narrow cone half-angle (46°) and its radius.
pub const CONE_NARROW: f32 = 0.802_851_44;
pub const CONE_NARROW_RADIUS: f32 = 5.0;
/// `+0x12AC` stored with the cone pick.
pub const CONE_PICK_TIME: f32 = 30.0;
/// Ray origin lift above `+0x44` and the ray radius.
pub const RAY_LIFT: f32 = 0.3;
pub const RAY_RADIUS: f32 = 0.1;
/// Collision filter low half (`(0x009F8B40() << 16) | 6`).
pub const RAY_FILTER_LOW: u32 = 6;
/// `vtable+0x308` turn arguments.
pub const TURN_RATE: f32 = 1.0;
pub const TURN_MIN: f32 = 0.000_174_532_92;
/// Lock-on part sweeps (`0x00C4D5F0`): wide half-angle/radius, narrow.
pub const PARTS_RADIUS: f32 = 2.5;
pub const PARTS_NARROW_CONE: f32 = 0.261_799_4;
pub const PARTS_NARROW_RADIUS: f32 = 4.0;
/// More than this many lock-on parts in the wide sweep starts action `0x70`.
pub const PARTS_MAX: u32 = 3;
/// ang² bound for the front lunge (~45°) and the behind bound (~135°).
pub const FRONT_ANG_SQ: f32 = 0.616_850_3;
pub const BEHIND_ANG_SQ: f32 = 5.551_652_4;
/// Front lunge distance² window, exclusive (2.5², 3.5²).
pub const LUNGE_MIN_SQ: f32 = 6.25;
pub const LUNGE_MAX_SQ: f32 = 12.25;
/// Side band edges (45°, 135°).
pub const SIDE_LO: f32 = 0.785_398_2;
pub const SIDE_HI: f32 = 2.356_194_5;

/// The actions `0x00BF4E00` starts through `0x00A8CAF0`.
pub const ACT_TURN: u32 = 0x61;
pub const ACT_DASH: u32 = 0x62;
pub const ACT_LOW: u32 = 0x66;
pub const ACT_LUNGE: u32 = 0x6F;
pub const ACT_CROWD: u32 = 0x70;

/// The callees of `0x00BF4E00`. Target handles are opaque ids.
pub trait OpenerEngine {
    /// `0x00C4DF80(list +0x4F0, radius)`: nearest enemy entry.
    fn near_search(&mut self, radius: f32) -> u32;
    /// `0x00A81330` on the entry, then `0x00B7B380(handle, &pos, 1)`.
    fn lock_entry(&mut self, entry: u32);
    /// `0x00C58490(list +0x4F0, angle, cone, radius)`: cone search.
    fn cone_search(&mut self, angle: f32, cone: f32, radius: f32) -> u32;
    /// `vtable+0x1D8()`: widens the second cone to pi.
    fn vt_1d8(&mut self) -> bool;
    /// `0x00B86010(1)`.
    fn b86010(&mut self, a: u32);
    /// `0x00A81330(+0x1370)` then `0x00A7C8A0`: the held target object
    /// (0 if none).
    fn held_target(&mut self) -> u32;
    /// The target's `vtable+0x228()`.
    fn target_vt_228(&mut self, tgt: u32) -> bool;
    /// `0x00C15010(+0x1370, &t)` then `0x00A8E880(&t)`: the aim point.
    fn aim_point(&mut self) -> [f32; 4];
    /// `0x00DDBA30(a)`: wrap an angle into (-pi, pi].
    fn wrap(&mut self, a: f32) -> f32;
    /// `0x0090EEA0(.., &o, 0.1, dir, filter, "Xcombo Low Check")` with an
    /// 8-point all-hits collector, then `0x0112BCF0` sort: `None` on miss,
    /// else the owner (`0x008F7780`) of the first hit when its kind byte
    /// `+0x18` is 1 or 2 (`0x00445CA0` / `0x00445CC0`), `Some(None)` for
    /// other kinds.
    fn low_check(&mut self, origin: [f32; 4], dir: [f32; 4]) -> Option<Option<u32>>;
    /// `vtable+0x308(rate, min, max, turn)`.
    fn vt_308(&mut self, rate: f32, min: f32, max: f32, turn: f32);
    /// `0x00C4D5F0(arr, list, yaw, cone, radius)` then `0x00C4D900(arr)`:
    /// lock-on parts in the sweep.
    fn parts(&mut self, yaw: f32, cone: f32, radius: f32) -> u32;
    /// `0x00DDE2D0(lo, hi)`: random int in `[lo, hi]`.
    fn rand(&mut self, lo: i32, hi: i32) -> i32;
    /// `0x00A8CAF0(id, 0, 0, 0)`: change action.
    fn change_action(&mut self, id: u32);
}

/// The fields `0x00BF4E00` reads and writes (byte offsets on Raiden).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenerState {
    /// `+0x40` position.
    pub pos: [f32; 4],
    /// `+0x94` yaw.
    pub yaw: f32,
    /// `+0xD28` stick magnitude², `+0xD30` stick angle.
    pub stick_mag_sq: f32,
    pub stick_angle: f32,
    /// `+0xBF8` turn side (0 behind, 1 left, 2 right).
    pub turn_side: u32,
    /// `+0x11C0` / `+0x1230` reach radii, picked by `+0x266C`.
    pub reach: f32,
    pub reach_alt: f32,
    pub use_alt_reach: bool,
    /// `+0x12A8` cone pick and `+0x12AC` its timer.
    pub cone_pick: u32,
    pub cone_pick_time: f32,
    /// `+0x1380` target radius.
    pub target_radius: f32,
    /// `+0x2640` attack target.
    pub attack_target: u32,
}

fn sq(x: f32) -> f32 {
    x * x
}

/// Choose the light-attack opener. Always returns 1 in the exe.
///
/// Original: 0x00BF4E00 (Raiden light-attack opener choice)
pub fn update<E: OpenerEngine>(s: &mut OpenerState, e: &mut E) -> u32 {
    let mut o = s.pos;
    o[1] += RAY_LIFT;
    s.attack_target = 0;

    if s.stick_mag_sq <= STICK_DEADZONE_SQ {
        s.attack_target = e.near_search(NEAR_RADIUS);
        if s.attack_target != 0 {
            e.lock_entry(s.attack_target);
        }
    } else {
        let first = e.cone_search(s.stick_angle, CONE_NARROW, CONE_NARROW_RADIUS);
        let pick = if first != 0 {
            let cone = if e.vt_1d8() { PI } else { CONE_NARROW };
            e.cone_search(s.stick_angle, cone, NEAR_RADIUS)
        } else {
            0
        };
        s.cone_pick = pick;
        s.cone_pick_time = CONE_PICK_TIME;
        s.attack_target = pick;
    }

    if s.attack_target == 0 {
        return 1;
    }
    e.b86010(1);
    let tgt = e.held_target();
    if tgt == 0 || !e.target_vt_228(tgt) {
        return 1;
    }
    let t = e.aim_point();

    let ang = e.wrap((t[0] - s.pos[0]).atan2(t[2] - s.pos[2]) - s.yaw);
    let d2 = sq(s.pos[2] - t[2]) + sq(s.pos[0] - t[0]);

    let dir = [t[0] - o[0], 0.0, t[2] - o[2], t[3] - o[3]];
    let blocked = match e.low_check(o, dir) {
        None => false,
        Some(Some(owner)) if owner == tgt => false,
        Some(_) => true,
    };
    if blocked
        && d2 >= sq(s.target_radius + 2.0)
        && d2 < sq(s.target_radius + 6.0)
    {
        e.vt_308(TURN_RATE, TURN_MIN, PI, 0.0);
        e.change_action(ACT_LOW);
        return 1;
    }

    // The exe falls through after 0x70 and 0x6F: later checks may start
    // further actions in the same call.
    if e.parts(s.yaw, PI, PARTS_RADIUS) > PARTS_MAX {
        e.change_action(ACT_CROWD);
    }
    // The narrow sweep's result is unused in the exe.
    e.parts(s.yaw, PARTS_NARROW_CONE, PARTS_NARROW_RADIUS);
    e.rand(0, 3);
    let roll = e.rand(0, 1);
    if roll == 1 && sq(ang) <= FRONT_ANG_SQ && d2 > LUNGE_MIN_SQ && d2 < LUNGE_MAX_SQ {
        e.change_action(ACT_LUNGE);
    }
    e.rand(0, 2);

    let mut turn = 0.0;
    if sq(ang) >= BEHIND_ANG_SQ {
        turn = PI;
        s.turn_side = 0;
        e.change_action(ACT_TURN);
    }
    if ang > SIDE_LO && ang < SIDE_HI {
        turn = -FRAC_PI_2;
        s.turn_side = 2;
        e.change_action(ACT_TURN);
    }
    if ang > -SIDE_HI && ang < -SIDE_LO {
        turn = FRAC_PI_2;
        s.turn_side = 1;
        e.change_action(ACT_TURN);
    }
    e.vt_308(TURN_RATE, TURN_MIN, PI, turn);

    let r = if s.use_alt_reach { s.reach_alt } else { s.reach };
    if d2 > sq(r + 3.0) && d2 < sq(r + 6.0) {
        e.change_action(ACT_LUNGE);
    } else if d2 >= sq(r + 6.0) && turn == 0.0 {
        e.change_action(ACT_DASH);
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        near: u32,
        cones: Vec<u32>,
        wide: bool,
        tgt: u32,
        alive: bool,
        aim: [f32; 4],
        hit: Option<Option<u32>>,
        parts: Vec<u32>,
        rolls: Vec<i32>,
        actions: Vec<u32>,
        turns: Vec<f32>,
        cone_args: Vec<(f32, f32)>,
    }

    impl OpenerEngine for Mock {
        fn near_search(&mut self, _r: f32) -> u32 {
            self.near
        }
        fn lock_entry(&mut self, _entry: u32) {}
        fn cone_search(&mut self, _a: f32, cone: f32, radius: f32) -> u32 {
            self.cone_args.push((cone, radius));
            self.cones.remove(0)
        }
        fn vt_1d8(&mut self) -> bool {
            self.wide
        }
        fn b86010(&mut self, _a: u32) {}
        fn held_target(&mut self) -> u32 {
            self.tgt
        }
        fn target_vt_228(&mut self, _t: u32) -> bool {
            self.alive
        }
        fn aim_point(&mut self) -> [f32; 4] {
            self.aim
        }
        fn wrap(&mut self, a: f32) -> f32 {
            let mut a = a;
            while a > PI {
                a -= 2.0 * PI;
            }
            while a <= -PI {
                a += 2.0 * PI;
            }
            a
        }
        fn low_check(&mut self, _o: [f32; 4], _d: [f32; 4]) -> Option<Option<u32>> {
            self.hit
        }
        fn vt_308(&mut self, _r: f32, _mn: f32, _mx: f32, turn: f32) {
            self.turns.push(turn);
        }
        fn parts(&mut self, _y: f32, _c: f32, _r: f32) -> u32 {
            self.parts.remove(0)
        }
        fn rand(&mut self, _lo: i32, _hi: i32) -> i32 {
            self.rolls.remove(0)
        }
        fn change_action(&mut self, id: u32) {
            self.actions.push(id);
        }
    }

    fn mock(aim: [f32; 4]) -> Mock {
        Mock {
            near: 5,
            tgt: 9,
            alive: true,
            aim,
            parts: vec![0, 0],
            rolls: vec![0, 0, 0],
            ..Default::default()
        }
    }

    fn state() -> OpenerState {
        OpenerState { reach: 1.0, target_radius: 1.0, ..Default::default() }
    }

    #[test]
    fn no_target_returns_early() {
        let mut s = state();
        let mut m = mock([0.0, 0.0, 5.0, 0.0]);
        m.near = 0;
        assert_eq!(update(&mut s, &mut m), 1);
        assert!(m.actions.is_empty() && m.turns.is_empty());
    }

    #[test]
    fn cone_pick_widens_with_vt_1d8() {
        let mut s = state();
        s.stick_mag_sq = 100_000.0;
        let mut m = mock([0.0, 0.0, 2.0, 0.0]);
        m.cones = vec![3, 4];
        m.wide = true;
        update(&mut s, &mut m);
        assert_eq!(m.cone_args, vec![(CONE_NARROW, 5.0), (PI, 10.0)]);
        assert_eq!((s.attack_target, s.cone_pick, s.cone_pick_time), (4, 4, 30.0));
    }

    #[test]
    fn blocked_ray_in_band_starts_low_attack() {
        let mut s = state();
        let mut m = mock([0.0, 0.0, 4.0, 0.0]);
        m.hit = Some(Some(77));
        update(&mut s, &mut m);
        assert_eq!(m.actions, vec![ACT_LOW]);
        // A hit on the target itself is not a block.
        let mut m = mock([0.0, 0.0, 4.0, 0.0]);
        m.hit = Some(Some(9));
        update(&mut s, &mut m);
        assert_ne!(m.actions.first(), Some(&ACT_LOW));
    }

    #[test]
    fn crowd_and_lunge_and_turns() {
        let mut s = state();
        let mut m = mock([0.0, 0.0, 3.0, 0.0]);
        m.parts = vec![4, 0];
        update(&mut s, &mut m);
        assert_eq!(m.actions, vec![ACT_CROWD]);

        // Front lunge roll, then the reach band (1+3)² < 9 fails: one 0x6F.
        let mut m = mock([0.0, 0.0, 3.0, 0.0]);
        m.rolls = vec![0, 1, 0];
        update(&mut s, &mut m);
        assert_eq!(m.actions, vec![ACT_LUNGE]);

        // Crowd falls through to the reach band lunge.
        let mut m = mock([0.0, 0.0, 4.5, 0.0]);
        m.parts = vec![4, 0];
        update(&mut s, &mut m);
        assert_eq!(m.actions, vec![ACT_CROWD, ACT_LUNGE]);

        // Target behind: turn pi, side 0, and no dash afterwards.
        let mut m = mock([0.0, 0.0, -20.0, 0.0]);
        update(&mut s, &mut m);
        assert_eq!((m.actions.clone(), m.turns.clone(), s.turn_side), (vec![ACT_TURN], vec![PI], 0));

        // Target to +x (90°): turn -pi/2, side 2.
        let mut m = mock([5.0, 0.0, 0.0, 0.0]);
        update(&mut s, &mut m);
        assert_eq!((m.turns[0], s.turn_side), (-FRAC_PI_2, 2));
    }

    #[test]
    fn distance_picks_lunge_or_dash() {
        let mut s = state();
        let mut m = mock([0.0, 0.0, 4.5, 0.0]);
        update(&mut s, &mut m);
        assert_eq!(m.actions, vec![ACT_LUNGE]);
        let mut m = mock([0.0, 0.0, 9.0, 0.0]);
        update(&mut s, &mut m);
        assert_eq!(m.actions, vec![ACT_DASH]);
    }
}
