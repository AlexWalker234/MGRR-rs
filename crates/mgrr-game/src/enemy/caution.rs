//! The enemies' caution manager (`cEnemyCautionStateManager`, the
//! enemy's sub-object at `+0xC10`; update `0x00A89560`), translated from
//! the exe (`docs/enemies.md` "Perception").
//!
//! Levels (`+0x3C`): 1 normal, 2 notice, 3 alert, 4 battle. Each level has a
//! row of the caution table (`DAT_018A7C18`, installed by `0x00A82B40`:
//! yaw limits and distances squared) with two sight cones: the **reflex**
//! cone (found at once) and the **scout** cone (seen). Per frame:
//!
//! * the target's body (feet to 2.1 m, `0x00A85AA0`) is tested against both
//!   cones from the enemy's eye: |yaw| below the row's (squared) limit, the
//!   distance², the pitch window overlapping the body, the line of sight
//!   (`0x00A853D0`);
//! * seen for more than 20 frames turns the manager **suspicious**
//!   (`+0x134` bit 25; 20 frames unseen clear it);
//! * while suspicious the meter (`+0x100`) fills 1 a frame plus
//!   `b · 0.2 · closeness`; the reflex cone goes straight to battle
//!   (`0x00A88080`), a full meter (`b` of the row) one level up
//!   (`0x00A87FF0`).
//!
//! Entering a level calls the enemy back: 2 → notice (`Em0010_onNotice`
//! `0x00B48ED0`), 3 → `0x00B320B0` (flags only), 4 → found
//! (`Em0010_onFound` `0x00B48F90`).

use bevy::math::{Vec3, Vec4};

/// One level's row (`[id, a, b, reflex yaw, reflex pitch, reflex dist,
/// scout yaw, scout pitch, scout dist]` before the install squares the yaw
/// limits and distances).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CautionRow {
    /// `+0x18`: not read by the update (the drop-back time, not traced).
    pub a: f32,
    /// `+0x1C`: the meter's goal and closeness bonus.
    pub b: f32,
    /// Reflex cone (`+0x30` yaw limit — the squared angle, compared with the
    /// yaw itself as the exe does —, `+0x34` pitch, `+0x38` distance²).
    pub reflex_yaw: f32,
    pub reflex_pitch: f32,
    pub reflex_dist2: f32,
    /// Scout cone (`+0x24` / `+0x28` / `+0x2C`).
    pub scout_yaw: f32,
    pub scout_pitch: f32,
    pub scout_dist2: f32,
}

impl CautionRow {
    /// `0x00A82B40`: a table row as installed.
    pub fn install(r: [f32; 9]) -> CautionRow {
        CautionRow { a: r[1], b: r[2], reflex_yaw: r[3] * r[3], reflex_pitch: r[4], reflex_dist2: r[5] * r[5], scout_yaw: r[6] * r[6], scout_pitch: r[7], scout_dist2: r[8] * r[8] }
    }
}

/// The soldiers' default table (`DAT_018A7C18`, levels 1..4).
pub const DEFAULT_TABLE: [[f32; 9]; 4] = [
    [1.0, -60.0, 1.0, std::f32::consts::FRAC_PI_3, 0.174533, 15.0, std::f32::consts::FRAC_PI_3, 0.261799, 25.0],
    [2.0, 180.0, 180.0, std::f32::consts::FRAC_PI_3, 0.174533, 15.0, std::f32::consts::FRAC_PI_3, 0.261799, 25.0],
    [3.0, 900.0, 30.0, std::f32::consts::PI, std::f32::consts::FRAC_PI_2, 50.0, std::f32::consts::PI, std::f32::consts::FRAC_PI_2, 50.0],
    [4.0, 900.0, -60.0, std::f32::consts::PI, std::f32::consts::FRAC_PI_2, 50.0, std::f32::consts::PI, std::f32::consts::FRAC_PI_2, 50.0],
];

/// Frames of sight that make the manager suspicious (`DAT_0163CCD8`).
pub const SUSPICION_FRAMES: f32 = 20.0;
/// Height of the target's body the cones look for (`0x00A85AA0`, 2.1 m for
/// Raiden).
pub const TARGET_HEIGHT: f32 = 2.1;

/// Height of a comrade's body for the sight sharing (`0x00A88C40`:
/// `DAT_0163F6C4`).
pub const COMRADE_HEIGHT: f32 = 1.7;

