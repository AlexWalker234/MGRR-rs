//! Raiden-side engine helpers of the `0x00600000..0x008D90B0` block and the light
//! list step `0x00E087F0`, ported with their engine calls as trait methods or
//! ordered op lists (batch 13). The pure filters they use live in
//! `raiden_helpers_85c.rs` (`gut_candidate_ok`, `datsu_start`) and
//! `raiden_rows_b10.rs` (`LightGroups`).
#![allow(dead_code)] // tested pure ports; their callers are engine objects not in the port

use super::raiden_helpers_85c::{gut_candidate_ok, GutCandidate, STATE_WORK_FIELD};
use super::raiden_rows_b10::{LightGroups, LightNode};

// ---------------------------------------------------------------- 0x008774A0 / 0x008B86A0

/// The engine calls of the two "apply the state work" thunks.
pub trait StateWorkEngine {
    /// The state object `+0x5E0` exists; its `vtable +4` class test runs against
    /// `class` (`DAT_01B35B20` / `DAT_01B35B90`, result unused).
    fn class_test(&mut self, class: u32) -> bool;
    /// `0x00B7AB30(field)` with the word at `+0x524`.
    fn b7ab30(&mut self, field: u32);
}

pub const STATE_CLASS_774A0: u32 = 0x01B3_5B20;
pub const STATE_CLASS_8B86A0: u32 = 0x01B3_5B90;

/// Original: 0x008774A0 (class `0x01B35B20`) / 0x008B86A0 (class `0x01B35B90`): with a
/// state object, its class test (the result is not used), then `0x00B7AB30(+0x524)`
/// in both branches.
pub fn apply_state_work(has_state: bool, class: u32, e: &mut impl StateWorkEngine) {
    if has_state {
        e.class_test(class);
    }
    e.b7ab30(STATE_WORK_FIELD);
}

// ---------------------------------------------------------------- 0x008AAA30

/// Original: 0x008AAA30 -- the effect controller `+0x190`'s `vtable +8` with
/// `(10.0, 0, 0)`; `call` is that vtable slot.
pub fn effect_fade(call: impl FnOnce(f32, u32, u32)) {
    let (t, a, b) = super::raiden_helpers_85c::effect_fade_args();
    call(t, a, b);
}

// ---------------------------------------------------------------- 0x008A5FC0

/// The sub-weapon attach slot and Raiden's hand bone of `0x008A5FC0`.
pub const SUB_WEAPON_SLOT: u32 = 6;
pub const SUB_WEAPON_BONE: u32 = 0x700;

/// The engine calls of [`attach_sub_weapon`].
pub trait AttachEngine {
    /// `0x00A9E060(slot)`: detach.
    fn detach(&mut self, slot: u32);
    /// `0x00A8C5F0(slot, model +0x4F0, bone object 0x00A81330(0x700, 0), 0x700, 0)`.
    fn attach(&mut self, slot: u32, bone: u32);
    /// `0x00A943E0(slot)`: the attachment record, if any.
    fn has_record(&mut self, slot: u32) -> bool;
    /// `0x008A20E0`: offset (`+0x30`) and rotation (`+0x20`) of the sub-weapon kind.
    fn offset(&mut self) -> ([f32; 4], [f32; 4]);
    /// Writes the record's `+0x30..+0x3C` and `+0x20..+0x2C`.
    fn set_record(&mut self, slot: u32, offset: [f32; 4], rotation: [f32; 4]);
}

/// Original: 0x008A5FC0 -- detach slot 6, attach it to bone 0x700 and, when the
/// record exists, store `0x008A20E0`'s offset and rotation in it.
pub fn attach_sub_weapon(e: &mut impl AttachEngine) {
    e.detach(SUB_WEAPON_SLOT);
    e.attach(SUB_WEAPON_SLOT, SUB_WEAPON_BONE);
    if e.has_record(SUB_WEAPON_SLOT) {
        let (o, r) = e.offset();
        e.set_record(SUB_WEAPON_SLOT, o, r);
    }
}

// ---------------------------------------------------------------- 0x0088FAA0 / 0x008C23E0

