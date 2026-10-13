//! `Em020a` (RAY's roof body): the small state machines the roof actions
//! share, as plain data with no engine handles — the head pool (three
//! marker "heads" that fly to Raiden), the `+0x2100` effect timer, the
//! foot-down hysteresis, the posture layer, the look / lock point and a
//! few one-line predicates. Wired into [`super::Ray`] by `roof_acts.rs`.
//!
//! Compare notes in `docs/re/r00_level.md` ("RAY's roof body"). Flag tests the
//! decompiler shows as `a < b != (a == b)` are `a <= b` (x87 flags), and
//! `a < b == (a == b)` is `a > b`.

use bevy::prelude::*;

/// The pool's bones (`0x0054ADC0`): extra bones `0xE00`, `0xE10`, `0xE11`
/// of the roof model, one per slot.
/// Original: 0x0054ADC0
pub const SLOT_BONES: [i16; 3] = [0xE00, 0xE10, 0xE11];
/// Frames a slot's "hit" bit stays set (`0x0054AF10`).
pub const HIT_FRAMES: f32 = 15.0;
/// A slot flies to Raiden's marked point + this height (`0x005549F0`).
pub const FOLLOW_HEIGHT: f32 = 1.3;
/// Squared distance under which a slot does not move (`0x005549F0`).
pub const STAY_DIST2: f32 = 0.0001;

/// One head pool slot (a 0xE0-byte record at `+0x2290`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HeadSlot {
    /// Flags byte `+0`: bit 0 armed, bit 1 on Raiden (hit window).
    pub armed: bool,
    pub on_raiden: bool,
    /// State byte `+1` (0 idle, 1 flying, 2 hit window) and its sub-step `+2`.
    pub state: u8,
    pub sub: u8,
    /// `+0xC`: frames left of the hit window.
    pub timer: f32,
    /// `+0x14`: the speed factor (times RAY's time scale = m a frame).
    pub speed: f32,
    /// The bone's world position (the exe moves the bone entity itself).
    pub pos: Vec3,
    /// The bone's link flag (`+0xA2` bit 2 of the bone entity).
    pub linked: bool,
}

/// What a slot asks the effect system for this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotFx {
    /// Effect helper `0xCD` started on the bone (state 1, first frame).
    Start(usize),
    /// The slot's effect ends over this many frames (state 0 / reset).
    Stop(usize, u32),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HeadPool {
    pub slots: [HeadSlot; 3],
    pub fx: Vec<SlotFx>,
}

impl HeadPool {
    /// `0x00548500`: clears each slot's flags, state, sub-step and speed
    /// (the timer stays) and stops its effect over 10 frames.
    /// Original: 0x00548500
    pub fn reset(&mut self) {
        for (i, s) in self.slots.iter_mut().enumerate() {
            s.armed = false;
            s.on_raiden = false;
            s.state = 0;
            s.sub = 0;
            s.speed = 0.0;
            self.fx.push(SlotFx::Stop(i, 10));
        }
    }

    /// `0x00548550`: one slot is armed and on Raiden (flag bits 0 and 1).
    /// Original: 0x00548550
    pub fn any_armed_hit(&self) -> bool {
        self.slots.iter().any(|s| s.armed && s.on_raiden)
    }

    /// `0x0054C910`: the first slot that is not armed gets linked, placed at
    /// `at`, armed in state 1 with `speed`; none free: nothing happens.
    /// Original: 0x0054C910
    pub fn arm(&mut self, at: Vec3, speed: f32) -> Option<usize> {
        let i = self.slots.iter().position(|s| !s.armed)?;
        let s = &mut self.slots[i];
        s.linked = true;
        s.pos = at;
        s.armed = true;
        s.state = 1;
        s.sub = 0;
        s.speed = speed;
        Some(i)
    }

    /// `0x0054AE90` (state 0): on its first frame the bone's link flag is
    /// cleared, the effect stops (5 frames) and the flags clear.
    /// Original: 0x0054AE90
    fn state0(&mut self, i: usize) {
        let s = &mut self.slots[i];
        if s.sub == 0 {
            s.sub = 1;
            s.linked = false;
            self.fx.push(SlotFx::Stop(i, 5));
            s.armed = false;
            s.on_raiden = false;
        }
    }

