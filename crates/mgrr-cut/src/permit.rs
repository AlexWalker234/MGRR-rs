//! The cut control's request gate (exe, traced 2026-10-19): the first three
//! words of `ModelCutCtrl` (an object's `+0x370`) and the permission test
//! every cut request passes before the box test.
//!
//! * `+0x00` the **cut-off word**: non-zero refuses every unforced request.
//!   The cut control's creation `0x009FD240` clears it, the `DRInfo` command
//!   `CUTOFF` (`0x0092AEB0`) sets it to 1, and `0x00AC8E10(v)` writes `v`.
//! * `+0x04` / `+0x08` the **allow words**, 1 at creation (`0x009FD240`) and
//!   written by `0x00AC8EB0(a, b)`: a request whose selector (attack record
//!   `+0xEC`, cut request `+0xD8`) is 0 needs `+0x04`, otherwise `+0x08`.
//!
//! The object's `+0x364` bit 0x400000 is written together with word 0
//! (set while it is 0, cleared while it is not); its only direct reader is
//! the mesh pass selection `0x00A18040` (the cuttable draw pass 0x40 / 0x1B),
//! not the cut path. `0x00AC8E10` was noted earlier as "shadow on / off".

/// The request selector of the allow words (attack record `+0xEC`, cut
/// request `+0xD8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selector {
    /// Selector 0: the `+0x04` allow word.
    A,
    /// Selector non-zero: the `+0x08` allow word.
    B,
}

/// What the object and the cut work say about a request (the parts of
/// `0x00A1B020` outside the three gate words).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermitContext {
    /// Object `+0x4F0` non-zero, `0x00C1D6C0()` zero, `0x00A7C7E0()`
    /// non-zero and object `+0x4C0` bit 0.
    pub owner_ready: bool,
    /// Cut control `+0x14` (the model data) non-zero.
    pub has_data: bool,
    /// Cut control `+0x10`: the running cut job (−1 = none).
    pub job: i32,
    /// Model data `+0xD4` (−1 = none; its writer is not traced).
    pub data_cutter: i32,
}

impl PermitContext {
    /// Ready, with data, no cut job and no recorded cutter.
    pub const IDLE: PermitContext = PermitContext { owner_ready: true, has_data: true, job: -1, data_cutter: -1 };
}

/// The cut control's gate words `+0x00` .. `+0x08`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CutPermit {
    /// `+0x00`: the cut-off word.
    pub cut_off: u32,
    /// `+0x04` / `+0x08`: the allow words.
    pub allow: [u32; 2],
}

impl CutPermit {
    /// The words `0x009FD240` leaves after creating the cut control: cut
    /// off 0, both allow words 1.
    pub const CREATED: CutPermit = CutPermit { cut_off: 0, allow: [1, 1] };

    /// The object's `+0x364` bit 0x400000 once `0x009FD240` created its cut
    /// control: set, except when the object's `+0x4A0` has bit 3 (8). That
    /// word is the creation descriptor's (`0x00A80E70` → `0x00A005F0`
    /// copies it); `0x009FD240` is its only bit-3 reader in the exe.
    ///
    /// Original: 0x009FD240
    pub fn created_draw_flag(w4a0: u32) -> bool {
        w4a0 & 8 == 0
    }

    /// Does `0x009FD240` create a cut control: none yet, model data
    /// (`+0x330`) present, the object's `+0x4C0` bit 1 clear, the model
    /// data's cut flag (`+0xD8`, cut data present) set, and, for a piece
    /// (cut depth `+0xCC` > 0), a radius (`0x00A13390`) of at least
    /// [`crate::wmb::MIN_CUT_RADIUS`]. A `false` here is still success
    /// (returns 1); only a failed creation (`0x00A1BEF0`) returns 0.
    ///
    /// Original: 0x009FD240
    pub fn creates_control(has_ctrl: bool, has_data: bool, flags_4c0: u32, data_cut_flag: bool, cut_depth: i32, radius: impl FnOnce() -> f32) -> bool {
        if has_ctrl || !has_data || flags_4c0 & 2 != 0 || !data_cut_flag {
            return false;
        }
        !(cut_depth > 0 && radius() < crate::wmb::MIN_CUT_RADIUS)
    }

    /// Write the cut-off word; returns the object's `+0x364` bit 0x400000
    /// afterwards (set while the word is 0). The exe writes the owner's
    /// cut control when the object has an owner (`0x00AC89D0`).
    ///
    /// Original: 0x00AC8E10
    pub fn set_cut_off(&mut self, v: u32) -> bool {
        self.cut_off = v;
        v == 0
    }

    /// `DRInfo` `CUTOFF`: word 0 = 1 (`+0x364` 0x400000 off).
    ///
    /// Original: 0x0092AEB0 (`CUTOFF`)
    pub fn cut_off_command(&mut self) {
        self.cut_off = 1;
    }

    /// Write the two allow words.
    ///
    /// Original: 0x00AC8EB0
    pub fn set_allow(&mut self, a: u32, b: u32) {
        self.allow = [a, b];
    }

