//! `<id>_DRInfo.bxm` (`DamageRigidList`): a breakable stage object's damage
//! levels and the work that steps them (`docs/re/functions.md`, "DRInfo
//! damage levels"; `docs/blademode.md`).
//!
//! An entry has up to five levels `Lv0..Lv4`; each holds hit points (`Hp`,
//! 500 when absent), the collision bodies (`ColList`) and meshes
//! (`MeshList`) shown at that level, a break effect (`EffId`), a sound
//! (`SeId`), an effect hold time (`EffKt`) and a `Command` line. The root's
//! `CommandList` holds extra body / mesh / command groups a level's `COMnn`
//! word runs. R-00's objects have one `DamageRigid` entry; the work keeps
//! that one (the exe holds up to 32).
//!
//! Command words are matched as substrings (`strstr`, `0x00FDBBD0`) after
//! upper-casing, in the exe's order, so `DELAL` wins over `DEL`, `RTIME`
//! over `TIME` and `HITDYNA` over `DYNA`.

use bevy::math::Vec3;
use mgrr_formats::bxm::{Bxm, Node};

/// Hit points of a level without an `Hp` node (`0x009287C0`).
pub const DEFAULT_HP: f32 = 500.0;
/// Levels per entry (`Lv0..Lv4`, every loop of `0x00928FF0` / `0x00929100`).
pub const LEVELS: usize = 5;
/// Frames a hit locks the entry (`0x0092B680`: bit 29, `+0x20`).
pub const DAMAGE_LOCK: f32 = 20.0;
/// Hit flag that stops reading the entry's hits (`0x0092B680`).
pub const HIT_IGNORE: u32 = 0x4000_0000;
/// Hit flag that breaks a flag-8 entry outright (`0x0092B680`).
pub const HIT_FORCE: u32 = 0x40_0000;
/// Attack id that never damages (`0x0092B680`).
pub const ID_IGNORED: u32 = 0x1B0;
/// Attack id that damages only `BULLET` / flag-8 entries or forced hits.
pub const ID_BULLET: u32 = 0x146;
const MAX_DAMAGE: f32 = 99999.0;

/// A level's break effect (`EffId`, `0x0092A0A0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelEffect {
    /// The first three characters as a decimal EST id, played at the object
    /// (`0x004039A0(id, object, 0)`, then moved to the point).
    Own(u32),
    /// The decimal number after `CORE`: played with `0x004039A0(id, object,
    /// −1)` on the object's effect controller at the point, flag 4. Which
    /// pack the −1 selects is not resolved.
    Core(u32),
}

impl LevelEffect {
    /// `0x0092A0A0`'s reading of the `EffId` string (empty: none).
    pub fn parse(s: &str) -> Option<LevelEffect> {
        let s = s.trim().to_ascii_uppercase();
        if s.is_empty() {
            return None;
        }
        if let Some(i) = s.find("CORE") {
            return Some(LevelEffect::Core((strtol(&s[i + 4..], 10) as u32) & 0xFFFF));
        }
        let head: String = s.chars().take(3).collect();
        Some(LevelEffect::Own((strtol(&head, 10) as u32) & 0xFFFF))
    }
}

/// One damage level of `DRInfo`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DamageLevel {
    pub command: String,
    /// Hit points (`0x009287C0`: a float, 500 when absent).
    pub hp: f32,
    /// `ColList` names (`0x00929D00`).
    pub collisions: Vec<String>,
    /// `MeshList` names (`0x00929E60`).
    pub meshes: Vec<String>,
    pub effect: Option<LevelEffect>,
    /// `SeId` (`0x009291C0`: played at the object when non-empty).
    pub sound: Option<String>,
    /// `EffKt` (`0x00928830`): frames of the object's effect timer (`+8`,
    /// the max of the levels passed).
    pub eff_kt: f32,
}

/// One `CommandList` group (`0x0092A7D0`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CommandGroup {
    /// Its `id` attribute (a byte), matched by `COMnn`.
    pub id: u8,
    pub collisions: Vec<String>,
    pub meshes: Vec<String>,
    pub command: String,
}

/// `<id>_DRInfo.bxm`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DamageInfo {
    /// The entry's `id` attribute (`0x00929840`: a u16 into `+4`).
    pub id: u16,
    pub levels: Vec<DamageLevel>,
    pub command_list: Vec<CommandGroup>,
}

