//! The live gut (`enemy::cut::Spine`) driven by the ported `BehaviorDatsu`
//! updates: each tick the dispatcher `0x00AE8B50` (mode 0) runs the update
//! by kind (`0x00AE4160` kind 0 / `0x00AE4460` kind 3) and the follow
//! `0x00AE4000`, with their engine calls answered by the gut's motion player.
//!
//! The other dispatcher calls (`0x00A8B7F0`, vtable `+0x64`, `0x00ACE440`,
//! the glow tint `0x00AC6A70`, the drop `0x00AE1C40`, the delete and
//! `0x00D9FA80`) stay with `combat::spine_pose` or are not modelled.

use super::datsu_gut_ops::{gut_follow, gut_take, GutObj, GutOp, MECHANICAL_DATSU_ID};
use super::datsu_gut_updates::{dispatch, gut_update_k0, gut_update_k3, DispatchCall, MOTION_0001, TIMER_A, TIMER_B};

/// The gut's fields as `0x00ACDF10` leaves them for `object` (kind 3 for the
/// mechanical gut `0x40520`, else kind 0; armed). The random colour of the
/// init is not drawn: colour 0 (R-00's guts are blue, the existing EST 0).
///
/// Original: 0x00ACDF10 (kind, armed)
pub fn gut_new(object: u32) -> GutObj {
    let mut g = GutObj { object_id: object as i32, armed: 1, motion_slot: 0, ..GutObj::default() };
    g.kind = if g.object_id == MECHANICAL_DATSU_ID { 3 } else { 0 };
    g
}

/// The gut's motion player as the updates see it: slot 0 holds `0001`
/// (index 0) and the held motion (`0002` / `0000`, index 1).
pub trait GutMotion {
    fn play(&mut self, index: usize, looping: bool, fade_frames: f32);
    fn current(&self) -> Option<usize>;
    /// The current motion reached its end (`0x00A94CE0(0)`).
    fn ended(&self) -> bool;
}

impl GutMotion for mgrr_anim::AnimPlayer {
    fn play(&mut self, index: usize, looping: bool, fade_frames: f32) {
        mgrr_anim::AnimPlayer::play(self, index, looping, fade_frames);
    }
    fn current(&self) -> Option<usize> {
        self.current_motion()
    }
    fn ended(&self) -> bool {
        self.current_motion().is_some_and(|m| self.current_frame() >= self.motions[m].loop_frames())
    }
}

/// What one tick asked of the live object.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GutTick {
    /// Slot 0's playback rate (`0x00A96030`), when set this tick.
    pub rate: Option<f32>,
    /// The glow set-up `0x00AE2430` ran (EST by colour, `setup_est`).
    pub setup: bool,
    /// Shown (`vtable +0x1C`) / hidden (`vtable +0x20`).
    pub visible: Option<bool>,
    /// The follow asked to ride the cut half (`0x00AE11F0`).
    pub ride: bool,
    /// The glow colour (ARGB) of `0x00AC6A70` this tick.
    pub glow: Option<u32>,
}

fn index_of(name: &str) -> usize {
    if name == MOTION_0001 {
        0
    } else {
        1
    }
}

/// Answers one update call. `world` is the world rate: the time scale of
/// the default handle `DAT_01BE939C` (channel 0) and, *inferred*, of
/// `DAT_01BE9450` (the effect default owner; its scale is not traced).
/// The cloth (`_1_0_clp.bxm`, `0x009FAD80`) is not simulated: the cloth
/// parameters answer 0, so the gut keeps no cloth. Every parent / resolve
/// test passes (*inferred*: the spawner links the parent at creation).
fn answer(op: GutOp, m: &mut dyn GutMotion, world: f32, out: &mut GutTick) -> f32 {
    match op {
        GutOp::GetParent | GutOp::Resolve | GutOp::A81410 => 1.0,
        GutOp::PlayMotionCut(n) => {
            m.play(index_of(n), n != MOTION_0001, 0.0);
            0.0
        }
        GutOp::PlayMotion { name, blend } => {
            m.play(index_of(name), name != MOTION_0001, blend * 60.0);
            0.0
        }
        GutOp::IsPlaying(n) => f32::from(u8::from(m.current() == Some(index_of(n)))),
        GutOp::MotionIndex(n) => index_of(n) as f32,
        GutOp::A94CE0 => f32::from(u8::from(m.ended())),
        GutOp::SetRate(r) => {
            out.rate = Some(r);
            0.0
        }
        GutOp::MotionRate { rate, .. } => {
            out.rate = Some(rate);
            0.0
        }
        GutOp::TimeScale(t) if t == TIMER_A || t == TIMER_B => world,
        GutOp::Vfunc1C => {
            out.visible = Some(true);
            0.0
        }
        GutOp::Vfunc20 => {
            out.visible = Some(false);
            0.0
        }
        GutOp::Setup => {
            out.setup = true;
            0.0
        }
        GutOp::RideCutHalf => {
            out.ride = true;
            0.0
        }
        _ => 0.0,
    }
}