/// The search-point stack (`+0x10`, entries (frames, level)) and its timer
/// `+0x108` / "forever" `+0x10C`.
///
/// * push (`0x00A82D70(level, frames)`): appended, the timer = its frames,
///   forever when negative;
/// * every frame (`0x00A88620`, from the update): unless forever, the
///   timer runs down by the time scale; below 0 with entries left, pop;
/// * pop (`0x00A87BA0`): the last entry goes, the timer = the new last's
///   frames (−1 when empty). Also popped when the enemy reaches its search
///   point (`0x00B3FF10`).
///
/// The search action's end (`0x00B40AF0`) pushes (4, 600) then (2, 600)
/// for `+0x1710` = 1, (3, 600) then (2, 600) for 2. The reader of the
/// entries' level (the drop back) was not located.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SearchStack {
    pub entries: Vec<(f32, u8)>,
    pub timer: f32,
    pub forever: bool,
}

impl SearchStack {
    /// The level of the newest entry (`0x00A85630`), if any.
    pub fn top(&self) -> Option<u8> {
        self.entries.last().map(|e| e.1)
    }

    pub fn push(&mut self, level: u8, frames: f32) {
        self.entries.push((frames, level));
        self.timer = frames;
        self.forever = frames < 0.0;
    }

    pub fn pop(&mut self) {
        self.entries.pop();
        self.timer = self.entries.last().map_or(-1.0, |e| e.0);
    }

    /// Empties the stack (`0x00A87B80`): the entries' count to 0 when the
    /// array has storage, the timer to −1. "Forever" stays.
    ///
    /// Original: 0x00A87B80
    pub fn clear(&mut self) {
        self.entries.clear();
        self.timer = -1.0;
    }

    /// Frees the entries (`lib::AllocatedArray<cEnemySubState>` release:
    /// data, count and capacity to 0).
    ///
    /// Original: 0x00A891A0
    pub fn release(&mut self) {
        self.entries = Vec::new();
    }

    /// Releases, then reserves `n` 8-byte entries (capacity `n & 0x1fffffff`,
    /// count 0). The exe returns 0 when the allocator gives nothing.
    ///
    /// Original: 0x00A89210
    pub fn allocate(&mut self, n: u32) -> bool {
        self.release();
        self.entries = Vec::with_capacity((n & 0x1fff_ffff) as usize);
        true
    }

    /// The array's destructor: the release, then the plain `lib::Array`
    /// words zeroed.
    ///
    /// Original: 0x00A89F40
    pub fn destroy(&mut self) {
        self.release();
    }

    pub fn tick(&mut self, frames: f32) {
        if self.forever {
            return;
        }
        self.timer -= frames;
        if self.timer < 0.0 && !self.entries.is_empty() {
            self.pop();
        }
    }
}

/// A level change for the enemy to act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CautionEvent {
    /// Level 2 (`vtable +0x298`, the notice look).
    Notice,
    /// Level 3 (`vtable +0x29C`).
    Alert,
    /// Level 4 (`vtable +0x2A0`, found).
    Battle,
}

/// What the eye sees this frame.
#[derive(Debug, Clone, Copy)]
pub struct Sight {
    pub eye: Vec3,
    /// The eye's yaw (`atan2(dx, dz)`) and pitch (+ = up; 0 unless the
    /// manager follows the head's pitch, `+0x110`).
    pub yaw: f32,
    pub pitch: f32,
    /// The target's feet.
    pub target: Vec3,
    /// Line of sight from the eye to the target.
    pub visible: bool,
}

