//! The soldier's limbless modes: `Em0010_setWait` (`0x00B45C60`) goes to the
//! legless actions `0x6000x` when `+0x1744` is 1 and to the armless ones
//! `0x5000x` when it is 2 (the cut reactions `0xA001A..` set it). A soldier
//! that lost its legs lies and crawls, fires from the ground or slashes at
//! what comes near; one that lost an arm does the same on the spot. The
//! thinks are `0x00B51FC0` (legless dispatcher) and `0x00B52090` (armless).
//!
//! The end of a unit is `loop_done` (`0x00A94CE0` on layer 0; for the units the
//! map marks looping, one round: *inferred*).
//!
//! The give-up test `0x00B34F30` (-> `0xB000A`) and the legless knock-backs
//! `0x6000B..0x60012` are in `knockback.rs`.
//!
//! Not ported: the armoured variants (`+0x4B0` 0x20170: `0x576` / `0x577`,
//! `0x1001A`; not R-00's family), the event-camera shake of a shot
//! (`0x00EAA6E0`), and the bit `+0xDD4` 0x40000000 (the weapon arm is lost;
//! ours: no weapon, `weapons[0]` = 0 after `cut_reaction_for`).
use super::*;

const DEG: f32 = std::f32::consts::PI / 180.0;

/// The limbless state of a soldier.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LimbState {
    /// `+0x1744`: 0 whole, 1 legless, 2 armless.
    pub mode: u8,
    /// `+0xDD4` bit 0x20000: a leg cut of kind 8 / 9 (units `0x49x`); read
    /// together with the last cut kind (`+0xDC8`).
    pub leg89: bool,
    /// `+0x1748` bit 1: the mirrored side (the left arm, cut kind 7;
    /// *inferred* from the kind that sets it).
    pub arm_mirror: bool,
}

/// What the limbless thinks read: the target values `+0xA8C` (distance
/// squared), `+0xAA0` (angle off the front), `+0xA9C` (signed) and the
/// soldier's own.
#[derive(Debug, Clone, Copy)]
pub struct Sense {
    /// `+0x13DC` with the weapon arm whole (1 blade, 2 rifle, else 0).
    pub weapon: i32,
    pub dist2: f32,
    pub abs_yaw: f32,
    pub rel_yaw: f32,
    pub leg89: bool,
    /// `+0x920` below 0 (the 60-frame hold of a wait is over).
    pub hold_over: bool,
    /// `+0x1088` at or below 0 (the exe's value counts on below 0; ours
    /// stops at 0).
    pub ready: bool,
    /// `+0x196C`.
    pub line_blocked: bool,
    /// `+0x1748` bit 1.
    pub mirror: bool,
}

/// Original: 0x00B49270 (side turns)
///
/// Beyond +-30 deg (+-50 deg for leg kinds 8 / 9); the later request wins.
fn legless_turn(s: &Sense) -> Option<u32> {
    let lim = if s.leg89 { 50.0 * DEG } else { 30.0 * DEG };
    let mut r = None;
    if s.rel_yaw > lim {
        r = Some(action::LEGLESS_TURN_POS);
    }
    if s.rel_yaw < -lim {
        r = Some(action::LEGLESS_TURN_NEG);
    }
    r
}

/// Original: 0x00B49270 (legless wait think)
///
/// Crawl beyond 2 m once the hold is over, then the blade within 3 m / 45 deg
/// or the rifle's aim within 3 m / 30 deg, then the turns (the last wins).
/// The exe skips all of these while `+0xDD8` has bit 0x2000000 (an event
/// hold set elsewhere on the soldier; not modelled for R-00's limbless soldiers).
pub fn legless_wait_choice(s: &Sense) -> Option<u32> {
    let mut r = None;
    if s.dist2 > 4.0 && s.hold_over {
        r = Some(action::LEGLESS_CRAWL);
    }
    if s.weapon == 1 && s.dist2 < 9.0 && s.abs_yaw < 45.0 * DEG {
        r = Some(action::LEGLESS_MELEE);
    }
    if s.weapon == 2 && s.dist2 < 9.0 && s.abs_yaw < 30.0 * DEG {
        r = Some(action::LEGLESS_AIM);
    }
    legless_turn(s).or(r)
}

