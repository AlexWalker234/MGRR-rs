//! The engine's light manager, translated from the exe (`docs/re/lights.md`).
//!
//! * **Graphic areas** (`r<c>00_gaa.bxm`, read by `0x00A451C0`): prisms
//!   that pick the GAD `<Work>` while the player stands in them
//!   (`0x00A45590`); outside every area the common room's Work 0 applies.
//! * **Work blend** (`0x00A424B0`, `0x00A389E0`, `0x00A391A0`): a change of
//!   Work is spread over `frames` game frames as per-frame deltas, then the
//!   target is copied exactly.
//! * **Derived values** (`0x00A40E10`): premultiplied ambient / light
//!   colours, light directions from the angles, the room point lights within
//!   their effective distance of the camera (flicker, distance fade).
//! * **Per object** (`0x00A2DEE0`, `0x00A2DC20`, `0x00FAC7D0`): the object's
//!   category (`0x009FD700`) and the shader setting's variant pick the apply
//!   scales; the five strongest point lights are ranked by luminance ×
//!   intensity × distance falloff over the object's bounding sphere.
//!
//! Pure logic: no GPU, no ECS. The game crate turns [`LightFrame`] into the
//! translated shaders' constants.

use crate::gad::{ApplyScale, GadWork, RoomLight};
use anyhow::Result;
use glam::{Vec2, Vec3, Vec4};
use mgrr_formats::bxm::{Bxm, Node};

/// Slots of the GAD light arrays (`m_AmbCol`, `m_DirCol`, ... have 8).
pub const SLOTS: usize = 8;
/// Point-light slots ranked per object (`0x00A2DEE0`: slot 0 = the effect
/// "main" light, 1..5 the room lights).
pub const OBJECT_LIGHT_SLOTS: usize = 6;
/// Default Work-blend length outside every area (`0x00A45590`,
/// `DAT_0163B958` = 60 frames).
pub const DEFAULT_BLEND_FRAMES: f32 = 60.0;

// ------------------------------------------------------------ areas (gaa)

/// One `AtPrim` of a graphic area (`0x00D95780` readers, `0x00D900C0` test).
#[derive(Debug, Clone, PartialEq)]
pub enum AreaPrim {
    /// Type 2 `PrimAtHexahedron` (`0x00D8DBC0`): a vertical prism over the
    /// quad `points` (x, z) between `bottom` and `top`.
    Hexahedron { points: [Vec2; 4], top: f32, bottom: f32 },
    /// A primitive type the R-00 data does not use (not ported: never inside).
    Other(u8),
}

impl AreaPrim {
    /// `0x00D900C0` case 2 (the edge tests in the exe's order and signs).
    pub fn contains(&self, p: Vec3) -> bool {
        match self {
            AreaPrim::Hexahedron { points, top, bottom } => {
                if !(*bottom < p.y && p.y < *top) {
                    return false;
                }
                let [p0, p1, p2, p3] = *points;
                let e01 = p1 - p0; // +0x68
                let e03 = p3 - p0; // +0x70
                let e23 = p3 - p2; // +0x78
                if e01.y * (p.x - p0.x) > e01.x * (p.z - p0.y) {
                    return false;
                }
                if e23.y * (p.x - p2.x) > e23.x * (p.z - p2.y) {
                    return false;
                }
                if e03.y * (p.x - p0.x) < e03.x * (p.z - p0.y) {
                    return false;
                }
                (p1.x - p2.x) * (p.z - p2.y) <= (p1.y - p2.y) * (p.x - p2.x)
            }
            AreaPrim::Other(_) => false,
        }
    }
}

/// One `PRIM` of `_gaa.bxm` (`0x00A1EDD0`).
#[derive(Debug, Clone, PartialEq)]
pub struct GraphicArea {
    pub name: String,
    /// `Filter` = (Work No, blend seconds (0 → 2), room id, flag): present
    /// when the PRIM's first child is `Filter` (a lighting area).
    pub filter: Option<Vec4>,
    /// `CubeMap` = (cube Work, blend, ...).
    pub cube: Option<Vec4>,
    pub priority: i32,
    pub prims: Vec<AreaPrim>,
}

fn floats(n: &Node) -> Vec<f32> {
    n.floats()
}

fn vec4_of(n: &Node) -> Vec4 {
    let v = floats(n);
    Vec4::new(v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0), v.get(2).copied().unwrap_or(0.0), v.get(3).copied().unwrap_or(0.0))
}

/// Reads `_gaa.bxm` in the order the exe keeps the list: by descending
/// priority, a later PRIM before earlier ones of the same priority
/// (`0x00A451C0` inserts before the first entry whose priority is ≤ its own).
pub fn parse_gaa(data: &[u8]) -> Result<Vec<GraphicArea>> {
    let bxm = Bxm::parse(data)?;
    let mut list: Vec<GraphicArea> = Vec::new();
    for ga in bxm.root.children.iter() {
        for prim in ga.children.iter().filter(|c| c.name == "PRIM") {
            let mut area = GraphicArea { name: prim.attr("Name").unwrap_or("").to_string(), filter: None, cube: None, priority: 0, prims: Vec::new() };
            for c in &prim.children {
                match c.name.as_str() {
                    "Filter" => {
                        let mut f = vec4_of(c);
                        if f.y == 0.0 {
                            f.y = 2.0;
                        }
                        area.filter = Some(f);
                    }
                    "CubeMap" => {
                        let mut f = vec4_of(c);
                        if f.y == 0.0 {
                            f.y = 2.0;
                        }
                        area.cube = Some(f);
                    }
                    "Priority" => area.priority = floats(c).first().copied().unwrap_or(0.0) as i32,
                    "AtPrim" => {
                        let ty = c.child("Type").map(floats).and_then(|v| v.first().copied()).unwrap_or(0.0) as u8;
                        let p2 = |name: &str| {
                            let v = c.child(name).map(floats).unwrap_or_default();
                            Vec2::new(v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0))
                        };
                        let f1 = |name: &str| c.child(name).map(floats).and_then(|v| v.first().copied()).unwrap_or(0.0);
                        area.prims.push(match ty {
                            2 => AreaPrim::Hexahedron { points: [p2("Point0"), p2("Point1"), p2("Point2"), p2("Point3")], top: f1("Top"), bottom: f1("Bottom") },
                            t => AreaPrim::Other(t),
                        });
                    }
                    _ => {}
                }
            }
            // Only a PRIM whose first child is `Filter` is a lighting area.
            if prim.children.first().map(|c| c.name.as_str()) != Some("Filter") {
                area.filter = None;
            }
            let at = list.iter().position(|a| a.priority <= area.priority).unwrap_or(list.len());
            list.insert(at, area);
        }
    }
    Ok(list)
}

