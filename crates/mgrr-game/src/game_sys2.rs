//! Game system 2 helpers (0x009826D0..0x009D18F0): difficulty by phase,
//! save chapters, the default PC key codes, global flag sets, the effect
//! light copy and the navigation mesh source queue.
#![allow(dead_code)]

/// Phase ids with a fixed difficulty (`0x009C4B40`).
pub const PHASE_E02: u32 = 0xE02;
pub const PHASE_E03: u32 = 0xE03;
pub const PHASE_E40: u32 = 0xE40;
pub const PHASE_C75: u32 = 0xC75;

/// The DLC / VR phase checks `0x009C4B40` asks (`0x00A4A3D0`, `0x00A4A320`,
/// `0x00A4A350`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PhaseKinds {
    pub a3d0: bool,
    pub a320: bool,
    pub a350: bool,
}

/// Original: 0x009C4B40 (difficulty a phase plays at): 0xE02 → 3, 0xE03 →
/// 4, 0xE40 → 1; in the VR phases 0xC71..0xC75 / 0xD71..0xD75 a chosen
/// difficulty 3 or 4 becomes 4; 0xC75 → 0; `0x00A4A3D0` / `0x00A4A320`
/// phases → 1, `0x00A4A350` phases → 2; else the chosen difficulty
/// (`DAT_01B76230`).
pub fn phase_difficulty(phase: u32, chosen: i32, kinds: PhaseKinds) -> i32 {
    match phase {
        PHASE_E02 => return 3,
        PHASE_E03 => return 4,
        PHASE_E40 => return 1,
        _ => {}
    }
    let vr = (0xC71..=0xC75).contains(&phase) || phase.wrapping_sub(0xD71) < 5;
    if vr && (chosen == 3 || chosen == 4) {
        return 4;
    }
    if phase == PHASE_C75 {
        return 0;
    }
    if kinds.a3d0 || kinds.a320 {
        return 1;
    }
    if kinds.a350 {
        2
    } else {
        chosen
    }
}

/// Original: 0x009C4BF0 (difficulty of the current phase `0x00932720`).
pub fn current_difficulty(current_phase: u32, chosen: i32, kinds: PhaseKinds) -> i32 {
    phase_difficulty(current_phase, chosen, kinds)
}

/// Original: 0x009C5600 (the Easy assist flag `DAT_01B76234`, only when the
/// current phase is not a `0x00A4A320` / `0x00A4A3D0` phase and plays at
/// difficulty 0; else 0).
pub fn easy_assist(current_phase: u32, chosen: i32, kinds: PhaseKinds, assist: u32) -> u32 {
    if !kinds.a320 && !kinds.a3d0 && phase_difficulty(current_phase, chosen, kinds) != 0 {
        return 0;
    }
    assist
}

/// Original: 0x009C5530 (story chapter of a save): phase `+0x8E24` 0xCxx →
/// 8, 0xDxx → 9; else the checkpoint phase `+0x7490`'s 0xF00 nibble: 0..7
/// map to themselves, 0xA00 → 0, anything else -1.
pub fn save_chapter(phase: u32, checkpoint_phase: u32) -> i32 {
    match phase & 0xF00 {
        0xC00 => return 8,
        0xD00 => return 9,
        _ => {}
    }
    match checkpoint_phase & 0xF00 {
        n @ 0..=0x700 => (n >> 8) as i32,
        0xA00 => 0,
        _ => -1,
    }
}

/// The mission result kind (`DAT_01B762B8` / `DAT_01B762BC`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MissionResultKind {
    pub kind: i32,
    pub field_bc: i32,
}

impl MissionResultKind {
    /// Original: 0x009C4B00 (set the kind; a change also clears the next word).
    pub fn set(&mut self, kind: i32) {
        if self.kind != kind {
            self.kind = kind;
            self.field_bc = 0;
        }
    }
}

/// Mouse button codes in the key config (bit 31 set).
pub const KEY_MOUSE1: u32 = 0x8000_0001;
pub const KEY_MOUSE2: u32 = 0x8000_0002;
pub const KEY_MOUSE4: u32 = 0x8000_0004;