    /// `0x0054AF10` (state 2): bit 1 for 15 frames (RAY's time scale `dt`
    /// per frame), then back to state 1.
    /// Original: 0x0054AF10
    fn state2(&mut self, i: usize, dt: f32) {
        let s = &mut self.slots[i];
        if s.sub == 0 {
            s.on_raiden = true;
            s.timer = HIT_FRAMES;
            s.sub = 1;
        } else if s.sub != 1 {
            return;
        }
        s.timer -= dt;
        if s.timer < 0.0 {
            s.on_raiden = false;
            s.state = 1;
            s.sub = 0;
        }
    }

    /// `0x005549F0` (state 1): first frame links the bone and starts the
    /// helper `0xCD`; then the bone moves toward Raiden's marked point +
    /// 1.3 m by `speed * dt`; when that step passes the point it lands on it
    /// and the slot goes to state 2. Nothing moves within 0.01 m.
    /// `norm_eps` stands for the exe's `PTR_0163B564` (not read: *inferred*
    /// tiny; the 1e-4 test above keeps it from mattering).
    /// Original: 0x005549F0
    fn state1(&mut self, i: usize, dt: f32, raiden: Vec3) {
        let s = &mut self.slots[i];
        if s.sub == 0 {
            s.sub = 1;
            s.linked = true;
            self.fx.push(SlotFx::Start(i));
        } else if s.sub != 1 {
            return;
        }
        let goal = raiden + Vec3::new(0.0, FOLLOW_HEIGHT, 0.0);
        let d = goal - s.pos;
        let d2 = d.length_squared();
        if d2 < STAY_DIST2 {
            return;
        }
        let step = s.speed * dt;
        if step * step > d2 {
            // The exe stores 2 as a 16-bit value at `+1`: state 2, sub 0.
            s.state = 2;
            s.sub = 0;
            s.pos = goal;
            return;
        }
        let dir = if d2 > 1e-12 { d / d2.sqrt() } else { Vec3::Y };
        s.pos += dir * step;
    }

    /// `0x00558D10`: each slot by its state (0 / 1 / 2), every frame.
    /// Original: 0x00558D10
    pub fn update(&mut self, dt: f32, raiden: Vec3) {
        for i in 0..3 {
            match self.slots[i].state {
                0 => self.state0(i),
                1 => self.state1(i, dt, raiden),
                2 => self.state2(i, dt),
                _ => {}
            }
        }
    }
}

/// The `+0x2100` effect timer (`0x005486C0`): kind (-1: off), `+0x2104` hold
/// frames and `+0x2108` lead-in frames. Set by the head-hit relay
/// (`0x0054AF90`); counts down only while the kind is set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FxTimer {
    pub kind: i32,
    pub hold: f32,
    pub lead: f32,
}

impl Default for FxTimer {
    fn default() -> Self {
        FxTimer { kind: -1, hold: -1.0, lead: -1.0 }
    }
}

impl FxTimer {
    /// Original: 0x005486C0 — returns true on the frame the effect slot
    /// `+0xDD0` ends (10 frames) and `+0xDCC` clears.
    pub fn tick(&mut self, dt: f32) -> bool {
        if self.kind == -1 {
            return false;
        }
        self.lead -= dt;
        if self.lead < 0.0 {
            self.hold -= dt;
        }
        if self.hold < 0.0 {
            *self = FxTimer::default();
            return true;
        }
        false
    }
}

/// `0x00547350`: the hit kinds `0x12`, `0x13`, `0x14` count as head hits
/// unless the hit-stop (`0x00AC82F0`) is running.
/// Original: 0x00547350
pub fn is_head_hit_kind(kind: i32, hit_stopped: bool) -> bool {
    matches!(kind, 0x12 | 0x13 | 0x14) && !hit_stopped
}

/// `0x00547120` (vt+0x54): the two (x, z) points `+0x1D50`..`+0x1D68` move by
/// the body's change of x / z since `+0x1E00` / `+0x1E08` (set by the foot
/// pass). Layout: `[x0, z0, x1, z1]`. The base update (`0x00ACEE90`) follows.
/// Original: 0x00547120
pub fn shift_path_points(p: &mut [f32; 4], now_xz: (f32, f32), prev_xz: (f32, f32)) {
    let dx = now_xz.0 - prev_xz.0;
    let dz = now_xz.1 - prev_xz.1;
    p[0] += dx;
    p[1] += dz;
    p[2] += dx;
    p[3] += dz;
}