// ------------------------------------------------------------ the blended state

/// The blended part of a Work (the fields `0x00A389E0` / `0x00A391A0` step).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LightState {
    pub amb_col: [Vec4; SLOTS],
    pub amb_scale: [ApplyScale; SLOTS],
    /// (polar angle from +Y, azimuth) in degrees.
    pub dir_ang: [[f32; 2]; SLOTS],
    pub dir_col: [Vec4; SLOTS],
    pub dir_scale: [ApplyScale; SLOTS],
    pub spec_rate: [f32; SLOTS],
    pub cube_rate: [f32; SLOTS],
    pub spec_scale: [ApplyScale; SLOTS],
    pub cube_scale: [ApplyScale; SLOTS],
    pub hemi_sky: [Vec4; SLOTS],
    pub hemi_ground: [Vec4; SLOTS],
    pub back_light_rate: f32,
    pub light_map_shadow_pow: Vec3,
    /// `m_ShadowMove` (manager `+0x1C` = Work `+0xC`); not blended.
    pub shadow_move: u32,
    /// `m_ShadowDirIdx` (manager `+0xBF0` = Work `+0xBE0`, a byte): the
    /// directional light the shadows follow; not blended, it changes when
    /// a Work is applied and at the start of a blend (`0x00A424B0`).
    pub shadow_dir: usize,
}

impl LightState {
    /// `0x00A36590`: the Work's values as the manager keeps them.
    pub fn from_work(w: &GadWork) -> LightState {
        let mut s = LightState::default();
        for i in 0..SLOTS {
            if let Some(a) = w.ambient.get(i) {
                s.amb_col[i] = a.color;
                s.amb_scale[i] = a.apply_scale;
            } else {
                s.amb_scale[i] = [1.0; 6];
            }
            if let Some(d) = w.dir.get(i) {
                s.dir_ang[i] = d.angles;
                s.dir_col[i] = d.color;
                s.dir_scale[i] = d.apply_scale;
                s.spec_rate[i] = d.spec_rate;
                s.cube_rate[i] = d.cube_rate;
                s.spec_scale[i] = d.spec_apply_scale;
                s.cube_scale[i] = d.cube_apply_scale;
            } else {
                s.dir_scale[i] = [1.0; 6];
                s.spec_scale[i] = [1.0; 6];
                s.cube_scale[i] = [1.0; 6];
            }
            s.hemi_sky[i] = w.hemisphere_sky.get(i).copied().unwrap_or(Vec4::ZERO);
            s.hemi_ground[i] = w.hemisphere_ground.get(i).copied().unwrap_or(Vec4::ZERO);
        }
        s.back_light_rate = w.back_light_rate;
        s.light_map_shadow_pow = w.light_map_shadow_pow;
        s.shadow_move = w.shadow_move;
        s.shadow_dir = w.shadow_dir;
        s
    }

    /// (float-divided fields, frame-count-divided fields): the exe divides
    /// colours / angles / rates by the remaining frames as a float and the
    /// apply scales by it truncated to an integer (`_ftol`, `0x00A389E0`).
    fn visit(&mut self, mut f: impl FnMut(&mut f32, bool)) {
        for i in 0..SLOTS {
            for v in [&mut self.amb_col[i], &mut self.dir_col[i], &mut self.hemi_sky[i], &mut self.hemi_ground[i]] {
                for k in 0..4 {
                    f(&mut v[k], false);
                }
            }
            f(&mut self.dir_ang[i][0], false);
            f(&mut self.dir_ang[i][1], false);
            f(&mut self.spec_rate[i], false);
            f(&mut self.cube_rate[i], false);
            for s in [&mut self.amb_scale[i], &mut self.dir_scale[i], &mut self.spec_scale[i], &mut self.cube_scale[i]] {
                for x in s.iter_mut() {
                    f(x, true);
                }
            }
        }
        f(&mut self.back_light_rate, false);
        for k in 0..3 {
            f(&mut self.light_map_shadow_pow[k], false);
        }
    }

    /// Every value with its kind (true = an apply scale).
    fn flat(&self) -> Vec<(f32, bool)> {
        let mut out = Vec::new();
        let mut c = self.clone();
        c.visit(|x, s| out.push((*x, s)));
        out
    }
}

/// Original: 0x00A331D0, 0x00A33220, 0x00A33270, 0x00A332C0, 0x00A33310
/// (the manager's five keyed lists: Works `+0xF0`, `+0x10C`, `+0x128`,
/// `+0x144`, `+0x160`): the entry with both keys, else the last entry with
/// the first key and a second key of 0; `None` stands for the list's
/// built-in default record (`+0x200`, `+0x2000`, `+0x2A20`, `+0x2AA4`,
/// `+0x2AF0`).
pub fn find_keyed(items: impl Iterator<Item = (i32, i32)>, a: i32, b: i32) -> Option<usize> {
    let mut fallback = None;
    for (i, (ka, kb)) in items.enumerate() {
        if ka == a {
            if kb == b {
                return Some(i);
            }
            if kb == 0 {
                fallback = Some(i);
            }
        }
    }
    fallback
}

/// One area record `0x00A33360` walks (`+0xD4` list): `+0x28` flags,
/// `+0x2C` kind, `+0x10` / `+0x18` the Work No / room, `+0x50` up to 32
/// shapes.
pub struct SetArea<'a> {
    pub w28: u32,
    pub w2c: i32,
    pub filter: Vec4,
    pub prims: &'a [AreaPrim],
}

/// Original: 0x00A33360 (light set at a position): the first area (kind
/// not 1; with `any` false also no flag in the top byte of `+0x28`) with a
/// shape containing `pos` gives `round(room) << 8 + round(No)`; else the
/// default room `+0x35E4` << 8.
pub fn pick_light_set<'a>(areas: impl Iterator<Item = SetArea<'a>>, pos: Vec3, any: bool, default_room: i32) -> i32 {
    for a in areas {
        if (!any && a.w28 & 0xFF00_0000 != 0) || a.w2c == 1 {
            continue;
        }
        if a.prims.iter().take(32).any(|p| p.contains(pos)) {
            return ((a.filter.z.round_ties_even() as i32) << 8) + a.filter.x.round_ties_even() as i32;
        }
    }
    default_room << 8
}