/// The manager's state.
#[derive(Debug, Clone)]
pub struct CautionManager {
    pub rows: [CautionRow; 4],
    /// 1..4.
    pub level: u8,
    pub suspicious: bool,
    /// `+0x11C`: frames seen (or unseen while suspicious).
    pub seen_frames: f32,
    /// `+0x100`.
    pub meter: f32,
    pub search: SearchStack,
    /// A noise source swept through the 10 m hearing sphere this frame
    /// (`0x00C46EF0`, see `search::noise_count`); the caller sets it. Nothing
    /// writes the noise sources yet, so it stays false.
    pub noise: bool,
    /// `+0x134`: the `flag` bits of the owner layer (active, locked, no
    /// wait reset). `suspicious` (bit 25) is kept apart above.
    pub flags: u32,
    /// `+0x118`: required by `can_react` (`0x00A87A80`).
    pub enabled: bool,
    /// `+0x114`: cleared by the drops to 1 and 2 (`0x00A87680` / `0x00A87700`).
    pub flag_114: bool,
    /// `+0x44`: the kind given to the init (`0x00A89480`).
    pub kind: i32,
    /// `+0x138`: 30.0 from the init.
    pub wait: f32,
    /// `+0x120..+0x12C`: the noticed point (`0x00A88250`, four words).
    pub point: Vec4,
    /// `+0x14`: set once a table is installed (`0x00A82B40`).
    pub rows_installed: bool,
    /// `+0x110`: the head's pitch is followed (cleared by the init).
    pub pitch_follow: bool,
    /// The level whose row is the current one (`+0x18..+0x38`, copied by
    /// `0x00A85340` only while active and unlocked).
    pub row_level: u8,
}

/// `+0x134` bits read by the owner layer.
pub mod flag {
    /// Bit 31: the manager runs (set by the init with a table).
    pub const ACTIVE: u32 = 0x8000_0000;
    /// Bit 27: the drop to 1 leaves the owner's `+0x824` / `+0x828` alone;
    /// also stops `can_react`.
    pub const NO_WAIT_RESET: u32 = 0x0800_0000;
    /// Bit 24 (`+0x137` bit 0): the level is locked.
    pub const LOCKED: u32 = 0x0100_0000;
}

/// `DAT_01BEA060` bits `can_react` (`0x00A87A80`) refuses on.
pub mod debug {
    pub const NO_REACT_A: u32 = 0x4000_0000;
    pub const NO_REACT_B: u32 = 0x0800_0000;
}

fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    let mut a = a;
    while a < -std::f32::consts::PI {
        a += t;
    }
    while a > std::f32::consts::PI {
        a -= t;
    }
    a
}

impl CautionManager {
    /// `0x00B2EC00`: the default table (copied to `+0xD80` by `0x00B2ED32`)
    /// with the soldier's `SetInfo` cones over levels 1 and 2: `ReflexView*`
    /// (`+0xBAC` yaw°, `+0xBB0` pitch°, `+0xBB4` m) into each row's reflex
    /// words when its distance is above 0, `ScoutView*` (`+0xBB8..+0xBC0`)
    /// likewise; then the rows are reinstalled at the current level.
    pub fn new(reflex_deg: Option<(f32, f32, f32)>, scout_deg: Option<(f32, f32, f32)>) -> CautionManager {
        let mut table = DEFAULT_TABLE;
        let reflex_deg = reflex_deg.filter(|v| v.2 > 0.0);
        let scout_deg = scout_deg.filter(|v| v.2 > 0.0);
        for row in table.iter_mut().take(2) {
            if let Some((y, p, d)) = reflex_deg {
                row[3] = y.to_radians();
                row[4] = p.to_radians();
                row[5] = d;
            }
            if let Some((y, p, d)) = scout_deg {
                row[6] = y.to_radians();
                row[7] = p.to_radians();
                row[8] = d;
            }
        }
        CautionManager { rows: table.map(CautionRow::install), level: 1, suspicious: false, seen_frames: 0.0, meter: 0.0, search: SearchStack::default(),
            noise: false,
            // The soldier's manager is initialised with a table (`0x00A89480`).
            flags: flag::ACTIVE,
            // DEVIATION: `+0x118` is required by `can_react` (`0x00A87A80`),
            // but its writer was not traced; it starts set so the soldier's
            // manager can react (docs/guide/09-deviations.md).
            enabled: true,
            flag_114: false,
            kind: 0,
            wait: 30.0,
            point: Vec4::ZERO,
            rows_installed: true,
            pitch_follow: false,
            row_level: 1,
        }
    }

    fn row(&self) -> &CautionRow {
        &self.rows[(self.row_level.clamp(1, 4) - 1) as usize]
    }

    /// Sets the level; while the manager is active and unlocked the level's
    /// row becomes the current one and the meter (`+0x100` / `+0x104`) is
    /// cleared.
    ///
    /// Original: 0x00A85340
    pub fn set_level(&mut self, level: u8) {
        self.level = level;
        if self.flags & flag::ACTIVE != 0 && self.flags & flag::LOCKED == 0 {
            self.row_level = level;
            self.meter = 0.0;
        }
    }

