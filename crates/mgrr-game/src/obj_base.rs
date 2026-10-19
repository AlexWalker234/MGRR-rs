//! Object base (`cObj`) members (`Engine: Object base`). The exe's object is a
//! large struct; only the fields these members touch are modelled, named by
//! their exe offset. Calls into exe functions that are not ported yet are
//! passed in as closures.

use bevy::prelude::Mat4;

/// Creation record read by 0x009F8940 (32 words; floats where noted).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CreateRecord {
    /// Words 0..3: object id, then three set words.
    pub ids: [u32; 4],
    /// Words 4..0x13: placement matrix.
    pub matrix: [f32; 16],
    /// Words 0x14..0x16: position.
    pub pos: [f32; 3],
    /// Words 0x17..0x19.
    pub v90: [f32; 3],
    /// Words 0x1A..0x1C.
    pub v70: [f32; 3],
    /// Word 0x1E.
    pub w1e: u32,
    /// Word 0x1F.
    pub w1f: u32,
}

/// The `cObj` fields used by this module.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjBase {
    pub pos_50: [f32; 4],
    pub v70: [f32; 4],
    pub v90: [f32; 4],
    pub matrix_b0: [f32; 16],
    pub inv_f0: [f32; 16],
    pub w490: u32,
    pub w49c: u32,
    pub id_4a0: u32,
    pub w4a4: u32,
    pub w4a8: u32,
    pub w4ac: u32,
    pub w4bc: u32,
    pub flags_4c0: u32,
    /// +0x4CC: the shared time-group id, when one is attached.
    pub time_group_4cc: Option<u32>,
    /// +0x4D0: a pushed time-group override is active.
    pub pushed_4d0: bool,
    /// +0x4D8: the pushed time-group id.
    pub pushed_4d8: u32,
    pub draw_flags_364: u32,
    pub flags_bd8: u32,
}

impl ObjBase {
    /// Original: 0x009F8460 (set bit 31 of +0xBD8).
    pub fn set_bd8_bit31(&mut self) {
        self.flags_bd8 |= 0x8000_0000;
    }
    /// Original: 0x009F8470 (clear bit 31 of +0xBD8).
    pub fn clear_bd8_bit31(&mut self) {
        self.flags_bd8 &= 0x7FFF_FFFF;
    }
    /// Original: 0x009FABA0 (set bit 0 of +0x4C0).
    /// Original: 0x00A92520 (same body).
    pub fn set_4c0_bit0(&mut self) {
        self.flags_4c0 |= 1;
    }
    /// Original: 0x009FABB0 (clear bit 0 of +0x4C0).
    /// Original: 0x00A92550 (same body).
    pub fn clear_4c0_bit0(&mut self) {
        self.flags_4c0 &= !1;
    }

    /// Original: 0x009F8940 (setup from a creation record). Positions get
    /// w = 1 and +0xF0 receives the inverse of the placement matrix.
    pub fn setup(&mut self, r: &CreateRecord) {
        self.w4a4 = r.ids[1];
        self.w4a8 = r.ids[3];
        self.w4ac = r.ids[2];
        self.id_4a0 = r.ids[0];
        let w1 = |v: [f32; 3]| [v[0], v[1], v[2], 1.0];
        self.pos_50 = w1(r.pos);
        self.v90 = w1(r.v90);
        self.v70 = w1(r.v70);
        self.matrix_b0 = r.matrix;
        // The inverse is layout-agnostic, so the raw 16 floats go in and out.
        self.inv_f0 = Mat4::from_cols_array(&r.matrix).inverse().to_cols_array();
        self.w490 = r.w1f;
        self.w49c = r.w1e;
    }

    /// Original: 0x009F8A10 (+0x4BC = source +0x4B4, then report whether the
    /// source passes 0x00A12110, supplied as `check`).
    pub fn copy_4b4(&mut self, src_4b4: u32, check: impl FnOnce() -> bool) -> bool {
        self.w4bc = src_4b4;
        check()
    }

    /// Original: 0x009F8B40 (current time-group id: the pushed one, else the
    /// attached group's, else 0).
    pub fn time_group(&self) -> u32 {
        if self.pushed_4d0 {
            self.pushed_4d8
        } else {
            self.time_group_4cc.unwrap_or(0)
        }
    }

    /// Original: 0x009F8B60 (which time-group slot is live: `true` for the
    /// pushed record at +0x4D8, `false` for the pointer at +0x4CC).
    pub fn time_group_slot_is_pushed(&self) -> bool {
        self.pushed_4d0
    }

    /// Original: 0x009F8A50 (pre-draw). `own_model` is true when +0x360 is
    /// null; `model_ok` is the result of the exe's +0x358 / model-flag test on
    /// the effective object; `update` stands for 0x00A16680 on +0xB0.
    pub fn pre_draw(&mut self, own_model: bool, needs_update: bool, update: impl FnOnce()) {
        if needs_update && own_model {
            update();
        }
        self.draw_flags_364 |= 0x10000;
    }

    /// Original: 0x009F8A80 (draw): 0x00C2AF30 runs first when +0x364 has
    /// 0x1000000 without 0x40000, then 0x00A18770.
    pub fn draw(&self, pre: impl FnOnce(), draw: impl FnOnce()) {
        if self.draw_flags_364 & 0x0104_0000 == 0x0100_0000 {
            pre();
        }
        draw();
    }
}