// ------------------------------------------------------------ the manager

/// A GAD Work registered with the manager (`+0xF0` list: room id, No).
#[derive(Debug, Clone)]
pub struct WorkEntry {
    /// Room id of the GAD (`'a' << 8 | 0x00` = `0xA00` for `ra00_00.gad`).
    pub room: i32,
    pub work: GadWork,
}

/// A light in the manager's pool (`+0x20E0`, 0x400 × 0xB0).
#[derive(Debug, Clone, PartialEq)]
pub struct PoolLight {
    pub pos: Vec3,
    /// rgb × intensity, a = 1 (`0x00A380B0`).
    pub color: Vec4,
    pub distance: [f32; 4],
    pub dir_ang: [f32; 3],
    pub group: u8,
    pub apply_flag: u8,
    pub light_type: u8,
    pub effective_dist: f32,
    pub apply_scale: ApplyScale,
    /// Bit 0 on, bit 2 effect ("main") light, bit 3 room light.
    pub flags: u32,
    pub priority: i32,
    /// Room the light belongs to (`+0x70`).
    pub room: i32,
    /// The No of the Work that added it (`+0x74`, Work `+8`, `0x00A42890`);
    /// the room pass `0x00A1FCC0` compares it with the target Work's.
    pub no: i32,
    pub anm_cycle: f32,
    pub anm_range: f32,
    pub anm_phase: f32,
    pub anm_dir: f32,
}

impl PoolLight {
    /// A Work's room light in the pool (`0x00A42890` → `0x00A380B0`).
    pub fn room(l: &RoomLight, room: i32, no: i32) -> PoolLight {
        PoolLight {
            pos: l.pos.truncate(),
            color: (l.color.truncate() * l.color.w).extend(1.0),
            distance: l.distance,
            dir_ang: l.dir_ang,
            group: l.group,
            apply_flag: l.apply_flag,
            light_type: l.light_type,
            effective_dist: l.effective_dist,
            apply_scale: l.apply_scale,
            flags: l.flag | 8,
            priority: l.priority,
            room,
            no,
            anm_cycle: l.anm_cycle,
            anm_range: l.anm_range,
            anm_phase: 0.0,
            anm_dir: 0.0,
        }
    }

    /// An effect light (`0x00EC9740` → `0x00A382A0`): flags 1 | 4, one frame.
    #[allow(clippy::too_many_arguments)]
    pub fn effect(pos: Vec3, radius: [f32; 2], color: Vec3, priority: i32, apply_flag: u8, group: u8, apply_scale: ApplyScale) -> PoolLight {
        PoolLight {
            pos,
            color: color.extend(1.0),
            distance: [radius[0], radius[1], 0.0, 0.0],
            dir_ang: [0.0; 3],
            group,
            apply_flag,
            light_type: 0,
            effective_dist: 0.0,
            apply_scale,
            flags: 5,
            priority,
            room: -1,
            // The exe leaves `+0x70` / `+0x74` as the slot held them
            // (`0x00A2D8E0` does not reset them); here effect lights are
            // dropped before the next room pass, so the value is unused.
            no: 0,
            anm_cycle: 0.0,
            anm_range: 0.0,
            anm_phase: 0.0,
            anm_dir: 0.0,
        }
    }
}

/// A light of this frame's active list (`+0x2E0E0`): within its effective
/// distance of the camera, flicker and distance fade applied.
#[derive(Debug, Clone, PartialEq)]
pub struct ActiveLight {
    pub pos: Vec3,
    pub color: Vec4,
    pub distance: [f32; 4],
    pub group: u8,
    pub apply_flag: u8,
    pub light_type: u8,
    pub flags: u32,
    pub priority: i32,
    pub room: i32,
    pub apply_scale: ApplyScale,
}

/// The per-frame derived values (`0x00A40E10`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LightFrame {
    /// rgb × a, a.
    pub amb: [Vec4; SLOTS],
    /// World-space direction towards light `i`.
    pub dir: [Vec3; SLOTS],
    /// rgb × a, a.
    pub dir_col: [Vec4; SLOTS],
    pub hemi_sky: [Vec4; SLOTS],
    pub hemi_ground: [Vec4; SLOTS],
    pub state: LightState,
    pub active: Vec<ActiveLight>,
    /// Room id of the current Work (the room lights' filter, `0x00A2DEE0`).
    pub room: i32,
    /// Index of the current Work in [`LightManager::works`].
    pub work: usize,
}

/// Object categories (`m_scale[6]` columns; `0x009FD700`).
pub mod category {
    pub const PLAYER: u8 = 0;
    pub const ENEMY: u8 = 1;
    /// Default of every model (`0x00A19480` writes `0x2FF` to `+0x44C`).
    pub const OBJECT: u8 = 2;
    pub const STAGE: u8 = 3;
    pub const EFFECT: u8 = 4;
    pub const UI: u8 = 5;
}

/// Category of a game object id (`0x009FD700`, run when an object is
/// created): `pl` 0, `em` 1, `wp` 0 / 1, `sc` (room pieces) 3, `ui` 5,
/// some `bm` / `bh` / `ba` 3, everything else the default 2.
/// `player_weapon`: the exe's test `0x009F9370` (a player weapon id).
pub fn object_category(id: u32, player_weapon: bool) -> u8 {
    let kind = id & 0xF0000;
    let low = id & 0xFFFF;
    match kind {
        0x10000 => category::PLAYER,
        0x20000 => category::ENEMY,
        0x30000 => {
            if player_weapon {
                category::PLAYER
            } else {
                category::ENEMY
            }
        }
        0x90000 => category::STAGE,
        0xA0000 => category::UI,
        0xD0000 if id & 0xF000 == 0x5000 || low == 0x401 || low == 0x402 => category::STAGE,
        0xE0000 if id & 0xF000 == 0x5000 => category::STAGE,
        0xF0000 if id & 0xF000 == 0x5000 || (0x400..0x411).contains(&low) || low == 0x41A || (0xD40..0xD43).contains(&low) => category::STAGE,
        _ => category::OBJECT,
    }
}