/// One entry of the guts list (`0x00C1C880` `+4`, count `+0xC`) as the engine resolves it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GutEntry {
    /// `0x00A81330` gives an entity.
    pub entity: bool,
    /// `0x00A7C8A0` gives its object (class `0x01BE9CA8` cast).
    pub object: bool,
    /// The candidate's `+0x968` handle resolves to a model (`0x00A7C800`).
    pub model: bool,
    /// The values the filter reads (hidden / excluded / heights / `+0x910` /
    /// `+0x988` / distance² / yaw delta).
    pub cand: GutCandidate,
}

/// Original: 0x0088FAA0 (`require_f988_zero = true`) / 0x008C23E0 (`false`): the list
/// `+0x344` (count `+0x350` reset to 0) gets the index of every entry passing
/// [`gut_candidate_ok`], in list order; nothing without the owner's model
/// (`0x00A7C800`). Returns the indices (the exe returns `+0x344`).
pub fn collect_guts(owner_model: bool, entries: &[GutEntry], any_height: bool, radius: f32, window: f32, require_f988_zero: bool) -> Vec<usize> {
    if !owner_model {
        return Vec::new();
    }
    entries
        .iter()
        .enumerate()
        .filter(|(_, g)| {
            g.entity && !g.cand.hidden && !g.cand.excluded && g.object && g.model && gut_candidate_ok(&g.cand, any_height, radius, window, require_f988_zero)
        })
        .map(|(n, _)| n)
        .collect()
}

// ---------------------------------------------------------------- 0x0089C390 (gut pick)

/// The radius² of `0x0089C390`'s gut pick (10 m).
pub const DATSU_PICK_RADIUS_SQ: f32 = 100.0;

/// One collected gut as `0x0089C390` re-reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DatsuGut {
    pub entity: bool,
    pub hidden: bool,
    pub object: bool,
    /// Object `+0x690`.
    pub f690: u32,
    pub model: bool,
    /// Distance² from Raiden (`vtable +0x204` position).
    pub dist_sq: f32,
}

/// Original: 0x0089C390 (gut pick) -- the LAST collected gut with an entity (not
/// hidden), an object with `+0x690` 0, a model and within 10 m wins: the exe computes
/// the yaw difference (`0x00DDBA30`) but never uses it, so there is no nearest pick.
pub fn datsu_pick_gut(guts: &[DatsuGut]) -> Option<usize> {
    guts.iter().rposition(|g| g.entity && !g.hidden && g.object && g.f690 == 0 && g.model && g.dist_sq <= DATSU_PICK_RADIUS_SQ)
}

/// Original: 0x0089C390 (target test after the pick) -- the picked object must be of
/// class `0x01BE9CA8`; its handle becomes the target; an object in state 2 (`+0x870`)
/// must also resolve its `+0x8F8` handle. This is `DatsuStartIn::target_ok`.
pub fn datsu_target_ok(picked: bool, class_ok: bool, state_870: i32, handle_8f8_ok: bool) -> bool {
    picked && class_ok && (state_870 != 2 || handle_8f8_ok)
}

// ---------------------------------------------------------------- 0x00E087F0

/// The light list `0x00E087F0` steps: nodes in an arena, linked by `+0x28` (towards the
/// head) / `+0x2C` (away), head `+0x38`; dead nodes from the pool range go back to the
/// free list `+8` (count `+0x10`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LightList {
    pub nodes: Vec<LightNode>,
    /// `+0x28` / `+0x2C` per node.
    pub prev: Vec<Option<usize>>,
    pub next: Vec<Option<usize>>,
    /// `+0x38`.
    pub head: Option<usize>,
    /// Nodes that belong to the pool (`+0x18`, `+0x1C` × 0x34 bytes).
    pub pooled: Vec<bool>,
    /// The free list `+8` (pushed at the front) and its count `+0x10`.
    pub free: Vec<usize>,
    pub free_count: i32,
    pub groups: LightGroups,
    /// `DAT_01DD9160` is set (else the warning `DAT_016CC124` and no value).
    pub manager: bool,
}

