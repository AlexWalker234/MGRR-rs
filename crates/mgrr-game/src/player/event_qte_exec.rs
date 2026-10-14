//! Pure decision logic shared by the Zangeki event-QTE execute states
//! (0x00BF8E60..0x00BFE5E0). Engine calls (camera, HUD, time scale, child
//! state placement) are not expressed here.

/// Inputs for the "target still present" test at the top of each execute.
#[derive(Clone, Copy, Debug, Default)]
pub struct TargetCheck {
    /// FUN_00a81330() != 0
    pub target_valid: bool,
    /// state+0x30 != 0
    pub has_target: bool,
    /// target+0x87C
    pub target_gone_flag: i32,
}

/// Original: 0x00BF8E60 (event-QTE execute, shared alive test)
/// True while the target exists and is not flagged gone (+0x87C == 0).
pub fn target_alive(c: TargetCheck) -> bool {
    c.target_valid && c.has_target && c.target_gone_flag == 0
}

/// Counters read from the player ctx by the continue test.
#[derive(Clone, Copy, Debug, Default)]
pub struct ContinueParams {
    /// ctx+0x2F4, +0x2F8, +0x2FC, +0x300
    pub c2f4: i32,
    pub c2f8: i32,
    pub c2fc: i32,
    pub c300: i32,
    /// ctx+0x304
    pub c304: i32,
    /// ctx+0x5D8
    pub f5d8: f32,
    /// FUN_00a81330 && state+0x30 != 0
    pub has_target: bool,
    /// target+0x87C
    pub target_gone_flag: i32,
}

/// Original: 0x00BF90C0 (event-QTE execute, end test)
/// True when the sequence must end (all counters idle and the target is gone).
pub fn should_end(p: ContinueParams) -> bool {
    p.c2f4 == 0
        && p.c2f8 == 0
        && p.c2fc == 0
        && p.c300 == 0
        && p.c304 < 1
        && p.f5d8 <= 0.0
        && (!p.has_target || p.target_gone_flag != 0)
}

/// Whether the per-frame "no 0x2F4 work" branch calls FUN_00bbb050.
/// Original: 0x00BF8E60 / 0x00BF90C0 tail
pub fn calls_default_tail(c2f4: i32) -> bool {
    c2f4 == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alive() {
        let c = TargetCheck { target_valid: true, has_target: true, target_gone_flag: 0 };
        assert!(target_alive(c));
        assert!(!target_alive(TargetCheck { target_gone_flag: 1, ..c }));
        assert!(!target_alive(TargetCheck { has_target: false, ..c }));
    }

    #[test]
    fn end_test() {
        let p = ContinueParams::default();
        assert!(should_end(p));
        assert!(!should_end(ContinueParams { c304: 1, ..p }));
        assert!(!should_end(ContinueParams { has_target: true, ..p }));
        assert!(should_end(ContinueParams { has_target: true, target_gone_flag: 1, ..p }));
        assert!(calls_default_tail(0) && !calls_default_tail(2));
    }
}