/// Every child's `name` attribute (`0x00929D00` / `0x00929E60` walk the
/// list's children by index).
fn names(list: Option<&Node>) -> Vec<String> {
    list.map_or_else(Vec::new, |n| n.children.iter().filter_map(|c| c.attr("name").map(str::to_string)).collect())
}

impl DamageInfo {
    /// Original: 0x0092B4E0, 0x00929840, 0x009287C0, 0x009288B0, 0x00928930, 0x00929D00, 0x00929E60
    ///
    /// The read of the first `DamageRigid` entry (id, per level `Hp`,
    /// `ColList`, `MeshList`, `Command`) and the `CommandList`. The entry
    /// array (`0x00928A20`, `0x0092B2C0`, `0x0092A530`, `0x0092A5D0`,
    /// `0x0092AE50`, `0x0092B420`, `0x0092B460`) is Rust ownership here.
    pub fn parse(bytes: &[u8]) -> Option<DamageInfo> {
        let bxm = Bxm::parse(bytes).ok()?;
        let dr = bxm.root.find("DamageRigidList")?.children.first()?;
        let mut levels = Vec::new();
        for i in 0..LEVELS {
            let Some(l) = dr.child(&format!("Lv{i}")) else { break };
            levels.push(DamageLevel {
                command: l.child_text("Command").unwrap_or("").trim().to_string(),
                hp: l.child_text("Hp").and_then(|s| s.trim().parse().ok()).unwrap_or(DEFAULT_HP),
                collisions: names(l.child("ColList")),
                meshes: names(l.child("MeshList")),
                effect: l.child_text("EffId").and_then(LevelEffect::parse),
                sound: l.child_text("SeId").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
                eff_kt: l.child_text("EffKt").and_then(|s| s.trim().parse().ok()).unwrap_or(0.0),
            });
        }
        let id = dr.attr("id").and_then(|s| s.trim().parse().ok()).unwrap_or(0xFFFF);
        let command_list = bxm
            .root
            .find("CommandList")
            .map_or_else(Vec::new, |cl| {
                cl.children
                    .iter()
                    .map(|g| CommandGroup {
                        id: g.attr("id").and_then(|s| s.trim().parse().ok()).unwrap_or(0),
                        collisions: names(g.child("ColList")),
                        meshes: names(g.child("MeshList")),
                        command: g.child_text("Command").unwrap_or("").trim().to_string(),
                    })
                    .collect()
            });
        Some(DamageInfo { id, levels, command_list })
    }

    /// Meshes of levels after the first (destroyed variants).
    pub fn later_meshes(&self) -> impl Iterator<Item = &str> {
        let first: Vec<&str> = self.levels.first().map_or_else(Vec::new, |l| l.meshes.iter().map(String::as_str).collect());
        self.levels.iter().skip(1).flat_map(|l| l.meshes.iter().map(String::as_str)).filter(move |m| !first.contains(m))
    }
}

/// C `strtol` over the leading number of `s` (0 when there is none).
fn strtol(s: &str, radix: u32) -> i64 {
    let t = s.trim_start();
    let (neg, t) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let end = t.find(|c: char| !c.is_digit(radix)).unwrap_or(t.len());
    let v = i64::from_str_radix(&t[..end], radix).unwrap_or(0);
    if neg {
        -v
    } else {
        v
    }
}

/// `0x00DDE300(lo, hi)` with the engine's random word `r`.
fn rand_range(r: u32, lo: f32, hi: f32) -> f32 {
    let f = (r >> 8) as f32 / 16_777_215.0;
    (1.0 - f) * hi + lo * f
}

/// Original: 0x00928DE0 — the hit points left over `works`' entries.
pub fn hp_sum(works: &[DamageWork]) -> f32 {
    works.iter().map(|w| w.hp).sum()
}

/// One hit read from a current-level body (`0x00915860`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyHit {
    pub damage: f32,
    pub id: u32,
    pub flags: u32,
    /// The hit point (inferred: the vector `0x0092A0A0` places the effect at).
    pub at: Vec3,
}