/// A foot-down effect to spawn (`0x00557E00`): the ground ray runs from 1 m
/// above the bone to 5 m below it (`em0200_ray`, filter `0x1E`); a hit moves
/// the effect to the stage point, then the camera call (`0x20200`) follows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FootDown {
    /// `0x2B` (left foot) or `0x20` (right foot).
    pub bone: i16,
    pub from: Vec3,
    pub to: Vec3,
}

/// Hysteresis bytes `+0xE92` / `+0xE93`: a foot is "low" once its height has
/// been under 0.01; when it then rises over 0.09 the effect fires.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FootState {
    pub left_low: bool,
    pub right_low: bool,
}

impl FootState {
    pub const LOW: f32 = 0.01;
    pub const HIGH: f32 = 0.089999996;

    fn one(low: &mut bool, h: f32) -> bool {
        if !*low {
            if h < Self::LOW {
                *low = true;
            }
            false
        } else if h > Self::HIGH {
            *low = false;
            true
        } else {
            false
        }
    }

    /// Original: 0x00557E00 — heights of bones `0xE10` (left) and `0xE11`
    /// (right); returns which feet fire. (The exe measures the right foot
    /// through the inverse of RAY's matrix; the caller passes that height.)
    pub fn step(&mut self, left_h: f32, right_h: f32) -> (bool, bool) {
        (Self::one(&mut self.left_low, left_h), Self::one(&mut self.right_low, right_h))
    }

    /// The ground ray for a foot effect at bone position `p`.
    pub fn ray(bone: i16, p: Vec3) -> FootDown {
        FootDown { bone, from: p + Vec3::Y, to: p - Vec3::Y * 5.0 }
    }
}

/// `+0xE90`, run by `0x00551900`: the posture layer (unit `0x58` on layer 2,
/// 16 frames in, weight 0.7) shown while `+0xE88` is 1 or motion flag `0x35`
/// is set, faded (16 frames) once neither is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PostureLayer {
    pub state: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerOp {
    Play,
    Fade,
}

impl PostureLayer {
    /// Original: 0x00551900 (layer part).
    pub fn step(&mut self, asked: bool, flag35: bool) -> Option<LayerOp> {
        let mut op = None;
        if self.state == 0 {
            op = Some(LayerOp::Play);
            self.state = 1;
        }
        if self.state == 1 {
            if asked || flag35 {
                self.state = 2;
            }
        } else if self.state == 2 {
            op = Some(LayerOp::Fade);
            self.state = 3;
            if !asked && !flag35 {
                self.state = 0;
            }
        } else if self.state == 3 && !asked && !flag35 {
            self.state = 0;
        }
        op
    }
}

/// The inputs of `0x00547F50` (the roof body's look / lock point).
#[derive(Debug, Clone, Copy, Default)]
pub struct LockIn {
    pub action: u32,
    pub step: u32,
    pub bone6: Vec3,
    pub bone6_forward: Vec3,
    pub bone13: Vec3,
    pub bone13_x_axis: Vec3,
    /// Motion flag 10 set (`0x00A8C760(10)`).
    pub flag10: bool,
    pub raiden: Vec3,
    pub ray_y: f32,
    /// `+0x4A0` is 2 (the run).
    pub run_mode: bool,
    /// The current step id is `0x39` (`0x00A8CAB0`).
    pub step_is_0x39: bool,
    /// `+0x940`.
    pub flag940: bool,
}