/// The exe's pre-draw test in 0x009F8A50: an update is needed when +0x358 is
/// (a half-word) is set or the model's flag half-word (+0x334 -> +0xA2)
/// lacks 0x4 or 0x2. The +0x358 half-word is read from the +0x360 object when
/// one is attached, the flags always from this object's model.
pub fn pre_draw_needs_update(w358: u16, model_flags_a2: u16) -> bool {
    w358 != 0 || model_flags_a2 & 0x4 == 0 || model_flags_a2 & 0x2 == 0
}

/// Model override slot at words 0x133..0x136 used by 0x009F8AE0 / 0x009F8B10.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModelOverride {
    pub saved_135: u32,
    pub active_134: bool,
    pub current_136: u32,
}

impl ModelOverride {
    /// Original: 0x009F8AE0 (save the base model, switch to `m`, then the
    /// object's vfunc +0x3C runs, supplied as `apply`).
    pub fn push(&mut self, base: u32, m: u32, apply: impl FnOnce()) {
        self.saved_135 = base;
        self.current_136 = m;
        self.active_134 = true;
        apply();
    }
    /// Original: 0x009F8B10 (restore the saved model when an override is
    /// active, then vfunc +0x3C with the base).
    pub fn pop(&mut self, base: u32, apply: impl FnOnce(u32)) {
        if self.active_134 {
            self.current_136 = self.saved_135;
            self.active_134 = false;
            apply(base);
        }
    }
}

/// A 12-byte model part record (model +0xB8 / +0xBC lists).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PartEntry {
    pub id: u16,
    pub enabled: u8,
}

/// Original: 0x009F8CE0 (first enabled part of a group): `list` is the u16
/// index list (terminated by 0xFFFF); returns that part's id or 0xFFFFFFFF.
pub fn first_enabled_part(list: &[u16], parts: &[PartEntry]) -> u32 {
    list.iter()
        .take_while(|&&i| i != 0xFFFF)
        .filter_map(|&i| parts.get(i as usize))
        .find(|p| p.enabled != 0)
        .map_or(0xFFFF_FFFF, |p| p.id as u32)
}

/// Original: 0x009F8D30 (any part of the +0xBC list enabled).
pub fn any_part_enabled(parts: &[PartEntry]) -> bool {
    parts.iter().any(|p| p.enabled != 0)
}

/// Original: 0x009F8C40 (notify the callback object at +0x4DC through its
/// vfunc +4 when one is attached).
pub fn notify_callback<T>(cb: Option<&mut T>, call: impl FnOnce(&mut T)) {
    if let Some(c) = cb {
        call(c);
    }
}

/// Original: 0x009F8A30, 0x009F8A40, 0x009F8AB0, 0x009FAB40, 0x009FAB50,
/// 0x009FAB60 (empty virtuals of the base object).
pub fn empty_virtual() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_and_time_group() {
        let mut o = ObjBase::default();
        o.set_bd8_bit31();
        assert_eq!(o.flags_bd8, 0x8000_0000);
        o.clear_bd8_bit31();
        o.set_4c0_bit0();
        assert_eq!((o.flags_bd8, o.flags_4c0), (0, 1));
        o.clear_4c0_bit0();
        assert_eq!(o.flags_4c0, 0);
        assert_eq!(o.time_group(), 0);
        o.time_group_4cc = Some(3);
        assert_eq!(o.time_group(), 3);
        o.pushed_4d0 = true;
        o.pushed_4d8 = 9;
        assert_eq!(o.time_group(), 9);
        assert!(o.time_group_slot_is_pushed());
    }

    #[test]
    fn setup_inverts_matrix() {
        let mut m = Mat4::IDENTITY.to_cols_array();
        m[12] = 5.0;
        let r = CreateRecord { ids: [0x20010, 1, 2, 3], matrix: m, pos: [1.0, 2.0, 3.0], ..Default::default() };
        let mut o = ObjBase::default();
        o.setup(&r);
        assert_eq!(o.pos_50, [1.0, 2.0, 3.0, 1.0]);
        assert_eq!((o.w4a4, o.w4a8, o.w4ac), (1, 3, 2));
        assert_eq!(o.inv_f0[12], -5.0);
    }

    #[test]
    fn draw_and_parts() {
        let mut o = ObjBase::default();
        let mut hit = false;
        o.pre_draw(true, pre_draw_needs_update(0, 0x6), || hit = true);
        assert!(!hit && o.draw_flags_364 & 0x10000 != 0);
        o.draw_flags_364 = 0x0100_0000;
        let n = std::cell::Cell::new(0);
        o.draw(|| n.set(n.get() + 1), || n.set(n.get() + 10));
        assert_eq!(n.get(), 11);
        let parts = [PartEntry { id: 7, enabled: 0 }, PartEntry { id: 8, enabled: 1 }];
        assert_eq!(first_enabled_part(&[0, 1, 0xFFFF], &parts), 8);
        assert_eq!(first_enabled_part(&[0, 0xFFFF, 1], &parts), 0xFFFF_FFFF);
        assert!(any_part_enabled(&parts));
        let mut mo = ModelOverride::default();
        mo.push(1, 2, || {});
        assert_eq!(mo.current_136, 2);
        mo.pop(1, |_| {});
        assert_eq!((mo.current_136, mo.active_134), (1, false));
    }
}