/// The fog parameter an object uses (`0x009F8B80` per id kind; room pieces
/// take `params[0] >> 8` of their `.scr` entry, `0x00935E60`): `pl` 12,
/// `em` 13, `wp` 12 / 13 (ids above `0x300FF`), `ui` 14, else 0.
pub fn object_fog(id: u32) -> usize {
    match id & 0xF0000 {
        0x10000 => 12,
        0x20000 => 13,
        0x30000 => 12 + usize::from(id > 0x300FF),
        0xA0000 => 14,
        _ => 0,
    }
}

/// Which apply-scale column the per-draw constants read (`0x00FAF0B0`,
/// `0x00FAF2F0`): the object's category, or 4 / 5 by the shader setting
/// (`ShaderSign` bits, `mgrr_formats::shadersign`).
pub fn scale_column(category: u8, scale4: bool, scale5: bool) -> usize {
    if scale4 {
        4
    } else if scale5 {
        5
    } else {
        category.min(5) as usize
    }
}

/// An object as the light selection sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightObject {
    pub category: u8,
    /// `+0x44C`: light group (`-1` = any).
    pub group: i8,
    /// World bounding sphere (`+0x130` centre, radius = |`+0x140`|).
    pub center: Vec3,
    pub radius: f32,
}

/// One ranked point-light slot of an object (`+0x3C0`, 6 × 0x14): the
/// active light's index, its apply scale for the object's category and the
/// two override columns 4 / 5, and the ranking weight.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LightSlot {
    pub light: Option<usize>,
    pub scale: [f32; 3],
    pub weight: f32,
}

/// Rec. 601 weights of the ranking (`DAT_0165F564..`).
const LUMA: Vec3 = Vec3::new(0.299, 0.587, 0.114);

/// `0x00A2DEE0` (game mode): ranks this frame's active lights for one
/// object. Slot 0 takes the strongest effect light (flag 4, type 0; higher
/// `priority` first), slots 1..5 the room lights by weight.
pub fn select_lights(frame: &LightFrame, obj: &LightObject) -> [LightSlot; OBJECT_LIGHT_SLOTS] {
    let mut slots = [LightSlot::default(); OBJECT_LIGHT_SLOTS];
    let mut normal = 0usize;
    let mut main = 0usize;
    let mut main_priority = -1;
    let cat = obj.category.min(5) as usize;
    for (k, l) in frame.active.iter().enumerate() {
        if l.flags & 1 == 0 {
            continue;
        }
        let main_light = l.flags & 4 != 0;
        if !(main_light || l.room == frame.room || frame.room < 0) {
            continue;
        }
        if l.apply_flag & (1u8 << cat.min(7)) == 0 {
            continue;
        }
        if !(l.group == 0 || obj.group < 0 || l.group as i8 == obj.group) {
            continue;
        }
        let falloff = if obj.radius == 0.0 {
            1.0
        } else {
            let reach = (l.distance[0] + obj.radius) * (l.distance[0] + obj.radius);
            if reach >= 1.0e-6 {
                (1.0 - ((obj.center - l.pos).length_squared() / reach).sqrt()).max(0.0)
            } else {
                1.0
            }
        };
        if falloff <= 0.0 {
            continue;
        }
        let weight = l.color.truncate().dot(LUMA) * l.color.w * falloff;
        let slot = LightSlot { light: Some(k), scale: [l.apply_scale[cat], l.apply_scale[4], l.apply_scale[5]], weight };
        if !main_light {
            // Sorted insert into slots 1..5 (descending weight).
            let mut at = 0;
            while at < normal && slots[1 + at].weight >= weight {
                at += 1;
            }
            if at > 4 {
                continue;
            }
            let last = normal.min(4);
            let mut j = last;
            while j > at {
                slots[1 + j] = slots[j];
                j -= 1;
            }
            slots[1 + at] = slot;
            if normal != 5 {
                normal += 1;
            }
        } else if l.light_type == 0 && (main == 0 || l.priority > main_priority || (l.priority == main_priority && weight > slots[0].weight)) {
            main_priority = l.priority;
            slots[0] = slot;
            main = 1;
        }
    }
    slots
}

/// The manager: Works, areas, the blend and the light pool.
#[derive(Debug, Clone, Default)]
pub struct LightManager {
    pub works: Vec<WorkEntry>,
    pub areas: Vec<GraphicArea>,
    /// The common room's id (the default Work's room, `0x00A4C980`).
    pub common_room: i32,
    /// The state the shaders see (`+0x10..`).
    pub current: LightState,
    /// Target Work (index into `works`) and the previous one.
    pub target: Option<usize>,
    pub previous: Option<usize>,
    /// Frames left of the blend (`+0x5BFA0`).
    pub counter: f32,
    /// `+0x5BFA4` (`DAT_01BDFCC4`, the manager is the global at
    /// `0x01B83D20`): the event fraction blend of `0x00A391A0`, runs while
    /// > 0. Set by the event path of `0x00A45590` ([`Self::set_event_blend`]),
    /// cleared by `0x00A424B0`.
    pub fraction: f32,
    /// The `m_ShadowMove` sun angles in degrees: (polar `DAT_01BE7518`,
    /// azimuth `DAT_01BE7514`), globals only `0x00A40E10` reads and writes
    /// (0 at start, never reset).
    pub sun_move: [f32; 2],
    deltas: Vec<f32>,
    /// Room lights of the target Work plus this frame's effect lights.
    pub pool: Vec<PoolLight>,
    /// The blend length of the last area selection (frames).
    pub blend_frames: f32,
}

impl LightManager {
    /// Works of every loaded GAD (`room`, file) and the stage's areas.
    pub fn new(works: Vec<WorkEntry>, areas: Vec<GraphicArea>, common_room: i32) -> LightManager {
        LightManager { works, areas, common_room, ..Default::default() }
    }

    /// Original: 0x00A331D0 (the Work (room, No), else the room's last Work
    /// 0; `None` = the manager's built-in default Work `+0x200`).
    pub fn find_work(&self, room: i32, no: u32) -> Option<usize> {
        find_keyed(self.works.iter().map(|w| (w.room, w.work.no as i32)), room, no as i32)
    }

    /// Original: 0x00A2D740 (release the pool lights whose flags share a
    /// bit with `mask`: bit 0 cleared, i.e. the slot freed). The exe holds
    /// the pool's critical section when threaded.
    pub fn release_lights(&mut self, mask: u32) {
        self.pool.retain(|l| !(l.flags & 1 != 0 && l.flags & mask != 0));
    }