/// What a `DRInfo` step asks of the object.
#[derive(Debug, Clone, PartialEq)]
pub enum DamageEvent {
    /// Level `level` ran out: its effect (`0x0092A0A0` / `0x0092A6D0`) and
    /// sound (`0x009291C0`). `at`: the hit point when a hit broke it; a
    /// timer break (`TIME` / `RTIME`) passes `0x0092A6D0`'s normalised
    /// direction from the object to its own `+0x50` instead (unresolved
    /// what that places). A hit break also calls the owner's vfunc +0x2F4
    /// with the level (`by_hit`).
    Broke { level: usize, effect: Option<LevelEffect>, sound: Option<String>, at: Option<Vec3>, by_hit: bool },
    /// `0x00928FF0`: every level's bodies removed and meshes hidden, then
    /// this level's bodies added and meshes shown.
    LevelShown { level: usize },
    /// `0x009298F0`: the new level's bodies take the transforms and
    /// velocities of the old bodies with the same layer.
    CopyBodies { level: usize },
    /// `0x00929100` (`MDEL`, or its timer ran out): every level's bodies
    /// removed and meshes hidden.
    AllOff,
    /// The `DEL` timer ran out: the owner's vfunc +0x20 (the exe calls it
    /// every frame after; sent once).
    Hidden,
    /// The object is deleted (`0x009FDDE0`).
    Deleted,
    /// `DEL` / `DELAL`: every body of every level gets motion type 4.
    BodiesFixed,
    /// `RECONST`: the level's bodies rebuilt (`0x008F2630`).
    Reconst { level: usize },
    /// `COMnn` → `CommandList` group `id`: its `ColList` bodies rebuilt
    /// (when the object has a collision set).
    CommandBodies { id: u8 },
    /// `HITDYNA` / `DYNA` in a group's command: each group body becomes
    /// dynamic (motion 1 / 2, quality 0xB; `DYNA` puts the object's layer
    /// in the high word), keeps its velocity; owner `+0x364` bit 1 off.
    BodiesDynamic { id: u8, layer: bool },
    /// `GRnn`: each group body's `+0x1FE` short = the high half of n × 0.5.
    BodiesWord1fe { id: u8, value: f32 },
}

/// The `DRInfo` work of one object (its single entry): `0x0092B4E0` load,
/// `0x0092AEB0` commands, `0x0092B680` damage, `0x0092BCD0` update.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DamageWork {
    /// The entry's level `+6`; `None` = 0xFF (ended) or no `DRInfo`.
    pub level: Option<usize>,
    /// The current level's hit points `+0` (re-read on a level change).
    pub hp: f32,
    pub levels: Vec<DamageLevel>,
    pub command_list: Vec<CommandGroup>,
    /// The object has its collision set (work `+0x48`): commands run only
    /// then (`0x0092B350`). Inferred: every loaded `DRInfo` object.
    pub collision_set: bool,
    /// Hit lock (entry bit 29) and its frames `+0x20`.
    pub locked: bool,
    pub lock: f32,
    /// Entry `+0x10`: the `MDELnn` timer (entry bit 30, `mdel`) and the
    /// `DELAL` fade time (work bit 30, `fading`) share it.
    pub timer10: f32,
    pub mdel: bool,
    pub fading: bool,
    /// Entry `+8`: the level whose meshes fade (the level when `DELAL` ran).
    pub fade_level: Option<usize>,
    /// Entry `+0x18`: alpha lost a frame (`DELAL`: 1 / frames; `ALFnn`: 1 / n).
    pub rate: f32,
    /// Alpha of the fading level's meshes (their `+0x2C`, `0x009295C0`).
    pub alpha: f32,
    /// `TIME` (n × 60) / `RTIME` (rand(0, n)) frames until the next level
    /// as a hit would (`+0x14`, entry bit 28).
    pub timer: Option<f32>,
    /// Entry `+7`: the `CommandList` group fading (`ALFnn`), its alpha.
    pub group_fade: Option<u8>,
    pub group_alpha: f32,
    /// `DEL` + 2 hex digits: frames until hidden and deleted (work `+4`,
    /// bit 31).
    pub del: Option<f32>,
    /// The effect timer `+8` (`EffKt`, the max of the levels passed).
    pub effect_timer: f32,
    /// `CUTOFF`: when the owner has its cut control (`+0x370`, created by
    /// `0x009FD240`, which clears its word 0 and sets `+0x364` 0x400000),
    /// word 0 of it = 1 and `+0x364` 0x400000 off (the cut-off word,
    /// `mgrr_cut::permit`; `0x00AC8E10` writes the same pair). The
    /// permission `0x00A1B020` then refuses every unforced cut; the stage
    /// objects copy it into `CuttableInstance::permit`.
    pub cut_off: bool,
    /// `DELAL`: the owner's `+0x364` 0x100000 off (meaning not resolved).
    pub owner_flag_100000_off: bool,
    pub hidden: bool,
    pub deleted: bool,
    /// The entry's flags `+0x24` (1: only attack ids 0x56 / 0x57 damage,
    /// 2: every hit is 99999, 4: hits count but do no damage unless the id
    /// is 0x18E, 8: hits with flag 0x400000 are 99999). No `DRInfo` load
    /// function writes it: source not found in the exe, so 0.
    pub entry_flags: u32,
    /// `BULLET` (bit 25): attack id 0x146 damages the entry.
    pub bullet: bool,
    /// `PL` (bit 23) / `EM` (bit 24): set, no reader found in the DRInfo
    /// functions.
    pub pl: bool,
    pub em: bool,
    /// Set by a flag-8 entry hit with 0x400000 (work bit 0x4000000).
    pub forced_break: bool,
}

