//! `Em0010DebrisActor` and `Em0010DebrisTest` (`0x005E3FC0`..`0x005E7680`,
//! "Blade engine: Enemy debris"): the decision logic of the enemy body-part
//! piece that rides a motion before it falls loose, and of the breakable
//! box test object.
//!
//! The port's enemy pieces run through the `BehaviorDebrisObject` path
//! ([`super::debris`], [`super::debris_object`]); the motion-riding actor
//! itself (its model work `+0x588`, the hit-part body `+0x7B4` and the
//! signal slot `+0x8F4`) is not spawned yet. The pure parts are here so the
//! actor can be assembled from them; the field names follow the exe offsets.

use bevy::math::{Vec3, Vec4};

/// Object id of the soldier's main piece (`+0x4B4` == 0x20010).
pub const SOLDIER_PIECE: u32 = 0x20010;
/// The Gekko core piece.
pub const GEKKO_CORE: u32 = 0x20030;
/// `0x005E6620` / `0x005E6A30`: the pieces that explode on their clock.
pub const EXPLOSIVE_IDS: [u32; 7] = [0x40050, 0x20030, 0xD006F, 0xD0080, 0xD0082, 0xD0084, 0xD0085];
/// `0x005E6A30`: the hit-part ids the soldier piece registers.
pub const SOLDIER_HIT_PARTS: [u32; 8] =
    [0xA0006, 0xB0007, 0xC0008, 0xD0009, 0x13000F, 0x140010, 0x150011, 0x160012];
/// `0x005E69D0`: the model-work signal that explodes the piece.
pub const EXPLOSION_SIGNAL: u32 = 0x1E;
/// `0x005E6620`: seconds after the explosion before the piece is removed.
pub const REMOVE_AFTER_EXPLODE: f32 = 7.0;
/// `0x005E6620`: the fade starts at this clock and the piece goes at 3.
pub const FADE_START: f32 = 2.0;
/// `0x005E6620`: removal clock of the non-explosive pieces.
pub const FADE_END: f32 = 3.0;
/// `0x005E6620`: alpha at or under which the piece is hidden.
pub const HIDE_ALPHA: f32 = 0.3;
/// `0x005E6620`: per-frame step of the `_DEB` mesh fade (1 / 90).
pub const DEB_FADE_STEP: f32 = 0.011_111_111;
/// `0x005E6620`: the cut-normal push per frame and its frame limit.
pub const NORMAL_PUSH: f32 = -0.000_625_000_04;
pub const NORMAL_PUSH_FRAMES: f32 = 60.0;
/// `0x005E5760`: fall motions (`DAT_01644278`, `01644B9C`, `01644BAC`, `01644BA4`).
pub const MOTION_FALL: &str = "41b0";
pub const MOTION_FALL_SIDE: &str = "41b1";
pub const MOTION_FALL_FRONT: &str = "41b2";
pub const MOTION_FALL_BACK: &str = "41b3";
/// `0x005E5760`: the mirror flag of the side fall.
pub const MIRROR: u32 = 0x40;

/// Is `id` one of the clock-exploding pieces.
pub fn is_explosive(id: u32) -> bool {
    EXPLOSIVE_IDS.contains(&id)
}

/// Original: 0x005E46D0 (mean cut-face normal of an enemy piece): the mean of
/// every face's normal (all four lanes, faces with a zero normal included),
/// the xyz normalised when its length is positive; a zero mean stays zero and
/// a non-finite one becomes (0, 1, 0).
pub fn mean_cut_normal(normals: &[Vec4]) -> Vec4 {
    let mut m = normals.iter().copied().sum::<Vec4>();
    if !normals.is_empty() {
        m /= normals.len() as f32;
    }
    let v = m.truncate();
    if v == Vec3::ZERO {
        return m;
    }
    let l2 = v.length_squared();
    if l2 > 0.0 {
        // inferred: 0x00DDF460 normalises the xyz and keeps w.
        (v / l2.sqrt()).extend(m.w)
    } else {
        Vec4::new(0.0, 1.0, 0.0, m.w)
    }
}

/// `0x005E6520`'s effect and sound choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExplodeFx {
    /// `0x004039A0` effect kind.
    pub effect: u8,
    /// The sound posted at the piece.
    pub se: Option<&'static str>,
}