/// Original: 0x00B49500 (legless crawl think)
///
/// The rifle's range is 10 m here, and within 2 m the crawl stops.
pub fn legless_crawl_choice(s: &Sense) -> Option<u32> {
    if s.weapon == 1 && s.dist2 < 9.0 && s.abs_yaw < 45.0 * DEG {
        return Some(action::LEGLESS_MELEE);
    }
    if s.weapon == 2 && s.dist2 < 100.0 && s.abs_yaw < 30.0 * DEG {
        return Some(action::LEGLESS_AIM);
    }
    if s.dist2 < 4.0 {
        return Some(action::LEGLESS_WAIT);
    }
    legless_turn(s)
}

/// Original: 0x00B49740 (legless rifle think)
///
/// With the attack timer over: fire within 10 m and 30 deg (45 deg for leg
/// kinds 8 / 9) with a clear line; beyond 11 m or 31 deg (46 deg) the step
/// back.
pub fn legless_rifle_choice(s: &Sense) -> Option<u32> {
    if !s.ready || s.weapon != 2 {
        return None;
    }
    let (fire, back) = if s.leg89 { (45.0 * DEG, 46.0 * DEG) } else { (30.0 * DEG, 31.0 * DEG) };
    let mut r = None;
    if s.dist2 < 100.0 && s.abs_yaw < fire && !s.line_blocked {
        r = Some(action::LEGLESS_FIRE);
    }
    if s.dist2 > 121.0 || s.abs_yaw >= back {
        r = Some(action::LEGLESS_BACK);
    }
    r
}

/// Original: 0x00B4A4B0 (armless wait think)
///
/// A weapon that cannot be used (the arm gone, the mirrored side) leaves
/// only the unarmed strike within 2 m.
pub fn armless_wait_choice(s: &Sense) -> Option<u32> {
    let mut r = None;
    if s.dist2 > 2.25 && s.hold_over {
        r = Some(action::ARMLESS_CRAWL);
    }
    if s.abs_yaw > 90.0 * DEG {
        r = Some(action::ARMLESS_CRAWL);
    }
    let blade = s.weapon == 1 && !s.mirror;
    let rifle = s.weapon == 2 && !s.mirror;
    if blade {
        if s.dist2 < 9.0 && s.abs_yaw < 45.0 * DEG {
            return Some(action::ARMLESS_MELEE);
        }
    } else {
        if !rifle {
            return if s.dist2 >= 4.0 { r } else { Some(action::ARMLESS_STRIKE) };
        }
        if s.dist2 < 100.0 && s.abs_yaw < 100.0 * DEG {
            return Some(action::ARMLESS_AIM);
        }
    }
    Some(action::ARMLESS_CRAWL)
}

/// Original: 0x00B4A7A0 (armless crawl think)
pub fn armless_crawl_choice(s: &Sense) -> Option<u32> {
    let blade = s.weapon == 1 && !s.mirror;
    let rifle = s.weapon == 2 && !s.mirror;
    if blade {
        if s.dist2 < 9.0 && s.abs_yaw < 45.0 * DEG {
            return Some(action::ARMLESS_MELEE);
        }
    } else if rifle {
        if s.dist2 < 100.0 && s.abs_yaw < 45.0 * DEG {
            return Some(action::ARMLESS_AIM);
        }
    } else if s.dist2 < 4.0 {
        return Some(action::ARMLESS_STRIKE);
    }
    None
}

/// Original: 0x00B4AA00 (armless rifle think)
pub fn armless_rifle_choice(s: &Sense) -> Option<u32> {
    if !s.ready || s.weapon != 2 || s.mirror {
        return None;
    }
    let mut r = None;
    if s.dist2 < 100.0 && s.abs_yaw < 45.0 * DEG && !s.line_blocked {
        r = Some(action::ARMLESS_FIRE);
    }
    if s.dist2 > 121.0 || s.abs_yaw >= 46.0 * DEG {
        r = Some(action::ARMLESS_BACK);
    }
    r
}