/// Original: 0x009C42F0 (default PC key config, written to `+0x30..+0x88`):
/// W S A D, Tab, Space, mouse 1, mouse 2, 0x9F, 0x9B, F R E C Q, 1 2 3, 0x91,
/// mouse 4, X Z, mouse 1.
pub const DEFAULT_KEY_CODES: [u32; 23] = [
    0x57, 0x53, 0x41, 0x44, 0x09, 0x20, KEY_MOUSE1, KEY_MOUSE2, 0x9F, 0x9B, 0x46, 0x52, 0x45, 0x43, 0x51, 0x31, 0x32, 0x33, 0x91,
    KEY_MOUSE4, 0x58, 0x5A, KEY_MOUSE1,
];

/// A big-endian bit set as the exe keeps its global flags (bit 0 is the top
/// bit of word 0).
pub fn flag_bit(words: &[u32], bit: u32) -> bool {
    words.get((bit >> 5) as usize).is_some_and(|w| w & (0x8000_0000 >> (bit & 31)) != 0)
}

/// Original: 0x009CD310 (bit of the flag set `DAT_01BEA080`),
/// 0x009CEF70 (bit of `DAT_01BEA09C`).
pub fn global_flag(set: &[u32], bit: u32) -> bool {
    flag_bit(set, bit)
}

/// Original: 0x009D18F0 (effect controller flag bit set / clear in its
/// bitset `+0x30`).
pub fn set_flag_bit(words: &mut [u32], bit: u32, on: bool) {
    if let Some(w) = words.get_mut((bit >> 5) as usize) {
        let m = 0x8000_0000 >> (bit & 31);
        if on {
            *w |= m;
        } else {
            *w &= !m;
        }
    }
}

/// Effect controller fields the small setters touch.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EffectController {
    /// `+0x30` flag bits.
    pub flags: [u32; 4],
    /// `+0x44`.
    pub field_44: u32,
}

impl EffectController {
    /// Original: 0x009D18A0 (`+0x44` = v).
    pub fn set_44(&mut self, v: u32) {
        self.field_44 = v;
    }

    /// Original: 0x009D18F0.
    pub fn set_flag(&mut self, bit: u32, on: bool) {
        set_flag_bit(&mut self.flags, bit, on);
    }
}

/// Process-wide values the small getters return.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameSys2Globals {
    /// `DAT_01B37918` (returned by `0x009826D0`; the startup takes it or
    /// `0x009C7B50` as "the Steam layer is up").
    pub steam_ready: u32,
    /// `DAT_01B3922C` (`0x0099A2E0`).
    pub mode_flag: u32,
    /// `DAT_01B78870` effect manager (`0x009CF0E0`).
    pub effect_manager: u32,
    /// `DAT_01BE9A30` (`0x00A6DD90`).
    pub object_manager: u32,
}

impl GameSys2Globals {
    /// Original: 0x009826D0.
    pub fn steam_ready(&self) -> u32 {
        self.steam_ready
    }

    /// Original: 0x0099A2E0.
    pub fn mode_flag_set(&self) -> bool {
        self.mode_flag != 0
    }

    /// Original: 0x009CF0E0.
    pub fn effect_manager(&self) -> u32 {
        self.effect_manager
    }

    /// Original: 0x00A6DD90.
    pub fn object_manager(&self) -> u32 {
        self.object_manager
    }
}

/// Original: 0x009CE370 (a virtual that returns 1).
pub fn returns_one() -> u32 {
    1
}

/// Original: 0x009CE380, 0x009CE390, 0x009C3BA0, 0x009C9410 (empty bodies;
/// 0x009C3BA0 is a step of the main cleanup).
pub fn empty_body() {}

/// Original: 0x009CF0F0 (effect system per-frame hook: `0x00F40EA0` when
/// the system `0x00F4C3A0` is active). Returns whether the step ran.
pub fn effect_frame_hook(active: bool, step: impl FnOnce()) -> bool {
    if active {
        step();
    }
    active
}

/// An RGB-ish colour set of a light area (six floats, `+4..+0x18`).
pub type LightSet = [f32; 6];

/// The effect light work `DAT_01EDDB74` fields `0x009CE4A0` fills.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EffectLightWork {
    /// `+4`: the area's first set (`DAT_01BE1B54 + area * 0x50`).
    pub a: LightSet,
    /// `+0x20`: the area's second set (`DAT_01BE19C4 + area * 0x140`).
    pub b: LightSet,
    /// `+0x3C`: the global set (`DAT_01B83C10 + 4`).
    pub global: LightSet,
    /// `+0x58`: the area's third set (`DAT_01B83BCC[area] + 4`).
    pub c: LightSet,
}