/// Original: 0x005E6520 (enemy debris explode): the Gekko core plays
/// `em0030_se_dmg_exp_s` with effect 3, id 0x40050 effect 11, the rest 10.
/// The caller then sets `+0x8EC`, spawns the class explosion (`0x00E00B40` →
/// `0x00A8C930`) at the body's position (else `+0x40`), hides the piece and
/// turns its shadow off (`+0x364` bit 22, `+0x370` → 1).
pub fn explode_fx(id: u32) -> ExplodeFx {
    match id {
        GEKKO_CORE => ExplodeFx { effect: 3, se: Some("em0030_se_dmg_exp_s") },
        0x40050 => ExplodeFx { effect: 11, se: None },
        _ => ExplodeFx { effect: 10, se: None },
    }
}

/// Original: 0x005E69D0 (`ExplosionSlot` callback): signal 0x1E from a
/// model work whose `+0xB0` matches the owner's work (`+0x588`, 0 without)
/// explodes the piece.
pub fn slot_fires(signal: u32, sender_work: Option<u32>, own_work: Option<u32>) -> bool {
    signal == EXPLOSION_SIGNAL && sender_work.is_some() && sender_work == Some(own_work.unwrap_or(0))
}

/// What the life step asks of the actor this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LifeOut {
    pub explode: bool,
    pub remove: bool,
    /// Alpha for every mesh of the piece and its children.
    pub alpha: Option<f32>,
    /// Hide (vfunc +0xC8(0)) and make the body inactive (`0x00917560`).
    pub hide: bool,
    /// Alpha for the `_DEB` meshes, and whether they lose visibility bit 0.
    pub deb_alpha: Option<f32>,
    pub deb_hide: bool,
    /// Velocity push (vfunc +0x70): the mean cut normal × [`NORMAL_PUSH`].
    pub push: Option<Vec4>,
}

/// The `0x005E6620` state of an `Em0010DebrisActor`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmDebrisLife {
    pub id: u32,
    /// `+0x884`: clock in seconds (world rate × motion rate).
    pub clock: f32,
    /// `+0x88C`: free of its motion.
    pub loose: bool,
    /// `+0x8EC`: exploded.
    pub exploded: bool,
    /// `+0x8F0`: explode clock (3 + rand(0..10) × 0.1 s).
    pub explode_at: f32,
    /// `+0x8D4` / `+0x8D0`: the `_DEB` mesh fade.
    pub deb_fade: bool,
    pub deb_alpha: f32,
    /// `+0x8C4` / `+0x8C8` / `+0x8CC`: the cut-normal push.
    pub push_on: bool,
    pub push_frames: f32,
    pub push_done: bool,
}

impl EmDebrisLife {
    /// Original: 0x005E6A30 (the state words cleared at startup; `+0x8D0` = 1).
    /// `explode_roll` is the startup roll in 0..=10 (`+0x8F0` = 3 + roll × 0.1).
    pub fn new(id: u32, explode_roll: u32) -> Self {
        EmDebrisLife {
            id,
            clock: 0.0,
            loose: false,
            exploded: false,
            explode_at: 3.0 + explode_roll as f32 * 0.1,
            deb_fade: false,
            deb_alpha: 1.0,
            push_on: false,
            push_frames: 0.0,
            push_done: false,
        }
    }

    /// Original: 0x005E6620 (`Em0010DebrisActor` +0x4C life, after the base
    /// `0x00A8B7F0`). `rate` is world rate × motion rate (`0x00A92FF0` ×
    /// `0x00A93060`), `world_rate` the world rate alone. `culled` is the
    /// base object's off-screen removal test (`+0x890`, `+0x470`, `+0x471`,
    /// `+0x472` bit 7) used while the piece still rides its motion.
    /// `riding` is `+0x8F8`, `normal` the mean cut normal (`None` without
    /// cut faces).
    pub fn step(&mut self, rate: f32, world_rate: f32, culled: bool, riding: bool, normal: Option<Vec4>) -> LifeOut {
        let mut o = LifeOut::default();
        if !self.loose {
            o.remove = culled;
        } else if is_explosive(self.id) {
            self.clock += rate;
            if self.explode_at <= self.clock && !self.exploded {
                o.explode = true;
                self.exploded = true;
            }
            o.remove = self.clock >= self.explode_at + REMOVE_AFTER_EXPLODE;
        } else {
            self.clock += rate;
            if FADE_START <= self.clock {
                let mut a = 1.0 - (self.clock - FADE_START);
                if a >= 1.0 {
                    a = 1.0;
                } else if a <= HIDE_ALPHA {
                    o.hide = true;
                }
                o.alpha = Some(a);
            }
            o.remove = self.clock >= FADE_END;
        }
        if self.deb_fade {
            self.deb_alpha -= DEB_FADE_STEP;
            if self.deb_alpha <= 0.0 {
                o.deb_hide = true;
                self.deb_alpha = 0.0;
            }
            o.deb_alpha = Some(self.deb_alpha);
        }
        if self.push_on && riding {
            if let Some(n) = normal {
                self.push_frames += world_rate;
                if self.push_frames <= NORMAL_PUSH_FRAMES {
                    o.push = Some(n * NORMAL_PUSH);
                } else {
                    self.push_done = true;
                }
            }
        }
        o
    }
}

