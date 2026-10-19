//! Small members of the lock / Zan target managers (`0x00C4D900..0x00C6AB00`):
//! the phase area lookup, the per-slot entity gather, the tracked point
//! list adds, the XML load wrapper, the sound-handle check and the two
//! "nearest targets" picks of `TargetManagerImplement`.
//!
//! The engine calls these make (shape tests, bone frames, the entity
//! gather of a slot, the XML parser, the sound queries) are passed in as
//! closures, named by their addresses.

use crate::camera_core::{Mat, IDENTITY};
use bevy::prelude::*;

/// The shape a phase area points to (`node+0x0C`): its id and the origin at
/// `shape+0x10..0x18` used as the translation of the local matrix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AreaShape {
    pub id: u32,
    pub origin: Vec3,
}

/// One node of the phase area list (`this+0x14 .. this+0x18`, next at
/// `node+0x1C`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseArea {
    /// `+0x00` (copied out whole).
    pub w0: u32,
    /// `+0x02` (the high half of `+0x00`): the bone the area follows,
    /// −1 = the object's root frame.
    pub bone: i16,
    /// `+0x04`.
    pub w1: u32,
    /// `+0x08`: its low byte −1 = an unset area.
    pub id: i16,
    /// `+0x0C`.
    pub shape: AreaShape,
    /// `+0x10` (copied with `0x00A7C960`).
    pub handle: u32,
    /// `+0x14`: bit 0 = armed.
    pub flags: u32,
}

impl PhaseArea {
    /// Armed (`+0x14` bit 0) and set (the char at `+0x08` not −1).
    pub fn active(&self) -> bool {
        self.flags & 1 != 0 && (self.id as u16 & 0xFF) != 0xFF
    }
}

/// The first armed phase area that holds `point`, in list order.
///
/// Without a player object (`0x00A81330` / `0x00A7C8A0`) the shape is tested
/// in world space (`inside_world`, `0x00D900C0`). With one, the shape is
/// tested through an identity matrix moved to the shape's origin and the
/// object's frame (`object+0x10`), or the area's bone frame (`0x00A12210`)
/// when the area names a bone that exists (`inside_framed`, `0x00D90100`).
///
/// Original: 0x00C4FD00
pub fn find_phase_area(
    areas: &[PhaseArea],
    point: Vec3,
    object_frame: Option<&Mat>,
    bone_frame: &dyn Fn(i16) -> Option<Mat>,
    inside_world: &dyn Fn(&AreaShape, Vec3) -> bool,
    inside_framed: &dyn Fn(&AreaShape, Vec3, &Mat, &Mat) -> bool,
) -> Option<PhaseArea> {
    areas.iter().copied().find(|a| {
        if !a.active() {
            return false;
        }
        match object_frame {
            None => inside_world(&a.shape, point),
            Some(obj) => {
                let mut local = IDENTITY;
                local[12] = a.shape.origin.x;
                local[13] = a.shape.origin.y;
                local[14] = a.shape.origin.z;
                let frame = if a.bone != -1 { bone_frame(a.bone).unwrap_or(*obj) } else { *obj };
                inside_framed(&a.shape, point, &local, &frame)
            }
        }
    })
}

/// The output list of [`gather_slots`]: the exe's resettable list (count
/// reset only while its buffer exists).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct EntityList {
    /// Whether the buffer (`+0x04`) exists.
    pub allocated: bool,
    pub items: Vec<Entity>,
}

/// The number of entity slots of the manager (`this+0x20`, 0x7170 bytes
/// each).
pub const SLOT_COUNT: usize = 32;

