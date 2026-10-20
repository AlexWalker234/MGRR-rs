//! The Gekko's asynchronous casts and its groups.
//!
//! * Space probes (`0x00B6F9B0` from the per-frame update `0x00B6FC90`):
//!   one "Em0030Space" sphere cast every 60 frames (`0x00B67430`), the
//!   eight directions in turn; each answer becomes a free flag
//!   `+0x1810..+0x1828`.
//! * Wall check (`0x00B6F890`, also from `0x00B6FC90`): every frame the
//!   answer of the previous frame's "Em0030WallCheck" cast goes to
//!   `+0x183C` and a new cast is queued.
//!
//! The casts go through the Havok ray-cast manager: `0x0090FB00` queues a
//! sphere-cast work into the caller's slot during the object update, the
//! manager's update `0x00907360` runs the queued works after the game
//! tasks, and `0x00907640` reads a finished work back by its slot. A
//! request made on frame N is therefore answered on frame N + 1:
//! [`CastSlot::queue`] in the Gekko's tick, [`CastSlot::run`] at the end of
//! it (the manager's pass), [`CastSlot::hit`] on the next tick.
//!
//! * The groups: the frame time `+0x910` is `0x00E049B0` on the Gekko's
//!   time group (`0x00A92FB0`; enemies are bound to channel 2, see
//!   `TimeScale::channel`), and `0x00A93090` / `0x00A930C0` move the
//!   object between the update groups `+0x604` (the grab kind `0x32` → 2,
//!   vt+0x15C → 6).

use super::gekko_helpers::{probe_step, ProbeSweep};
use bevy::math::{Quat, Vec3};

/// One sphere-cast request: the `0x0090FB00` record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CastReq {
    /// Record `+0x10`: the sphere's start.
    pub from: Vec3,
    /// Record `+0x20`: the cast's path (end − start).
    pub delta: Vec3,
    /// Record `+0x30` (nothing is queued unless it is positive).
    pub radius: f32,
    /// Record `+0x04`, handed to the cast work (`0x0090CA20`'s first
    /// argument; its meaning is not traced).
    pub arg: u32,
    /// Record `+0x34`: `(0x009F8B40() << 16) | 7`; only the low half is
    /// kept here (the time group id is the object's).
    pub filter_low: u32,
    /// Record `+0x38`.
    pub mask: u32,
    /// Record `+0x3C`.
    pub kind: u32,
    /// Record `+0x44`.
    pub name: &'static str,
}

/// A cast slot (`+0x1808` the space probe, `+0x1838` the wall check).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CastSlot {
    queued: Option<CastReq>,
    /// The finished work's answer: hit or not.
    done: Option<bool>,
}

impl CastSlot {
    /// Original: 0x0090FB00 (ray-cast manager: queue a sphere cast
    /// (record)): only with a positive radius.
    pub fn queue(&mut self, r: CastReq) {
        if r.radius > 0.0 {
            self.queued = Some(r);
        }
    }

    /// Original: 0x00907360 (ray-cast manager: update): the queued work runs
    /// once, after the objects' update.
    pub fn run(&mut self, cast: impl FnOnce(&CastReq) -> bool) {
        if let Some(r) = self.queued.take() {
            self.done = Some(cast(&r));
        }
    }

    /// Original: 0x00907640 (sphere-cast result) / 0x00B673F0 (Em0030: read
    /// a ray result): 1 when the slot's work has run and found a body; 0
    /// with no work yet.
    pub fn hit(&self) -> bool {
        self.done == Some(true)
    }

    pub fn pending(&self) -> Option<&CastReq> {
        self.queued.as_ref()
    }
}

/// The height of the space probes' start above the position (`0x0163B60C`).
pub const SPACE_LIFT: f32 = 1.5;
/// The space probes' radius (`0x0163B7D4`).
pub const SPACE_RADIUS: f32 = 0.2;
/// The cast mask both Gekko casts use.
pub const CAST_MASK: u32 = 0x03FF_001B;

/// Rotates a local offset by the object's rotation rows `+0x10`
/// (`D3DXVec3TransformNormal`; the Gekko stands upright, so its yaw).
fn local(yaw: f32, v: Vec3) -> Vec3 {
    Quat::from_rotation_y(yaw) * v
}

/// Original: 0x00B67430 (Em0030: space probe request): a 0.2 m sphere from
/// 1.5 m above the position along the offset turned by the Gekko's
/// rotation, into the slot `+0x1808`; mask `0x3FF001B`, kind 2.
pub fn space_cast(pos: Vec3, yaw: f32, offset: Vec3) -> CastReq {
    CastReq {
        from: pos + Vec3::Y * SPACE_LIFT,
        delta: local(yaw, offset),
        radius: SPACE_RADIUS,
        arg: 0,
        filter_low: 7,
        mask: CAST_MASK,
        kind: 2,
        name: "Em0030Space",
    }
}

/// Original: 0x00B6F890 (Em0030: wall check), the cast half: a 0.1 m
/// sphere (`0x0163B728`) from 2 m above the position (`0x0163B740`) along
/// (0, 0, 2) turned by the rotation, into `+0x1838`; record `+0x04` = 0x1E,
/// kind 0.
pub fn wall_cast(pos: Vec3, yaw: f32) -> CastReq {
    CastReq {
        from: pos + Vec3::Y * 2.0,
        delta: local(yaw, Vec3::new(0.0, 0.0, 2.0)),
        radius: 0.1,
        arg: 0x1E,
        filter_low: 7,
        mask: CAST_MASK,
        kind: 0,
        name: "Em0030WallCheck",
    }
}

