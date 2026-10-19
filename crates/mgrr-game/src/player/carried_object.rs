//! Carried objects on the Sai weapon actor (`cPl0000SaiWeapon`) and the QTE
//! exit (`docs/re/functions.md`, "Raiden: parkour enters / exits, carried
//! objects"). The handle lookups, motion calls and sound go through
//! [`CarryHost`] / [`QteExitHost`]; the vector maths is done here.

use bevy::math::{Mat3, Vec3};

/// Fields of the weapon object the carry code reads and writes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarryState {
    /// `+0x61C` phase (0 = enter, 1 = swinging).
    pub phase: u32,
    /// `+0x618` grab mode, read by [`grab_hit`] when the hit has bit 0x8000.
    pub mode: u32,
    /// `+0x988` armed.
    pub armed: u32,
    /// `+0xB60` swing velocity (xyz; the w lane is scaled too in the original).
    pub velocity: Vec3,
    /// `+0xB74` frame delta.
    pub dt: f32,
    /// `+0xBD0` grabbed flag.
    pub grabbed: u32,
    /// `+0xD30..+0xD4C` the hit record copied from the hit (`+0x100..+0x11C`).
    pub hit: [f32; 8],
    /// `+0xDC4` swing speed.
    pub speed: f32,
    /// `+0xDCC` swing timer (300 at the start).
    pub timer: f32,
}

impl Default for CarryState {
    fn default() -> Self {
        Self { phase: 0, mode: 0, armed: 0, velocity: Vec3::ZERO, dt: 0.0, grabbed: 0, hit: [0.0; 8], speed: 0.0, timer: 0.0 }
    }
}

/// A transform as the engine stores it (rotation rows at `+0x10`, position at
/// `+0x40`). `rot`'s columns are the D3D rows, so `rot * v` is
/// `D3DXVec3TransformNormal`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub rot: Mat3,
    pub pos: Vec3,
}

/// Engine side of the carry functions.
pub trait CarryHost {
    /// The carrier (`FUN_00a81330` → `FUN_00a7c8a0`): its frame and whether
    /// it allows the swing (`+0x4E4 == 0` and `+0x4C0 & 1`).
    fn carrier(&mut self) -> Option<(Frame, bool)>;
    /// The carried object's frame (the second handle lookup).
    fn carried(&mut self) -> Option<Frame>;
    /// Swing-enter setup: `FUN_00a8d280` then `FUN_00a9dd90(+0xA60)`.
    fn enter_swing(&mut self);
    /// `FUN_00b90310(..., rate, limit, 0)`: turn towards the target. The
    /// function's own behaviour is not part of these rows.
    fn turn(&mut self, rate: f32, limit: f32);
    /// Move the carried object to `pos` and apply it (`vt+0x18C`); returns
    /// the vtable call's result.
    fn place_carried(&mut self, pos: Vec3) -> bool;
    /// `FUN_00a7c950`: drop the carried object.
    fn release(&mut self);
    /// `FUN_00a8caf0(1, 4, 0, 0)`: end the action.
    fn end_action(&mut self);
    /// `FUN_00448f50(hit)`.
    fn consume_hit(&mut self);
    /// `FUN_00a974f0(&hit)`: snap to the nearest bone of the hit record.
    fn nearest_bone(&mut self, hit: &[f32; 8]);
    /// Set the actor's root position (`FUN_00a12210(0) + 0x40`).
    fn set_root(&mut self, pos: Vec3);
    /// Inverse/multiply into the carry matrix `+0xB90` and `vt+0x18C`; the
    /// original builds the matrix from the actor and carried frames.
    fn attach(&mut self);
    /// `FUN_00b80760(handle, -1)`.
    fn link_handle(&mut self);
}

/// What one swing tick ended with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SwingResult {
    /// Phase was neither 0 nor 1.
    Idle,
    /// The carried object moved and was placed.
    Placed,
    /// The place call failed and the object was dropped.
    Released,
    /// Timer out, arrival, or the carrier refused: the action ended.
    Ended,
}

/// Local offset of the swing target in the carrier frame.
pub const SWING_TARGET: Vec3 = Vec3::new(0.0, 0.3, 2.3);
/// Arrival radius added to the per-frame step.
pub const ARRIVE_RADIUS: f32 = 0.3;