/// A motion request of the fall (`0x00AA4940(name, 0, 0.1, 1.0, flags, -1, 1.0)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FallMotion {
    pub name: &'static str,
    pub flags: u32,
}

/// Original: 0x005E5760 (kind 0 of the soldier piece, once free with a body):
/// the fall motions requested in order (the last one plays). `side` and
/// `front` are the player direction (from the piece, normalised, (0, 1, 0)
/// when equal) dotted with the piece's axes `0x00A925A0` / `0x00A92640`;
/// `face_b` the first cut face's normal dotted with the second axis;
/// `player_busy` the player's `+0x2678`; `parts` the hit-body parts' kinds
/// (`+0xA0` of each bone record, 0xFFFF without one).
pub fn fall_motions(side: f32, front: f32, face_b: f32, player_busy: bool, parts: &[u16]) -> Vec<FallMotion> {
    let by_side = if side <= 0.0 { MOTION_FALL_BACK } else { MOTION_FALL_FRONT };
    let plain = |name| FallMotion { name, flags: 0 };
    if player_busy {
        return vec![plain(by_side)];
    }
    // PTR_0163B564 is 0.0.
    let mirror = if front > 0.5 || (front >= -0.5 && face_b > 0.0) { 0 } else { MIRROR };
    let mut out = vec![FallMotion { name: MOTION_FALL_SIDE, flags: mirror }];
    let mut limbs = false;
    let mut core = false;
    for &k in parts {
        match k {
            0..=2 => {
                core = true;
                break;
            }
            0x10..=0x12 | 0x14..=0x16 => limbs = true,
            _ => {}
        }
        if !limbs {
            break;
        }
    }
    if !core {
        out.push(plain(by_side));
    }
    if !limbs {
        out.push(plain(MOTION_FALL));
    }
    out
}

/// Original: 0x005E5760 (kind 1): past half the motion the piece plays the
/// plain fall and enters the world; before that it is pushed along its first
/// cut face's normal × −0.01 (y ≥ 0) or × 0.01.
pub fn kind1_push(frame: f32, face_n: Vec4) -> Option<Vec4> {
    if frame > 0.5 {
        None
    } else if face_n.y >= 0.0 {
        Some(face_n * -0.01)
    } else {
        Some(face_n * 0.01)
    }
}

/// Original: 0x005E5760 (kind 2): the linear (`0x0091AB40`) and angular
/// (`0x0091AC60`) impulses from the first cut face's normal `n` and the body
/// value `m` (`0x00916DE0`, inferred the mass). `work_kind2` is the shared
/// work's kind == 2, `roll` a uniform value in [0, 2) (`0x00DDE300(0, 2)`).
pub fn kind2_impulses(n: Vec4, m: f32, work_kind2: bool, roll: f32) -> (Vec4, Vec4) {
    if work_kind2 {
        let mut s = roll - 1.0;
        if s == 0.0 {
            s = 0.1;
        }
        (n * m, n * m * s)
    } else {
        let lin = Vec4::new(n.x * 2.0 * m, n.y * 2.0 * m + m * 2.0, n.z * 2.0 * m, n.w * 2.0 * m);
        (lin, n * m * 10.0)
    }
}

/// Original: 0x005E5760 (kind 3): the piece settles (`+0x8E4`) once its
/// motion is within 4.1666665 frames of the end and the body value is under 0.5.
pub fn kind3_settled(frame: f32, end: f32, m: f32) -> bool {
    frame > end - 4.166_666_5 && m < 0.5
}

/// Original: 0x005E5760 (tail): the motion is over (end ≤ frame, −1 each
/// without a motion): the body goes dynamic (`0x0091C6C0(4)`), `+0x888` = 0
/// and the piece is loose (`+0x88C`).
pub fn motion_over(frame: f32, end: f32) -> bool {
    end <= frame
}