/// Gather the entities of all 32 slots into `out`.
///
/// One 256-entry scratch array is shared by every slot: `fill(slot, scratch)`
/// (`0x00CA36D0`) fills it and returns a count that is summed into the
/// result; after each slot every entry of the scratch array is appended to
/// `out` (its vtable `+0x0C`). No list = 0.
///
/// Original: 0x00C50000
pub fn gather_slots(out: Option<&mut EntityList>, fill: &mut dyn FnMut(usize, &mut Vec<Entity>) -> i32) -> i32 {
    let Some(out) = out else {
        return 0;
    };
    if out.allocated {
        out.items.clear();
    }
    let mut scratch: Vec<Entity> = Vec::with_capacity(256);
    let mut total = 0;
    for slot in 0..SLOT_COUNT {
        total += fill(slot, &mut scratch);
        out.items.extend(scratch.iter().copied());
    }
    total
}

/// One record of the tracked point list (built on the stack by the three
/// adds, then inserted with `0x00C567E0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackedPoint {
    /// The owner handle (copied with `0x00A7C940`).
    pub owner: Entity,
    /// −1 (0xFFFF) for a world point, else the bone.
    pub bone: i16,
    /// Set by the offset add only.
    pub has_offset: bool,
    pub pos: Vec3,
    /// Zero except for the offset add.
    pub offset: Vec3,
    /// Always (1, 1, 1).
    pub scale: Vec3,
    /// 1.0 except for the offset add.
    pub weight: f32,
    pub a: u32,
    pub b: u32,
    /// Set by the world add only.
    pub world: bool,
}

/// The tracked point list: capacity `+0x08`, count `+0x0C`, the records at
/// `+0x18` (a critical section at `+0x38` taken while `+0x50` is set).
#[derive(Debug, Clone, PartialEq)]
pub struct TrackedPoints {
    pub cap: usize,
    pub items: Vec<TrackedPoint>,
}

impl TrackedPoints {
    pub fn with_cap(cap: usize) -> Self {
        Self { cap, items: Vec::new() }
    }

    // DEVIATION: no critical section; the `&mut` borrow gives the same
    // exclusivity. The keyed container at `+0x18` is an insertion-ordered
    // `Vec`, and a full list just reports `false` instead of logging
    // `DAT_016A7080`.
    fn push(&mut self, p: TrackedPoint) -> bool {
        if self.items.len() < self.cap {
            self.items.push(p);
            true
        } else {
            false
        }
    }

    fn record(owner: Entity, bone: i16, pos: Vec3, a: u32, b: u32) -> TrackedPoint {
        TrackedPoint {
            owner,
            bone,
            has_offset: false,
            pos,
            offset: Vec3::ZERO,
            scale: Vec3::ONE,
            weight: 1.0,
            a,
            b,
            world: false,
        }
    }

    /// A world point (bone −1, world flag set).
    ///
    /// Original: 0x00C62C50
    pub fn add_world(&mut self, owner: Entity, pos: Vec3, a: u32, b: u32) -> bool {
        self.push(TrackedPoint { world: true, ..Self::record(owner, -1, pos, a, b) })
    }

    /// A point on a bone.
    ///
    /// Original: 0x00C62FE0
    pub fn add_bone(&mut self, owner: Entity, bone: i16, pos: Vec3, a: u32, b: u32) -> bool {
        self.push(Self::record(owner, bone, pos, a, b))
    }

    /// A point on a bone with an offset and a weight.
    ///
    /// Original: 0x00C630C0
    #[allow(clippy::too_many_arguments)]
    pub fn add_bone_offset(&mut self, owner: Entity, bone: i16, pos: Vec3, offset: Vec3, a: u32, weight: f32, b: u32) -> bool {
        self.push(TrackedPoint { has_offset: true, offset, weight, ..Self::record(owner, bone, pos, a, b) })
    }
}

/// Load the manager's setup XML: none = 0; else the XML is kept (`+0x20`),
/// wrapped in a `cXmlBinary` (`0x00E05360` / `0x00E062B0`) and handed with
/// `arg` to the parser `0x00C5E700`, whose result is returned.
///
/// Original: 0x00C62510
pub fn load_xml<X: Clone>(slot: &mut Option<X>, arg: u32, xml: Option<X>, parse: &mut dyn FnMut(u32, &X) -> u32) -> u32 {
    let Some(xml) = xml else {
        return 0;
    };
    *slot = Some(xml.clone());
    parse(arg, &xml)
}