/// Original: 0x00E03BD0 / 0x00E087F0 (per-node step) -- the exe's order: with `+0x1C`
/// set: `+0x24` < 1 counts `+0x20` down (at < 1: `+0x14` = 1, `+0x20` = 0, `+0x1C` = 0)
/// and `+0x10` = `+0x14`; else `+0x10` = 1 and `+0x24` − 1. Without `+0x1C` nothing.
/// The value `+0x18` follows when the manager exists.
pub fn light_node_step(n: &mut LightNode, groups: &LightGroups, manager: bool) {
    if n.f1c != 0 {
        if n.f24 < 1.0 {
            n.f20 -= 1.0;
            if n.f20 < 1.0 {
                n.f14 = 1.0;
                n.f20 = 0.0;
                n.f1c = 0;
            }
            n.f10 = n.f14;
        } else {
            n.f10 = 1.0;
            n.f24 -= 1.0;
        }
    }
    if manager {
        super::raiden_rows_b10::node_value(n, groups);
    }
}

impl LightList {
    /// Original: 0x00E087F0 -- the group cascade, the new nodes (`0x00E143A0`, each
    /// pushed at the head), then every node from the head: life `+8` < 1 unlinks it
    /// (pool nodes back to the free list), the others step.
    pub fn step(&mut self, mut incoming: impl FnMut() -> Option<usize>) {
        self.groups.cascade();
        while let Some(n) = incoming() {
            if let Some(h) = self.head {
                self.prev[h] = Some(n);
                self.next[n] = Some(h);
            }
            self.head = Some(n);
        }
        let mut cur = self.head;
        while let Some(n) = cur {
            cur = self.next[n];
            if self.nodes[n].life < 1.0 {
                match self.prev[n] {
                    None => self.head = self.next[n],
                    Some(p) => self.next[p] = self.next[n],
                }
                if let Some(x) = self.next[n] {
                    self.prev[x] = self.prev[n];
                }
                self.prev[n] = None;
                self.next[n] = None;
                if self.pooled[n] {
                    self.free.insert(0, n);
                    self.free_count += 1;
                }
            } else {
                light_node_step(&mut self.nodes[n], &self.groups, self.manager);
            }
        }
    }
}

// ---------------------------------------------------------------- 0x00600000

/// The bullet description `0x00600000` fills for each pod (word = 4-byte index).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PodBullet {
    /// Word 0 bit 2 is set; word 1 the id `0x3B005`.
    pub id: u32,
    /// Words 5..8: 30, 150, 30, `0xA00`.
    pub w5: u32,
    pub w6: u32,
    pub w7: u32,
    pub w8: u32,
    /// Word 9: RAY's `+0x8E8`.
    pub w9: u32,
    /// Word `0x44` (BulletId) `0x81`, word `0x45` (behaviour kind) 6.
    pub bullet_id: u32,
    pub kind: u32,
    /// Word `0x5C`: `0x009F8B40()` (the group).
    pub group: u32,
    /// Raiden's position (`0x00C13920` `vtable +0x28(0)` → `0x00A7C8B0`), else zero.
    pub target: [f32; 4],
    /// Slot `i`'s point (`+0x1210 + i*0x10`) and the second point (`+0x1280 + i*0x10`).
    pub slot: usize,
    /// `0x00416E30`'s speed and range.
    pub speed: f32,
    pub range: f32,
}

pub const POD_COUNT: usize = 7;
pub const POD_SPEED: f32 = 0.1;
pub const POD_RANGE: f32 = 800.0;

/// Original: 0x00600000 -- 7 bullets, one per slot, each fired through the bullet
/// manager `0x00AD3BE0(+0x4F0, desc)` (the caller fires them in order).
pub fn pod_bullets(f8e8: u32, group: u32, raiden: Option<[f32; 4]>) -> Vec<PodBullet> {
    (0..POD_COUNT)
        .map(|slot| PodBullet {
            id: 0x3B005,
            w5: 0x1E,
            w6: 0x96,
            w7: 0x1E,
            w8: 0xA00,
            w9: f8e8,
            bullet_id: 0x81,
            kind: 6,
            group,
            target: raiden.unwrap_or([0.0; 4]),
            slot,
            speed: POD_SPEED,
            range: POD_RANGE,
        })
        .collect()
}

// ---------------------------------------------------------------- 0x00602820