/// Original: 0x00BA5E90 (cPl0000SaiWeapon carry swing, slot 19 action 3)
///
/// Partial: the turn (`FUN_00b90310`) and the placement matrix built from
/// `+0xB90` before `vt+0x18C` are host calls.
pub fn carry_swing<H: CarryHost>(s: &mut CarryState, host: &mut H) -> SwingResult {
    if s.phase == 0 {
        s.phase = 1;
        host.enter_swing();
        s.timer = 300.0;
    } else if s.phase != 1 {
        return SwingResult::Idle;
    }
    let carrier = host.carrier();
    let carried = host.carried();
    if let (Some((cf, allowed)), Some(obj)) = (carrier, carried) {
        s.timer -= s.dt;
        if allowed && s.timer >= 0.0 {
            let target = cf.rot * SWING_TARGET + cf.pos;
            host.turn(0.1, 0.069_813_17);
            let mut dir = target - obj.pos;
            // PTR_0163b564 is 0.0: normalise unless the length is zero; the
            // zero case logs DAT_0163d0ac and points straight up.
            if dir.length_squared() > 0.0 {
                dir = dir.normalize();
            } else {
                dir = Vec3::Y;
            }
            s.velocity = dir * (s.speed * 0.3);
            let new_pos = obj.pos + s.velocity * s.dt;
            s.timer -= s.dt;
            let reach = s.dt * s.speed + ARRIVE_RADIUS;
            if s.timer >= 0.0 && reach * reach < (new_pos - target).length_squared() {
                return if host.place_carried(new_pos) {
                    SwingResult::Placed
                } else {
                    host.release();
                    SwingResult::Released
                };
            }
        }
    }
    host.end_action();
    SwingResult::Ended
}

/// Hit-flag bit that ends the grab in modes 1 and 2.
pub const HIT_END: u32 = 0x8000;
/// Hit-flag bit that attaches the carried object.
pub const HIT_ATTACH: u32 = 1;

/// Original: 0x00BA65D0 (cPl0000SaiWeapon slot 105, grab hit)
///
/// Partial: the turn by π and the carry matrix maths are inside
/// [`CarryHost::attach`].
pub fn grab_hit<H: CarryHost>(s: &mut CarryState, hit: &[f32; 8], flags: u32, host: &mut H) {
    if s.armed == 0 {
        return;
    }
    s.hit = *hit;
    s.grabbed = 1;
    host.consume_hit();
    if flags & HIT_END != 0 {
        if s.mode == 1 || s.mode == 2 {
            host.end_action();
        }
        return;
    }
    if flags & HIT_ATTACH == 0 {
        return;
    }
    if host.carried().is_none() || host.carrier().is_none() {
        return;
    }
    host.nearest_bone(&s.hit);
    host.set_root(Vec3::new(s.hit[0], s.hit[1], s.hit[2]));
    host.turn(1.0, std::f32::consts::PI);
    host.attach();
    host.link_handle();
}

/// Global flag word `DAT_01bea060`; the QTE exit clears this bit.
pub const QTE_ACTIVE_BIT: u32 = 0x0200_0000;
/// Sound the exit plays.
pub const QTE_OUT_SE: &str = "core_se_btl_qte_out";

/// Fields of the player the QTE exit touches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct QteExitState {
    /// `this[0x1D9]`.
    pub pending: u32,
    /// `this[0x224..0x226]`.
    pub a: [u32; 3],
    /// `this[0x408..0x40A]`.
    pub b: [u32; 3],
    /// `this[0x14FC]`.
    pub flags: u32,
}

/// Engine side of [`qte_exit`].
pub trait QteExitHost {
    /// `FUN_008e6d00`.
    fn flush_pending(&mut self);
    /// `vt+0x388(0)`.
    fn clear_qte_mode(&mut self);
    /// `FUN_00a7c950` then `FUN_00b90990`.
    fn release_and_reset(&mut self);
    /// `FUN_00d467a0()`.
    fn check(&mut self) -> bool;
    /// `FUN_00b89a20` then `FUN_00b89850`.
    fn restore_control(&mut self);
    /// `FUN_00e5e0c0(name, this, -1, 0)`.
    fn play_se(&mut self, name: &str);
}