    /// Goes to battle (`0x00A88080`, a hit or the group alert).
    pub fn battle(&mut self) -> Option<CautionEvent> {
        if self.level == 4 {
            return None;
        }
        self.set_level(4);
        Some(CautionEvent::Battle)
    }

    fn up(&mut self) -> Option<CautionEvent> {
        // `0x00A87FF0`.
        if self.level >= 4 {
            return None;
        }
        self.set_level(self.level + 1);
        Some(match self.level {
            2 => CautionEvent::Notice,
            3 => CautionEvent::Alert,
            _ => CautionEvent::Battle,
        })
    }

    /// The cone tests of `0x00A89560` / `0x00A88C40` for a body from
    /// `s.target` to `height` above it: (in the reflex cone, in the scout
    /// cone, the distance² to its top).
    fn cones(&self, s: &Sight, height: f32) -> (bool, bool, f32) {
        let r = *self.row();
        let to = s.target - s.eye;
        let top = s.target + Vec3::Y * height - s.eye;
        let d2 = top.length_squared();
        let yaw = wrap(to.x.atan2(to.z) - s.yaw).abs();
        let pitch_of = |v: Vec3| v.y.atan2(Vec3::new(v.x, 0.0, v.z).length());
        let (mut hi, mut lo) = (pitch_of(top), pitch_of(to));
        if hi < lo {
            std::mem::swap(&mut hi, &mut lo);
        }
        let overlap = |a: f32| lo < s.pitch + a && s.pitch - a < hi;
        let in_reflex = yaw < r.reflex_yaw && d2 <= r.reflex_dist2 && overlap(r.reflex_pitch) && s.visible;
        let in_scout = !in_reflex && yaw <= r.scout_yaw && d2 <= r.scout_dist2 && overlap(r.scout_pitch) && s.visible;
        (in_reflex, in_scout, d2)
    }

    /// `0x00A88C40` (sight sharing): a flagged comrade's body (its feet to
    /// 1.7 m up) inside either cone of the current row, in line of sight.
    /// The caller goes to battle (`0x00A88080(1)`).
    pub fn sees(&self, s: &Sight, height: f32) -> bool {
        if self.level >= 4 {
            return false;
        }
        let (a, b, _) = self.cones(s, height);
        a || b
    }

    /// One frame (`0x00A89560`), `frames` = the enemy's time step.
    /// At level 4 the sight test still runs: the suspicion bit (`+0x134`
    /// bit 25, the soldier's `+0x18F0` "visible") is kept at every level;
    /// only the level changes stop (`0x00A88080` / `0x00A87FF0` do nothing
    /// at 4).
    pub fn update(&mut self, s: &Sight, frames: f32) -> Option<CautionEvent> {
        self.search.tick(frames);
        let r = *self.row();
        let (in_reflex, in_scout, d2) = self.cones(s, TARGET_HEIGHT);
        let seen = in_reflex || in_scout;
        // Closeness bonus between the reflex and scout distances.
        let (dr, ds) = (r.reflex_dist2.sqrt(), r.scout_dist2.sqrt());
        let mut rate = frames;
        if ds - dr > 0.0 {
            let f = (1.0 - (d2.sqrt() - dr) / (ds - dr)).clamp(0.0, 1.0);
            rate += r.b * 0.2 * f;
        }
        if !self.suspicious {
            self.seen_frames = if seen { self.seen_frames + frames } else { 0.0 };
            if self.seen_frames > SUSPICION_FRAMES {
                self.suspicious = true;
                self.seen_frames = 0.0;
            }
        } else {
            self.seen_frames = if seen { 0.0 } else { self.seen_frames + frames };
            if self.seen_frames > SUSPICION_FRAMES {
                self.suspicious = false;
                self.seen_frames = 0.0;
            }
        }
        if self.suspicious {
            self.meter += rate;
            if in_reflex {
                return self.battle();
            }
            if r.b > 0.0 && r.b < self.meter {
                return self.up();
            }
            if self.noise {
                return self.up();
            }
        } else {
            self.meter = 0.0;
            // The unsuspicious tail of `0x00A89560`: a noise raises the level.
            if self.noise {
                return self.up();
            }
        }
        None
    }
}