    /// `0x00A45590` (game mode): the lighting area the player stands in picks
    /// the Work, else the common room's Work 0; returns (Work, blend frames).
    pub fn area_work(&self, player: Option<Vec3>) -> (Option<usize>, f32) {
        if let Some(p) = player {
            for a in &self.areas {
                let Some(f) = a.filter else { continue };
                if a.prims.iter().take(32).any(|pr| pr.contains(p)) {
                    let no = f.x.round() as u32;
                    // `_ftol` of the room field.
                    let room = f.z as i32;
                    return (self.find_work(room, no), f.y * 30.0);
                }
            }
        }
        (self.find_work(self.common_room, 0), DEFAULT_BLEND_FRAMES)
    }

    /// Original: 0x00A424B0 (+ 0x00A389E0): selects Work `w`.
    ///
    /// Clears [`Self::fraction`]. Nothing happens when `w` is already the
    /// target. With a current target the blend length is `frames` (else
    /// 0), and `keep_sun` (arg 4) makes `w` inherit the target Work's
    /// `m_ShadowMove` / `m_DirAng` block ([`GadWork::inherit_sun`]).
    /// Without a previous Work or with 0 frames the Work is applied at once
    /// (`0x00A36590`) with the counter at 1 (the next [`Self::step_blend`]
    /// ends it). Otherwise the counter becomes `frames − counter` (`frames`
    /// when negative; 0 leaves the blend stopped where it is), the deltas
    /// are taken (`0x00A389E0`), and the shadow light index moves to `w`'s
    /// at once when it differs and the light it names now is going to turn
    /// (the new Work's angles for that index differ from the blended
    /// ones). Without `keep_sun` the pool's room pass runs last
    /// ([`Self::room_pass`], `0x00A1FCC0`).
    pub fn set_work(&mut self, w: usize, frames: f32, keep_sun: bool) {
        self.fraction = 0.0;
        if self.target == Some(w) {
            return;
        }
        let mut f = 0.0;
        if let Some(t) = self.target {
            f = frames;
            if keep_sun {
                let prev = self.works[t].work.clone();
                self.works[w].work.inherit_sun(&prev);
            }
        }
        let target = LightState::from_work(&self.works[w].work);
        if self.previous.is_none() || f == 0.0 {
            self.counter = 1.0;
            self.current = target;
            self.previous = Some(w);
            self.target = Some(w);
            self.register_room_lights();
        } else {
            let c = f - self.counter;
            self.counter = if c < 0.0 { f } else { c };
            self.previous = self.target;
            self.target = Some(w);
            self.register_room_lights();
            self.deltas = if self.counter == 0.0 {
                // The exe divides by 0 here; the blend step never runs
                // with the counter at 0, so the deltas are never read.
                Vec::new()
            } else {
                let c = self.counter;
                let whole = (c as i32).max(1) as f32; // `_ftol` truncates
                // Apply scales divide by the integer frame count, the rest by `c`.
                self.current.flat().into_iter().zip(target.flat()).map(|((a, scale), (b, _))| if scale { (b - a) / whole } else { (b - a) / c }).collect()
            };
            let idx = self.current.shadow_dir;
            if idx != target.shadow_dir {
                // The exe reads 8-byte pairs at `idx` (a byte); clamped to
                // the 8 slots here as in [`Self::shadow`].
                let k = idx.min(SLOTS - 1);
                if target.dir_ang[k] != self.current.dir_ang[k] {
                    self.current.shadow_dir = target.shadow_dir;
                }
            }
        }
        if !keep_sun {
            self.room_pass();
        }
    }

    /// Original: 0x00A1FCC0 (room pass over the 0x400 pool lights): a used
    /// light (bit 0) added by Work No 0 of a room below 0xF000 is global
    /// and loses flag 0x20; one whose Work No is the target Work's loses it
    /// too; any other gets 0x20 (out of room, skipped by [`Self::frame`])
    /// and, when it is an effect light (bit 2), is switched off.
    pub fn room_pass(&mut self) {
        let cur = self.target.map(|t| self.works[t].work.no as i32);
        for l in self.pool.iter_mut().filter(|l| l.flags & 1 != 0) {
            if (l.no == 0 && l.room < 0xF000) || cur == Some(l.no) {
                l.flags &= !0x20;
            } else {
                if l.flags & 4 != 0 {
                    l.flags &= !1;
                }
                l.flags |= 0x20;
            }
        }
    }

    /// `0x00A42890`: the target Work's room lights (`m_flag` bit 0 set) in
    /// the pool; the previous Work's are dropped.
    fn register_room_lights(&mut self) {
        self.pool.retain(|l| l.flags & 8 == 0);
        let Some(t) = self.target else { return };
        let room = self.works[t].room;
        let no = self.works[t].work.no as i32;
        let lights: Vec<PoolLight> = self.works[t].work.room_lights.iter().filter(|l| l.flag & 1 != 0 && l.flag & 2 == 0).map(|l| PoolLight::room(l, room, no)).collect();
        self.pool.extend(lights);
    }

    /// Original: 0x00A45590 (the event lighting part, manager `+0x360C`
    /// set): `a` = the area / key Work (`+0x35FC`, `+0x3600`), `b` = the
    /// event's Work, `f` = the event fraction (`+0x363C`). The counter
    /// becomes 1 and the fraction `f`; the state is `a`'s while `f` < 1
    /// (or NaN), else `b`'s (`0x00A36590`); `a` is the previous Work, `b`
    /// the target; the deltas are taken (`0x00A389E0`, so `b` − state) and
    /// the room pass runs (`0x00A1FCC0`). The next [`Self::step_blend`]
    /// then shows `a` → `b` at `f`. Nothing calls it yet: the event path
    /// (who sets `+0x360C` / `+0x363C`) is not traced.
    pub fn set_event_blend(&mut self, a: usize, b: usize, f: f32) {
        self.counter = 1.0;
        self.fraction = f;
        let from = if f.is_nan() || f < 1.0 { a } else { b };
        self.current = LightState::from_work(&self.works[from].work);
        self.previous = Some(a);
        self.target = Some(b);
        let t = LightState::from_work(&self.works[b].work);
        self.deltas = self.current.flat().into_iter().zip(t.flat()).map(|((x, _), (y, _))| y - x).collect();
        self.room_pass();
    }