/// A leg-kind variant of a legless unit: `(base, kind 8, kind 9)`; kind 8
/// is mirrored where `mirror8` (the waits, the crawl, the hit, the death).
pub fn leg_unit(leg_kind: u32, base: u32, k8: u32, k9: u32, mirror8: bool) -> (u32, bool) {
    match leg_kind {
        8 => (k8, mirror8),
        9 => (k9, false),
        _ => (base, false),
    }
}

impl Soldier {
    /// `+0xDC8` read with `+0xDD4` bit 0x20000: 8 / 9 for those leg cuts.
    pub(super) fn leg_kind(&self) -> u32 {
        if self.limb.leg89 && matches!(self.cut_kind, 8 | 9) {
            self.cut_kind
        } else {
            0
        }
    }

    fn leg(&self, base: u32, k8: u32, k9: u32, mirror8: bool) -> (u32, bool) {
        leg_unit(self.leg_kind(), base, k8, k9, mirror8)
    }

    /// The limb state after a cut of `kind` (`0x00B4C530`'s kinds; the mode
    /// is `+0x1744`, the latest cut wins).
    pub(super) fn set_limb_mode(&mut self, kind: u32) {
        match kind {
            4 | 5 | 8 | 9 => {
                self.limb.mode = 1;
                self.limb.leg89 = kind >= 8;
            }
            0xF => self.limb.mode = 1,
            6 | 7 => {
                self.limb.mode = 2;
                self.limb.arm_mirror = kind == 7;
            }
            // Feet, belt, graze: the exe leaves `+0x1744` alone. DEVIATION
            // (*inferred*): severed legs keep the soldier down.
            _ => {
                if self.legless() {
                    self.limb.mode = 1;
                }
            }
        }
    }

    fn sense(&self, t: &TargetInfo) -> Sense {
        Sense {
            weapon: self.weapons[0],
            dist2: t.dist2,
            abs_yaw: t.abs_rel_yaw,
            rel_yaw: t.rel_yaw,
            leg89: self.limb.leg89,
            hold_over: self.timer < 0.0,
            ready: self.attack_cooldown <= 0.0,
            line_blocked: self.line_blocked,
            mirror: self.limb.arm_mirror,
        }
    }

    /// Original: 0x00B51FC0 (legless think dispatcher); armless 0x00B52090
    ///
    /// The thinks of the limbless modes run before the action; all but the
    /// turns wait for the action's second frame.
    pub(super) fn think_limbless(&mut self, input: &TickIn) {
        let t = input.target;
        if !t.present {
            return;
        }
        if self.gun().is_some() {
            self.line_blocked = self.line_of_fire_blocked(input);
        }
        let s = self.sense(&t);
        let started = self.step != 0;
        // The four waiting / crawling thinks test the give-up first
        // (`0x00B34F30`); the later choices are not made then.
        if started
            && matches!(self.action, action::LEGLESS_WAIT | action::LEGLESS_CRAWL | action::ARMLESS_WAIT | action::ARMLESS_CRAWL)
            && self.limbless_gives_up(input)
        {
            return;
        }
        let choice = match self.action {
            action::LEGLESS_WAIT if started => legless_wait_choice(&s),
            action::LEGLESS_CRAWL if started => legless_crawl_choice(&s),
            action::LEGLESS_RIFLE if started => legless_rifle_choice(&s),
            action::ARMLESS_WAIT if started => armless_wait_choice(&s),
            action::ARMLESS_CRAWL if started => armless_crawl_choice(&s),
            action::ARMLESS_RIFLE if started => armless_rifle_choice(&s),
            // `0x00B49850` and the armless case: the magazine is empty.
            action::LEGLESS_FIRE | action::ARMLESS_FIRE if started && self.ammo == 0 => {
                self.attack_cooldown = 30.0;
                Some(if self.action == action::LEGLESS_FIRE { action::LEGLESS_RIFLE } else { action::ARMLESS_RIFLE })
            }
            // The turns end within 10 deg of the target.
            action::LEGLESS_TURN_NEG | action::LEGLESS_TURN_POS if s.abs_yaw < 10.0 * DEG => Some(action::LEGLESS_WAIT),
            _ => None,
        };
        if let Some(a) = choice {
            self.request(a);
        }
    }