/// The owner calls of the manager's layer (the enemy behind the handle
/// `+0x0C`, resolved by `0x00A81330` / `0x00A7C8A0`).
pub trait CautionOwner {
    /// The handle resolves, its entry's `+0x28` bit 1 is clear and the owner
    /// exists.
    fn present(&self) -> bool;
    /// `+0x4E4`: the owner is dying.
    fn dying(&self) -> bool;
    /// A virtual call on the owner.
    fn call(&mut self, slot: OwnerSlot);
    /// `vtable +0x2D4`: may the level change.
    fn may_change(&mut self) -> bool;
    /// `0x004DDCD0(owner)`, tested when the global flag 6 is set.
    fn class_ok(&self) -> bool;
    /// The drop to 1's mark reset: `+0x824` (i16) = 0, `+0x828` = 120.
    fn reset_mark(&mut self);
    /// The alert director's level callbacks (`enemy::alert`), with the
    /// caller's argument.
    fn director(&mut self, call: DirectorCall, arg: i32);
}

/// The owner's virtual slots the layer calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerSlot {
    /// `+0x29C`: entered alert from below (`0x00A87500`).
    AlertUp,
    /// `+0x2A4`: dropped to normal (`0x00A87680`).
    DropNormal,
    /// `+0x2A8`: dropped to notice (`0x00A87700`).
    DropNotice,
    /// `+0x2AC`: dropped to alert (`0x00A87760`).
    DropAlert,
    /// `+0x2C4` / `+0x2C8` / `+0x2CC` / `+0x2D0`: left level 1..4
    /// (`0x00A87940` / `0x00A87990` / `0x00A879E0` / `0x00A87A30`).
    Leave(u8),
}

/// The director callbacks of the level change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectorCall {
    /// `0x00A873E0`: up to 1.
    UpNormal,
    /// `0x00A87430`: up to 2.
    UpNotice,
    /// `0x00A87550`: up to 4.
    UpBattle,
    /// `0x00A877B0`: down to 4.
    DownBattle,
}

/// The globals `can_react` reads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReactGate {
    /// `DAT_01BEA060`.
    pub debug: u32,
    /// `0x00416910(6)`.
    pub flag6: bool,
}

impl CautionManager {
    fn locked(&self) -> bool {
        self.flags & flag::LOCKED != 0
    }

    /// The owner if present and alive; a dying owner zeroes the level.
    ///
    /// Original: 0x00A85390
    pub fn live_owner(&mut self, o: &dyn CautionOwner) -> bool {
        if !o.present() {
            return false;
        }
        if o.dying() {
            self.level = 0;
            return false;
        }
        true
    }

    fn owner_call(&mut self, o: &mut dyn CautionOwner, slot: OwnerSlot) -> bool {
        if !self.live_owner(o) {
            return false;
        }
        o.call(slot);
        true
    }

    /// Entered alert from below: the owner's `+0x29C`.
    ///
    /// Original: 0x00A87500
    pub fn enter_alert_up(&mut self, o: &mut dyn CautionOwner) {
        self.owner_call(o, OwnerSlot::AlertUp);
    }

    /// Dropped to normal: unless bit 27 is up the owner's mark is reset
    /// first, then its `+0x2A4`; `+0x114` cleared.
    ///
    /// Original: 0x00A87680
    pub fn drop_to_normal(&mut self, o: &mut dyn CautionOwner) {
        if !self.live_owner(o) {
            return;
        }
        if self.flags & flag::NO_WAIT_RESET == 0 {
            o.reset_mark();
        }
        o.call(OwnerSlot::DropNormal);
        self.flag_114 = false;
    }

    /// Dropped to notice: the owner's `+0x2A8`, `+0x114` cleared.
    ///
    /// Original: 0x00A87700
    pub fn drop_to_notice(&mut self, o: &mut dyn CautionOwner) {
        if self.owner_call(o, OwnerSlot::DropNotice) {
            self.flag_114 = false;
        }
    }

    /// Dropped to alert: the owner's `+0x2AC`.
    ///
    /// Original: 0x00A87760
    pub fn drop_to_alert(&mut self, o: &mut dyn CautionOwner) {
        self.owner_call(o, OwnerSlot::DropAlert);
    }

