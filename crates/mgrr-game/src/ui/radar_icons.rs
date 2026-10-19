//! The radar's enemy markers: `cRadarMapEnemy{L,M,S}IconParts`.
//!
//! Original: 0x00C46690 (per object registration), 0x00CD61A0 (class pick),
//! 0x00CBDF80 / 0x00CBE1A0 / 0x00CBE3E0 (slot take), 0x00CBE040 / 0x00CBE280 /
//! 0x00CBE4C0 (box clamp), 0x00CD6A70 / 0x00CD6C30 / 0x00CF1050 (update),
//! 0x00D3E590 (the parts), 0x00D25A50 / 0x00D25AD0 / 0x00D25B50 (layouts).
//!
//! From the exe:
//!
//! * Every frame the radar's update walks the manager's object list. For the objects of
//!   class `0x2xxxx` (enemies; `+0x4B0` the object id) alive (`+0x870` life) the world
//!   position (y zeroed) goes through the map matrix `0x00C2FD40` and the radar camera
//!   (`ui/radar_map.rs` `Projector`) and is registered with the part picked by the id
//!   (`0x00CD61A0`): `0x20200` / `0x2020A` (RAY) the L part (`hud0517`, 5 slots), `0x20030`
//!   (Gekko) / `0x20080` the M part (`hud0516`, 10 slots), every other id (the soldiers) the
//!   S part (`hud0511`, 10 slots). The part's slot is the next free one this frame (the
//!   slot keys are cleared by the update); more than 5 / 10 are dropped.
//! * The update clamps the point to the 180 x 180 box around the map's anchor
//!   (1094, 144): inside it stays, outside it is pushed onto the box edge along the line from
//!   the centre (the larger of |dx|/90, |dy|/90 divides the offset). The slot's layout is
//!   shown there (`hud0517` / `0516` / `0511`: a pulse ring `lockon_04` and the dot
//!   `map_icon_*`; the colours are the layouts' own: S red dot with a ring, M dark red, L
//!   pink-red).
//! * The S part also takes the object's `+0x814` (the soldier's caution level `+0x3C`
//!   copied by `0x00A89560`, -1 before): when it differs from last frame's, layout state 2
//!   plays for 1, state 0 for 4, state 1 otherwise. The three states of `hud0511` have the
//!   same window, so the marker looks the same at every alert level; only the restart of
//!   the pulse differs.
//!
//! * The objectives: `0x00C46690` also takes the lists the radar manager received this frame
//!   (`0x00C1D240` / `0x00C1D2F0` from `0x00C2D880`, `radio/objective.rs`), puts each point (x, 0, z)
//!   through the map matrix and radar camera and registers it by slot (`0x00CD6210` / `0x00CD6250`);
//!   ten slots each. The parts (`cRadarMapDestIconParts` `0x00CD6710`, `cRadarMapFreeIconParts`
//!   `0x00CD6920`, factory kinds 0x38 / 0x39) clamp to the same 180 x 180 box
//!   (`0x00CBDC80` / `0x00CBDE20`, the same constants) and draw `hud0513` (Dest) / `hud0514` (Free)
//!   at layout state 0; they never change state. Mind the names: the *first* list (record
//!   type not 1, which is every R-00 record) feeds the "Dest" part and type 1 the "Free" part.
//! * `DAT_01DC0EC8` hides every part's markers (all five update functions test it). Its only writer
//!   of 1 is the trigger action `JammingDispStart` (`0x00C804E0`; cleared by `cJammingDisp`
//!   `0x00CD5220` / `0x00D31200`); no R-00 phase (`pa10`..`pa90`) has that action, so it stays 0.
//!   `RadarIcons::jamming` carries it.
//! * The armoured skip: an enemy of id `0x20140` / `0x20142` / `0x20144` / `0x20160` whose `+0x4A0`
//!   (`SetType`) is 8 and whose action `+0x618` is `0xC0000` gets no marker. R-00's soldiers are
//!   `0x20140` / `0x20142`, but their `SetType` in `pa10` / `pa15` is 0, 1, 4 or 7 and the exe never
//!   stores a literal 8 into `+0x4A0` (searched the whole image), so it cannot trigger in R-00;
//!   ported as `RadarMark::skipped` all the same.
//!
//! *Inferred / not read*: the `+0xA50` and `+0x870` tests (taken as: the enemy is active
//! and alive); the draw order against the radar layout (markers over the map, under the layout's
//! frame) and between the parts (creation order: enemy L, M, S, then Free, Dest, *inferred*);
//! the `0x00C2D880` gate `PlayerManager +0x28(0)` is taken as "Raiden exists".

use bevy::math::{Mat4, Vec3};
use bevy::prelude::Resource;
use mgrr_render::ui::UiDrawList;
use mgrr_ui::{LayoutInstance, UiLibrary};

use super::radar_map::{Projector, ANCHOR};
use crate::radio::objective::Points;

