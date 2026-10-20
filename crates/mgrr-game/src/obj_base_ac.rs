//! Object base members in 0x00AC0A70..0x00AC95D0 (`Blade engine: Object
//! base`, the 0x00AC.. rows): the state-range predicates on +0x618, small
//! field setters/getters, the target metrics at +0xA84, the bitset at +0xD94,
//! the owner-forwarded table at +0x370 and the frame counter at +0xBF4.
//!
//! Only the fields these members touch are modelled, named by exe offset.
//! Exe calls that are not ported are closures.
#![allow(dead_code)]

/// `0x00DDBA30`: wrap into [-pi, pi].
fn wrap(mut a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    while a < -PI {
        a += TAU;
    }
    while a > PI {
        a -= TAU;
    }
    a
}

/// Bit 22 of +0x364, set while the cut control's cut-off word (+0x370 word 0)
/// is 0; read only by the mesh pass selection `0x00A18040` (cuttable draw
/// pass), see `mgrr_cut::permit`.
pub const FLAG_364_TABLE_EMPTY: u32 = 0x40_0000;

/// Word written into each 12-byte record by `0x00AC5CE0`.
pub const RECORD_FILL_WORD: u32 = 0x4200B;

/// One entry of the +0x370 table's 12-byte record array (word 0 only).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rec370 {
    pub word0: u32,
}

/// The cut control (`ModelCutCtrl`) pointed to by +0x370 (`mgrr_cut::ctrl`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table370 {
    /// +0x00 the cut-off word (`mgrr_cut::permit::CutPermit::cut_off`).
    pub head: u32,
    /// +0x04 / +0x08: the allow words.
    pub a_4: u32,
    pub b_8: u32,
    /// +0x1C records (12 bytes each), +0x24 their count.
    pub recs: Vec<Rec370>,
}

/// The object fields used by this module.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjAc {
    /// +0x40..+0x4C position.
    pub pos: [f32; 4],
    /// +0x94 yaw.
    pub yaw_94: f32,
    /// +0x364 flags.
    pub flags_364: u32,
    /// +0x370 table (null = `None`).
    pub table_370: Option<Table370>,
    /// +0x4A8 word whose sign bit `0x00AC46D0` returns.
    pub word_4a8: u32,
    /// +0x4C0 flags.
    pub flags_4c0: u32,
    /// +0x590 byte.
    pub byte_590: u8,
    /// +0x618 state, +0x61C sub-state.
    pub state_618: i32,
    pub sub_61c: i32,
    /// +0x87C mode mapped by `0x00AC6FC0`.
    pub mode_87c: i32,
    /// +0x884 flag mirrored into the +0x764 object's +0x104.
    pub flag_884: i32,
    /// +0x8E8, +0x8F0..+0x8FC, +0x900 (u16), +0x904.
    pub word_8e8: u32,
    pub vec_8f0: [f32; 4],
    pub half_900: u16,
    pub set_904: i32,
    /// +0xA1C/+0xA20/+0xA24.
    pub set_a1c: i32,
    pub a_a20: u32,
    pub b_a24: u32,
    /// +0xA34.
    pub word_a34: i32,
    /// +0xA48.
    pub word_a48: i32,
    /// Target metrics written by `0x00AC4490`.
    pub dist_sq_a8c: f32,
    pub dist_xz_sq_a90: f32,
    pub dy_a94: f32,
    pub abs_dy_a98: f32,
    pub yaw_diff_a9c: f32,
    pub abs_yaw_diff_aa0: f32,
    /// +0xBF4 counter, +0xBF8 phase.
    pub count_bf4: f32,
    pub phase_bf8: i32,
    /// +0xC00.
    pub word_c00: i32,
    /// +0xD94 bitset (MSB-first within each word).
    pub bits_d94: Vec<u32>,
    /// +0x1410.
    pub word_1410: i32,
    /// +0x2668.
    pub word_2668: u32,
    /// +0x2BAC.
    pub f_2bac: f32,
    /// +0x392C.
    pub word_392c: u32,
    /// +0x3444/+0x3448/+0x344C.
    pub set_3444: i32,
    pub a_3448: u32,
    pub b_344c: u32,
}

/// The fields of the +0x764 linked object touched here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Linked764 {
    /// +0x104 flag.
    pub flag_104: i32,
    /// Word +4 of the struct pointed to by +0xD0.
    pub d0_word_4: u32,
}

/// The target object at +0xA84 as `0x00AC4490` reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Target {
    /// +0x40..+0x4C position.
    pub pos: [f32; 4],
}

impl ObjAc {
    /// Original: 0x00AC0A80
    pub fn state_is_0_or_1(&self) -> bool {
        matches!(self.state_618, 0 | 1)
    }

    /// Original: 0x00AC0AA0
    pub fn word_2668(&self) -> u32 {
        self.word_2668
    }