    /// Leaving `level` (1..4): the owner's `+0x2C4 + 4·(level − 1)`; other
    /// levels call nothing.
    ///
    /// Original: 0x00A87940 (level 1), 0x00A87990 (2), 0x00A879E0 (3), 0x00A87A30 (4)
    pub fn leave(&mut self, o: &mut dyn CautionOwner, level: u8) {
        if (1..=4).contains(&level) {
            self.owner_call(o, OwnerSlot::Leave(level));
        }
    }

    /// May the manager react: active, level above 0, neither debug bit,
    /// `+0x118` set, unlocked; then (with flag 6 up) the owner's class test,
    /// and the owner's `+0x2D4`.
    ///
    /// Original: 0x00A87A80
    pub fn can_react(&mut self, o: &mut dyn CautionOwner, g: ReactGate) -> bool {
        if self.flags & flag::ACTIVE == 0
            || self.level == 0
            || g.debug & (debug::NO_REACT_A | debug::NO_REACT_B) != 0
            || !self.enabled
            || self.locked()
        {
            return false;
        }
        let live = self.live_owner(o);
        // `0x004DDCD0` is called with the owner (null when not live).
        let class = live && o.class_ok();
        if g.flag6 && !class {
            return false;
        }
        live && o.may_change()
    }

    /// The common level change: unless locked, already at `target` or unable
    /// to react, the new level, the old one left, then the up or down
    /// callback of the target. Returns whether it changed.
    ///
    /// Original: 0x00A87EA0
    pub fn change_level(&mut self, o: &mut dyn CautionOwner, g: ReactGate, target: u8, arg: i32) -> bool {
        let old = self.level;
        if self.locked() || old == target || !self.can_react(o, g) {
            return false;
        }
        self.set_level(target);
        self.leave(o, old);
        if old < target {
            match target {
                1 => o.director(DirectorCall::UpNormal, arg),
                2 => o.director(DirectorCall::UpNotice, arg),
                3 => self.enter_alert_up(o),
                4 => o.director(DirectorCall::UpBattle, arg),
                _ => {}
            }
        } else {
            match target {
                1 => self.drop_to_normal(o),
                2 => self.drop_to_notice(o),
                3 => self.drop_to_alert(o),
                4 => o.director(DirectorCall::DownBattle, arg),
                _ => {}
            }
        }
        true
    }

    /// To battle with the owner layer: a dying owner zeroes the level first
    /// (`p` = 1 also resolves the handle, no effect here); then, unless
    /// locked, at 4 or unable to react, level 4, the old level left and the
    /// director's up (or down) callback with `p`.
    ///
    /// Original: 0x00A88080
    pub fn to_battle(&mut self, o: &mut dyn CautionOwner, g: ReactGate, p: i32) -> bool {
        if self.locked() || self.level == 4 {
            return false;
        }
        if o.present() && o.dying() {
            self.level = 0;
        }
        let old = self.level;
        if self.locked() || old == 4 || !self.can_react(o, g) {
            return false;
        }
        self.set_level(4);
        self.leave(o, old);
        o.director(if old < 4 { DirectorCall::UpBattle } else { DirectorCall::DownBattle }, p);
        true
    }

    /// Up to alert: unless locked, at 3 / 4 or unable to react, level 3, the
    /// old level left and the alert-up (or drop-to-alert) call.
    ///
    /// Original: 0x00A881B0
    pub fn rise_to_alert(&mut self, o: &mut dyn CautionOwner, g: ReactGate) -> bool {
        let old = self.level;
        if self.locked() || old == 3 || old == 4 || !self.can_react(o, g) {
            return false;
        }
        self.set_level(3);
        self.leave(o, old);
        if old < 3 {
            self.enter_alert_up(o);
        } else {
            self.drop_to_alert(o);
        }
        true
    }

    /// Noticed at a point: while active, able to react, unlocked and the
    /// owner alive, to battle (`p` = 1) and the point kept (`+0x120`); an
    /// object whose handle resolves gives its `+0x40..+0x4C` (`obj`)
    /// instead.
    ///
    /// Original: 0x00A88250
    pub fn notice_at(&mut self, o: &mut dyn CautionOwner, g: ReactGate, obj: Option<Vec4>, point: Vec4) {
        if self.flags & flag::ACTIVE == 0 || !self.can_react(o, g) || self.locked() || !self.live_owner(o) {
            return;
        }
        self.to_battle(o, g, 1);
        self.point = obj.unwrap_or(point);
    }

