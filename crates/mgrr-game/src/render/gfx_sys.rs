//! Graphics-system / phase helpers of `0x00A200A0`..`0x00A4C980`: the
//! per-object light scale pick (`0x00A2DC20`), the room-key helpers, the
//! DLC / VR phase checks, the system flag word and the slot table checks.
//! The light manager's Work blend itself lives in `mgrr_stage::light`.

#![allow(dead_code)]

/// Original: 0x00A200A0, 0x00A28B40 (empty).
pub fn empty() {}

/// Original: 0x00A28B50: the object's `+0x80`, 0 while `DAT_01BEA084`
/// bit 17 is set.
pub fn word80_unless_hidden(w80: u32, dat_01bea084: u32) -> u32 {
    if dat_01bea084 & 0x2_0000 != 0 {
        0
    } else {
        w80
    }
}

/// The light manager's four apply-scale tables (`+0x15C`, `+0x36C`,
/// `+0x48C`, `+0x56C`): 8 slots × 7 words each. Words 0..6 are indexed by
/// the object's scale column; words 4 and 5 also go out as the slot's two
/// extra values.
pub type ScaleTables = [[[f32; 7]; 8]; 4];

/// The model fields `0x00A2DC20` reads and writes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectLightSlots {
    /// +0x374..+0x377 slot per table (8 = 0).
    pub slot: [u8; 4],
    /// +0x440 the scale column (copy of byte +0x44D).
    pub column: u32,
    /// byte +0x44D.
    pub b44d: u8,
    /// +0x444 light group key (0 = none).
    pub group_key: u32,
    /// +0x448 the slot picked by the group (0xFF none).
    pub group_slot: u32,
    /// +0x37C..+0x388 the scales.
    pub scale: [f32; 4],
    /// +0x38C..+0x398 word 4 of the slot.
    pub w4: [f32; 4],
    /// +0x39C..+0x3A8 word 5 of the slot.
    pub w5: [f32; 4],
}

impl Default for ObjectLightSlots {
    fn default() -> Self {
        Self { slot: [0; 4], column: 0, b44d: 0, group_key: 0, group_slot: 0xFF, scale: [0.0; 4], w4: [0.0; 4], w5: [0.0; 4] }
    }
}

fn load_slot(o: &mut ObjectLightSlots, t: &ScaleTables, cat: usize, slot: usize) {
    let col = o.column as usize;
    let r = &t[cat][slot];
    // A column above 6 reads into the next slot's record in the exe.
    o.scale[cat] = if col < 7 { r[col] } else { t[cat].get(slot + col / 7).map_or(0.0, |n| n[col % 7]) };
    o.w4[cat] = r[4];
    o.w5[cat] = r[5];
}

/// Original: 0x00A2DC20 (an object's light scales). Each of the four
/// tables gives the scale of the object's slot (8 wraps to 0) at its
/// column, plus words 4 and 5. In game mode (`0x00E6B900` = 3, `mode`) the
/// object's group key picks the slot among the manager's 8 group bytes
/// (`+0x360`; else the first free one) for all four tables.
pub fn object_light_scales(o: &mut ObjectLightSlots, t: &ScaleTables, groups: &[u8; 8], mode: i32) {
    o.column = o.b44d as u32;
    for cat in 0..4 {
        if o.slot[cat] == 8 {
            o.slot[cat] = 0;
        }
        // DEVIATION: slots above 8 index past the tables in the exe; clamped.
        let s = (o.slot[cat] as usize).min(7);
        load_slot(o, t, cat, s);
    }
    if mode != 3 {
        return;
    }
    o.group_slot = 0xFF;
    if o.group_key != 0 {
        if let Some(i) = groups.iter().position(|&g| g as u32 == o.group_key) {
            o.group_slot = i as u32;
        }
    }
    if o.group_slot == 0xFF {
        if let Some(i) = groups.iter().position(|&g| g == 0) {
            o.group_slot = i as u32;
        }
    }
    // DEVIATION: with no slot (0xFF) the exe reads far past the tables;
    // the values are left as they are.
    if o.group_slot == 0xFF {
        o.slot = [0xFF; 4];
        return;
    }
    let s = o.group_slot as usize;
    o.slot = [s as u8; 4];
    for cat in 0..4 {
        load_slot(o, t, cat, s);
    }
}

/// Original: 0x00A497E0 (a room key's light-group base): keys from 0x100
/// keep their 0xF00 part and round the low byte down to a multiple of 0x20
/// (0xE0 and above, -1 and keys below 0x100 → -1; a result of 0 → -1).
pub fn room_group(key: u32) -> u32 {
    if key == u32::MAX || (key as i32) < 0x100 {
        return u32::MAX;
    }
    let lo = key & 0xFF;
    if lo >= 0xE0 {
        return u32::MAX;
    }
    let r = (key & 0xF00) | (lo & 0xE0);
    if r == 0 {
        u32::MAX
    } else {
        r
    }
}