/// Original: 0x005E7680 (activation, no contact): the soldier piece's kind
/// from |y| of the mean cut normal: ≥ 0.8 → 0, < 0.3 → 2, else 1; the shared
/// work's kind set forces 2. With contact it is kind 3 and the motion restarts
/// rand(5..15) frames later when the work has more than one entry.
pub fn activation_kind(normal: Vec4, work_kind_set: bool) -> i32 {
    let ny = normal.y.abs();
    let k = if ny >= 0.8 {
        0
    } else if ny < 0.3 {
        2
    } else {
        1
    };
    if work_kind_set {
        2
    } else {
        k
    }
}

/// `0x005E4B60`'s carried motion: frame + rate / 60 (−1 without a motion).
pub fn carried_frame(frame: Option<f32>, rate: f32) -> f32 {
    rate * 0.016_666_668 + frame.unwrap_or(-1.0)
}

/// `0x005E4B60`: the work kind after a reset (1 → 2, else 1).
pub fn carried_kind(kind: i32) -> i32 {
    if kind == 1 {
        2
    } else {
        1
    }
}

/// `Em0010DebrisTest` `+0xA78` flags.
pub mod test_flags {
    /// `0x005E41B0`: set at startup.
    pub const STARTED: u32 = 1 << 31;
    /// A break with a debris burst at the model (`0x00A82090`).
    pub const BURST: u32 = 1 << 29;
    /// Break requested.
    pub const BREAK: u32 = 1 << 27;
    /// Broken: the removal timer `+0xA70` runs.
    pub const BROKEN: u32 = 1 << 26;
}

/// The box that links the next object on break (`0x005E6080`).
pub const LINK_BOX: u32 = 0x110E_0110;
pub const LINK_TARGET: u32 = 0x110F_0127;
pub const LINK_RADIUS: f32 = 1000.0;
/// `0x005E6080`: fade of effect 10 when the box breaks.
pub const BREAK_FX_FADE: f32 = 240.0;

/// Original: 0x005E6080: the break sound of boxes 0x110EB000..4.
pub fn break_se(id: u32) -> Option<&'static str> {
    Some(match id {
        0x110E_B000 => "Play_HAKO_bhb000_se_Break00",
        0x110E_B001 => "Play_HAKO_bhb001_se_Break00",
        0x110E_B002 => "Play_HAKO_bhb002_se_Break00",
        0x110E_B003 => "Play_HAKO_bhb003_se_Break00",
        0x110E_B004 => "Play_HAKO_bhb004_se_Break00",
        _ => return None,
    })
}

/// What `0x005E6080` does this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TestBreak {
    /// Run the base `0x00AA14B0`.
    pub base: bool,
    pub hide_child: bool,
    pub se: Option<&'static str>,
    pub burst: bool,
    pub link: bool,
}

/// `Em0010DebrisTest` state (`+0xA70` timer, `+0xA78` flags, `+0xA84` broke).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DebrisTest {
    pub id: u32,
    pub flags: u32,
    pub timer: f32,
    pub broke: bool,
}

impl DebrisTest {
    /// Original: 0x005E41B0 (startup after the base `0x00AA94C0`).
    pub fn start(&mut self) {
        self.flags |= test_flags::STARTED;
        self.timer = 0.0;
    }

    /// Original: 0x005E4E90 (update after the base `0x00A99040`): true when
    /// the broken box's timer ran out (delete).
    pub fn update(&mut self, world_rate: f32) -> bool {
        if self.flags & test_flags::BROKEN == 0 {
            return false;
        }
        self.timer -= world_rate;
        self.timer < 0.0
    }

    /// Original: 0x005E6080 (+0x48): the break edge.
    pub fn break_step(&mut self, fx10_on: bool) -> TestBreak {
        let mut o = TestBreak::default();
        if self.flags & test_flags::BROKEN != 0 {
            return o;
        }
        o.base = true;
        if self.flags & test_flags::BREAK == 0 {
            return o;
        }
        self.flags = (self.flags & !test_flags::BREAK) | test_flags::BROKEN;
        o.hide_child = true;
        if fx10_on {
            self.timer = BREAK_FX_FADE;
        }
        o.se = break_se(self.id);
        o.burst = self.flags & test_flags::BURST != 0;
        o.link = self.id == LINK_BOX;
        o
    }