/// Whether the sound handle at `+0x858` has finished: no handle = false;
/// else the query `0x00907560` reports 0, after which `0x00905E50` runs on
/// the handle.
///
/// Original: 0x00C68B80
pub fn sound_done(handle: u32, query: &mut dyn FnMut(u32) -> i32, after: &mut dyn FnMut(u32)) -> bool {
    if handle == 0 {
        return false;
    }
    let r = query(handle);
    after(handle);
    r == 0
}

/// The candidates of the two picks, nearest first: each non-empty entity
/// that is not `skip`, whose byte `+0x28` has bit 2 clear, and for which
/// `score` gives a value (`0x00A7C8A0` object, its vfunc `+0x200`,
/// `+0x6EC`, then `0x00DC0F70(obj, 8.0)`), sorted ascending by score (the
/// comparator `0x00C15810` is `a.score < b.score`, sort `0x00C3FA00`).
fn ranked(entities: &[Option<Entity>], skip: Option<Entity>, flags28: &dyn Fn(Entity) -> u8, score: &dyn Fn(Entity) -> Option<f32>) -> Vec<Entity> {
    let mut v: Vec<(Entity, f32)> = entities
        .iter()
        .flatten()
        .copied()
        .filter(|&e| Some(e) != skip && flags28(e) & 4 == 0)
        .filter_map(|e| score(e).map(|s| (e, s)))
        .collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    v.into_iter().map(|(e, _)| e).collect()
}

/// The two nearest targets other than `skip`: none when fewer than two
/// entities are listed or no candidate passes; the second may be missing.
///
/// Original: 0x00C595E0 (TargetManagerImplement vtable +0x50)
pub fn nearest_two(
    entities: &[Option<Entity>],
    skip: Option<Entity>,
    flags28: &dyn Fn(Entity) -> u8,
    score: &dyn Fn(Entity) -> Option<f32>,
) -> Option<(Entity, Option<Entity>)> {
    if entities.len() < 2 {
        return None;
    }
    let r = ranked(entities, skip, flags28, score);
    r.first().map(|&a| (a, r.get(1).copied()))
}

