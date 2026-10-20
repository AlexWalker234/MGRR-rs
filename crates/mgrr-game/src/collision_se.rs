//! Collision / footstep / hit sound tables (0x009CA1B0..0x009D1F40, "Game
//! system 2: sound tables").
//!
//! The rule lookups and the per-pair cooldown are the game's own logic; the
//! cue they produce is posted through the port's audio (Wwise in the exe:
//! `0x00E5E080` at a position, `0x00E5E170` at an object).
#![allow(dead_code)]

/// Object id of the stage (`0x009CA1B0`).
pub const STAGE_ID: u32 = 0x70_0000;
/// The "no object" class `0x009CC2E0` uses (and `0x009CBA50` rejects).
pub const CLASS_NONE: u32 = 0x9_0000;

/// A 12-byte SE rule record of a phase material set: the object it is for
/// (table 4 only; `None` = any), the material key and the default flag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeRule {
    pub object: Option<u32>,
    pub material: i32,
    pub default: bool,
    /// The cue pair the record points at (`[0]` cue, `[1]` DLC alternate).
    pub cue: Option<(u32, u32)>,
}

/// A phase material set's five rule tables (`this[0..4]`, counts
/// `this[5..9]`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeRuleSet {
    /// `0x2C`-byte entry key (`+0x28`) the request's `[0]` selects.
    pub key: u32,
    /// [0] fallback, [1] player class, [2] enemy class, [3] the stage /
    /// background classes, [4] per object.
    pub tables: [Vec<SeRule>; 5],
}

/// Which record a lookup returned (table, index).
pub type RuleRef = (usize, usize);

/// Object class tests `0x009CA1B0` asks: `0x009F9500`, player
/// (`0x009F9350`) and enemy (`0x009F93B0`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClassTests {
    pub f9500: bool,
    pub player: bool,
    pub enemy: bool,
}

fn scan(t: &[SeRule], material: i32, fallback: &mut Option<RuleRef>, table: usize) -> Option<RuleRef> {
    for (i, r) in t.iter().enumerate() {
        if r.material == material {
            return Some((table, i));
        }
        if r.default {
            *fallback = Some((table, i));
        }
    }
    None
}

impl SeRuleSet {
    /// Original: 0x009CA1B0 (SE rule for a collision request: first the per
    /// object table (not for the stage), then by the object's class group,
    /// then the fallback table; inside a table the record with the material,
    /// else the last default record).
    pub fn lookup(&self, object: u32, material: i32, cls: ClassTests) -> Option<RuleRef> {
        let mut fb = None;
        if object != STAGE_ID && !self.tables[4].is_empty() {
            for (i, r) in self.tables[4].iter().enumerate() {
                if r.object.is_none_or(|o| o == object) {
                    if r.material == material {
                        return Some((4, i));
                    }
                    if r.default {
                        fb = Some((4, i));
                    }
                }
            }
            if fb.is_some() {
                return fb;
            }
        }
        let class = object & 0xF_0000;
        let group = !cls.f9500 && ![0x9_0000, 0xD_0000, 0xE_0000, 0xF_0000].contains(&class) && object != STAGE_ID;
        if group {
            let t = if cls.player {
                1
            } else if cls.enemy {
                2
            } else {
                0
            };
            if t != 0 {
                if let Some(r) = scan(&self.tables[t], material, &mut fb, t) {
                    return Some(r);
                }
                if fb.is_some() {
                    return fb;
                }
            }
        } else {
            for (i, r) in self.tables[3].iter().enumerate() {
                if r.material == material {
                    return Some((3, i));
                }
                if r.default {
                    // The exe points the fallback into table 4 at this index.
                    fb = (i < self.tables[4].len()).then_some((4, i));
                }
            }
            if fb.is_some() {
                return fb;
            }
        }
        scan(&self.tables[0], material, &mut fb, 0).or(fb)
    }

    pub fn rule(&self, r: RuleRef) -> Option<&SeRule> {
        self.tables.get(r.0)?.get(r.1)
    }
}

/// A collision SE request (`0x009CAE00` layout): `[0]` set key, `[1]`
/// material, `[2]` object id, `[4..7]` position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeRequest {
    pub set_key: u32,
    pub material: i32,
    pub object: u32,
    pub position: [f32; 4],
}

impl Default for SeRequest {
    /// Original: 0x009CAE00 (reset: object -1, the rest 0).
    fn default() -> Self {
        SeRequest { set_key: 0, material: 0, object: u32::MAX, position: [0.0; 4] }
    }
}

/// Original: 0x009CB4F0 (play the collision SE of a request): the request's
/// set among the phase's sets (`DAT_01B78830[set]`), its rule, the rule's
/// cue (the DLC alternate when `0x00A4A2D0` and one exists), posted at the
/// position by `post`; a failed post is logged. Returns the post result.
pub fn play_collision_se(sets: &[SeRuleSet], req: &SeRequest, cls: ClassTests, alternate: bool, post: impl FnOnce(u32, [f32; 4]) -> u32, log: &mut Vec<String>) -> u32 {
    let Some(set) = sets.iter().find(|s| s.key == req.set_key) else { return 0 };
    let Some(rule) = set.lookup(req.object, req.material, cls).and_then(|r| set.rule(r)) else { return 0 };
    let Some((cue, alt)) = rule.cue else { return 0 };
    if cue == 0 {
        return 0;
    }
    let cue = if alternate && alt != 0 { alt } else { cue };
    let h = post(cue, req.position);
    if h == 0 {
        log.push(format!("collision se failed: set {:x} cue {:x}", req.set_key, cue));
    }
    h
}