/// The calls `0x00602820` makes on a created impact wave, in order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WaveOp {
    /// Object `+0x1210` = 1.
    SetActive,
    /// Wave `+0x380` = object `+0x940`, `+0x38C` = 1.
    Owner,
    /// Wave `vtable +0x20(0x1E, room +0xB9C, 0)`.
    Start { kind: u32 },
    /// `0x00D77C50(+0x4F0, -1)`.
    Bind,
    /// Wave `+0x510` = 0.4 (radius).
    Radius(f32),
    /// `0x00A8C370(wave, +0x760)` (attack data), `0x00D7B0F0`, `0x00D7B890`.
    AttackData,
    /// Effect 0 at the object (`0x004039A0`, `0x00DFFB20(+0xDB0)`, `0x00E030A0`,
    /// `0x00A8C8B0(+0x4B0)`).
    Effect(u32),
}

pub const WAVE_LAYER: u32 = 2;
pub const WAVE_RADIUS: f32 = 0.4;

/// Original: 0x00602820 -- `0x00D7DF90(2, +0xB9C, matrix of +0x940)` creates a
/// `CollisionImpactWave`; when it exists, the ops in order. None: nothing.
pub fn impact_wave(created: bool) -> Vec<WaveOp> {
    if !created {
        return Vec::new();
    }
    vec![WaveOp::SetActive, WaveOp::Owner, WaveOp::Start { kind: 0x1E }, WaveOp::Bind, WaveOp::Radius(WAVE_RADIUS), WaveOp::AttackData, WaveOp::Effect(0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guts_and_pick() {
        let ok = GutEntry { entity: true, object: true, model: true, cand: GutCandidate { f910: 1, dist_sq: 1.0, ..Default::default() } };
        let bad = GutEntry { cand: GutCandidate { f988: 1, ..ok.cand }, ..ok };
        assert_eq!(collect_guts(true, &[ok, bad, ok], false, 2.0, 1.0, true), vec![0, 2]);
        assert_eq!(collect_guts(true, &[ok, bad], false, 2.0, 1.0, false), vec![0, 1]);
        assert!(collect_guts(false, &[ok], false, 2.0, 1.0, false).is_empty());
        let g = DatsuGut { entity: true, object: true, model: true, dist_sq: 4.0, ..Default::default() };
        assert_eq!(datsu_pick_gut(&[g, g, DatsuGut { dist_sq: 101.0, ..g }]), Some(1));
        assert!(datsu_target_ok(true, true, 2, true) && !datsu_target_ok(true, true, 2, false));
    }

    #[test]
    fn light_list_unlinks_and_steps() {
        let mut l = LightList { manager: true, ..Default::default() };
        for _ in 0..3 {
            l.nodes.push(LightNode { life: 1.0, f0c: 1.0, ..Default::default() });
            l.prev.push(None);
            l.next.push(None);
            l.pooled.push(true);
        }
        l.groups.f7c = 1.0;
        l.nodes[1].life = 0.0;
        let mut q = vec![2, 1, 0];
        l.step(|| q.pop());
        assert_eq!(l.head, Some(2));
        assert_eq!((l.next[2], l.prev[0]), (Some(0), Some(2)));
        assert_eq!((l.free.clone(), l.free_count), (vec![1], 1));
        // Without +0x1C the step leaves +0x10 alone.
        let mut n = LightNode { f10: 0.3, f24: 5.0, ..Default::default() };
        light_node_step(&mut n, &l.groups, false);
        assert_eq!((n.f10, n.f24), (0.3, 5.0));
    }

    #[test]
    fn pods_and_wave() {
        let p = pod_bullets(9, 3, None);
        assert_eq!(p.len(), 7);
        assert_eq!((p[6].slot, p[0].id, p[0].bullet_id, p[0].kind, p[0].w9), (6, 0x3B005, 0x81, 6, 9));
        assert_eq!(impact_wave(true)[4], WaveOp::Radius(0.4));
        assert!(impact_wave(false).is_empty());
        struct E(Vec<u32>);
        impl StateWorkEngine for E {
            fn class_test(&mut self, c: u32) -> bool {
                self.0.push(c);
                true
            }
            fn b7ab30(&mut self, f: u32) {
                self.0.push(f);
            }
        }
        let mut e = E(vec![]);
        apply_state_work(true, STATE_CLASS_8B86A0, &mut e);
        assert_eq!(e.0, vec![STATE_CLASS_8B86A0, 0x524]);
    }
}