/// Original: 0x009CE4A0 (copy the current light area's (`DAT_01BE5564`)
/// colour sets into the effect light work).
pub fn copy_light_area(work: &mut EffectLightWork, a: LightSet, b: LightSet, global: LightSet, c: LightSet) {
    work.a = a;
    work.b = b;
    work.global = global;
    work.c = c;
}

/// Max navigation mesh sources (`0x009880B0`).
pub const NAV_SOURCES_MAX: usize = 128;

/// One mesh of a model as the navigation queue sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NavMesh {
    pub name: String,
    /// `+0x38` mesh flags.
    pub flags: u32,
    /// `+0x51C` flags of each batch.
    pub batch_flags: Vec<u32>,
}

/// A queued navigation source: the model and the mesh index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavSource {
    pub model: u32,
    pub mesh: usize,
}

/// Original: 0x009880B0 (stage navigation object): the first mesh whose name
/// holds "nr_navi_obj" is hidden (flag bit 0 cleared, 0x10 and later 8 set),
/// its batches flagged 0x80000, and queued as a source (`0x00985150`).
/// Full queue → a warning; no request slot → a warning.
pub fn queue_nav_source(queue: &mut Vec<NavSource>, enabled: bool, model: u32, meshes: &mut [NavMesh], log: &mut Vec<String>) {
    if queue.len() >= NAV_SOURCES_MAX {
        log.push(format!("navi source over {NAV_SOURCES_MAX}"));
        return;
    }
    if !enabled {
        log.push("navi source request failed".into());
        return;
    }
    let Some(i) = meshes.iter().position(|m| m.name.contains("nr_navi_obj")) else { return };
    let m = &mut meshes[i];
    m.flags = (m.flags & !1) | 0x10;
    for b in &mut m.batch_flags {
        *b |= 0x80000;
    }
    m.flags |= 8;
    queue.push(NavSource { model, mesh: i });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn difficulty_rules() {
        let k = PhaseKinds::default();
        assert_eq!(phase_difficulty(0xE02, 0, k), 3);
        assert_eq!(phase_difficulty(0xE40, 2, k), 1);
        assert_eq!(phase_difficulty(0xC72, 3, k), 4);
        assert_eq!(phase_difficulty(0xD73, 4, k), 4);
        assert_eq!(phase_difficulty(0xC75, 2, k), 0);
        assert_eq!(phase_difficulty(0xC75, 3, k), 4);
        assert_eq!(phase_difficulty(0x310, 2, PhaseKinds { a350: true, ..k }), 2);
        assert_eq!(phase_difficulty(0x310, 2, PhaseKinds { a320: true, ..k }), 1);
        assert_eq!(phase_difficulty(0x310, 2, k), 2);
        assert_eq!(easy_assist(0x310, 0, k, 1), 1);
        assert_eq!(easy_assist(0x310, 2, k, 1), 0);
    }

    #[test]
    fn chapters_and_flags() {
        assert_eq!(save_chapter(0xC10, 0), 8);
        assert_eq!(save_chapter(0x100, 0x510), 5);
        assert_eq!(save_chapter(0x100, 0xA00), 0);
        assert_eq!(save_chapter(0x100, 0x900), -1);
        let mut w = [0u32; 2];
        set_flag_bit(&mut w, 33, true);
        assert_eq!(w[1], 0x4000_0000);
        assert!(global_flag(&w, 33));
        let mut r = MissionResultKind { kind: 1, field_bc: 5 };
        r.set(1);
        assert_eq!(r.field_bc, 5);
        r.set(2);
        assert_eq!(r.field_bc, 0);
        assert_eq!(DEFAULT_KEY_CODES[0], b'W' as u32);
    }

    #[test]
    fn nav_queue() {
        let mut q = Vec::new();
        let mut log = Vec::new();
        let mut meshes = vec![NavMesh { name: "a".into(), ..Default::default() }, NavMesh { name: "x_nr_navi_obj".into(), flags: 1, batch_flags: vec![0, 1] }];
        queue_nav_source(&mut q, true, 9, &mut meshes, &mut log);
        assert_eq!(q, vec![NavSource { model: 9, mesh: 1 }]);
        assert_eq!(meshes[1].flags, 0x18);
        assert_eq!(meshes[1].batch_flags, vec![0x80000, 0x80001]);
    }
}