impl DamageWork {
    /// Original: 0x0092B4E0 (entry set-up), 0x0092B350 — the entry at level 0 with its hit points, level 0's
    /// commands, then `0x00928FF0(0)`. Init events are dropped (the
    /// loader hides the later levels' meshes itself).
    pub fn new(info: &DamageInfo) -> DamageWork {
        let mut w = DamageWork {
            level: (!info.levels.is_empty()).then_some(0),
            hp: info.levels.first().map_or(0.0, |l| l.hp),
            levels: info.levels.clone(),
            command_list: info.command_list.clone(),
            collision_set: true,
            alpha: 1.0,
            group_alpha: 1.0,
            ..Default::default()
        };
        let mut ev = Vec::new();
        w.commands(0, 0, &mut ev);
        w
    }

    fn level_has(&self, n: usize) -> (bool, bool) {
        self.levels.get(n).map_or((false, false), |l| (!l.collisions.is_empty(), !l.meshes.is_empty()))
    }

    /// Original: 0x0092B350, 0x00929A50 — level `n`'s `Command` words split
    /// on spaces, upper-cased, through `0x0092AEB0`.
    fn commands(&mut self, n: usize, rand: u32, events: &mut Vec<DamageEvent>) {
        if n >= LEVELS || !self.collision_set {
            return;
        }
        let Some(line) = self.levels.get(n).map(|l| l.command.clone()) else { return };
        for w in line.split(' ').filter(|w| !w.is_empty()) {
            self.command_word(&w.to_ascii_uppercase(), n, rand, events);
        }
    }

    /// Original: 0x0092AEB0 — one upper-cased command word of level `n`.
    pub fn command_word(&mut self, w: &str, n: usize, rand: u32, events: &mut Vec<DamageEvent>) {
        let tail = |k: usize| w.get(k..).unwrap_or("");
        if w.contains("RECONST") {
            if self.level_has(n).0 {
                events.push(DamageEvent::Reconst { level: n });
            }
        } else if w.contains("MDEL") {
            match w.len() {
                4 => events.push(DamageEvent::AllOff),
                6 => {
                    self.timer10 = strtol(tail(4), 16) as f32 * 60.0;
                    self.mdel = true;
                }
                _ => {}
            }
        } else if w.contains("DELAL") {
            let frames = strtol(tail(5), 16) as f32 * 60.0;
            // 0: the exe only warns.
            if frames != 0.0 {
                self.timer10 = frames;
                self.fading = true;
                self.fade_level = self.level;
                self.rate = 1.0 / frames;
                events.push(DamageEvent::BodiesFixed);
                self.owner_flag_100000_off = true;
            }
        } else if w.contains("DEL") {
            let frames = if w.len() == 5 { strtol(tail(3), 16) as f32 * 60.0 } else { 0.0 };
            self.del = Some(frames);
            events.push(DamageEvent::BodiesFixed);
        } else if w.contains("COM") {
            self.run_group((strtol(tail(3), 10) & 0xFF) as u8, events);
        } else if w.contains("RTIME") {
            self.timer = Some(rand_range(rand, 0.0, strtol(tail(5), 16) as f32));
        } else if w.contains("TIME") {
            self.timer = Some(strtol(tail(4), 16) as f32 * 60.0);
        } else if w.contains("CUTOFF") {
            self.cut_off = true;
        } else {
            self.bullet |= w.contains("BULLET");
            self.pl |= w.contains("PL");
            self.em |= w.contains("EM");
        }
    }

    /// Original: 0x0092A7D0 — `CommandList` group `id`: bodies rebuilt,
    /// its command words through `0x00929290`. (Its meshes are collected
    /// into a list freed on return.)
    fn run_group(&mut self, id: u8, events: &mut Vec<DamageEvent>) {
        let groups: Vec<CommandGroup> = self.command_list.iter().filter(|g| g.id == id).cloned().collect();
        for g in groups {
            if self.collision_set && !g.collisions.is_empty() {
                events.push(DamageEvent::CommandBodies { id });
            }
            for w in g.command.split(' ').filter(|w| !w.is_empty()) {
                self.group_word(&w.to_ascii_uppercase(), &g, events);
            }
        }
    }