/// Original: 0x00A4C980 (the common room): the first of the 8 room words
/// (`+0x214`) that is a room key (≥ 0x100, not -1) with a low byte of 0,
/// 0x20, .. 0xC0; else -1.
pub fn common_room(rooms: &[u32; 8]) -> u32 {
    rooms
        .iter()
        .copied()
        .find(|&r| r != u32::MAX && (r as i32) >= 0x100 && matches!(r & 0xFF, 0 | 0x20 | 0x40 | 0x60 | 0x80 | 0xA0 | 0xC0))
        .unwrap_or(u32::MAX)
}

/// Original: 0x00A4A320 (phases 0xC08 / 0xC09 and 0xEF3..0xEF7).
pub fn phase_a320(phase: i32) -> bool {
    phase < 0xEF8 && (phase > 0xEF2 || (phase > 0xC07 && phase < 0xC0A))
}

/// Original: 0x00A4A350 (DLC / VR phases): 0xD20 / 0xD21, 0xE00..0xEFF,
/// 0xC71..0xC7F, 0xC00..0xC0F, 0xD71..0xD7F, 0xD20..0xD2F.
pub fn phase_a350(phase: u32) -> bool {
    let p = phase as i32;
    phase == 0xD20
        || phase == 0xD21
        || phase & 0xFFFF_FF00 == 0xE00
        || (0xC71..=0xC7F).contains(&p)
        || phase.wrapping_sub(0xC00) <= 0xF
        || (0xD71..=0xD7F).contains(&p)
        || phase.wrapping_sub(0xD20) <= 0xF
}

/// Original: 0x00A4A3D0 (phases 0xD20 / 0xD21).
pub fn phase_a3d0(phase: i32) -> bool {
    phase == 0xD20 || phase == 0xD21
}

/// Original: 0x00A4AE60 (the current phase's `0x00A4A350` check, returned:
/// the player manager's `+0x5C` / `+0x70` test it).
pub fn current_phase_check(phase: impl FnOnce() -> u32) -> bool {
    phase_a350(phase())
}

/// Original: 0x00A4AE30 (the current phase `0x00932720` through `0x00A4A320`).
pub fn current_phase_a320(phase: impl FnOnce() -> u32) -> bool {
    phase_a320(phase() as i32)
}

/// `DAT_01BEA060` bit 14: synchronous loading.
pub const SYNC_LOAD: u32 = 0x4000;

/// Original: 0x00A4A6B0 (start synchronous loading: bit 14 on, then
/// `0x00DD8570(1)`).
pub fn sync_load_on(dat_01bea060: &mut u32, dd8570: impl FnOnce(u32)) {
    *dat_01bea060 |= SYNC_LOAD;
    dd8570(1);
}

/// Original: 0x00A4A6D0 (bit 14 off).
pub fn sync_load_off(dat_01bea060: &mut u32) {
    *dat_01bea060 &= !SYNC_LOAD;
}

/// The system words `0x00A49D40` clears (`DAT_01BEA060..8C`) and the
/// owner's fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SysFlags {
    /// `DAT_01BEA060`..`DAT_01BEA08C`.
    pub words: [u32; 12],
    /// +0x80, +0x9C, +0xA0 (-1 after reset).
    pub w80: u32,
    pub w9c: u32,
    pub wa0: u32,
    /// +0x84..+0x94.
    pub w84: [u32; 5],
    /// +0x98 (1 after reset).
    pub w98: u32,
}

/// Original: 0x00A49D40 (reset the system flag words). Returns 1.
pub fn sys_flags_reset(s: &mut SysFlags) -> u32 {
    s.words = [0; 12];
    s.w84 = [0; 5];
    s.w80 = u32::MAX;
    s.w9c = u32::MAX;
    s.wa0 = u32::MAX;
    s.w98 = 1;
    1
}

/// Original: 0x00A4B150 (speed manager start-up): `0x00E086A0(arg, 60.0)`,
/// then channels 0, 1, 2, 3, 3, 0 reset (`0x00E08640`). False when the init
/// fails.
pub fn speed_init(init: impl FnOnce(f32) -> bool, mut reset: impl FnMut(u32)) -> bool {
    if !init(60.0) {
        return false;
    }
    for c in [0, 1, 2, 3, 3, 0] {
        reset(c);
    }
    true
}

/// Original: 0x00A4A4E0 (system start-up). The steps: with synchronous
/// loading `0x00A04670` first (and stop if still loading), `0x00DD8DA0`
/// (stop if loading), then `0x00907360`, `0x009074A0`, `0x00907BB0`,
/// `0x00982280` (false sets `DAT_01BE8E3E`), `0x00EBDCC0`, `0x009C9410`,
/// `0x00A1D3F0`. `step(n)` runs step n and returns its result where one
/// is used; `loading()` reads bit 14.
pub fn system_start(mut loading: impl FnMut() -> bool, mut step: impl FnMut(u32) -> bool, dat_01be8e3e: &mut u8) {
    if loading() {
        step(0x00A0_4670);
        if loading() {
            return;
        }
    }
    step(0x00DD_8DA0);
    if loading() {
        return;
    }
    step(0x0090_7360);
    step(0x0090_74A0);
    step(0x0090_7BB0);
    if !step(0x0098_2280) {
        *dat_01be8e3e = 1;
    }
    step(0x00EB_DCC0);
    step(0x009C_9410);
    step(0x00A1_D3F0);
}