/// `0x00547F50` (vt+0x208): the point the lock-on / camera aims at. Bone 6
/// minus 2 m (not under 21.5); actions 6 / 7 / 0xC: bone 6 + 1 m; action 8
/// with flag 10, or action 9 before step 2: 6 m along bone 0x13's x axis
/// from it (not under 21.5; the exe then compares **z** with Raiden's z + 5
/// and stores that into **y** — copied as is); in the run (mode 2): bone 6 +
/// 5 m (action 0x14: +1 in step 0x39, else −5) plus 30 m along bone 6's
/// forward in x / z (10 m when Raiden is not 70 m above RAY, 0 in action
/// 0x14 with `+0x940`). Not ported: the final transform by RAY's own matrix
/// the exe adds (an operand the listing does not show; *inferred* neutral).
/// Original: 0x00547F50
pub fn lock_point(i: &LockIn) -> Vec3 {
    let mut p = i.bone6;
    p.y = (p.y - 2.0).max(21.5);
    if i.action == 0xC || i.action == 6 || i.action == 7 {
        p = i.bone6;
        p.y += 1.0;
    }
    let off13 = |p: &mut Vec3| {
        *p = i.bone13_x_axis * 6.0 + i.bone13;
        if p.y < 21.5 {
            p.y = 21.5;
        }
        let z5 = i.raiden.z + 5.0;
        if p.z < z5 {
            p.y = z5;
        }
    };
    if i.action == 8 && i.flag10 {
        off13(&mut p);
    }
    if i.action == 9 && i.step < 2 {
        off13(&mut p);
    }
    if i.run_mode {
        p = i.bone6;
        p.y += 5.0;
        if i.action == 0x14 {
            p.y += if i.step_is_0x39 { 1.0 } else { -5.0 };
        }
        let mut ahead = 30.0;
        if i.raiden.y < i.ray_y + 70.0 {
            ahead = 10.0;
        }
        if i.action == 0x14 && i.flag940 {
            ahead = 0.0;
        }
        p.x += i.bone6_forward.x * ahead;
        p.z += i.bone6_forward.z * ahead;
    }
    p
}

/// Commands the roof body gives the boss module (events, objects, effects).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RoofCmd {
    /// An event camera (`0x00551B80` / `0x00551BF0` / `0x00E015D0`): the
    /// helper id on Raiden, mode, and the point when given.
    Camera { id: u32, mode: u32, at: Option<Vec3> },
    /// A hit object on the model (`0x00AD09E0`, type 6): kind, damage, level,
    /// power, and the id word `0xA00`. `on` false removes it.
    HitObject { on: bool, kind: u32, damage: i32, level: u32, power: u32 },
    /// A foot-down effect (see [`FootDown`]).
    FootDown(FootDown),
    /// `0x00558280`: remove every object of this id.
    RemoveObjects(u32),
    /// An object made / removed by id (`0x00A82090`; `0x2020C` is
    /// `Em020A Head`).
    Object { id: u32, create: bool },
    /// Action 0x19 in region `0x14` asks the arm's action `n` (`0x00A8CAF0`).
    ArmAction(u32),
}

/// The roof body's extra state (`Ray::roof`).
#[derive(Debug, Clone, Default)]
pub struct RoofWork {
    pub pool: HeadPool,
    pub fx: FxTimer,
    pub foot: FootState,
    pub layer: PostureLayer,
    pub path_pts: [f32; 4],
    pub cmds: Vec<RoofCmd>,
    /// A hit object (`+0x15F0`) is on the model.
    pub hit_obj: bool,
    /// Damage values `+0x20D8` / `+0x20DC` (set by Raiden's cut events).
    pub damage: [i32; 2],
    /// `+0x940`: Raiden's invulnerability seen by action 3 / 4.
    pub target_invuln: bool,
    /// Raiden's `vtable +0x1FC` answered true this frame (set by the boss
    /// module; the method's name is not known).
    pub target_flag_1fc: bool,
    /// `+0xE88`: the posture layer is asked this frame (cleared by the tail).
    pub layer_ask: bool,
    /// `+0x1634`: the `+0x1630` meshes stay shown; `+0x20E0`.
    pub meshes_shown: bool,
    pub flag_20e0: bool,
    /// `+0x2260`: a cut hit landed during the head-down (the hit record's
    /// `+0x94`, as RAY01's `+0x21B0` in `0x00AFC7E0`; *inferred* for
    /// `Em020a`, its setter is not traced): the part effect starts.
    pub camera_ready: bool,
    /// Bits the exe ORs into the global `DAT_01B77CD4` (4: head, 0x40: left arm).
    pub global_bits: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_arms_first_free_slot_and_flies_to_raiden() {
        let mut p = HeadPool::default();
        assert_eq!(p.arm(Vec3::new(309.17, 21.0, 103.27), 0.2), Some(0));
        assert_eq!(p.arm(Vec3::ZERO, 1.0), Some(1));
        assert!(!p.any_armed_hit());
        let r = Vec3::new(310.0, 20.0, 110.0);
        for _ in 0..200 {
            p.update(1.0, r);
        }
        // Slot 0 reached Raiden + 1.3 m and keeps cycling state 1 <-> 2.
        assert!((p.slots[0].pos - (r + Vec3::new(0.0, 1.3, 0.0))).length() < 0.01);
    }