    /// The down-to-notice message: unless locked or at 1 / 2, the level
    /// change to 2.
    ///
    /// Original: 0x00A885D0
    pub fn drop_message(&mut self, o: &mut dyn CautionOwner, g: ReactGate, arg: i32) -> bool {
        if self.locked() || self.level == 1 || self.level == 2 {
            return false;
        }
        self.change_level(o, g, 2, arg)
    }

    /// The caution message: unless locked, level 1 rises to alert and
    /// levels 3 / 4 drop to notice (`0x00A885D0`). The exe passes no
    /// argument on (the callees ignore it).
    ///
    /// Original: 0x00A88BE0
    pub fn caution_message(&mut self, o: &mut dyn CautionOwner, g: ReactGate) {
        if self.locked() {
            return;
        }
        match self.level {
            1 => {
                self.rise_to_alert(o, g);
            }
            3 | 4 => {
                self.drop_message(o, g, 0);
            }
            _ => {}
        }
    }

    /// Installs table rows by their id (word 0, levels 1..4): words 1 / 2
    /// as they are, the yaw limits and distances squared; `+0x14` = 1.
    /// Nothing for an empty table.
    ///
    /// Original: 0x00A82B40
    pub fn install_table(&mut self, table: &[[f32; 9]]) {
        if table.is_empty() {
            return;
        }
        for r in table {
            let id = r[0] as usize;
            // DEVIATION: the exe writes `+0x4C + id·0x24` unchecked; ids outside 1..4
            // are skipped here.
            if (1..=4).contains(&id) {
                self.rows[id - 1] = CautionRow::install(*r);
            }
        }
        self.rows_installed = true;
    }