/// One 0x3C-byte slot of the table `0x00A4BF60` checks (`+0x2C`, 8 slots).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SlotEntry {
    /// +0x1C key.
    pub key: i32,
    /// +0x24 (-1 = idle).
    pub w24: i32,
    /// +0x28 kind (0 = unused).
    pub kind: u32,
}

fn busy_kind(k: u32) -> bool {
    matches!(k, 2..=0xC | 0xE..=0x13)
}

/// Original: 0x00A4BF60 (slot free / table idle). `key` -2 asks for the
/// whole table: false when a used slot is running a busy kind (2..0xC,
/// 0xE..0x13), else `+4 == 0`. Any other key: false when no used slot has
/// it or it runs a busy kind.
pub fn slot_idle(slots: &[SlotEntry; 8], w4: u32, key: i32) -> bool {
    if key == -2 {
        if slots.iter().any(|s| s.kind != 0 && s.w24 != -1 && busy_kind(s.kind)) {
            return false;
        }
        return w4 == 0;
    }
    match slots.iter().find(|s| s.kind != 0 && s.key == key) {
        None => false,
        Some(s) => !(s.w24 != -1 && busy_kind(s.kind)),
    }
}

/// Original: 0x00A4C810 (`0x00A4BF60` as a bool).
pub fn slot_idle_bool(slots: &[SlotEntry; 8], w4: u32, key: i32) -> bool {
    slot_idle(slots, w4, key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_keys() {
        assert_eq!(room_group(0xA00), 0xA00);
        assert_eq!(room_group(0xA35), 0xA20);
        assert_eq!(room_group(0xAE0), u32::MAX);
        assert_eq!(room_group(0x50), u32::MAX);
        assert_eq!(common_room(&[u32::MAX, 0x50, 0xA05, 0xA40, 0, 0, 0, 0]), 0xA40);
        assert_eq!(common_room(&[0; 8]), u32::MAX);
    }

    #[test]
    fn phase_checks() {
        assert!(phase_a320(0xC08) && phase_a320(0xEF7) && !phase_a320(0xEF8) && !phase_a320(0xC0A));
        assert!(phase_a350(0xE40) && phase_a350(0xC75) && phase_a350(0xD2F) && phase_a350(0xC0F));
        assert!(!phase_a350(0xA00) && !phase_a350(0xD30) && !phase_a350(0xC10));
        assert!(phase_a3d0(0xD21) && !phase_a3d0(0xD22));
    }

    #[test]
    fn light_scale_pick() {
        let mut t: ScaleTables = [[[0.0; 7]; 8]; 4];
        for c in 0..4 {
            for s in 0..8 {
                for w in 0..7 {
                    t[c][s][w] = (c * 100 + s * 10 + w) as f32;
                }
            }
        }
        let mut o = ObjectLightSlots { slot: [8, 1, 2, 3], b44d: 2, ..Default::default() };
        object_light_scales(&mut o, &t, &[0; 8], 0);
        assert_eq!(o.slot[0], 0);
        assert_eq!(o.scale, [2.0, 112.0, 222.0, 332.0]);
        assert_eq!(o.w4[1], 114.0);
        let mut g = [5u8, 7, 0, 0, 0, 0, 0, 0];
        o.group_key = 7;
        object_light_scales(&mut o, &t, &g, 3);
        assert_eq!((o.group_slot, o.scale[3]), (1, 312.0));
        o.group_key = 9;
        g[2] = 1;
        object_light_scales(&mut o, &t, &g, 3);
        assert_eq!(o.group_slot, 3);
    }

    #[test]
    fn slot_table() {
        let mut s = [SlotEntry { key: 0, w24: -1, kind: 0 }; 8];
        assert!(slot_idle(&s, 0, -2));
        assert!(!slot_idle(&s, 1, -2));
        s[3] = SlotEntry { key: 4, w24: 0, kind: 5 };
        assert!(!slot_idle(&s, 0, -2));
        assert!(!slot_idle(&s, 0, 4));
        s[3].kind = 0xD;
        assert!(slot_idle(&s, 0, 4));
        assert!(!slot_idle(&s, 0, 9));
    }

    #[test]
    fn speed_channels() {
        let mut v = vec![];
        assert!(speed_init(|r| r == 60.0, |c| v.push(c)));
        assert_eq!(v, vec![0, 1, 2, 3, 3, 0]);
    }
}