    /// Original: 0x00A391A0 (one frame of the blend). With
    /// [`Self::fraction`] > 0 and a target every blended field is set to
    /// target − delta × (1 − fraction) and the counter is left alone;
    /// otherwise the counter blend below.
    pub fn step_blend(&mut self) {
        if let (true, Some(t)) = (self.fraction > 0.0, self.target) {
            let k = 1.0 - self.fraction;
            let target = LightState::from_work(&self.works[t].work).flat();
            let mut i = 0;
            let deltas = &self.deltas;
            self.current.visit(|x, _| {
                *x = target[i].0 - deltas.get(i).copied().unwrap_or(0.0) * k;
                i += 1;
            });
            return;
        }
        if self.counter <= 0.0 {
            return;
        }
        let mut i = 0;
        let deltas = std::mem::take(&mut self.deltas);
        self.current.visit(|x, _| {
            *x += deltas.get(i).copied().unwrap_or(0.0);
            i += 1;
        });
        self.deltas = deltas;
        self.counter -= 1.0;
        if self.counter <= 0.0 {
            if let Some(t) = self.target {
                self.current = LightState::from_work(&self.works[t].work);
                self.counter = 0.0;
                self.previous = Some(t);
            }
        }
    }

    /// One game frame: area selection, blend, room-light flicker; `time_rate`
    /// = the world time scale (`0x00E03A90(0)`, 1 at normal speed).
    pub fn update(&mut self, player: Option<Vec3>, time_rate: f32) {
        let (w, frames) = self.area_work(player);
        if let Some(w) = w {
            self.blend_frames = frames;
            // Arg 4 is the manager's `+0x35EC`, 0 on the
            // area path (1 only on the `+0x3628` override and the phase
            // 0x340 case of `0x00A45590`, not ported here).
            self.set_work(w, frames, false);
        }
        self.step_blend();
        self.step_sun_move(time_rate);
        // Effect lights live one frame (`+0x60` = 1).
        self.pool.retain(|l| l.flags & 4 == 0);
        for l in &mut self.pool {
            if l.anm_cycle != 0.0 && l.anm_range != 0.0 {
                if l.anm_dir <= 0.0 {
                    l.anm_phase -= time_rate;
                    if l.anm_phase <= -l.anm_cycle {
                        l.anm_phase = -l.anm_cycle;
                        l.anm_dir = 1.0;
                    }
                } else {
                    l.anm_phase += time_rate;
                    if l.anm_cycle <= l.anm_phase {
                        l.anm_phase = l.anm_cycle;
                        l.anm_dir = -1.0;
                    }
                }
            }
        }
    }

    /// The current Work's shadow parameters and shadow light
    /// (`0x00A45590` → `0x00A33CF0`; light index = the manager's
    /// `+0xBF0`, i.e. the blended state's, which `0x00A424B0` moves).
    pub fn shadow(&self) -> Option<(crate::gad::ShadowParam, usize)> {
        let w = &self.works[self.target?].work;
        Some((w.shadow?, self.current.shadow_dir.min(SLOTS - 1)))
    }

    /// Original: 0x00A40E10 (the `m_ShadowMove` part): with bit 0 the sun
    /// polar angle grows by light 0's polar angle × the time rate each
    /// frame, with bit 7 the azimuth by light 0's azimuth; either goes back
    /// to 0 once above 360.
    pub fn step_sun_move(&mut self, time_rate: f32) {
        let mv = self.current.shadow_move;
        let [polar, az] = self.current.dir_ang[0];
        if mv & 1 != 0 {
            self.sun_move[0] += time_rate * polar;
        }
        if mv & 0x80 != 0 {
            self.sun_move[1] += time_rate * az;
        }
        for a in &mut self.sun_move {
            if *a > 360.0 {
                *a = 0.0;
            }
        }
    }

    /// World-space direction towards directional light `i` of the blended
    /// state (`0x00A40E10`: polar / azimuth in degrees, the poles nudged;
    /// light 0 takes the [`Self::sun_move`] angles that `m_ShadowMove`
    /// turns on, bit 0 polar and bit 7 azimuth, without the nudge).
    pub fn light_dir(&self, i: usize) -> Vec3 {
        const DEG: f32 = 0.017_453_292;
        let i = i.min(SLOTS - 1);
        let [polar, mut az] = self.current.dir_ang[i];
        let mut el = if polar == 0.0 {
            0.000_174_532_92
        } else if polar == 180.0 {
            3.139_847_3
        } else {
            polar * DEG
        };
        if i == 0 {
            let mv = self.current.shadow_move;
            if mv & 1 != 0 {
                el = self.sun_move[0] * DEG;
            }
            if mv & 0x80 != 0 {
                az = self.sun_move[1];
            }
        }
        let az = az * DEG;
        Vec3::new(az.sin() * el.sin(), el.cos(), az.cos() * el.sin())
    }

    /// Adds this frame's effect lights (cleared by the next `update`).
    pub fn add_effect_light(&mut self, l: PoolLight) {
        self.pool.push(l);
    }

    /// `0x00A40E10`: the values the per-draw constants read this frame;
    /// `eye` = camera position (room lights beyond their effective distance
    /// are dropped, faded over the last 20 %).
    pub fn frame(&self, eye: Vec3) -> LightFrame {
        let s = &self.current;
        let mut f = LightFrame { state: s.clone(), room: self.target.map_or(-1, |t| self.works[t].room), work: self.target.unwrap_or(0), ..Default::default() };
        for i in 0..SLOTS {
            let pre = |c: Vec4| (c.truncate() * c.w).extend(c.w);
            f.amb[i] = pre(s.amb_col[i]);
            f.dir_col[i] = pre(s.dir_col[i]);
            f.hemi_sky[i] = pre(s.hemi_sky[i]);
            f.hemi_ground[i] = pre(s.hemi_ground[i]);
            f.dir[i] = self.light_dir(i);
        }
        for l in &self.pool {
            if l.flags & 1 == 0 || l.flags & 0x20 != 0 {
                continue;
            }
            let d = l.pos.distance(eye);
            if !(l.effective_dist < 1.0 || d <= l.effective_dist) {
                continue;
            }
            let mut color = l.color;
            if l.anm_cycle > 0.0 && l.anm_phase > 0.0 {
                let k = (l.anm_range * l.color.w / l.anm_cycle) * l.anm_phase;
                color += color * k;
            }
            if l.effective_dist > 1.0 && d / l.effective_dist > 0.8 {
                color *= (1.0 - d / l.effective_dist) * 5.0;
            }
            f.active.push(ActiveLight {
                pos: l.pos,
                color,
                distance: l.distance,
                group: l.group,
                apply_flag: l.apply_flag,
                light_type: l.light_type,
                flags: l.flags,
                priority: l.priority,
                room: l.room,
                apply_scale: l.apply_scale,
            });
        }
        f
    }
}

