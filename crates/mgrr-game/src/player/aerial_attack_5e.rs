//! Raiden's aerial attack action `0x5E` (`0x00B99D60`), the per-frame phase
//! script behind input handler `0x00C096E0`. Phase in `+0x61C`; the motion
//! units are `0x3BD..0x3C1`. Engine calls go through [`AerialEngine`].

/// `+0x894 *= 0.994` per frame in phase 1, minus this while `A8C760(0x12)`.
pub const HOLD_DRAG: f32 = 0.005;
/// Phase-1 pitch once the motion frame passes 18 (30°).
pub const PITCH_30: f32 = 0.523_598_8;
/// Phase-3 forward push `+0xBE0` (local z, `0x0163D2E8`).
pub const DIVE_PUSH: f32 = 0.7;
/// Phase-3 fall rate on `+0x1024` (`0x01643668`).
pub const FALL_RATE: f32 = -0.03;
/// Phase-3 aim: minimum local z of the target (`0x0163B740`).
pub const AIM_MIN_Z: f32 = 2.0;
/// `0x00A8DB10` turn rate and its min/max step (0.1°, 3°).
pub const EASE_RATE: f32 = 0.1;
pub const EASE_MIN: f32 = 0.001_745_329_3;
pub const EASE_MAX: f32 = 0.052_359_88;

/// The callees of `0x00B99D60`.
pub trait AerialEngine {
    /// `vtable+0x314()` (`0x00AC0C90`: `+0x884` = 0, the `+0x764` proxy's
    /// `+0x104` = 0).
    fn vt_314(&mut self);
    /// `vtable+0x318()` (`0x00AC0CC0`: `+0x884` = 1, the `+0x764` proxy's
    /// `+0x104` = 1 and its `+0xD0` object's `+4` = 0 when it changes).
    fn vt_318(&mut self);
    /// `0x00A8C760(id)`: button held.
    fn button(&mut self, id: u32) -> bool;
    /// `0x00B884C0()`: `+0x1404` = 1; when the held object (`+0x1370`)
    /// casts to the class `DAT_01BE9F20`, `0x00C11F90()`.
    fn b884c0(&mut self);
    /// `0x00A81330(+0x1370)` then `0x00A7C8A0`: the held target's `+0x40`
    /// position, if any.
    fn held_target_pos(&mut self) -> Option<[f32; 4]>;
    /// `vtable+0x308(1.0, 0.0001745, pi, 0)` after `+0x8F4` is set
    /// (`0x00A984B0`, `obj_base_a9::turn` toward `face`): returns the new
    /// yaw `+0x94`.
    fn vt_308(&mut self, yaw: f32, face: f32, a: f32, b: f32, c: f32, d: u32) -> f32;
    /// `0x00AA4080(unit, 0, blend, 1.0, 0x8000000, ..)`: play a motion unit.
    fn play_unit(&mut self, unit: u32, blend: f32);
    /// `0x00B86010(1)`.
    fn b86010(&mut self, a: u32);
    /// `0x00B94FC0()`.
    fn b94fc0(&mut self);
    /// `(int)0x00A959F0(0)`: current motion frame.
    fn frame(&mut self) -> i32;
    /// `0x00B7B200()`: a lock target exists.
    fn has_target(&mut self) -> bool;
    /// `0x00B7B230(&t)`: the lock target position.
    fn target_pos(&mut self) -> [f32; 4];
    /// `0x00DDE510` / `0x00DDE5D0(&p, &yaw, t, pos)`: with d = t − pos,
    /// p = atan2(d.y, √(d.x² + d.z²)) and yaw = atan2(d.x, d.z) (listing
    /// `0x00DDE510`: the two `_CIatan2` calls take (dy, h) and (dx, dz)).
    /// The behaviour stores −p in the pitch `+0x90`.
    fn angles(&mut self, t: [f32; 4], pos: [f32; 4]) -> (f32, f32);
    /// `0x00B94790(1, 1)`.
    fn b94790(&mut self);
    /// `0x00A92F90(0)`.
    fn a92f90(&mut self);
    /// `0x0085BE10()`: the motion has ended.
    fn motion_end(&mut self) -> bool;
    /// `0x01436F2C(v, m)` (`D3DXVec3TransformNormal`): `v` rotated by the
    /// matrix at `+0x10`. `inverse`: the phase-3 aim, `v` taken into
    /// Raiden's frame as a point: `D3DXMatrixInverse` (`0x01436F50`) of
    /// `+0x10`, `TransformNormal` by it, plus the inverse's translation row
    /// (the stack words `ESP+0x70..0x78` added at `0x00B9A15B` are that
    /// row of the inverse built at `ESP+0x40`).
    fn transform(&mut self, v: [f32; 4], inverse: bool) -> [f32; 4];
    /// `vtable+0x324()` (`0x00B7AD80`: Raiden's `+0x8A0`, the landing test).
    fn vt_324(&mut self) -> bool;
    /// `vtable+0x388(0)` (`0x00B87BD0`, `blade_in_out::back_to_idle`).
    fn vt_388(&mut self);
    /// `0x0041CC40(0)` on the `+0x118C` object.
    fn c41cc40(&mut self);
    /// `0x00A8CAF0(id, 0, 0, 0)`: change action.
    fn change_action(&mut self, id: u32);
    /// `0x00A8DB10(cur, goal, rate, min, max)`: eased angle.
    fn ease(&mut self, cur: f32, goal: f32, rate: f32, min: f32, max: f32) -> f32;
}