/// Original: 0x00BA6810 (QTE exit)
pub fn qte_exit<H: QteExitHost>(p: &mut QteExitState, global: &mut u32, restore: bool, host: &mut H) {
    if restore && p.pending != 0 {
        host.flush_pending();
    }
    host.clear_qte_mode();
    *global &= !QTE_ACTIVE_BIT;
    host.release_and_reset();
    p.a = [0; 3];
    p.b = [0; 3];
    if (!host.check() || p.flags & 0x80000 == 0) && restore {
        host.restore_control();
    }
    host.play_se(QTE_OUT_SE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Host {
        carrier: Option<(Frame, bool)>,
        carried: Option<Frame>,
        place_ok: bool,
        log: Vec<String>,
        placed: Option<Vec3>,
        check: bool,
    }

    impl CarryHost for Host {
        fn carrier(&mut self) -> Option<(Frame, bool)> { self.carrier }
        fn carried(&mut self) -> Option<Frame> { self.carried }
        fn enter_swing(&mut self) { self.log.push("enter".into()) }
        fn turn(&mut self, r: f32, l: f32) { self.log.push(format!("turn {r} {l}")) }
        fn place_carried(&mut self, p: Vec3) -> bool { self.placed = Some(p); self.place_ok }
        fn release(&mut self) { self.log.push("release".into()) }
        fn end_action(&mut self) { self.log.push("end".into()) }
        fn consume_hit(&mut self) { self.log.push("consume".into()) }
        fn nearest_bone(&mut self, _: &[f32; 8]) { self.log.push("bone".into()) }
        fn set_root(&mut self, p: Vec3) { self.log.push(format!("root {}", p.x)) }
        fn attach(&mut self) { self.log.push("attach".into()) }
        fn link_handle(&mut self) { self.log.push("link".into()) }
    }

    impl QteExitHost for Host {
        fn flush_pending(&mut self) { self.log.push("flush".into()) }
        fn clear_qte_mode(&mut self) { self.log.push("mode".into()) }
        fn release_and_reset(&mut self) { self.log.push("reset".into()) }
        fn check(&mut self) -> bool { self.check }
        fn restore_control(&mut self) { self.log.push("restore".into()) }
        fn play_se(&mut self, n: &str) { self.log.push(n.into()) }
    }

    fn frame(pos: Vec3) -> Frame {
        Frame { rot: Mat3::IDENTITY, pos }
    }

    #[test]
    fn swing_moves_towards_target_then_ends() {
        let mut h = Host { carrier: Some((frame(Vec3::ZERO), true)), carried: Some(frame(Vec3::new(0.0, 0.3, 12.3))), place_ok: true, ..Default::default() };
        let mut s = CarryState { dt: 1.0, speed: 2.0, ..Default::default() };
        assert_eq!(carry_swing(&mut s, &mut h), SwingResult::Placed);
        assert_eq!(s.phase, 1);
        assert_eq!(s.timer, 298.0);
        // Target (0, 0.3, 2.3); direction -Z scaled by speed * 0.3.
        assert!((s.velocity - Vec3::new(0.0, 0.0, -0.6)).length() < 1e-6);
        assert!((h.placed.unwrap().z - 11.7).abs() < 1e-5);
        // Within reach: dt * speed + 0.3 = 2.3 >= distance.
        h.carried = Some(frame(Vec3::new(0.0, 0.3, 4.0)));
        assert_eq!(carry_swing(&mut s, &mut h), SwingResult::Ended);
        assert_eq!(h.log.last().unwrap(), "end");
    }

    #[test]
    fn swing_release_refuse_and_zero_dir() {
        let mut h = Host { carrier: Some((frame(Vec3::ZERO), true)), carried: Some(frame(Vec3::new(0.0, 0.3, 20.0))), ..Default::default() };
        let mut s = CarryState { phase: 1, dt: 1.0, speed: 1.0, timer: 10.0, ..Default::default() };
        assert_eq!(carry_swing(&mut s, &mut h), SwingResult::Released);
        h.carrier = Some((frame(Vec3::ZERO), false));
        assert_eq!(carry_swing(&mut s, &mut h), SwingResult::Ended);
        s.phase = 2;
        assert_eq!(carry_swing(&mut s, &mut h), SwingResult::Idle);
        // Zero-length direction points up.
        h.carrier = Some((frame(Vec3::ZERO), true));
        h.carried = Some(frame(SWING_TARGET));
        s.phase = 1;
        carry_swing(&mut s, &mut h);
        assert_eq!(s.velocity, Vec3::new(0.0, 0.3, 0.0));
    }

    #[test]
    fn grab_hit_paths() {
        let hit = [1.0, 2.0, 3.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let mut h = Host { carrier: Some((frame(Vec3::ZERO), true)), carried: Some(frame(Vec3::ZERO)), ..Default::default() };
        let mut s = CarryState::default();
        grab_hit(&mut s, &hit, 1, &mut h);
        assert!(h.log.is_empty());
        s.armed = 1;
        grab_hit(&mut s, &hit, 1, &mut h);
        assert_eq!(s.grabbed, 1);
        assert_eq!(s.hit, hit);
        assert_eq!(h.log, ["consume", "bone", "root 1", &format!("turn 1 {}", std::f32::consts::PI), "attach", "link"]);
        h.log.clear();
        s.mode = 2;
        grab_hit(&mut s, &hit, HIT_END | 1, &mut h);
        assert_eq!(h.log, ["consume", "end"]);
    }

    #[test]
    fn qte_exit_order() {
        let mut h = Host::default();
        let mut p = QteExitState { pending: 1, a: [1; 3], b: [2; 3], flags: 0x80000 };
        let mut g = 0xFFFF_FFFF;
        h.check = true;
        qte_exit(&mut p, &mut g, true, &mut h);
        assert_eq!(g, 0xFDFF_FFFF);
        assert_eq!(p.a, [0; 3]);
        assert_eq!(p.b, [0; 3]);
        assert_eq!(h.log, ["flush", "mode", "reset", QTE_OUT_SE]);
        h.log.clear();
        h.check = false;
        qte_exit(&mut p, &mut g, true, &mut h);
        assert_eq!(h.log, ["flush", "mode", "reset", "restore", QTE_OUT_SE]);
    }
}