    /// Plays unit `id` on the first step; true on that frame.
    fn first(&mut self, id: u32, mirrored: bool) -> bool {
        if self.step != 0 {
            return false;
        }
        self.play_flags(id, 8.0 / 60.0, 1.0, mirrored);
        self.step = 1;
        true
    }

    fn turn_to_target(&mut self, t: &TargetInfo, rate: f32, min: f32, max: f32) {
        if t.present {
            self.turn(rate, min, max);
        }
    }

    /// The limbless actions' handlers (see the module doc for the
    /// addresses). False for any other action.
    pub(super) fn execute_limbless(&mut self, input: &TickIn, out: &mut TickOut) -> bool {
        let t = input.target;
        let dt = input.time;
        let (min, small) = (0.01 * DEG, 0.1 * DEG);
        match self.action {
            action::LEGLESS_WAIT | action::ARMLESS_WAIT => {
                // 0x00B49420 / 0x00B4A6A0: the stance; the weapon in hand
                // (0x00B3A190); a 60-frame hold.
                let (id, m) = if self.action == action::LEGLESS_WAIT { self.leg(0x366, 0x490, 0x490, true) } else { (0x37B, self.limb.arm_mirror) };
                if self.first(id, m) {
                    if self.weapons[0] == 1 && !(self.action == action::ARMLESS_WAIT && self.limb.arm_mirror) {
                        self.drawn = true;
                    }
                    self.timer = 60.0;
                }
                self.timer -= dt;
            }
            action::LEGLESS_CRAWL => {
                // 0x00B2BCF0: the crawl (its root motion moves the body).
                let (id, m) = self.leg(0x367, 0x491, 0x491, true);
                self.first(id, m);
                self.turn_to_target(&t, 0.1, min, 1f32.to_radians());
            }
            action::ARMLESS_CRAWL => {
                // 0x00B388D0.
                self.first(0x37D, self.limb.arm_mirror);
                self.turn_to_target(&t, 0.1, min, 5f32.to_radians());
            }
            action::LEGLESS_MELEE => {
                // 0x00B2BDE0: the blade; the cooldown 30 at its end.
                let (id, _) = self.leg(0x368, 0x499, 0x493, false);
                self.first(id, false);
                if self.loop_done() {
                    self.set_wait();
                    self.attack_cooldown = 30.0;
                }
                if self.flag(0) {
                    self.turn_to_target(&t, 0.1, min, 5f32.to_radians());
                }
            }
            action::ARMLESS_MELEE => {
                // 0x00B2C280: `0x37F`, `0x388` on the mirrored side.
                self.first(if self.limb.arm_mirror { 0x388 } else { 0x37F }, false);
                if self.loop_done() {
                    self.set_wait();
                    self.attack_cooldown = 30.0;
                }
                self.turn_to_target(&t, 0.1, min, 5f32.to_radians());
            }
            action::ARMLESS_STRIKE => {
                // 0x00B2C550: the unarmed strike `0x389`.
                self.first(0x389, self.limb.arm_mirror);
                if self.loop_done() {
                    self.set_wait();
                }
            }
            action::LEGLESS_AIM => {
                // 0x00B49690: the rifle raised, then `0x60004`.
                let (id, _) = self.leg(0x36A, 0x49A, 0x494, false);
                self.first(id, false);
                if self.loop_done() {
                    self.request(action::LEGLESS_RIFLE);
                }
            }
            action::ARMLESS_AIM => {
                // 0x00B4A920: `0x381`, then `0x50004`.
                self.first(0x381, self.limb.arm_mirror);
                if self.loop_done() {
                    self.request(action::ARMLESS_RIFLE);
                }
                if self.flag(0) {
                    self.turn_to_target(&t, 0.1, min, 5f32.to_radians());
                }
            }
            action::LEGLESS_RIFLE => {
                // 0x00B2BF00: the rifle held; the think decides.
                let (id, _) = self.leg(0x36B, 0x49B, 0x495, false);
                self.first(id, false);
            }
            action::ARMLESS_RIFLE | action::ARMLESS_FIRE => {
                // 0x00B2C370 "HAIZURI ASS WAIT" / 0x00B4AC10 "HAIZURI ASS
                // FIRE": the 1-D blend over `0x386` / `0x382` / `0x385`
                // driven by the aim; the fire: 60..180 frames (unused
                // afterwards), 50 frames, then 15 rounds 6 frames apart.
                let fire = self.action == action::ARMLESS_FIRE;
                if self.step == 0 {
                    self.play_aim_mirrored(0x382, 0x386, 0x385, 8.0 / 60.0, 1.0, self.limb.arm_mirror);
                    self.step = 1;
                    if fire {
                        let _ = self.rng.int(3, 6);
                        self.timer = self.rng.int(1, 3) as f32 * 60.0;
                        self.timer2 = 50.0;
                        self.fire_state = 0;
                        self.ammo = 15;
                    }
                }
                if fire {
                    self.timer2 -= dt;
                    if self.timer2 <= 0.0 && self.ammo != 0 {
                        self.shot_layer_mirrored(899, self.limb.arm_mirror);
                        out.shots.push(ShotKind::Rifle);
                        self.ammo -= 1;
                        self.timer2 = 6.0;
                    }
                    if self.loop_done() {
                        self.request(action::ARMLESS_RIFLE);
                    }
                }
            }
            action::LEGLESS_BACK => {
                // 0x00B2BFA0: a step back, then the wait.
                let (id, _) = self.leg(0x36D, 0x49C, 0x496, false);
                self.first(id, false);
                if self.loop_done() {
                    self.set_wait();
                }
            }
            action::ARMLESS_BACK => {
                // 0x00B2C460: unit 900, then the wait.
                self.first(900, self.limb.arm_mirror);
                if self.loop_done() {
                    self.set_wait();
                }
            }
            action::LEGLESS_FIRE => {
                // 0x00B49890: 50 frames, then 15 rounds 6 frames apart,
                // each with the arm motion `0x36C` on layer 2.
                let (id, _) = self.leg(0x36B, 0x49B, 0x495, false);
                if self.step == 0 {
                    self.play(id, 8.0 / 60.0, 1.0);
                    let _ = self.rng.int(3, 6);
                    self.timer = self.rng.int(1, 3) as f32 * 60.0;
                    self.timer2 = 50.0;
                    self.fire_state = 0;
                    self.ammo = 15;
                    self.step = 1;
                }
                self.timer2 -= dt;
                if self.timer2 <= 0.0 && self.ammo != 0 {
                    let (layer, _) = self.leg(0x36C, 0x49D, 0x497, false);
                    self.shot_layer(layer);
                    out.shots.push(ShotKind::Rifle);
                    self.ammo -= 1;
                    self.timer2 = 6.0;
                }
                if self.loop_done() {
                    self.request(action::LEGLESS_RIFLE);
                }
                self.turn_to_target(&t, 0.1, min, small);
            }
            action::LEGLESS_TURN_NEG | action::LEGLESS_TURN_POS => {
                // 0x00B2C070: the lying turn `0x374` / `0x375`; the leg
                // kinds swap them (kind 8 mirrored).
                let pos = self.action == action::LEGLESS_TURN_POS;
                let (id, m) = match self.leg_kind() {
                    8 => (if pos { 0x4A3 } else { 0x4A4 }, true),
                    9 => (if pos { 0x4A4 } else { 0x4A3 }, false),
                    _ => (if pos { 0x375 } else { 0x374 }, false),
                };
                self.first(id, m);
                self.turn_to_target(&t, 0.2, small, min);
            }
            action::LEGLESS_HIT => {
                // 0x00B32520: `0x36F` / `0x370` (`0x49F` / `0x4A0` for leg
                // kinds 8 / 9) at random, then the wait. DEVIATION: the exe
                // draws every frame, ours on the first.
                if self.step == 0 {
                    let pick = (self.rng.int(0, 100) & 1) as usize;
                    let (id, m) = match self.leg_kind() {
                        k @ (8 | 9) => {
                            let again = (self.rng.int(0, 100) & 1) as usize;
                            ([0x49F, 0x4A0][again], k == 8)
                        }
                        _ => ([0x36F, 0x370][pick], false),
                    };
                    self.release_item();
                    self.first(id, m);
                }
                if self.loop_done() {
                    self.set_wait();
                }
            }
            action::LEGLESS_DEATH => {
                // 0x00B32620: `0x372` (`0x4A1`), effect `0xE4`; the body
                // goes with the dying timer of `kill`.
                let (id, m) = self.leg(0x372, 0x4A1, 0x4A1, true);
                if self.first(id, m) {
                    out.ctl_fx.push(CtlFx::new(0xE4, ctl::DEATH));
                }
            }
            _ => return false,
        }
        true
    }
}