    /// Original: 0x00AC0AB0
    pub fn state_5e_early(&self) -> bool {
        self.state_618 == 0x5E && self.sub_61c < 4
    }

    /// Original: 0x00AC0AD0
    pub fn state_is_d0(&self) -> bool {
        self.state_618 == 0xD0
    }

    /// Original: 0x00AC0AE0
    pub fn state_b7_or_bd(&self) -> bool {
        matches!(self.state_618, 0xB7 | 0xBD)
    }

    /// Original: 0x00AC0B00
    pub fn state_c9_cb_d1(&self) -> bool {
        matches!(self.state_618, 0xC9 | 0xCB | 0xD1)
    }

    /// Original: 0x00AC0B30
    pub fn state_b7_group_early(&self) -> bool {
        matches!(self.state_618, 0xB7..=0xBA | 0xBD..=0xBF) && self.sub_61c <= 1
    }

    /// Original: 0x00AC0B80 (returns 0)
    pub fn always_false_b80(&self) -> bool {
        false
    }

    /// Original: 0x00AC0B90
    pub fn state_7c_to_88(&self) -> bool {
        self.state_618 > 0x7B && self.state_618 < 0x89
    }

    /// `linked` = +0x764 non-null, `f_894` = f32 +0x894, `check` = `0x008E2740`.
    /// Original: 0x00AC0BB0
    pub fn linked_negative_check(linked: bool, f_894: f32, check: impl FnOnce() -> bool) -> bool {
        linked && f_894 < 0.0 && check()
    }

    /// Original: 0x00AC0BE0
    pub fn state_82_to_88_free(&self) -> bool {
        self.word_1410 == 0 && self.state_618 > 0x81 && self.state_618 < 0x89
    }

    /// Original: 0x00AC0C10
    pub fn state_7c_to_81_free(&self) -> bool {
        self.word_1410 == 0 && self.state_618 > 0x7B && self.state_618 < 0x82
    }

    /// Original: 0x00AC0C40
    pub fn state_is_60(&self) -> bool {
        self.state_618 == 0x60
    }

    /// Original: 0x00AC0C50 (returns 1)
    pub fn always_true_c50(&self) -> bool {
        true
    }

    /// Position with y raised by 1.4.
    /// Original: 0x00AC0C60
    pub fn raised_pos(&self) -> [f32; 4] {
        let mut p = self.pos;
        p[1] += 1.4;
        p
    }

    /// Original: 0x00AC0C90
    pub fn clear_884(&mut self, linked: Option<&mut Linked764>) {
        self.flag_884 = 0;
        if let Some(l) = linked {
            if l.flag_104 != 0 {
                l.flag_104 = 0;
            }
        }
    }

    /// Original: 0x00AC0CC0
    pub fn set_884(&mut self, linked: Option<&mut Linked764>) {
        self.flag_884 = 1;
        if let Some(l) = linked {
            if l.flag_104 != 1 {
                l.flag_104 = 1;
                l.d0_word_4 = 0;
            }
        }
    }

    /// Original: 0x00AC0D00
    pub fn reset_2bac_if_590_is_8(&mut self) {
        if self.byte_590 == 8 {
            self.f_2bac = -1.0;
        }
    }

    /// Original: 0x00AC0D20
    pub fn set_3444(&mut self, a: u32, b: u32) {
        self.set_3444 = 1;
        self.a_3448 = a;
        self.b_344c = b;
    }

    /// Original: 0x00AC0D60
    pub fn word_392c(&self) -> u32 {
        self.word_392c
    }

    /// Original: 0x00AC0D70 (returns 0)
    pub fn always_false_d70(&self) -> bool {
        false
    }

    /// Distance and yaw metrics to the +0xA84 target. `target_yaw` is
    /// `0x00A8EC30` on the target's +0x50 block. The trailing D3DX transform
    /// in the exe only writes locals and has no effect.
    /// Original: 0x00AC4490
    pub fn update_target_metrics(&mut self, target: Option<&Target>, target_yaw: impl FnOnce() -> f32) {
        self.dist_sq_a8c = 0.0;
        self.dist_xz_sq_a90 = 0.0;
        let Some(t) = target else { return };
        let dx = t.pos[0] - self.pos[0];
        let dy = t.pos[1] - self.pos[1];
        let dz = t.pos[2] - self.pos[2];
        self.dy_a94 = dy;
        self.abs_dy_a98 = dy.abs();
        self.dist_sq_a8c = dy * dy + dx * dx + dz * dz;
        self.dist_xz_sq_a90 = dx * dx + dz * dz;
        let d = wrap(target_yaw() - self.yaw_94);
        self.yaw_diff_a9c = d;
        self.abs_yaw_diff_aa0 = d.abs();
    }

    /// Original: 0x00AC46D0
    pub fn word_4a8_sign(&self) -> u32 {
        self.word_4a8 >> 31
    }