    /// May a request cut the model: the owner ready, the model data
    /// present and no cut job running; then a forced request (cut request
    /// `+0xDC`) passes, any other one is refused when `cutter` (attack
    /// record `+0xF0`, cut request `+0xE0`) is the model data's recorded
    /// cutter, when the cut-off word is set, or when its allow word is 0.
    ///
    /// Original: 0x00A1B020
    pub fn permits(&self, ctx: &PermitContext, selector: Selector, cutter: i32, forced: bool) -> bool {
        if !ctx.owner_ready || !ctx.has_data || ctx.job != -1 {
            return false;
        }
        if forced {
            return true;
        }
        if ctx.data_cutter != -1 && ctx.data_cutter == cutter {
            return false;
        }
        if self.cut_off != 0 {
            return false;
        }
        match selector {
            Selector::A => self.allow[0] != 0,
            Selector::B => self.allow[1] != 0,
        }
    }
}

/// The cut test of an attack hit: the object needs a cut control, the
/// permission (never forced) and a cutter that reaches one of its boxes
/// (`reaches`, [`crate::ctrl::ModelCutCtrl::reaches`]). `0x00AC8CD0` runs
/// it on the owner's cut control when the object has an owner
/// (`0x00AC89D0`).
///
/// Original: 0x00A9F890, 0x00AC8CD0
pub fn cut_test(permit: Option<&CutPermit>, ctx: &PermitContext, selector: Selector, cutter: i32, reaches: impl FnOnce() -> bool) -> bool {
    match permit {
        Some(p) => p.permits(ctx, selector, cutter, false) && reaches(),
        None => false,
    }
}

/// The permission half of [`cut_test`] alone (no box test).
///
/// Original: 0x00A98220
pub fn permit_test(permit: Option<&CutPermit>, ctx: &PermitContext, selector: Selector, cutter: i32) -> bool {
    permit.is_some_and(|p| p.permits(ctx, selector, cutter, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn created_words_permit_both_selectors() {
        let p = CutPermit::CREATED;
        assert!(p.permits(&PermitContext::IDLE, Selector::A, 5, false));
        assert!(p.permits(&PermitContext::IDLE, Selector::B, 5, false));
    }

    #[test]
    fn cut_off_refuses_unforced_requests_only() {
        let mut p = CutPermit::CREATED;
        p.cut_off_command();
        assert!(!p.permits(&PermitContext::IDLE, Selector::A, 5, false));
        assert!(!p.permits(&PermitContext::IDLE, Selector::B, 5, false));
        assert!(p.permits(&PermitContext::IDLE, Selector::A, 5, true));
    }

    #[test]
    fn set_cut_off_returns_the_draw_flag() {
        let mut p = CutPermit::CREATED;
        assert!(!p.set_cut_off(1));
        assert!(!p.permits(&PermitContext::IDLE, Selector::A, 0, false));
        assert!(p.set_cut_off(0));
        assert!(p.permits(&PermitContext::IDLE, Selector::A, 0, false));
    }

    #[test]
    fn creation_gate_and_draw_flag() {
        assert!(CutPermit::created_draw_flag(0));
        assert!(!CutPermit::created_draw_flag(8));
        assert!(CutPermit::creates_control(false, true, 0, true, 0, || 0.0));
        assert!(!CutPermit::creates_control(true, true, 0, true, 0, || 1.0));
        assert!(!CutPermit::creates_control(false, true, 2, true, 0, || 1.0));
        assert!(!CutPermit::creates_control(false, true, 0, false, 0, || 1.0));
        assert!(!CutPermit::creates_control(false, true, 0, true, 1, || 0.05));
        assert!(CutPermit::creates_control(false, true, 0, true, 1, || 0.1));
    }

    #[test]
    fn allow_words_by_selector() {
        let mut p = CutPermit::CREATED;
        p.set_allow(0, 1);
        assert!(!p.permits(&PermitContext::IDLE, Selector::A, 0, false));
        assert!(p.permits(&PermitContext::IDLE, Selector::B, 0, false));
    }

    #[test]
    fn same_cutter_busy_job_and_owner_refuse() {
        let p = CutPermit::CREATED;
        let ctx = PermitContext { data_cutter: 7, ..PermitContext::IDLE };
        assert!(!p.permits(&ctx, Selector::A, 7, false));
        assert!(p.permits(&ctx, Selector::A, 8, false));
        assert!(p.permits(&ctx, Selector::A, 7, true));
        let busy = PermitContext { job: 3, ..PermitContext::IDLE };
        assert!(!p.permits(&busy, Selector::A, 0, true));
        let not_ready = PermitContext { owner_ready: false, ..PermitContext::IDLE };
        assert!(!p.permits(&not_ready, Selector::A, 0, true));
    }

    #[test]
    fn cut_test_needs_a_control_and_a_reach() {
        let p = CutPermit::CREATED;
        assert!(!cut_test(None, &PermitContext::IDLE, Selector::A, 0, || true));
        assert!(!cut_test(Some(&p), &PermitContext::IDLE, Selector::A, 0, || false));
        assert!(cut_test(Some(&p), &PermitContext::IDLE, Selector::A, 0, || true));
        assert!(permit_test(Some(&p), &PermitContext::IDLE, Selector::A, 0));
    }
}