    /// The init (`(owner, kind, table, n)`): `editor` (`0x00D466F0() != 0`)
    /// clears bits 24 and 31; a fresh search array of 8; the wait 30, the
    /// kind, `+0x14` and `+0x110` cleared; with a table it is installed and
    /// the manager turns active (true). The owner handle and the
    /// registration with the global list (`0x00C54F40`) are the caller's.
    ///
    /// Original: 0x00A89480
    pub fn init(&mut self, kind: i32, table: Option<&[[f32; 9]]>, editor: bool) -> bool {
        if editor {
            self.flags &= 0x7eff_ffff;
        }
        self.search = SearchStack::default();
        self.search.allocate(8);
        self.wait = 30.0;
        self.kind = kind;
        self.rows_installed = false;
        self.pitch_follow = false;
        match table {
            Some(t) => {
                self.install_table(t);
                self.flags |= flag::ACTIVE;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sight(dist: f32, visible: bool) -> Sight {
        Sight { eye: Vec3::new(0.0, 1.6, 0.0), yaw: 0.0, pitch: 0.0, target: Vec3::new(0.0, 0.0, dist), visible }
    }

    #[test]
    fn search_stack_runs_down_and_pops() {
        let mut s = SearchStack::default();
        s.push(4, 600.0);
        s.push(2, 600.0);
        for _ in 0..600 {
            s.tick(1.0);
        }
        assert_eq!(s.entries.len(), 2);
        s.tick(1.0);
        assert_eq!(s.entries, vec![(600.0, 4)]);
        assert_eq!(s.timer, 600.0);
        s.push(1, -1.0);
        s.tick(1000.0);
        assert_eq!(s.entries.len(), 2, "a negative time holds");
    }

    #[test]
    fn scout_then_notice_then_battle() {
        let mut m = CautionManager::new(Some((60.0, 15.0, 15.0)), Some((60.0, 20.0, 25.0)));
        // 20 m: the scout cone only. 21 frames make it suspicious, then the
        // level-1 meter (b = 1) fills: notice.
        let mut ev = None;
        for _ in 0..30 {
            ev = ev.or(m.update(&sight(20.0, true), 1.0));
        }
        assert_eq!(ev, Some(CautionEvent::Notice));
        assert_eq!(m.level, 2);
        // Inside the reflex cone while suspicious: battle at once.
        assert_eq!(m.update(&sight(10.0, true), 1.0), Some(CautionEvent::Battle));
        // A battle comrade in the cones (sight sharing).
        let m = CautionManager::new(None, None);
        assert!(m.sees(&sight(10.0, true), COMRADE_HEIGHT));
        assert!(!m.sees(&sight(40.0, true), COMRADE_HEIGHT));
        // Hidden: nothing.
        let mut m = CautionManager::new(None, None);
        for _ in 0..100 {
            assert_eq!(m.update(&sight(10.0, false), 1.0), None);
        }
    }

    #[derive(Default)]
    struct Owner {
        absent: bool,
        dying: bool,
        refuse: bool,
        calls: Vec<OwnerSlot>,
        dir: Vec<DirectorCall>,
        marks: u32,
    }

    impl CautionOwner for Owner {
        fn present(&self) -> bool {
            !self.absent
        }
        fn dying(&self) -> bool {
            self.dying
        }
        fn call(&mut self, slot: OwnerSlot) {
            self.calls.push(slot);
        }
        fn may_change(&mut self) -> bool {
            !self.refuse
        }
        fn class_ok(&self) -> bool {
            false
        }
        fn reset_mark(&mut self) {
            self.marks += 1;
        }
        fn director(&mut self, call: DirectorCall, _arg: i32) {
            self.dir.push(call);
        }
    }

    #[test]
    fn owner_layer_changes_levels() {
        let g = ReactGate::default();
        let mut m = CautionManager::new(None, None);
        let mut o = Owner::default();
        assert!(m.rise_to_alert(&mut o, g));
        assert_eq!(m.level, 3);
        assert_eq!(o.calls, vec![OwnerSlot::Leave(1), OwnerSlot::AlertUp]);
        assert!(!m.rise_to_alert(&mut o, g), "already at 3");
        // The caution message from 3 drops to notice.
        o.calls.clear();
        m.caution_message(&mut o, g);
        assert_eq!(m.level, 2);
        assert_eq!(o.calls, vec![OwnerSlot::Leave(3), OwnerSlot::DropNotice]);
        // Down to 1: the mark reset unless bit 27.
        assert!(m.change_level(&mut o, g, 1, 0));
        assert_eq!(o.marks, 1);
        m.flags |= flag::NO_WAIT_RESET;
        m.set_level(2);
        m.change_level(&mut o, g, 1, 0);
        assert_eq!(o.marks, 1);
        m.flags &= !flag::NO_WAIT_RESET;
        // Battle goes through the director.
        assert!(m.to_battle(&mut o, g, 1));
        assert_eq!(m.level, 4);
        assert_eq!(o.dir, vec![DirectorCall::UpBattle]);
        assert!(!m.to_battle(&mut o, g, 1));
    }

    #[test]
    fn can_react_gates() {
        let mut m = CautionManager::new(None, None);
        let mut o = Owner::default();
        assert!(m.can_react(&mut o, ReactGate::default()));
        assert!(!m.can_react(&mut o, ReactGate { debug: debug::NO_REACT_A, flag6: false }));
        assert!(!m.can_react(&mut o, ReactGate { debug: 0, flag6: true }), "class test fails");
        o.refuse = true;
        assert!(!m.can_react(&mut o, ReactGate::default()));
        o.refuse = false;
        m.flags |= flag::LOCKED;
        assert!(!m.can_react(&mut o, ReactGate::default()));
        m.flags &= !flag::LOCKED;
        o.dying = true;
        assert!(!m.can_react(&mut o, ReactGate::default()));
        assert_eq!(m.level, 0, "a dying owner zeroes the level");
    }

    #[test]
    fn notice_keeps_the_point_and_init_installs() {
        let g = ReactGate::default();
        let mut m = CautionManager::new(None, None);
        let mut o = Owner::default();
        m.notice_at(&mut o, g, None, Vec4::new(1.0, 2.0, 3.0, 1.0));
        assert_eq!(m.level, 4);
        assert_eq!(m.point, Vec4::new(1.0, 2.0, 3.0, 1.0));
        let mut m = CautionManager::new(None, None);
        assert!(!m.init(5, None, false));
        assert!(!m.rows_installed);
        assert!(m.search.entries.capacity() >= 8);
        assert!(m.init(5, Some(&DEFAULT_TABLE[2..3]), true));
        assert_eq!(m.kind, 5);
        assert_eq!(m.rows[2].reflex_dist2, 2500.0);
        m.search.push(2, 10.0);
        m.search.clear();
        assert!(m.search.entries.is_empty());
        assert_eq!(m.search.timer, -1.0);
    }
}