    /// Original: 0x00AC4BB0
    pub fn clear_a48(&mut self) {
        self.word_a48 = 0;
    }

    /// Original: 0x00AC4D60
    pub fn bit_d94(&self, n: u32) -> bool {
        let w = self.bits_d94.get((n >> 5) as usize).copied().unwrap_or(0);
        (0x8000_0000u32 >> (n & 31)) & w != 0
    }

    /// `release` is `0x00A7C950`.
    /// Original: 0x00AC4F70
    pub fn reset_a34(&mut self, release: impl FnOnce()) {
        self.word_a34 = -1;
        release();
    }

    /// Original: 0x00AC5020
    pub fn set_a1c(&mut self, a: u32, b: u32) {
        self.set_a1c = 1;
        self.a_a20 = a;
        self.b_a24 = b;
    }

    /// Original: 0x00AC5700
    pub fn set_904(&mut self, a2: u32, v: [f32; 4], a3: u16) {
        self.set_904 = 1;
        self.half_900 = a3;
        self.vec_8f0 = v;
        self.word_8e8 = a2;
    }

    /// Original: 0x00AC5AA0
    pub fn force_state_100(&mut self) {
        if self.word_c00 != 0 && self.state_618 < 5 {
            self.state_618 = 100;
        }
    }

    /// `handle_live` is the `0x00A81330` resolve, `on_lost` is `0x009FDDE0`.
    /// Original: 0x00AC5BA0
    pub fn step_start_state(&mut self, handle_live: impl FnOnce() -> bool, on_lost: impl FnOnce()) {
        if self.state_618 == 0 {
            self.state_618 = 1;
        } else if self.state_618 == 1 && self.set_904 != 0 && !handle_live() {
            on_lost();
        }
    }

    /// The `0x00A8C9B0` second argument for the +0x87C mode.
    /// Original: 0x00AC6FC0
    pub fn mode_87c_arg(&self) -> i32 {
        match self.mode_87c {
            1 => 1,
            2 => 2,
            3 => 4,
            4 => 3,
            _ => 0,
        }
    }

    /// Original: 0x00AC8170 (null object returns 0)
    pub fn flag_4c0_bit4(obj: Option<&ObjAc>) -> u32 {
        obj.map_or(0, |o| (o.flags_4c0 >> 4) & 1)
    }

    /// `Wpc001` / `Wpb004` vfunc +0x318 (the effect-attr sound post): 0 when
    /// `+0x8E4` is 0xFFFF (no sound entry), else the post `0x00C76DB0` of the
    /// record (`post`, [`crate::gamework::sound_table::SoundTable::post_params`]).
    /// Original: 0x00AC59C0
    pub fn wp_effect_attr_post<T>(word_8e4: u32, post: impl FnOnce() -> T) -> Option<T> {
        (word_8e4 != 0xFFFF).then(post)
    }

    /// Sets +0xA48 then forwards to the owner (or self) via `forward`.
    /// Original: 0x00AC8D00
    pub fn set_a48_and_forward(&mut self, forward: impl FnOnce(&mut ObjAc)) {
        self.word_a48 = 1;
        forward(self);
    }

    /// Writes word 0 of record `i` in the +0x370 table. The caller passes the
    /// owner (`0x00AC89D0`) when there is one, else self.
    /// Original: 0x00AC8D80
    pub fn table_set_rec(&mut self, i: i32, v: u32) -> bool {
        match self.table_370.as_mut() {
            Some(t) if i >= 0 && (i as usize) < t.recs.len() => {
                t.recs[i as usize].word0 = v;
                true
            }
            _ => false,
        }
    }

    /// Cut on / off: writes the cut-off word (non-zero refuses unforced
    /// cuts in `0x00A1B020`); zero also sets bit 22 of +0x364, non-zero
    /// clears it (formerly noted as shadow on / off).
    /// Original: 0x00AC8E10
    pub fn table_set_head(&mut self, v: u32) {
        if let Some(t) = self.table_370.as_mut() {
            if v != 0 {
                self.flags_364 &= !FLAG_364_TABLE_EMPTY;
                t.head = v;
            } else {
                self.flags_364 |= FLAG_364_TABLE_EMPTY;
                t.head = 0;
            }
        }
    }

    /// Original: 0x00AC8EB0
    pub fn table_set_ab(&mut self, a: u32, b: u32) {
        if let Some(t) = self.table_370.as_mut() {
            t.a_4 = a;
            t.b_8 = b;
        }
    }