/// The space probes: the sweep state `+0x1804` / `+0x180C`, the slot
/// `+0x1808` and the free flags `+0x1810..+0x1828` (forward, back, right,
/// left, the two forward diagonals, up). The flags start clear
/// (*inferred*: the object's memory is cleared at creation; the
/// constructor's writes were not traced).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpaceProbes {
    pub sweep: ProbeSweep,
    pub slot: CastSlot,
    pub free: [bool; 7],
}

impl SpaceProbes {
    /// Original: 0x00B6F9B0 (Em0030 space probes), one frame: `frame` is
    /// `+0x910`.
    pub fn step(&mut self, frame: f32, pos: Vec3, yaw: f32) {
        let o = probe_step(self.sweep, frame, !self.slot.hit());
        self.sweep = o.sweep;
        if let Some((state, free)) = o.store {
            self.free[state as usize - 1] = free;
        }
        if let Some(off) = o.probe_offset {
            self.slot.queue(space_cast(pos, yaw, Vec3::from(off)));
        }
    }

    /// `+0x1810`: forward (7 m) free.
    pub fn f1810(&self) -> bool {
        self.free[0]
    }
    /// `+0x1820`: the forward-right diagonal (2, 0, 2) free.
    pub fn f1820(&self) -> bool {
        self.free[4]
    }
    /// `+0x1824`: the forward-left diagonal (−2, 0, 2) free.
    pub fn f1824(&self) -> bool {
        self.free[5]
    }
}

/// The wall check: the slot `+0x1838` and its answer `+0x183C`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WallCheck {
    pub slot: CastSlot,
    pub hit_183c: bool,
}

impl WallCheck {
    /// Original: 0x00B6F890 (Em0030: wall check): the previous cast's answer
    /// to `+0x183C`, then the next cast.
    pub fn step(&mut self, pos: Vec3, yaw: f32) {
        self.hit_183c = self.slot.hit();
        self.slot.queue(wall_cast(pos, yaw));
    }
}

/// The update group `+0x604` / `+0x608` and the changes queued for the
/// manager (`0x00A8F590`). The class id a new object starts in (`0x00A98940`
/// writes it) is not traced for Em0030, so `cur` starts unknown; the
/// queue's consumer is not traced either, so the changes are only queued.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UpdateGroup {
    pub cur_604: Option<i32>,
    pub prev_608: Option<i32>,
    pub queued: Vec<i32>,
}

impl UpdateGroup {
    /// Original: 0x00A93090 (change the group; the old one kept at `+0x608`).
    pub fn change(&mut self, s: i32) {
        if self.cur_604 != Some(s) {
            self.prev_608 = self.cur_604;
            self.queued.push(s);
        }
    }

    /// Original: 0x00A930C0 (back to the previous group).
    pub fn restore(&mut self) {
        let prev = self.prev_608;
        if self.cur_604 != prev {
            self.prev_608 = self.cur_604;
            if let Some(p) = prev {
                self.queued.push(p);
            }
        }
    }
}

/// Original: 0x00B62680 (Em0030 vt+0x15C): the base's handle clear
/// (`0x00A8F030`) and update group 6.
pub fn vt15c(g: &mut UpdateGroup) {
    g.change(6);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cast_answers_next_frame() {
        let mut s = CastSlot::default();
        s.queue(space_cast(Vec3::ZERO, 0.0, Vec3::Z * 7.0));
        assert!(!s.hit(), "nothing before the manager runs");
        s.run(|r| {
            assert_eq!(r.from, Vec3::Y * 1.5);
            assert!((r.delta - Vec3::Z * 7.0).length() < 1e-5);
            true
        });
        assert!(s.hit());
        let mut z = CastSlot::default();
        z.queue(CastReq { radius: 0.0, ..wall_cast(Vec3::ZERO, 0.0) });
        assert!(z.pending().is_none());
    }

    #[test]
    fn sweep_fills_flags_in_order() {
        let mut p = SpaceProbes::default();
        // Frame 0: the forward cast goes out.
        p.step(1.0, Vec3::ZERO, 0.0);
        assert_eq!(p.slot.pending().map(|r| r.delta.z), Some(7.0));
        p.slot.run(|_| false);
        // Frame 1: forward free, the back cast goes out; then 60 frames.
        p.step(1.0, Vec3::ZERO, 0.0);
        assert!(p.f1810());
        assert_eq!(p.sweep.timer_180c, 60.0);
        p.slot.run(|_| true);
        for _ in 0..59 {
            p.step(1.0, Vec3::ZERO, 0.0);
        }
        assert!(!p.free[1]);
        p.step(1.0, Vec3::ZERO, 0.0);
        assert!(!p.free[1], "back blocked");
        assert_eq!(p.sweep.state_1804, 3);
    }

    #[test]
    fn wall_check_reads_previous_frame() {
        let mut w = WallCheck::default();
        w.step(Vec3::ZERO, std::f32::consts::FRAC_PI_2);
        assert!(!w.hit_183c);
        let r = *w.slot.pending().unwrap();
        assert!((r.delta - Vec3::X * 2.0).length() < 1e-5);
        assert_eq!((r.radius, r.arg, r.from.y), (0.1, 0x1E, 2.0));
        w.slot.run(|_| true);
        w.step(Vec3::ZERO, 0.0);
        assert!(w.hit_183c);
    }

    #[test]
    fn group_changes_queue() {
        let mut g = UpdateGroup::default();
        g.change(2);
        g.change(2);
        assert_eq!(g.queued, vec![2, 2]);
        g.cur_604 = Some(2);
        g.change(2);
        assert_eq!(g.queued.len(), 2);
        vt15c(&mut g);
        assert_eq!((g.prev_608, g.queued.last()), (Some(2), Some(&6)));
    }
}