/// A masked rule record of the footstep / collision tables: id match
/// `key == mask & id` and material match `mat_key == mat_mask & material`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MaskRule {
    pub key: u32,
    pub mask: u32,
    /// Footstep only: attribute (-1 = any).
    pub attr: u32,
    pub mat_key: u32,
    pub mat_mask: u32,
    /// Collision only (`+0x14`): bit 1 needs a hit, bit 0 not the same class.
    pub flags: u32,
    pub cue: u32,
}

/// A group of rules selected by `key == mask & id` (16-byte group entry).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RuleGroup {
    pub key: u32,
    pub mask: u32,
    pub rules: Vec<MaskRule>,
}

/// Original: 0x009CAB20 (footstep rule: id, attribute (or -1) and material).
pub fn footstep_rule(g: &RuleGroup, id: u32, attr: u32, material: u32) -> Option<&MaskRule> {
    g.rules.iter().find(|r| r.key == r.mask & id && (r.attr == u32::MAX || r.attr == attr) && r.mat_key == r.mat_mask & material)
}

/// Original: 0x009CABD0 (collision rule, 32-byte records: id and material).
pub fn collision_rule(g: &RuleGroup, id: u32, material: u32) -> Option<&MaskRule> {
    g.rules.iter().find(|r| r.key == r.mask & id && r.mat_key == r.mat_mask & material)
}

/// Original: 0x009CB9F0 (footstep SE cue by object, attribute and material
/// from the `SeFootstep` tables `DAT_01B781F8`; 0 when the first matching
/// group has no rule).
pub fn footstep_cue(groups: &[RuleGroup], id: u32, attr: u32, material: u32) -> u32 {
    match groups.iter().find(|g| g.key == g.mask & id) {
        Some(g) => footstep_rule(g, id, attr, material).map(|r| r.cue).unwrap_or(0),
        None => 0,
    }
}

/// Entries of the collision SE cooldown table (`DAT_01B78230`, 0x600 bytes).
pub const COOLDOWN_SLOTS: usize = 128;

/// One cooldown slot: the object, the rule and the time it started (> 0 =
/// in use).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CooldownSlot {
    pub object: u32,
    pub rule: usize,
    pub time: i32,
}

/// The collision SE tables `DAT_01B78200` and the cooldown slots.
#[derive(Clone, Debug, PartialEq)]
pub struct CollisionSe {
    pub groups: Vec<RuleGroup>,
    pub slots: [CooldownSlot; COOLDOWN_SLOTS],
    pub log: Vec<String>,
}

impl Default for CollisionSe {
    fn default() -> Self {
        CollisionSe { groups: Vec::new(), slots: [CooldownSlot::default(); COOLDOWN_SLOTS], log: Vec::new() }
    }
}

impl CollisionSe {
    /// Original: 0x009CBA50 (collision SE cue for an object of class `cls`
    /// hitting class `other` with `material`: none for the empty class or a
    /// negative material; the first matching group's rule; flag 2 needs a
    /// hit, flag 1 rejects the same class; one sound per object and rule
    /// while its slot is in use (*inferred*: `0x00A7C9B0` compares handles,
    /// 0 = same); a free slot takes the object, the rule and `now`
    /// (`0x00FDBC60`); no free slot → a warning and 0).
    pub fn cue(&mut self, object: u32, cls: u32, hit: bool, other: u32, material: i32, now: i32) -> u32 {
        if cls == CLASS_NONE || material < 0 {
            return 0;
        }
        let Some(gi) = self.groups.iter().position(|g| g.key == g.mask & cls) else { return 0 };
        let g = &self.groups[gi];
        let Some(ri) = g.rules.iter().position(|r| r.key == r.mask & cls && r.mat_key == r.mat_mask & other) else { return 0 };
        let rule = g.rules[ri];
        if rule.flags & 2 != 0 && !hit {
            return 0;
        }
        if rule.flags & 1 != 0 && cls == other {
            return 0;
        }
        let mut free = None;
        for (i, s) in self.slots.iter().enumerate() {
            if s.time < 1 {
                free.get_or_insert(i);
            } else if s.object == object && s.rule == ri {
                return 0;
            }
        }
        match free {
            Some(i) => {
                self.slots[i] = CooldownSlot { object, rule: ri, time: now };
                rule.cue
            }
            None => {
                self.log.push("collision se slots full".into());
                0
            }
        }
    }
}

/// One side of a contact for `0x009CC2E0`: its object handle, the object's
/// class (`+0x4B4`, `None` without object → 0x90000), its hit flag and the
/// material it reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContactSide {
    pub handle: u32,
    pub class: Option<u32>,
    pub hit: bool,
    pub material: i32,
}