/// The fields `0x00B99D60` reads and writes (byte offsets on Raiden).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AerialState {
    /// `+0x40` position.
    pub pos: [f32; 4],
    /// `+0x50` velocity block (four floats).
    pub vel: [f32; 4],
    /// `+0x90` pitch, `+0x94` yaw.
    pub pitch: f32,
    pub yaw: f32,
    /// `+0x61C`.
    pub phase: u32,
    /// `+0x890`, `+0x894`, `+0x898`.
    pub v890: f32,
    pub v894: f32,
    pub v898: f32,
    /// `+0x8F4` facing yaw.
    pub face_yaw: f32,
    /// `+0x910` frame step.
    pub dt: f32,
    /// `+0x920` dive timer.
    pub dive_timer: f32,
    /// `+0x924`.
    pub v924: f32,
    /// `+0xB74`.
    pub vb74: u32,
    /// `+0xBE0` dive push (world after the transform).
    pub push: [f32; 4],
    /// `+0x1024` fall speed.
    pub fall: f32,
    /// `+0x118C` non-null.
    pub has_118c: bool,
    /// `+0x11A4`.
    pub v11a4: u32,
    /// `+0x2620` counter, `+0x2654` flags, `+0x27D0`.
    pub count_2620: u32,
    pub flags_2654: u32,
    pub v27d0: u32,
}

/// Original: 0x00B99D60 (Raiden: aerial attack 0x5E update)
pub fn update<E: AerialEngine>(e: &mut E, s: &mut AerialState) {
    e.vt_314();
    if e.button(0x12) {
        e.vt_318();
    }
    e.b884c0();
    match s.phase {
        0 | 1 => {
            if s.phase == 0 {
                enter(e, s);
            }
            rise(e, s);
        }
        2 | 3 => {
            if s.phase == 2 {
                e.play_unit(0x3BE, 0.0);
                s.phase += 1;
                s.dive_timer = 30.0;
            }
            dive(e, s);
        }
        4 | 5 => {
            if s.phase == 4 {
                e.play_unit(0x3BF, 0.0);
                s.phase += 1;
                s.pitch = 0.0;
            }
            e.b94790();
            e.a92f90();
            if e.motion_end() {
                e.vt_388();
            }
        }
        6 => {
            e.play_unit(0x3C0, 0.0);
            s.pitch = 0.0;
            s.phase += 1;
            s.v894 = 0.15;
            if s.has_118c {
                e.c41cc40();
            }
            tail(e);
        }
        8 => {
            e.play_unit(0x3C1, 0.0);
            s.phase += 1;
            s.pitch = 0.0;
            s.v894 = 0.15;
            tail(e);
        }
        7 | 9 => tail(e),
        _ => {}
    }
}