    /// Counts 4 warm-up frames, then feeds the counter to `0x00C45FD0`
    /// (model +0x4F0) every frame, wrapping after 10000.
    /// Original: 0x00AC95D0
    pub fn tick_bf4(&mut self, mut feed: impl FnMut(f32)) {
        if self.phase_bf8 == 0 {
            self.count_bf4 += 1.0;
            if self.count_bf4 > 3.0 {
                self.phase_bf8 = 1;
                self.count_bf4 = 0.0;
            }
        } else {
            feed(self.count_bf4);
            self.count_bf4 += 1.0;
            if self.count_bf4 > 10000.0 {
                self.count_bf4 = 0.0;
            }
        }
    }
}

/// Picks the owner when present, else self (the `0x00AC89D0` pattern of
/// 0x00AC8A30..0x00AC8EB0).
pub fn owner_or_self<'a>(owner: Option<&'a mut ObjAc>, this: &'a mut ObjAc) -> &'a mut ObjAc {
    owner.unwrap_or(this)
}

/// Writes `RECORD_FILL_WORD` into word 0 of each of `n` 12-byte records.
/// Original: 0x00AC5CE0
pub fn fill_records(recs: &mut [[u32; 3]], n: i32) {
    for r in recs.iter_mut().take(n.max(0) as usize) {
        r[0] = RECORD_FILL_WORD;
    }
}

/// `*(rec + 0x18) = 0x42000`.
/// Original: 0x00AC4BA0
pub fn set_rec_18(rec_18: &mut u32) {
    *rec_18 = 0x42000;
}

/// Bit 15 of the global word `DAT_01BEA074`.
/// Original: 0x00AC4770
pub fn global_bit15(dat_01bea074: u32) -> u32 {
    (dat_01bea074 >> 15) & 1
}

#[cfg(test)]
mod tests {
    #[test]
    fn wp_effect_attr_post_gate() {
        assert_eq!(ObjAc::wp_effect_attr_post(0xFFFF, || 1), None);
        assert_eq!(ObjAc::wp_effect_attr_post(3, || 1), Some(1));
    }

    use super::*;

    #[test]
    fn state_predicates() {
        let mut o = ObjAc::default();
        o.state_618 = 0xBA;
        o.sub_61c = 1;
        assert!(o.state_b7_group_early());
        o.state_618 = 0xBB;
        assert!(!o.state_b7_group_early());
        o.state_618 = 0x82;
        assert!(o.state_82_to_88_free() && !o.state_7c_to_81_free() && o.state_7c_to_88());
        o.word_1410 = 1;
        assert!(!o.state_82_to_88_free());
    }

    #[test]
    fn target_metrics() {
        let mut o = ObjAc { yaw_94: 3.0, ..Default::default() };
        let t = Target { pos: [3.0, -2.0, 4.0, 1.0] };
        o.update_target_metrics(Some(&t), || -3.0);
        assert_eq!(o.dist_sq_a8c, 29.0);
        assert_eq!(o.dist_xz_sq_a90, 25.0);
        assert_eq!(o.abs_dy_a98, 2.0);
        assert!((o.yaw_diff_a9c - (-6.0 + std::f32::consts::TAU)).abs() < 1e-5);
        o.update_target_metrics(None, || 0.0);
        assert_eq!(o.dist_sq_a8c, 0.0);
        assert_eq!(o.dy_a94, -2.0);
    }

    #[test]
    fn bitset_msb_first() {
        let o = ObjAc { bits_d94: vec![0x8000_0000, 1], ..Default::default() };
        assert!(o.bit_d94(0) && !o.bit_d94(1) && o.bit_d94(63) && !o.bit_d94(32));
    }

    #[test]
    fn table_ops() {
        let mut o = ObjAc {
            table_370: Some(Table370 { recs: vec![Rec370::default(); 2], ..Default::default() }),
            ..Default::default()
        };
        assert!(o.table_set_rec(1, 7) && !o.table_set_rec(2, 7) && !o.table_set_rec(-1, 7));
        o.table_set_head(0);
        assert_eq!(o.flags_364, FLAG_364_TABLE_EMPTY);
        o.table_set_head(5);
        assert_eq!((o.flags_364, o.table_370.as_ref().unwrap().head), (0, 5));
    }

    #[test]
    fn counter_bf4() {
        let mut o = ObjAc::default();
        let mut fed = vec![];
        for _ in 0..6 {
            o.tick_bf4(|v| fed.push(v));
        }
        assert_eq!(fed, vec![0.0, 1.0]);
        o.count_bf4 = 10000.0;
        o.tick_bf4(|_| {});
        assert_eq!(o.count_bf4, 0.0);
    }

    #[test]
    fn misc() {
        let o = ObjAc { mode_87c: 3, ..Default::default() };
        assert_eq!(o.mode_87c_arg(), 4);
        let mut r = [[0u32; 3]; 3];
        fill_records(&mut r, 2);
        assert_eq!([r[0][0], r[1][0], r[2][0]], [0x4200B, 0x4200B, 0]);
        assert_eq!(global_bit15(0x8000), 1);
    }
}