/// Inputs of the limbless think dispatchers `0x00B51FC0` / `0x00B52090`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[allow(dead_code)] // tested pure port; live think_limbless not yet switched over
pub struct DispIn {
    /// `+0x618`
    pub action: u32,
    /// `+0x61C`
    pub step: i32,
    /// `+0xDD8`
    pub dd8: u32,
    /// `+0xAA0` (the angle the turns test)
    pub aa0: f32,
    /// `+0x1590` (the armless fire's aim slider)
    pub slider: f32,
    /// the angle `0x00DDE510` gives from this body (`+0x40`) to the
    /// target's position (`+0xA84` → `+0x40`)
    pub aim_angle: f32,
    /// `+0x12D0` (rounds left)
    pub ammo: i32,
}

/// What a limbless dispatcher does this frame.
#[derive(Clone, Debug, Default, PartialEq)]
#[allow(dead_code)] // tested pure port; live think_limbless not yet switched over
pub struct DispOut {
    /// `vt+0x1D4` calls in order (the datsu-able flag)
    pub vt1d4: Vec<i32>,
    /// `+0x168C = 1` (legless only)
    pub set_168c: bool,
    /// the per-action think called (its address)
    pub think: Option<u32>,
    /// `0x00B39F00(id, 0, 0, 0)`
    pub request: Option<u32>,
    /// `vt+0x34C` (the state end)
    pub vt34c: bool,
    /// new `+0x1590`
    pub slider: Option<f32>,
    /// new `+0x1088` (the attack cooldown)
    pub t1088: Option<f32>,
}