/// Phase 0: face the held target, start unit `0x3BD`, reset the counters.
fn enter<E: AerialEngine>(e: &mut E, s: &mut AerialState) {
    if let Some(o) = e.held_target_pos() {
        s.face_yaw = (o[0] - s.pos[0]).atan2(o[2] - s.pos[2]);
        s.yaw = e.vt_308(s.yaw, s.face_yaw, 1.0, 0.000_174_532_9, std::f32::consts::PI, 0);
    }
    e.play_unit(0x3BD, 1.0 / 6.0);
    s.face_yaw = s.yaw;
    e.b86010(1);
    s.phase += 1;
    s.v894 = 0.2;
    e.b94fc0();
    s.count_2620 += 1;
    s.fall = 0.0;
    s.flags_2654 |= 1;
    s.v27d0 = 0;
    s.vb74 = 0;
}

/// Phase 1: rise with drag; pitch up after frame 18 (toward the lock target
/// when there is one).
fn rise<E: AerialEngine>(e: &mut E, s: &mut AerialState) {
    s.v890 *= 0.97;
    s.v898 *= 0.97;
    s.v894 *= 0.994;
    if e.button(0x12) {
        s.v894 -= HOLD_DRAG;
    }
    if 18 < e.frame() {
        let mut pitch = PITCH_30;
        if e.has_target() {
            let t = e.target_pos();
            let (p, y) = e.angles(t, s.pos);
            s.yaw = y;
            pitch = -p;
        }
        s.pitch = pitch;
    }
    s.v11a4 = 1;
    s.v924 -= s.dt;
    e.b94790();
    e.a92f90();
    if e.motion_end() {
        s.phase += 1;
    }
}

/// Phase 3: dive along the local z push until `+0x920` runs out, steering
/// toward the held target while it stays in front.
fn dive<E: AerialEngine>(e: &mut E, s: &mut AerialState) {
    e.vt_318();
    s.v890 *= 0.0;
    s.v898 *= 0.0;
    s.v894 *= 0.0;
    s.fall += s.dt * FALL_RATE;
    e.b94790();
    s.push = e.transform([0.0, 0.0, DIVE_PUSH, 0.0], false);
    for i in 0..4 {
        s.vel[i] += s.push[i];
    }
    s.dive_timer -= s.dt;
    if 0.0 < s.push[1] {
        s.dive_timer -= 2.0 * s.dt;
    }
    if s.dive_timer < 0.0 {
        s.phase += 1;
        if !e.vt_324() {
            s.phase = 8;
        }
    }
    if e.held_target_pos().is_none() {
        return;
    }
    let t = e.target_pos();
    let local = e.transform(t, true);
    if local[2] < AIM_MIN_Z {
        return;
    }
    let (p, y) = e.angles(t, s.pos);
    s.yaw = e.ease(s.yaw, y, EASE_RATE, EASE_MIN, EASE_MAX);
    s.pitch = e.ease(s.pitch, -p, EASE_RATE, EASE_MIN, EASE_MAX);
}