/// One enemy as the radar sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadarMark {
    /// `+0x4B0`: the object id (`0x20010` soldier, `0x20030` Gekko, `0x20200` RAY ...).
    pub id: u32,
    pub pos: Vec3,
    /// `+0x814`: the caution level (soldiers), else -1.
    pub level: i32,
    /// `+0x4A0` (`SetType`).
    pub set_type: i32,
    /// `+0x618`: the current action.
    pub action: u32,
}

impl RadarMark {
    /// `0x00C46690`: the armoured ids in their `0xC0000` action with `+0x4A0` = 8 get no marker.
    pub fn skipped(&self) -> bool {
        matches!(self.id, 0x20140 | 0x20142 | 0x20144 | 0x20160) && self.set_type == 8 && self.action == 0xC0000
    }
}

/// The enemies alive this tick (filled by `enemy_tick`).
#[derive(Resource, Default)]
pub struct RadarMarks(pub Vec<RadarMark>);

/// Half size of the clamp box (`0x00CBE040`: 90 x 90 around the anchor).
const HALF: f32 = 90.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    L,
    M,
    S,
    /// `cRadarMapDestIconParts` (kind 0x38): the objectives of type not 1.
    Dest,
    /// `cRadarMapFreeIconParts` (kind 0x39): the objectives of type 1.
    Free,
}

impl Part {
    /// `0x00CD61A0`.
    pub fn of(id: u32) -> Part {
        match id {
            0x20200 | 0x2020A => Part::L,
            0x20030 | 0x20080 => Part::M,
            _ => Part::S,
        }
    }

    /// `0x00D25A50` / `0x00D25AD0` / `0x00D25B50`: the layout and its slot count.
    fn layout(self) -> (u32, usize) {
        match self {
            Part::L => (0x517, 5),
            Part::M => (0x516, 10),
            Part::S => (0x511, 10),
            Part::Dest => (0x513, 10),
            Part::Free => (0x514, 10),
        }
    }
}

/// `0x00CBE040`: the point clamped to the box around the anchor.
pub fn clamp_to_box(p: [f32; 2]) -> [f32; 2] {
    let (dx, dy) = (p[0] - ANCHOR[0], p[1] - ANCHOR[1]);
    let m = (dx / HALF).abs().max((dy / HALF).abs());
    if m <= 1.0 {
        return p;
    }
    [ANCHOR[0] + dx / m, ANCHOR[1] + dy / m]
}

/// The enemy markers' slots this frame (`0x00C46690` → `0x00CD61A0` → the slot takes
/// `0x00CBDF80` / `0x00CBE1A0` / `0x00CBE3E0`): (part, slot, clamped point, mark), in
/// the object list's order. A slot take is keyed by the object (the pointer): it takes the
/// first free slot after the last slot already holding that object, so an object is never
/// listed twice, while two objects at the same place each take a slot (no position test,
/// no distance cull: only the part's slot count, 5 for L and 10 for M / S, drops markers).
/// Two soldiers a metre apart are about 2 px apart on the radar at the running zoom (1.8), so
/// their markers (the same layout) are drawn on top of each other.
pub fn enemy_slots<'a>(marks: &'a [RadarMark], screen: impl Fn(Vec3) -> Option<[f32; 2]>) -> Vec<(Part, usize, [f32; 2], &'a RadarMark)> {
    let mut used = [0usize; 3];
    let mut out = Vec::new();
    for m in marks.iter().filter(|m| !m.skipped()) {
        let part = Part::of(m.id);
        let k = part as usize;
        if used[k] >= part.layout().1 {
            continue;
        }
        // Y zeroed before the matrix (`uStack_5c = 0`).
        let Some(p) = screen(Vec3::new(m.pos.x, 0.0, m.pos.z)) else { continue };
        out.push((part, used[k], clamp_to_box(p), m));
        used[k] += 1;
    }
    out
}

/// The S part's layout state for the object's `+0x814` (`0x00CF1050`).
pub fn s_state(level: i32) -> u32 {
    match level {
        1 => 2,
        4 => 0,
        _ => 1,
    }
}

struct Slot {
    layout: LayoutInstance,
    at: Option<[f32; 2]>,
    /// `+0x118..`: last frame's param.
    prev: i32,
}

pub struct RadarIcons {
    parts: [Vec<Slot>; 5],
    /// `DAT_01DC0EC8`: hides every marker (0 in R-00, see the module docs).
    pub jamming: bool,
}

impl RadarIcons {
    pub fn new(lib: &UiLibrary) -> anyhow::Result<RadarIcons> {
        let make = |p: Part| -> anyhow::Result<Vec<Slot>> {
            let (id, n) = p.layout();
            (0..n)
                .map(|_| {
                    let mut layout = LayoutInstance::new(lib, "hud", id)?;
                    layout.play_state(lib, 0);
                    Ok(Slot { layout, at: None, prev: -1 })
                })
                .collect()
        };
        Ok(RadarIcons { parts: [make(Part::L)?, make(Part::M)?, make(Part::S)?, make(Part::Dest)?, make(Part::Free)?], jamming: false })
    }