/// Action `0x25` ends when `+0xDD8` bit `0x2000000` is clear (both
/// dispatchers).
#[allow(dead_code)] // tested pure port; live think_limbless not yet switched over
fn end_25(i: &DispIn, o: &mut DispOut) {
    if i.action == 0x25 && i.dd8 & 0x0200_0000 == 0 {
        o.vt34c = true;
    }
}

/// Original: 0x00B51FC0 (Em0010 legless think dispatcher)
///
/// `vt+0x1D4(0)` and `+0x168C = 1`, then by the action: the wait / crawl /
/// rifle / fire thinks `0x00B49270` / `0x00B49500` / `0x00B49740` /
/// `0x00B49850`; the turns `0x60009`/`0x6000A` request `0x60000` once
/// `+0xAA0` is under 10 degrees (signed compare); `0x6000C..0x6000F` call
/// `vt+0x1D4(1)`. Live form: [`Soldier::think_limbless`].
#[allow(dead_code)] // tested pure port; live think_limbless not yet switched over
pub fn dispatch_b51fc0(i: &DispIn) -> DispOut {
    let mut o = DispOut { vt1d4: vec![0], set_168c: true, ..Default::default() };
    match i.action {
        0x60000 => o.think = Some(0x00B4_9270),
        0x60001 => o.think = Some(0x00B4_9500),
        0x60004 => o.think = Some(0x00B4_9740),
        0x60006 => o.think = Some(0x00B4_9850),
        0x60009 | 0x6000A => {
            if i.aa0 < 0.17453292 {
                o.request = Some(0x60000);
            }
        }
        0x6000C..=0x6000F => o.vt1d4.push(1),
        _ => end_25(i, &mut o),
    }
    o
}