/// Phases 6..9: wait for the motion, then back to action `0xB`.
fn tail<E: AerialEngine>(e: &mut E) {
    e.b94790();
    e.a92f90();
    if e.motion_end() {
        e.change_action(0xB);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Rec {
        log: Vec<String>,
        held: bool,
        target: Option<[f32; 4]>,
        frame: i32,
        end: bool,
        v324: bool,
    }

    impl AerialEngine for Rec {
        fn vt_314(&mut self) { self.log.push("314".into()) }
        fn vt_318(&mut self) { self.log.push("318".into()) }
        fn button(&mut self, _: u32) -> bool { self.held }
        fn b884c0(&mut self) {}
        fn held_target_pos(&mut self) -> Option<[f32; 4]> { self.target }
        fn vt_308(&mut self, _: f32, face: f32, _: f32, _: f32, _: f32, _: u32) -> f32 {
            self.log.push("308".into());
            face
        }
        fn play_unit(&mut self, u: u32, _: f32) { self.log.push(format!("unit {u:#x}")) }
        fn b86010(&mut self, _: u32) {}
        fn b94fc0(&mut self) {}
        fn frame(&mut self) -> i32 { self.frame }
        fn has_target(&mut self) -> bool { self.target.is_some() }
        fn target_pos(&mut self) -> [f32; 4] { self.target.unwrap_or_default() }
        fn angles(&mut self, _: [f32; 4], _: [f32; 4]) -> (f32, f32) { (0.25, 1.5) }
        fn b94790(&mut self) {}
        fn a92f90(&mut self) {}
        fn motion_end(&mut self) -> bool { self.end }
        fn transform(&mut self, v: [f32; 4], _: bool) -> [f32; 4] { v }
        fn vt_324(&mut self) -> bool { self.v324 }
        fn vt_388(&mut self) { self.log.push("388".into()) }
        fn c41cc40(&mut self) {}
        fn change_action(&mut self, id: u32) { self.log.push(format!("action {id:#x}")) }
        fn ease(&mut self, _: f32, goal: f32, _: f32, _: f32, _: f32) -> f32 { goal }
    }

    #[test]
    fn enter_then_rise() {
        let mut e = Rec { target: Some([1.0, 0.0, 1.0, 1.0]), frame: 20, ..Default::default() };
        let mut s = AerialState { yaw: 0.3, ..Default::default() };
        update(&mut e, &mut s);
        assert_eq!(e.log, ["314", "308", "unit 0x3bd"]);
        assert_eq!(s.phase, 1);
        // The turn snapped the yaw to the held target; `+0x8F4` = `+0x94` after it.
        assert_eq!(s.face_yaw, 1.0f32.atan2(1.0));
        assert_eq!(s.flags_2654, 1);
        assert!((s.v894 - 0.2 * 0.994).abs() < 1e-6);
        assert_eq!((s.pitch, s.yaw), (-0.25, 1.5));
    }

    #[test]
    fn rise_untargeted_pitch_and_end() {
        let mut e = Rec { frame: 19, end: true, ..Default::default() };
        let mut s = AerialState { phase: 1, ..Default::default() };
        update(&mut e, &mut s);
        assert_eq!(s.pitch, PITCH_30);
        assert_eq!(s.phase, 2);
    }

    #[test]
    fn dive_timeout_goes_to_landing_or_8() {
        let mut e = Rec { v324: false, ..Default::default() };
        let mut s = AerialState { phase: 2, dt: 31.0, ..Default::default() };
        update(&mut e, &mut s);
        assert_eq!(s.phase, 8);
        assert_eq!(s.vel[2], DIVE_PUSH);
        e.v324 = true;
        let mut s = AerialState { phase: 3, dt: 1.0, dive_timer: 0.5, ..Default::default() };
        update(&mut e, &mut s);
        assert_eq!(s.phase, 4);
    }

    #[test]
    fn dive_steers_only_in_front() {
        let mut e = Rec { target: Some([0.0, 0.0, 1.0, 1.0]), ..Default::default() };
        let mut s = AerialState { phase: 3, dive_timer: 10.0, ..Default::default() };
        update(&mut e, &mut s);
        assert_eq!(s.yaw, 0.0);
        e.target = Some([0.0, 0.0, 3.0, 1.0]);
        update(&mut e, &mut s);
        assert_eq!((s.pitch, s.yaw), (-0.25, 1.5));
    }

    #[test]
    fn landing_tail_changes_action() {
        let mut e = Rec { end: true, ..Default::default() };
        let mut s = AerialState { phase: 8, ..Default::default() };
        update(&mut e, &mut s);
        assert_eq!(e.log, ["314", "unit 0x3c1", "action 0xb"]);
        assert_eq!(s.phase, 9);
    }
}