    /// Original: 0x00929290 — a `CommandList` command word.
    fn group_word(&mut self, w: &str, g: &CommandGroup, events: &mut Vec<DamageEvent>) {
        let two_hex = |k: usize| strtol(&w.chars().skip(k).take(2).collect::<String>(), 16);
        if w.contains("ALF") {
            self.group_fade = Some(g.id);
            self.rate = 1.0 / two_hex(3) as f32;
        } else if w.contains("RECONST") {
            if self.collision_set && !g.collisions.is_empty() {
                events.push(DamageEvent::CommandBodies { id: g.id });
            }
        } else if w.contains("HITDYNA") {
            events.push(DamageEvent::BodiesDynamic { id: g.id, layer: false });
        } else if w.contains("DYNA") {
            events.push(DamageEvent::BodiesDynamic { id: g.id, layer: true });
        } else if w.contains("GR") && !g.collisions.is_empty() {
            events.push(DamageEvent::BodiesWord1fe { id: g.id, value: two_hex(2) as f32 * 0.5 });
        }
    }

    /// Original: 0x0092A0A0, 0x0092A6D0, 0x009291C0, 0x009298F0, 0x00928FF0
    ///
    /// The current level ran out (`0x0092B680` with `at`, `0x0092BCD0`'s
    /// timer without): effect / sound, `EffKt`, the next level's commands,
    /// its bodies' transforms, then the next level if it has bodies or
    /// meshes, else the entry ends. (`0x0092B680` tests entry bit 27 after
    /// `0x00929A50`, which clears it first, so the carry never stops there.)
    fn advance(&mut self, at: Option<Vec3>, rand: u32, events: &mut Vec<DamageEvent>) {
        let Some(n) = self.level else { return };
        let l = &self.levels[n];
        events.push(DamageEvent::Broke { level: n, effect: l.effect, sound: l.sound.clone(), at, by_hit: at.is_some() });
        self.effect_timer = self.effect_timer.max(l.eff_kt);
        self.commands(n + 1, rand, events);
        let m = n + 1;
        let (bodies, meshes) = if m < LEVELS { self.level_has(m) } else { (false, false) };
        if bodies {
            events.push(DamageEvent::CopyBodies { level: m });
        }
        if bodies || meshes {
            self.level = Some(m);
            events.push(DamageEvent::LevelShown { level: m });
            self.hp = self.levels[m].hp;
        } else {
            self.level = None;
            self.hp = 0.0;
        }
    }

    /// Original: 0x0092B680 — one frame of the entry's body hits at the
    /// world rate `rate`. Returns whether a hit was taken.
    pub fn damage(&mut self, hits: &[BodyHit], rate: f32, rand: u32, events: &mut Vec<DamageEvent>) -> bool {
        if self.level.is_none() || self.timer.is_some() || self.fading {
            return false;
        }
        if self.locked {
            self.lock -= rate;
            if self.lock < 0.0 {
                self.locked = false;
            }
            return false;
        }
        let mut taken = false;
        for h in hits {
            if h.flags & HIT_IGNORE != 0 {
                break;
            }
            if h.id == ID_IGNORED || h.damage == 0.0 {
                continue;
            }
            let mut damage = h.damage;
            self.locked = true;
            self.lock = DAMAGE_LOCK;
            let e = self.entry_flags;
            if e & 8 != 0 && h.flags & HIT_FORCE != 0 {
                self.forced_break = true;
                damage = MAX_DAMAGE;
            }
            if h.id == ID_BULLET && !self.bullet && e & 8 == 0 && h.flags & HIT_FORCE == 0 {
                damage = 0.0;
            }
            if e & 2 != 0 {
                damage = MAX_DAMAGE;
            }
            if e & 1 != 0 && h.id != 0x56 && h.id != 0x57 {
                damage = 0.0;
            }
            taken = true;
            if (e & 4 != 0 && h.id != 0x18E) || damage <= 0.0 {
                continue;
            }
            loop {
                if self.level.is_none() || self.timer.is_some() {
                    break;
                }
                let hp = self.hp;
                self.hp = hp - damage;
                damage -= hp;
                if self.hp <= 0.0 {
                    self.advance(Some(h.at), rand, events);
                }
                if damage <= 0.0 {
                    break;
                }
            }
        }
        taken
    }