/// Original: 0x009CC2E0 (collision sound between two contact bodies), thunk
/// 0x009CC420 (caller the contact listener `0x0092F1C0`): side A's cue
/// against B's class with B's material, posted at A; when the classes
/// differ, side B's against A's with A's material, posted at B. Returns the
/// (cue, handle) posts.
pub fn contact_sounds(se: &mut CollisionSe, a: ContactSide, b: ContactSide, now: i32) -> Vec<(u32, u32)> {
    let ca = a.class.unwrap_or(CLASS_NONE);
    let cb = b.class.unwrap_or(CLASS_NONE);
    let mut out = Vec::new();
    let c = se.cue(a.handle, ca, a.hit, cb, b.material, now);
    if c != 0 {
        out.push((c, a.handle));
    }
    if cb != ca {
        let c = se.cue(b.handle, cb, b.hit, ca, a.material, now);
        if c != 0 {
            out.push((c, b.handle));
        }
    }
    out
}

/// The hit record fields `0x009D1F40` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HitRecord {
    /// `[0..3]` position.
    pub position: [f32; 4],
    /// `[10]` material.
    pub material: i32,
    /// `[0xB]` set key.
    pub set_key: u32,
    /// `[0xE]` bone matrix translation (`+0x30..`), when a bone is given.
    pub bone_pos: Option<[f32; 3]>,
    /// `[0x11]` target object id.
    pub object: u32,
}

/// Original: 0x009D1F40 (hit sound request from a hit record: the bone's
/// position when it has one, else the record's; true when a sound played).
pub fn hit_request(h: &HitRecord) -> SeRequest {
    let mut r = SeRequest { set_key: h.set_key, material: h.material, object: h.object, ..Default::default() };
    r.position = match h.bone_pos {
        Some(p) => [p[0], p[1], p[2], 0.0],
        None => h.position,
    };
    r
}

/// Original: 0x009CA8A0 (attack table lookup and apply: index = vfunc +0x9C;
/// -1 → false; else vfunc +0xE8(index, a) and true).
pub fn lookup_and_apply(find: impl FnOnce() -> i32, apply: impl FnOnce(i32)) -> bool {
    let i = find();
    if i == -1 {
        return false;
    }
    apply(i);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(material: i32, default: bool, cue: u32) -> SeRule {
        SeRule { object: None, material, default, cue: Some((cue, cue + 1)) }
    }

    #[test]
    fn lookup_order() {
        let mut s = SeRuleSet::default();
        s.tables[0] = vec![rule(5, false, 0x10), rule(9, true, 0x20)];
        s.tables[2] = vec![rule(5, false, 0x30)];
        s.tables[4] = vec![SeRule { object: Some(0x20010), material: 7, default: false, cue: Some((0x40, 0)) }];
        let enemy = ClassTests { enemy: true, ..Default::default() };
        assert_eq!(s.lookup(0x20010, 7, enemy), Some((4, 0)));
        assert_eq!(s.lookup(0x20010, 5, enemy), Some((2, 0)));
        assert_eq!(s.lookup(0x20010, 6, enemy), Some((0, 1)));
        assert_eq!(s.lookup(STAGE_ID, 5, ClassTests::default()), Some((0, 0)));
        let mut log = Vec::new();
        let req = SeRequest { set_key: 0, material: 5, object: 0x20010, position: [1.0; 4] };
        let h = play_collision_se(&[s.clone()], &req, enemy, true, |c, _| c, &mut log);
        assert_eq!(h, 0x31);
    }

    #[test]
    fn cooldown_one_per_pair() {
        let mut se = CollisionSe::default();
        se.groups = vec![RuleGroup { key: 0x20000, mask: 0xF0000, rules: vec![MaskRule { key: 0x20000, mask: 0xF0000, mat_key: 0, mat_mask: 0, flags: 1, cue: 0x99, ..Default::default() }] }];
        assert_eq!(se.cue(1, 0x20000, true, 0x10000, 0, 5), 0x99);
        assert_eq!(se.cue(1, 0x20000, true, 0x10000, 0, 6), 0);
        assert_eq!(se.cue(2, 0x20000, true, 0x10000, 0, 6), 0x99);
        assert_eq!(se.cue(3, 0x20000, true, 0x20000, 0, 6), 0);
        assert_eq!(se.cue(3, CLASS_NONE, true, 0x20000, 0, 6), 0);
    }

    #[test]
    fn footstep_and_requests() {
        let g = RuleGroup { key: 1, mask: 0xF, rules: vec![MaskRule { key: 1, mask: 0xF, attr: u32::MAX, mat_key: 2, mat_mask: 0xF, cue: 0x55, ..Default::default() }] };
        assert_eq!(footstep_cue(&[g], 0x11, 3, 0x12), 0x55);
        let r = hit_request(&HitRecord { bone_pos: Some([1.0, 2.0, 3.0]), object: 4, ..Default::default() });
        assert_eq!(r.position, [1.0, 2.0, 3.0, 0.0]);
        assert_eq!(SeRequest::default().object, u32::MAX);
        assert!(!lookup_and_apply(|| -1, |_| {}));
    }
}