    /// Original: 0x005E6290 (+0x34 break): after the request it hides and
    /// sets `+0xA84`.
    pub fn broken(&mut self) {
        self.broke = true;
    }

    /// Original: 0x005E4EE0 (+0x50): once `+0xA84` (unless `+0xB28`) the
    /// process flag is raised; returns whether it was.
    pub fn post(&mut self, b28: bool) -> bool {
        if self.broke && !b28 {
            self.broke = false;
            return true;
        }
        false
    }
}

/// `0x005E6290`'s spawn request (`0x00D73030`, object 5 via `0x00602CB0`).
pub mod break_request {
    pub const KIND: u32 = 0x18A;
    pub const A: u32 = 50;
    pub const B: u32 = 100;
    pub const C: u32 = 500;
    pub const BYTE_11: u8 = 7;
    pub const OBJECT: u32 = 5;
    pub const EFFECT: u32 = 0xB;
    pub const RATE: f32 = 1.666_666_6;
    pub const BURST: (f32, f32, f32) = (0.1, 4.0, 0.25);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mean_normal_cases() {
        assert_eq!(mean_cut_normal(&[]), Vec4::ZERO);
        let n = mean_cut_normal(&[Vec4::new(2.0, 0.0, 0.0, 1.0), Vec4::new(0.0, 0.0, 0.0, 3.0)]);
        assert_eq!(n, Vec4::new(1.0, 0.0, 0.0, 2.0));
        assert_eq!(mean_cut_normal(&[Vec4::new(f32::NAN, 0.0, 0.0, 0.0)]).y, 1.0);
    }

    #[test]
    fn explode_choice() {
        assert_eq!(explode_fx(0x20030).effect, 3);
        assert_eq!(explode_fx(0x40050).effect, 11);
        assert_eq!(explode_fx(0x20010), ExplodeFx { effect: 10, se: None });
        assert!(slot_fires(0x1E, Some(0), None));
        assert!(!slot_fires(0x1D, Some(0), None));
    }

    #[test]
    fn explosive_clock() {
        let mut l = EmDebrisLife::new(0x20030, 0);
        l.loose = true;
        let mut fired = 0;
        for _ in 0..(3 * 60 + 1) {
            if l.step(1.0 / 60.0, 1.0, false, false, None).explode {
                fired += 1;
            }
        }
        assert_eq!(fired, 1);
        l.clock = 9.99;
        assert!(l.step(0.02, 1.0, false, false, None).remove);
    }

    #[test]
    fn fade_and_remove() {
        let mut l = EmDebrisLife::new(0x20010, 0);
        assert!(l.step(1.0, 1.0, true, false, None).remove);
        l.loose = true;
        l.clock = 2.5;
        let o = l.step(0.25, 1.0, false, false, None);
        assert!((o.alpha.unwrap() - 0.25).abs() < 1e-6 && o.hide && !o.remove);
        assert!(l.step(0.25, 1.0, false, false, None).remove);
    }

    #[test]
    fn falls() {
        let m = fall_motions(1.0, 0.9, 0.0, false, &[0x10, 0x11]);
        assert_eq!(m.last().unwrap().name, MOTION_FALL_FRONT);
        let m = fall_motions(-1.0, 0.0, -1.0, false, &[1]);
        assert_eq!(m, vec![FallMotion { name: MOTION_FALL_SIDE, flags: MIRROR }, FallMotion { name: MOTION_FALL, flags: 0 }]);
        assert_eq!(fall_motions(-1.0, 0.0, 0.0, true, &[]), vec![FallMotion { name: MOTION_FALL_BACK, flags: 0 }]);
        assert_eq!(activation_kind(Vec4::new(0.0, -0.9, 0.0, 0.0), false), 0);
        assert_eq!(activation_kind(Vec4::new(0.0, 0.5, 0.0, 0.0), false), 1);
        assert_eq!(activation_kind(Vec4::new(0.0, 0.1, 0.0, 0.0), false), 2);
    }

    #[test]
    fn test_box() {
        let mut t = DebrisTest { id: 0x110E_B002, flags: test_flags::BREAK | test_flags::BURST, ..Default::default() };
        let o = t.break_step(true);
        assert_eq!(o.se, Some("Play_HAKO_bhb002_se_Break00"));
        assert!(o.burst && !o.link && t.timer == 240.0);
        assert!(!t.update(239.0) && t.update(2.0));
        assert_eq!(carried_kind(1), 2);
        assert!((carried_frame(None, 60.0) - 0.0).abs() < 1e-6);
    }
}