    /// Original: 0x0092BCD0, 0x009295C0, 0x0092AC10, 0x00929100 — one frame
    /// at the world rate `rate`.
    pub fn update(&mut self, rate: f32, rand: u32, events: &mut Vec<DamageEvent>) {
        if self.deleted {
            return;
        }
        if self.effect_timer > 0.0 {
            self.effect_timer -= rate;
        }
        if let Some(t) = self.del.as_mut() {
            *t -= rate;
            let out = *t < 0.0;
            if out && !self.hidden {
                self.hidden = true;
                events.push(DamageEvent::Hidden);
            }
            if out && self.effect_timer <= 0.0 {
                self.del = None;
                self.deleted = true;
                events.push(DamageEvent::Deleted);
                return;
            }
        }
        if self.levels.is_empty() {
            return;
        }
        if self.mdel {
            self.timer10 -= rate;
            if self.timer10 < 0.0 {
                self.mdel = false;
                events.push(DamageEvent::AllOff);
            }
        }
        if let Some(t) = self.timer.as_mut() {
            *t -= rate;
            if *t < 0.0 {
                self.timer = None;
                self.advance(None, rand, events);
            }
        }
        if self.fading {
            self.timer10 -= rate;
            if self.timer10 >= 0.0 {
                // `0x009295C0`: per call, not scaled by the world rate; its
                // answer is not used here.
                group_fade_step(&mut self.alpha, self.rate);
            } else {
                self.fading = false;
                self.deleted = true;
                events.push(DamageEvent::Deleted);
            }
        }
        if self.group_fade.is_some() && group_fade_step(&mut self.group_alpha, self.rate) {
            self.group_fade = None;
        }
    }
}