/// The per-draw light registers of one object (`0x00FAC7D0` then
/// `0x00FAF0B0` / `0x00FAF2F0`), in the order the shaders name them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DrawLights {
    /// `light_Color`: rgb, w = specular rate × scale.
    pub light_color: Vec4,
    /// World direction towards the light (the shader rotates it into view
    /// space, `lightpos.w` = 1).
    pub light_dir: Vec3,
    /// `ambient_rate_rate`: rgb, w = cube rate × scale.
    pub ambient: Vec4,
    /// With the light-map variant: `ambient_rate` (c40) rgb becomes
    /// `1 − m_LightMapShadowPow`.
    pub ambient_rate: Option<Vec3>,
    /// `point_light1` / `point_lightpos1`, `point_light2` / `..pos2`,
    /// `muzzle_light` / `muzzle_lightpos` (= slot 0), then the `ev`
    /// shaders' three: (colour rgb × scale, w = 1 / (d0 − 0.999·d1)),
    /// (world position, w = d0).
    pub points: [(Vec4, Vec4); 6],
}

/// An object's light descriptor (`+0x374`): Work slot indices.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LightIndices {
    pub ambient: usize,
    pub dir: usize,
    pub spec: usize,
    pub cube: usize,
}

/// `0x00FAC7D0` + `0x00FAF0B0` + `0x00FAF2F0` for one draw.
pub fn draw_lights(frame: &LightFrame, idx: LightIndices, column: usize, light_map_shadow: bool, slots: &[LightSlot; OBJECT_LIGHT_SLOTS]) -> DrawLights {
    let s = &frame.state;
    let c = column.min(5);
    let (ai, di, si, ci) = (idx.ambient.min(7), idx.dir.min(7), idx.spec.min(7), idx.cube.min(7));
    let amb = frame.amb[ai] * s.amb_scale[ai][c];
    let mut out = DrawLights {
        light_color: (frame.dir_col[di].truncate() * s.dir_scale[di][c]).extend(s.spec_rate[si] * s.spec_scale[si][c]),
        light_dir: frame.dir[di],
        ambient: amb.truncate().extend(s.cube_rate[ci] * s.cube_scale[ci][c]),
        ambient_rate: None,
        points: [(Vec4::ZERO, Vec4::ZERO); 6],
    };
    if light_map_shadow {
        // `0x00FAF0B0` with setting `+0x7C0`.
        out.ambient = s.light_map_shadow_pow.extend(out.ambient.w);
        out.ambient_rate = Some(Vec3::ONE - s.light_map_shadow_pow);
    }
    // Shader register order: point 1, point 2, muzzle (slot 0), ev 3..5.
    let order = [1usize, 2, 0, 3, 4, 5];
    let col_ix = if column == 4 {
        1
    } else if column == 5 {
        2
    } else {
        0
    };
    for (r, &k) in order.iter().enumerate() {
        let slot = &slots[k];
        let Some(l) = slot.light.and_then(|i| frame.active.get(i)) else {
            // The exe's empty slot reads a zeroed light: colour 0.
            out.points[r] = (Vec4::new(0.0, 0.0, 0.0, f32::MAX), Vec4::ZERO);
            continue;
        };
        let scale = slot.scale[col_ix];
        let d0 = l.distance[0];
        // The exe's constant 0x3F7FBE77 (0.999).
        let span = d0 - l.distance[1] * f32::from_bits(0x3F7F_BE77);
        let w = if span != 0.0 { 1.0 / span } else { f32::MAX };
        out.points[r] = ((l.color.truncate() * scale).extend(w), l.pos.extend(d0));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad() -> AreaPrim {
        AreaPrim::Hexahedron { points: [Vec2::new(220.0, 93.5), Vec2::new(400.0, 93.5), Vec2::new(400.0, 235.0), Vec2::new(220.0, 235.0)], top: 80.0, bottom: -5.0 }
    }

    #[test]
    fn hexahedron_contains() {
        let q = quad();
        assert!(q.contains(Vec3::new(300.0, 10.0, 150.0)));
        assert!(!q.contains(Vec3::new(300.0, 90.0, 150.0)));
        assert!(!q.contains(Vec3::new(200.0, 10.0, 150.0)));
        assert!(!q.contains(Vec3::new(300.0, 10.0, 250.0)));
        assert!(!q.contains(Vec3::new(300.0, 10.0, 50.0)));
        assert!(!q.contains(Vec3::new(410.0, 10.0, 150.0)));
    }

    #[test]
    fn categories() {
        assert_eq!(object_category(0x10010, false), category::PLAYER);
        assert_eq!(object_category(0x20142, false), category::ENEMY);
        assert_eq!(object_category(0x90001, false), category::STAGE);
        assert_eq!(object_category(0xD0020, false), category::OBJECT);
        assert_eq!(object_category(0xF0401, false), category::STAGE);
        assert_eq!(object_fog(0x10010), 12);
        assert_eq!(object_fog(0x20010), 13);
        assert_eq!(object_fog(0xD0020), 0);
    }

    #[test]
    fn ranking_keeps_the_strongest_five() {
        let mk = |x: f32, i: f32| ActiveLight {
            pos: Vec3::new(x, 0.0, 0.0),
            color: Vec4::new(i, i, i, 1.0),
            distance: [100.0, 0.0, 0.0, 0.0],
            group: 0,
            apply_flag: 0x1F,
            light_type: 0,
            flags: 9,
            priority: 0,
            room: 0xA00,
            apply_scale: [1.0; 6],
        };
        let frame = LightFrame { active: (0..7).map(|k| mk(k as f32, k as f32 + 1.0)).collect(), room: 0xA00, ..Default::default() };
        let s = select_lights(&frame, &LightObject { category: 3, group: -1, center: Vec3::ZERO, radius: 1.0 });
        let picked: Vec<_> = s[1..].iter().map(|x| x.light.unwrap()).collect();
        assert_eq!(picked, vec![6, 5, 4, 3, 2]);
        assert!(s[0].light.is_none());
    }
}

#[cfg(test)]
mod set_work_tests {
    use super::*;
    use crate::gad::DirLight;

    fn dir(polar: f32, az: f32) -> DirLight {
        DirLight { angles: [polar, az], color: Vec4::ONE, apply_flag: 0, apply_scale: [1.0; 6], spec_rate: 0.0, spec_apply_scale: [1.0; 6], cube_rate: 0.0, cube_apply_scale: [1.0; 6] }
    }

    fn work(no: u32, dirs: Vec<DirLight>, shadow_move: u32, shadow_dir: usize) -> WorkEntry {
        WorkEntry {
            room: 0xA00,
            work: GadWork {
                no,
                dir: dirs,
                ambient: Vec::new(),
                hemisphere_sky: Vec::new(),
                hemisphere_ground: Vec::new(),
                back_light_rate: 0.0,
                light_map_shadow_pow: Vec3::ONE,
                shadow_move,
                room_lights: Vec::new(),
                shadow_dir,
                noise_param: Vec4::ZERO,
                noise_col: Vec4::ZERO,
                fog: Vec::new(),
                filter: None,
                dof: None,
                shadow: None,
            },
        }
    }

    fn manager() -> LightManager {
        LightManager::new(vec![work(0, vec![dir(30.0, 10.0), dir(60.0, 20.0)], 0, 0), work(1, vec![dir(90.0, 40.0), dir(60.0, 20.0)], 1, 1), work(2, vec![dir(30.0, 10.0)], 0, 1)], Vec::new(), 0xA00)
    }

    #[test]
    fn first_work_applies_at_once_with_counter_one() {
        let mut m = manager();
        m.fraction = 0.5;
        m.set_work(0, 60.0, false);
        assert_eq!(m.fraction, 0.0);
        assert_eq!(m.counter, 1.0);
        assert_eq!((m.target, m.previous), (Some(0), Some(0)));
        m.step_blend();
        assert_eq!(m.counter, 0.0);
        assert_eq!(m.current, LightState::from_work(&m.works[0].work));
    }

    #[test]
    fn blend_counter_and_shadow_index() {
        let mut m = manager();
        m.set_work(0, 60.0, false);
        m.step_blend();
        // Light 0 (the shadow light) turns towards Work 1: the index moves at once.
        m.set_work(1, 60.0, false);
        assert_eq!(m.counter, 60.0);
        assert_eq!(m.current.shadow_dir, 1);
        assert_eq!(m.current.dir_ang[0], [30.0, 10.0]);
        m.step_blend();
        assert_eq!(m.counter, 59.0);
        // Back to Work 0 mid-blend: 60 − 59 = 1 frame.
        m.set_work(0, 60.0, false);
        assert_eq!(m.counter, 1.0);
        // Same frames as the remaining counter: stopped at 0.
        let mut m = manager();
        m.set_work(0, 60.0, false);
        m.step_blend();
        m.counter = 60.0;
        m.set_work(1, 60.0, false);
        assert_eq!(m.counter, 0.0);
        m.step_blend();
        assert_eq!(m.current.dir_ang[0], [30.0, 10.0]);
    }

    #[test]
    fn shadow_index_waits_while_its_light_keeps_still() {
        let mut m = manager();
        m.set_work(0, 60.0, false);
        m.step_blend();
        // Work 2 names light 1 but light 0 does not turn: the index stays
        // until the blend applies Work 2.
        m.set_work(2, 2.0, false);
        assert_eq!(m.current.shadow_dir, 0);
        m.step_blend();
        m.step_blend();
        assert_eq!(m.current.shadow_dir, 1);
        assert_eq!(m.previous, Some(2));
    }

    #[test]
    fn keep_sun_copies_the_angles_into_the_new_work() {
        let mut m = manager();
        m.set_work(1, 60.0, false);
        m.step_blend();
        m.set_work(2, 30.0, true);
        let w = &m.works[2].work;
        assert_eq!(w.shadow_move, 1);
        assert_eq!(w.dir_angles()[..2], [[90.0, 40.0], [60.0, 20.0]]);
        assert_eq!(w.dir[0].color, Vec4::ONE);
        assert_eq!(w.dir[1].apply_scale, [1.0; 6]);
        assert_eq!(m.counter, 30.0);
    }

    #[test]
    fn room_pass_marks_lights_of_other_works() {
        let mut m = manager();
        m.set_work(1, 0.0, true);
        let mut l = PoolLight::effect(Vec3::ZERO, [1.0, 2.0], Vec3::ONE, 0, 0x1F, 0, [1.0; 6]);
        let mut global = l.clone();
        global.flags = 1 | 8 | 0x20;
        global.room = 0xA00;
        l.no = 3;
        let mut own = global.clone();
        own.no = 1;
        let mut other = global.clone();
        other.no = 2;
        m.pool = vec![l, global, own, other];
        m.room_pass();
        let f: Vec<u32> = m.pool.iter().map(|l| l.flags).collect();
        assert_eq!(f, vec![4 | 0x20, 9, 9, 9 | 0x20]);
    }

    #[test]
    fn shadow_move_turns_light_zero() {
        let mut m = manager();
        m.set_work(0, 0.0, false);
        m.step_blend();
        m.current.shadow_move = 0x81;
        m.current.dir_ang[0] = [100.0, 50.0];
        for _ in 0..4 {
            m.step_sun_move(1.0);
        }
        assert_eq!(m.sun_move, [0.0, 200.0]);
        let d = m.light_dir(0);
        assert!(d.y.abs() > 0.99, "{d:?}");
        m.current.shadow_move = 0;
        let az = 50.0f32.to_radians();
        let el = 100.0f32.to_radians();
        assert!((m.light_dir(0) - Vec3::new(az.sin() * el.sin(), el.cos(), az.cos() * el.sin())).length() < 1e-5);
    }

    #[test]
    fn event_fraction_lerps_between_two_works() {
        let mut m = manager();
        m.set_event_blend(0, 1, 0.25);
        m.step_blend();
        assert_eq!(m.current.dir_ang[0], [45.0, 17.5]);
        assert_eq!(m.counter, 1.0);
        m.set_event_blend(0, 1, 1.0);
        assert_eq!(m.current.dir_ang[0], [90.0, 40.0]);
        // A normal selection clears the fraction.
        m.set_work(2, 0.0, false);
        assert_eq!(m.fraction, 0.0);
    }
}