    /// Original: 0x00C804E0 (`JammingDispStart`)
    ///
    /// The trigger action: sets `DAT_01DC0EC8` to 1, hiding every marker.
    pub fn jamming_disp_start(&mut self) {
        self.jamming = true;
    }

    /// One frame: register the marks (`0x00C46690`), clamp and place (the parts' updates).
    pub fn update(&mut self, lib: &UiLibrary, dt: f32, marks: &[RadarMark], objectives: &Points, pr: &Projector) {
        let mut used = [0usize; 5];
        for s in self.parts.iter_mut().flatten() {
            s.at = None;
        }
        // The objective lists (`0x00C46690`): x and z with y zero, through the matrix and camera.
        for (part, list) in [(Part::Dest, &objectives.0), (Part::Free, &objectives.1)] {
            let k = part as usize;
            for p in list.iter().take(self.parts[k].len()) {
                let Some(p) = pr.screen(Vec3::new(p[0], 0.0, p[1])) else { continue };
                let slot = &mut self.parts[k][used[k]];
                used[k] += 1;
                let at = clamp_to_box(p);
                slot.at = Some(at);
                slot.layout.transform = Mat4::from_translation(Vec3::new(at[0], at[1], 0.0));
            }
        }
        for (part, i, at, m) in enemy_slots(marks, |p| pr.screen(p)) {
            let k = part as usize;
            let slot = &mut self.parts[k][i];
            slot.at = Some(at);
            slot.layout.transform = Mat4::from_translation(Vec3::new(at[0], at[1], 0.0));
            if part == Part::S && m.level != slot.prev {
                // `0x00CDEEC0` on the shared layout: every copy restarts.
                let st = s_state(m.level);
                slot.prev = m.level;
                for s in self.parts[k].iter_mut() {
                    s.layout.play_state(lib, st);
                }
            }
        }
        if self.jamming {
            for s in self.parts.iter_mut().flatten() {
                s.at = None;
            }
        }
        for s in self.parts.iter_mut().flatten() {
            s.layout.update(dt);
        }
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        let mut misses = 0;
        for s in self.parts.iter().flatten() {
            if s.at.is_some() {
                misses += mgrr_ui::draw::draw_layout(lib, &s.layout, list);
            }
        }
        misses
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_by_id() {
        assert_eq!(Part::of(0x20200), Part::L);
        assert_eq!(Part::of(0x2020A), Part::L);
        assert_eq!(Part::of(0x20030), Part::M);
        assert_eq!(Part::of(0x20080), Part::M);
        assert_eq!(Part::of(0x20010), Part::S);
        assert_eq!(Part::of(0x20142), Part::S);
    }

    #[test]
    fn armoured_skip() {
        let m = |id, set_type, action| RadarMark { id, pos: Vec3::ZERO, level: -1, set_type, action };
        assert!(m(0x20142, 8, 0xC0000).skipped());
        assert!(m(0x20160, 8, 0xC0000).skipped());
        assert!(!m(0x20142, 7, 0xC0000).skipped());
        assert!(!m(0x20142, 8, 0x80000).skipped());
        assert!(!m(0x20010, 8, 0xC0000).skipped());
    }

    #[test]
    fn clamp() {
        let c = ANCHOR;
        assert_eq!(clamp_to_box([c[0] + 10.0, c[1] - 20.0]), [c[0] + 10.0, c[1] - 20.0]);
        let p = clamp_to_box([c[0] + 180.0, c[1] + 90.0]);
        assert!((p[0] - (c[0] + 90.0)).abs() < 1e-3 && (p[1] - (c[1] + 45.0)).abs() < 1e-3);
        let p = clamp_to_box([c[0] - 30.0, c[1] - 300.0]);
        assert!((p[1] - (c[1] - 90.0)).abs() < 1e-3 && (p[0] - (c[0] - 9.0)).abs() < 1e-3);
    }

    #[test]
    fn neighbours_each_get_a_slot() {
        let pr = Projector::new(Vec3::ZERO, 0.0, 1.8);
        let m = |x: f32| RadarMark { id: 0x20010, pos: Vec3::new(x, 0.0, 5.0), level: -1, set_type: 0, action: 0 };
        let two = [m(0.0), m(1.0)];
        let s = enemy_slots(&two, |p| pr.screen(p));
        assert_eq!(s.iter().map(|e| (e.0, e.1)).collect::<Vec<_>>(), vec![(Part::S, 0), (Part::S, 1)]);
        let d = ((s[0].2[0] - s[1].2[0]).powi(2) + (s[0].2[1] - s[1].2[1]).powi(2)).sqrt();
        assert!(d > 0.5 && d < 4.0, "{d}");
        let same = [m(2.0), m(2.0)];
        assert_eq!(enemy_slots(&same, |p| pr.screen(p)).len(), 2);
        let many: Vec<_> = (0..12).map(|i| m(i as f32)).collect();
        assert_eq!(enemy_slots(&many, |p| pr.screen(p)).len(), 10);
    }

    #[test]
    fn s_states() {
        assert_eq!((s_state(1), s_state(4), s_state(2), s_state(-1)), (2, 0, 1, 1));
    }
}