/// One frame of a fading mesh alpha (`+0x2C`): `rate` off, clamped at 0.
/// Returns whether it went below 0 (an alpha landing exactly on 0 does not
/// count; the next call does).
/// Original: 0x009295C0 (the fading level's meshes), 0x0092AC10 (the
/// `ALFnn` group's `MeshList` meshes, matched by name). Both answer 1 when
/// any mesh was clamped (the byte at `[esp+0xE]`, set beside the clamp in
/// `0x0092AC10`'s listing); `0x0092BCD0` ends the group fade (entry `+7` =
/// 0xFF) on `0x0092AC10`'s answer and ignores `0x009295C0`'s (the `DELAL`
/// fade ends on its `+0x10` timer).
pub fn group_fade_step(alpha: &mut f32, rate: f32) -> bool {
    let a = *alpha - rate;
    if a < 0.0 {
        *alpha = 0.0;
        true
    } else {
        *alpha = a;
        false
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn group_fade_ends_below_zero() {
        let mut a = 0.5;
        assert!(!super::group_fade_step(&mut a, 0.25));
        assert!(!super::group_fade_step(&mut a, 0.25));
        assert_eq!(a, 0.0);
        assert!(super::group_fade_step(&mut a, 0.25));
        assert_eq!(a, 0.0);
    }

    use super::*;

    fn level(hp: f32, command: &str, sound: &str) -> DamageLevel {
        DamageLevel { command: command.into(), hp, effect: Some(LevelEffect::Own(1)), sound: Some(sound.into()), ..Default::default() }
    }

    fn hit(damage: f32, id: u32, flags: u32) -> [BodyHit; 1] {
        [BodyHit { damage, id, flags, at: Vec3::ZERO }]
    }

    fn unlock(w: &mut DamageWork) {
        w.locked = false;
        w.lock = 0.0;
    }

    #[test]
    fn effect_strings() {
        assert_eq!(LevelEffect::parse(""), None);
        assert_eq!(LevelEffect::parse("105"), Some(LevelEffect::Own(105)));
        assert_eq!(LevelEffect::parse("10512"), Some(LevelEffect::Own(105)));
        assert_eq!(LevelEffect::parse("core71"), Some(LevelEffect::Core(71)));
    }

    #[test]
    fn strtol_and_rand() {
        assert_eq!(strtol("1A", 16), 26);
        assert_eq!(strtol("", 16), 0);
        assert_eq!(strtol("12x", 10), 12);
        assert_eq!(rand_range(0, 0.0, 10.0), 10.0);
        assert_eq!(rand_range(u32::MAX, 0.0, 10.0), 0.0);
    }

    /// The car's `DRInfo` (`bm0080`): 5 hit points to the first explosion,
    /// 15 more to the second, then `DEL00` (deleted once the effect timer
    /// ran out); damage carries over levels; a hit locks for 20 frames.
    #[test]
    fn car_damage_levels() {
        let mut lv = vec![level(5.0, "", "core_se_exp_car"), level(15.0, "", "core_se_exp_car_2nd"), level(500.0, "DEL00", "")];
        lv[0].eff_kt = 120.0;
        lv[1].meshes.push("m".into());
        lv[2].meshes.push("m".into());
        let mut w = DamageWork::new(&DamageInfo { levels: lv, ..Default::default() });
        let mut ev = Vec::new();
        assert!(w.damage(&hit(3.0, 0, 0), 1.0, 0, &mut ev));
        assert!(ev.is_empty() && w.hp == 2.0);
        // Locked: 20 frames count down, the 21st goes below 0.
        for _ in 0..21 {
            assert!(!w.damage(&hit(3.0, 0, 0), 1.0, 0, &mut ev));
        }
        assert!(!w.locked);
        // 2 + 15 at once: both levels break, level 2's DEL00 runs.
        assert!(w.damage(&hit(17.0, 0, 0), 1.0, 0, &mut ev));
        assert_eq!(ev.iter().filter(|e| matches!(e, DamageEvent::Broke { .. })).count(), 2);
        assert!(ev.contains(&DamageEvent::LevelShown { level: 2 }));
        assert_eq!(w.del, Some(0.0));
        w.update(1.0, 0, &mut ev);
        assert!(w.hidden && !w.deleted, "waits for the effect timer");
        for _ in 0..120 {
            w.update(1.0, 0, &mut ev);
        }
        assert!(w.deleted);
    }

    /// R-00's pipes (`bm0020`): level 0 breaks, level 1 has no meshes or
    /// bodies so the entry ends, but its `DEL` still runs.
    #[test]
    fn pipe_breaks_and_is_deleted() {
        let mut w = DamageWork::new(&DamageInfo { levels: vec![level(2.0, "", "core_se_brk_mthl_pipe_s"), level(500.0, "DEL", "")], ..Default::default() });
        let mut ev = Vec::new();
        assert!(w.damage(&hit(2.0, 0, 0), 1.0, 0, &mut ev));
        assert_eq!(w.level, None);
        assert_eq!(w.del, Some(0.0));
        w.update(1.0, 0, &mut ev);
        assert!(w.deleted);
    }

    #[test]
    fn del_digits_are_seconds_and_need_five_chars() {
        let mut w = DamageWork::default();
        let mut ev = Vec::new();
        w.command_word("DEL02", 0, 0, &mut ev);
        assert_eq!(w.del, Some(120.0));
        w.command_word("DEL2", 0, 0, &mut ev);
        assert_eq!(w.del, Some(0.0));
        assert!(ev.iter().all(|e| *e == DamageEvent::BodiesFixed));
    }

    #[test]
    fn mdel_delal_time_words() {
        let mut ev = Vec::new();
        let mut w = DamageWork { levels: vec![level(1.0, "", "")], level: Some(0), alpha: 1.0, ..Default::default() };
        w.command_word("MDEL", 0, 0, &mut ev);
        assert_eq!(ev, vec![DamageEvent::AllOff]);
        w.command_word("MDEL01", 0, 0, &mut ev);
        assert!(w.mdel && w.timer10 == 60.0);
        w.command_word("TIME02", 0, 0, &mut ev);
        assert_eq!(w.timer, Some(120.0));
        w.command_word("RTIME10", 0, 0, &mut ev);
        assert_eq!(w.timer, Some(16.0), "rand(0, 16) frames, not seconds");
        let mut f = DamageWork { levels: vec![level(1.0, "", "")], level: Some(0), alpha: 1.0, ..Default::default() };
        f.command_word("DELAL0", 0, 0, &mut ev);
        assert!(!f.fading, "0 seconds only warns");
        f.command_word("DELAL1", 0, 0, &mut ev);
        assert!(f.fading && f.timer10 == 60.0 && f.fade_level == Some(0) && !f.cut_off);
        assert!(!f.damage(&hit(5.0, 0, 0), 1.0, 0, &mut ev), "a fading object takes no hits");
        let mut ev = Vec::new();
        for _ in 0..61 {
            f.update(1.0, 0, &mut ev);
        }
        assert!(f.deleted && f.alpha < 0.01);
        assert_eq!(ev, vec![DamageEvent::Deleted]);
    }

    #[test]
    fn flag_words_are_substrings() {
        let mut w = DamageWork::default();
        let mut ev = Vec::new();
        w.command_word("BULLET", 0, 0, &mut ev);
        w.command_word("PLEM", 0, 0, &mut ev);
        assert!(w.bullet && w.pl && w.em);
        w.command_word("CUTOFF", 0, 0, &mut ev);
        assert!(w.cut_off);
    }

    #[test]
    fn time_break_stops_the_carry_and_runs_later() {
        let mut lv = vec![level(1.0, "", ""), level(5.0, "TIME01", ""), level(5.0, "", "")];
        lv[1].meshes.push("a".into());
        lv[2].meshes.push("b".into());
        let mut w = DamageWork::new(&DamageInfo { levels: lv, ..Default::default() });
        let mut ev = Vec::new();
        w.damage(&hit(100.0, 0, 0), 1.0, 0, &mut ev);
        assert_eq!(w.level, Some(1), "level 1's TIME stops the carry");
        assert_eq!(w.timer, Some(60.0));
        let mut ev = Vec::new();
        for _ in 0..61 {
            w.update(1.0, 0, &mut ev);
        }
        assert_eq!(w.level, Some(2));
        assert!(matches!(ev[0], DamageEvent::Broke { level: 1, at: None, by_hit: false, .. }));
    }

    #[test]
    fn command_list_group() {
        let info = DamageInfo {
            levels: vec![level(1.0, "", ""), level(500.0, "COM3", "")],
            command_list: vec![CommandGroup { id: 3, collisions: vec!["c".into()], meshes: vec![], command: "hitdyna alf02 gr04".into() }],
            ..Default::default()
        };
        let mut w = DamageWork::new(&info);
        let mut ev = Vec::new();
        w.damage(&hit(1.0, 0, 0), 1.0, 0, &mut ev);
        assert!(ev.contains(&DamageEvent::CommandBodies { id: 3 }));
        assert!(ev.contains(&DamageEvent::BodiesDynamic { id: 3, layer: false }));
        assert!(ev.contains(&DamageEvent::BodiesWord1fe { id: 3, value: 2.0 }));
        assert_eq!(w.group_fade, Some(3));
        w.update(1.0, 0, &mut ev);
        w.update(1.0, 0, &mut ev);
        // At exactly 0 the fade goes on; it ends when a step goes below 0.
        assert_eq!((w.group_fade, w.group_alpha), (Some(3), 0.0));
        w.update(1.0, 0, &mut ev);
        assert_eq!(w.group_fade, None);
    }

    #[test]
    fn attack_id_and_entry_flag_filter() {
        let info = DamageInfo { levels: vec![level(5.0, "", ""), level(500.0, "DEL", "")], ..Default::default() };
        let mut ev = Vec::new();
        let mut w = DamageWork::new(&info);
        assert!(!w.damage(&hit(3.0, ID_IGNORED, 0), 1.0, 0, &mut ev));
        assert!(!w.damage(&hit(3.0, 1, HIT_IGNORE), 1.0, 0, &mut ev));
        assert!(w.damage(&hit(3.0, ID_BULLET, 0), 1.0, 0, &mut ev), "taken, no damage");
        assert_eq!(w.hp, 5.0);
        let mut w = DamageWork::new(&DamageInfo { levels: vec![level(5.0, "BULLET", ""), level(500.0, "DEL", "")], ..Default::default() });
        assert!(w.bullet);
        w.damage(&hit(3.0, ID_BULLET, 0), 1.0, 0, &mut ev);
        assert_eq!(w.hp, 2.0);
        let mut w = DamageWork::new(&info);
        w.entry_flags = 2;
        w.damage(&hit(1.0, 7, 0), 1.0, 0, &mut ev);
        assert_eq!(w.level, None, "99999 breaks every level");
        let mut w = DamageWork::new(&info);
        w.entry_flags = 1;
        w.damage(&hit(3.0, 7, 0), 1.0, 0, &mut ev);
        assert_eq!(w.hp, 5.0);
        unlock(&mut w);
        w.damage(&hit(3.0, 0x57, 0), 1.0, 0, &mut ev);
        assert_eq!(w.hp, 2.0);
        let mut w = DamageWork::new(&info);
        w.entry_flags = 8;
        w.damage(&hit(1.0, 7, HIT_FORCE), 1.0, 0, &mut ev);
        assert!(w.forced_break && w.level.is_none());
    }
}