/// Original: 0x00B52090 (Em0010 armless think dispatcher)
///
/// `vt+0x1D4(0)`, then: the wait / crawl / rifle thinks `0x00B4A4B0` /
/// `0x00B4A7A0` / `0x00B4AA00`; the fire `0x50006` (from its second frame)
/// eases `+0x1590` a tenth of the way to the aim angle × 4/π clamped to
/// ±1, and with no rounds left requests `0x50004` and sets `+0x1088 = 30`;
/// `0xA0005..0xA0008` and `0xA0012` call `vt+0x1D4(1)`.
#[allow(dead_code)] // tested pure port; live think_limbless not yet switched over
pub fn dispatch_b52090(i: &DispIn) -> DispOut {
    let mut o = DispOut { vt1d4: vec![0], ..Default::default() };
    match i.action {
        0x50000 => o.think = Some(0x00B4_A4B0),
        0x50001 => o.think = Some(0x00B4_A7A0),
        0x50004 => o.think = Some(0x00B4_AA00),
        0x50006 => {
            if i.step != 0 {
                let t = (i.aim_angle * 1.2732395).clamp(-1.0, 1.0);
                o.slider = Some((t - i.slider) * 0.1 + i.slider);
                if i.ammo == 0 {
                    o.request = Some(0x50004);
                    o.t1088 = Some(30.0);
                }
            }
        }
        0xA0005..=0xA0008 | 0xA0012 => o.vt1d4.push(1),
        _ => end_25(i, &mut o),
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatchers_b51fc0_b52090() {
        let i = DispIn { action: 0x6000A, aa0: 0.17, ..Default::default() };
        let o = dispatch_b51fc0(&i);
        assert!(o.set_168c);
        assert_eq!(o.request, Some(0x60000));
        assert_eq!(dispatch_b51fc0(&DispIn { action: 0x6000E, ..Default::default() }).vt1d4, vec![0, 1]);
        assert!(dispatch_b51fc0(&DispIn { action: 0x25, ..Default::default() }).vt34c);
        assert!(!dispatch_b51fc0(&DispIn { action: 0x25, dd8: 0x0200_0000, ..Default::default() }).vt34c);
        assert_eq!(dispatch_b51fc0(&DispIn { action: 0x60006, ..Default::default() }).think, Some(0x00B4_9850));
        let o = dispatch_b52090(&DispIn { action: 0x50006, step: 1, aim_angle: 2.0, slider: 0.0, ammo: 0, ..Default::default() });
        assert_eq!(o.slider, Some(0.1));
        assert_eq!((o.request, o.t1088), (Some(0x50004), Some(30.0)));
        assert!(!o.set_168c);
        assert_eq!(dispatch_b52090(&DispIn { action: 0x50006, ..Default::default() }).slider, None);
        assert_eq!(dispatch_b52090(&DispIn { action: 0xA0012, ..Default::default() }).vt1d4, vec![0, 1]);
    }

    fn sense() -> Sense {
        Sense { weapon: 1, dist2: 25.0, abs_yaw: 0.0, rel_yaw: 0.0, leg89: false, hold_over: false, ready: true, line_blocked: false, mirror: false }
    }

    #[test]
    fn legless_wait_crawls_after_the_hold() {
        let mut s = sense();
        assert_eq!(legless_wait_choice(&s), None);
        s.hold_over = true;
        assert_eq!(legless_wait_choice(&s), Some(action::LEGLESS_CRAWL));
        s.dist2 = 3.0;
        assert_eq!(legless_wait_choice(&s), Some(action::LEGLESS_MELEE));
        s.dist2 = 1.5;
        s.weapon = 0;
        assert_eq!(legless_wait_choice(&s), None);
    }

    #[test]
    fn legless_wait_attacks_and_turns() {
        let mut s = sense();
        s.dist2 = 4.0;
        assert_eq!(legless_wait_choice(&s), Some(action::LEGLESS_MELEE));
        s.weapon = 2;
        assert_eq!(legless_wait_choice(&s), Some(action::LEGLESS_AIM));
        s.abs_yaw = 40.0 * DEG;
        assert_eq!(legless_wait_choice(&s), None);
        // The turn beats the rest; kinds 8 / 9 turn from 50 deg.
        s.rel_yaw = 40.0 * DEG;
        assert_eq!(legless_wait_choice(&s), Some(action::LEGLESS_TURN_POS));
        s.leg89 = true;
        assert_eq!(legless_wait_choice(&s), None);
        s.rel_yaw = -51.0 * DEG;
        assert_eq!(legless_wait_choice(&s), Some(action::LEGLESS_TURN_NEG));
    }

    #[test]
    fn crawl_stops_close_and_rifle_aims_at_10_m() {
        let mut s = sense();
        s.weapon = 2;
        s.dist2 = 81.0;
        assert_eq!(legless_crawl_choice(&s), Some(action::LEGLESS_AIM));
        s.dist2 = 101.0;
        assert_eq!(legless_crawl_choice(&s), None);
        s.dist2 = 3.9;
        assert_eq!(legless_crawl_choice(&s), Some(action::LEGLESS_AIM));
        s.weapon = 0;
        assert_eq!(legless_crawl_choice(&s), Some(action::LEGLESS_WAIT));
    }

    #[test]
    fn rifle_fires_in_range_and_steps_back_outside() {
        let mut s = sense();
        s.weapon = 2;
        s.dist2 = 64.0;
        assert_eq!(legless_rifle_choice(&s), Some(action::LEGLESS_FIRE));
        s.line_blocked = true;
        assert_eq!(legless_rifle_choice(&s), None);
        s.line_blocked = false;
        s.dist2 = 130.0;
        assert_eq!(legless_rifle_choice(&s), Some(action::LEGLESS_BACK));
        s.dist2 = 64.0;
        s.abs_yaw = 35.0 * DEG;
        assert_eq!(legless_rifle_choice(&s), Some(action::LEGLESS_BACK));
        s.leg89 = true;
        assert_eq!(legless_rifle_choice(&s), Some(action::LEGLESS_FIRE));
        s.ready = false;
        assert_eq!(legless_rifle_choice(&s), None);
    }

    #[test]
    fn armless_choices() {
        let mut s = sense();
        s.dist2 = 4.0;
        assert_eq!(armless_wait_choice(&s), Some(action::ARMLESS_MELEE));
        // The weapon arm gone: only the strike within 2 m.
        s.weapon = 0;
        s.dist2 = 3.9;
        assert_eq!(armless_wait_choice(&s), Some(action::ARMLESS_STRIKE));
        s.dist2 = 9.0;
        assert_eq!(armless_wait_choice(&s), None);
        s.hold_over = true;
        assert_eq!(armless_wait_choice(&s), Some(action::ARMLESS_CRAWL));
        s.weapon = 2;
        s.dist2 = 50.0;
        s.abs_yaw = 95.0 * DEG;
        assert_eq!(armless_wait_choice(&s), Some(action::ARMLESS_AIM));
        s.mirror = true;
        assert_eq!(armless_crawl_choice(&s), None);
        s.mirror = false;
        s.abs_yaw = 50.0 * DEG;
        assert_eq!(armless_crawl_choice(&s), None);
        s.abs_yaw = 10.0 * DEG;
        assert_eq!(armless_crawl_choice(&s), Some(action::ARMLESS_AIM));
        assert_eq!(armless_rifle_choice(&s), Some(action::ARMLESS_FIRE));
        s.dist2 = 150.0;
        assert_eq!(armless_rifle_choice(&s), Some(action::ARMLESS_BACK));
    }

    #[test]
    fn leg_units_by_kind() {
        assert_eq!(leg_unit(0, 0x366, 0x490, 0x490, true), (0x366, false));
        assert_eq!(leg_unit(8, 0x366, 0x490, 0x490, true), (0x490, true));
        assert_eq!(leg_unit(9, 0x368, 0x499, 0x493, false), (0x493, false));
    }
}