    #[test]
    fn hit_window_lasts_fifteen_frames() {
        let mut p = HeadPool::default();
        p.arm(Vec3::new(0.0, 1.3, 0.0), 1.0);
        p.update(1.0, Vec3::ZERO); // first frame of state 1
        p.update(1.0, Vec3::ZERO); // distance 0: stays (no arrival test)
        assert_eq!(p.slots[0].state, 1);
        p.slots[0].pos = Vec3::new(0.0, 1.3, 0.5);
        p.update(1.0, Vec3::ZERO); // step 1.0 > 0.5: lands, state 2
        assert_eq!(p.slots[0].state, 2);
        p.update(1.0, Vec3::ZERO);
        assert!(p.any_armed_hit());
        let mut n = 1;
        while p.slots[0].on_raiden {
            p.update(1.0, Vec3::ZERO);
            n += 1;
        }
        assert_eq!(n, 16);
        assert_eq!(p.slots[0].state, 1);
    }

    #[test]
    fn reset_clears_and_stops_effects() {
        let mut p = HeadPool::default();
        p.arm(Vec3::ZERO, 0.2);
        p.reset();
        assert!(!p.slots[0].armed);
        assert_eq!(p.fx.iter().filter(|f| matches!(f, SlotFx::Stop(_, 10))).count(), 3);
    }

    #[test]
    fn effect_timer_counts_lead_then_hold() {
        let mut t = FxTimer { kind: 0xC, hold: 3.0, lead: 2.0 };
        let mut n = 0;
        while !t.tick(1.0) {
            n += 1;
            assert!(n < 20);
        }
        assert_eq!(t, FxTimer::default());
        assert!(!FxTimer::default().tick(1.0));
    }

    #[test]
    fn head_hit_kinds() {
        assert!(is_head_hit_kind(0x13, false));
        assert!(!is_head_hit_kind(0x13, true));
        assert!(!is_head_hit_kind(0x15, false));
    }

    #[test]
    fn path_points_follow_the_body() {
        let mut p = [1.0, 2.0, 3.0, 4.0];
        shift_path_points(&mut p, (10.0, 20.0), (8.0, 17.0));
        assert_eq!(p, [3.0, 5.0, 5.0, 7.0]);
    }

    #[test]
    fn feet_fire_when_rising_over_the_high_mark() {
        let mut f = FootState::default();
        assert_eq!(f.step(0.5, 0.5), (false, false));
        assert_eq!(f.step(0.0, 0.5), (false, false));
        assert_eq!(f.step(0.05, 0.0), (false, false));
        assert_eq!(f.step(0.1, 0.05), (true, false));
        assert_eq!(f.step(0.1, 0.2), (false, true));
        let r = FootState::ray(0x2B, Vec3::new(1.0, 10.0, 2.0));
        assert_eq!((r.from.y, r.to.y), (11.0, 5.0));
    }

    #[test]
    fn posture_layer_plays_then_fades() {
        let mut l = PostureLayer::default();
        assert_eq!(l.step(false, false), Some(LayerOp::Play));
        assert_eq!(l.step(false, false), None);
        assert_eq!(l.step(true, false), None);
        assert_eq!(l.step(true, false), Some(LayerOp::Fade));
        assert_eq!(l.step(true, false), None);
        assert_eq!(l.step(false, false), None);
        assert_eq!(l.state, 0);
    }

    #[test]
    fn lock_point_rules() {
        let mut i = LockIn { bone6: Vec3::new(1.0, 30.0, 2.0), bone6_forward: Vec3::Z, ..Default::default() };
        assert_eq!(lock_point(&i), Vec3::new(1.0, 28.0, 2.0));
        i.bone6.y = 22.0;
        assert_eq!(lock_point(&i).y, 21.5);
        i.action = 6;
        assert_eq!(lock_point(&i).y, 23.0);
        i.action = 0;
        i.run_mode = true;
        i.raiden.y = 0.0;
        i.ray_y = 0.0;
        assert_eq!(lock_point(&i), Vec3::new(1.0, 27.0, 12.0));
        i.raiden.y = 100.0;
        assert_eq!(lock_point(&i).z, 32.0);
    }
}