/// One tick of the dispatcher's mode 0 calls this port drives: the update
/// by kind, then the follow. `step` is `+0x874` (the live `Spine::state`).
///
/// Original: 0x00AE8B50 (mode 0: `0x00AE4E30` → 0x00AE4160 / 0x00AE4460,
/// then 0x00AE4000)
pub fn gut_tick(g: &mut GutObj, step: u8, m: &mut dyn GutMotion, world: f32) -> GutTick {
    let mut out = GutTick::default();
    g.step = i32::from(step);
    for c in dispatch(0, g.f934, true, 0, g.armed) {
        let mut call = |op: GutOp| answer(op, m, world, &mut out);
        match c {
            DispatchCall::UpdateByKind => match g.kind {
                0 => gut_update_k0(g, &mut call),
                3 => gut_update_k3(g, &mut call),
                _ => {}
            },
            // The glow pass (`0x00AC6A70`); the per-mesh tint goes to the
            // caller's meshes through `glow_apply`, here only the timer and
            // the colour.
            DispatchCall::Glow => {
                out.glow = Some(crate::blade::datsu_gut::glow_apply(&mut g.glow_timer, world, g.colour, g.kind, g.f884, &mut []));
            }
            DispatchCall::Follow => gut_follow(g, &|| [[0.0; 4]; 4], &mut call),
            _ => {}
        }
    }
    out
}

/// The take (`0x00AE45B0`) when Raiden's hand closes on the gut.
///
/// Original: 0x00AE45B0
pub fn gut_taken(g: &mut GutObj, m: &mut dyn GutMotion, world: f32) -> GutTick {
    let mut out = GutTick::default();
    let mut call = |op: GutOp| answer(op, m, world, &mut out);
    gut_take(g, &mut call);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct M {
        cur: Option<usize>,
        ended: bool,
        plays: Vec<(usize, bool)>,
    }
    impl GutMotion for M {
        fn play(&mut self, i: usize, l: bool, _: f32) {
            self.cur = Some(i);
            self.ended = false;
            self.plays.push((i, l));
        }
        fn current(&self) -> Option<usize> {
            self.cur
        }
        fn ended(&self) -> bool {
            self.ended
        }
    }

    #[test]
    fn kind0_appear_then_held_motion() {
        let mut g = gut_new(0x40501);
        assert_eq!(g.kind, 0);
        let mut m = M::default();
        // stage 0 → 1 (parent), 1 → cut to 0001 and show.
        gut_tick(&mut g, 0, &mut m, 0.5);
        let t = gut_tick(&mut g, 0, &mut m, 0.5);
        assert_eq!(m.plays, [(0, false)]);
        assert_eq!(t.visible, Some(true));
        // stage 2 while 0001 plays: rate 2, shown + set-up once, ride.
        let t = gut_tick(&mut g, 0, &mut m, 0.5);
        assert_eq!(t.rate, Some(2.0));
        assert!(t.setup && t.ride);
        // 0001 ended: 0002 looping; world rate after it.
        m.ended = true;
        gut_tick(&mut g, 1, &mut m, 0.5);
        assert_eq!(m.plays.last(), Some(&(1, true)));
        let t = gut_tick(&mut g, 1, &mut m, 0.5);
        assert_eq!(t.rate, Some(0.5));
        assert!(!t.setup);
    }

    #[test]
    fn kind3_and_held_no_ride() {
        let mut g = gut_new(0x40520);
        assert_eq!(g.kind, 3);
        let mut m = M::default();
        let t = gut_tick(&mut g, 0, &mut m, 0.5);
        assert_eq!(m.plays, [(0, false)]);
        assert_eq!(t.rate, Some(4.0));
        let t = gut_taken(&mut g, &mut m, 0.5);
        assert_eq!(t.rate, Some(1.0));
        assert!(gut_tick(&mut g, 1, &mut m, 0.5).ride == false);
    }
}