/// The three nearest targets: none when no entities are listed or no
/// candidate passes; the second and third may be missing.
///
/// Original: 0x00C59850 (TargetManagerImplement vtable +0x54)
pub fn nearest_three(
    entities: &[Option<Entity>],
    flags28: &dyn Fn(Entity) -> u8,
    score: &dyn Fn(Entity) -> Option<f32>,
) -> Option<[Option<Entity>; 3]> {
    if entities.is_empty() {
        return None;
    }
    let r = ranked(entities, None, flags28, score);
    if r.is_empty() {
        return None;
    }
    Some([r.first().copied(), r.get(1).copied(), r.get(2).copied()])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(i: u32) -> Entity {
        Entity::from_raw_u32(i).unwrap()
    }

    fn area(id: i16, flags: u32, bone: i16, x: f32) -> PhaseArea {
        PhaseArea { w0: 7, bone, w1: 8, id, shape: AreaShape { id: id as u32, origin: Vec3::new(x, 0.0, 0.0) }, handle: 3, flags }
    }

    #[test]
    fn phase_area_skips_unarmed_and_unset() {
        let areas = [area(1, 0, -1, 0.0), area(0x00FF, 1, -1, 0.0), area(2, 1, -1, 5.0)];
        let world = |s: &AreaShape, p: Vec3| (p - s.origin).length() < 1.0;
        let framed = |_: &AreaShape, _: Vec3, _: &Mat, _: &Mat| false;
        let got = find_phase_area(&areas, Vec3::new(5.0, 0.0, 0.0), None, &|_| None, &world, &framed);
        assert_eq!(got.map(|a| a.id), Some(2));
        assert!(find_phase_area(&areas, Vec3::ZERO, None, &|_| None, &world, &framed).is_none());
    }

    #[test]
    fn phase_area_framed_uses_bone_and_origin() {
        let areas = [area(4, 1, 3, 2.0)];
        let mut obj = IDENTITY;
        obj[12] = 10.0;
        let mut bone = IDENTITY;
        bone[12] = 20.0;
        let framed = |_: &AreaShape, p: Vec3, l: &Mat, f: &Mat| p.x == l[12] + f[12];
        let world = |_: &AreaShape, _: Vec3| false;
        let p = Vec3::new(22.0, 0.0, 0.0);
        assert!(find_phase_area(&areas, p, Some(&obj), &|b| (b == 3).then_some(bone), &world, &framed).is_some());
        // A missing bone falls back to the object's frame.
        assert!(find_phase_area(&areas, Vec3::new(12.0, 0.0, 0.0), Some(&obj), &|_| None, &world, &framed).is_some());
    }

    #[test]
    fn gather_appends_shared_scratch() {
        let mut out = EntityList { allocated: true, items: vec![e(99)] };
        let n = gather_slots(Some(&mut out), &mut |slot, s| {
            if slot == 0 || slot == 5 {
                s.clear();
                s.push(e(slot as u32 + 1));
                1
            } else {
                0
            }
        });
        assert_eq!(n, 2);
        // Slot 0's entry stays in the scratch array for slots 1..4.
        assert_eq!(out.items.len(), 32);
        assert_eq!(out.items[0], e(1));
        assert_eq!(out.items[5], e(6));
        assert_eq!(gather_slots(None, &mut |_, _| 1), 0);
    }

    #[test]
    fn tracked_points_fields_and_cap() {
        let mut l = TrackedPoints::with_cap(2);
        assert!(l.add_world(e(1), Vec3::X, 4, 5));
        assert!(l.add_bone_offset(e(1), 3, Vec3::Y, Vec3::Z, 6, 0.5, 7));
        assert!(!l.add_bone(e(1), 2, Vec3::Y, 0, 0));
        let w = l.items[0];
        assert_eq!((w.bone, w.world, w.has_offset, w.weight, w.a, w.b), (-1, true, false, 1.0, 4, 5));
        let o = l.items[1];
        assert_eq!((o.bone, o.world, o.has_offset, o.offset, o.weight, o.a, o.b), (3, false, true, Vec3::Z, 0.5, 6, 7));
        assert_eq!(o.scale, Vec3::ONE);
    }

    #[test]
    fn xml_and_sound() {
        let mut slot = None;
        assert_eq!(load_xml(&mut slot, 1, None::<u32>, &mut |_, _| 9), 0);
        assert!(slot.is_none());
        assert_eq!(load_xml(&mut slot, 1, Some(5u32), &mut |a, x| a + x), 6);
        assert_eq!(slot, Some(5));
        let mut after = 0;
        assert!(!sound_done(0, &mut |_| 0, &mut |_| after += 1));
        assert!(sound_done(3, &mut |_| 0, &mut |_| after += 1));
        assert!(!sound_done(3, &mut |_| 1, &mut |_| after += 1));
        assert_eq!(after, 2);
    }

    #[test]
    fn nearest_picks() {
        let ents = [Some(e(1)), None, Some(e(2)), Some(e(3)), Some(e(4))];
        let flags = |x: Entity| if x == e(4) { 4 } else { 0 };
        let score = |x: Entity| Some(match x.index_u32() {
            1 => 3.0,
            2 => 1.0,
            3 => 2.0,
            _ => 0.0,
        });
        assert_eq!(nearest_two(&ents, Some(e(2)), &flags, &score), Some((e(3), Some(e(1)))));
        assert_eq!(nearest_two(&ents[..1], None, &flags, &score), None);
        assert_eq!(nearest_three(&ents, &flags, &score), Some([Some(e(2)), Some(e(3)), Some(e(1))]));
        assert_eq!(nearest_three(&[], &flags, &score), None);
        assert_eq!(nearest_three(&ents, &flags, &|_| None), None);
    }
}
