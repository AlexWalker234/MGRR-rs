//! Sam (`Em0020`): pure decisions of the set-up helpers in 0x0041D210..0x0041EC40.
#![allow(dead_code)]

/// Writes made by 0x0041D210 (spawn set-up) apart from the copied pose.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct SpawnSetup {
    /// `+0x1068` copy of `param_2 + 0x44`; value 1 also posts state 0x200002.
    pub v1068: i32,
    /// Position w component is fixed at 1.0.
    pub pos_w: f32,
    pub post_200002: bool,
    pub v1200: Option<i32>,
    pub v1208: Option<i32>,
    pub v121c: Option<i32>,
    pub v1414: Option<f32>,
    pub v1480: Option<f32>,
    pub v14cc: Option<i32>,
}

/// Original: 0x0041D210. `p44`/`p70` are `param_2 + 0x44/0x70`;
/// `named_phase` is the R-00 sub-phase test plus the stage-name compare
/// against the string at 0x0163D100.
pub fn spawn_setup(p44: i32, p70: i32, named_phase: bool) -> SpawnSetup {
    let mut s = SpawnSetup { v1068: p44, pos_w: 1.0, post_200002: p44 == 1, ..Default::default() };
    if named_phase {
        s.v1200 = Some(1);
        s.v1414 = Some(200.0);
        s.v1208 = Some(1);
        s.v1480 = Some(5.0);
        s.v14cc = Some(0);
    }
    if p70 == 2 {
        s.v1200 = Some(1);
        s.v1208 = Some(1);
        s.v121c = Some(1);
    }
    s
}

/// Original: 0x0041D6B0. `flags_4c0` is the byte at `+0x4C0` of the object
/// from `FUN_00a7c8a0` when `param_2 != 0` and that lookup succeeded.
pub fn d6b0(kind: i32, flags_4c0: Option<u8>) -> bool {
    matches!(kind, 9 | 10 | 11) && flags_4c0.map_or(false, |f| f & 0x10 != 0)
}

/// Result of 0x0041D750.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpeedScale {
    Zero,
    One,
    /// `FUN_00dde300(1.3, 1.5)`.
    Random(f32, f32),
}

/// Original: 0x0041D750. `matched` is the `FUN_00dd6d80` answer for the
/// owner's `+4` query (false when there is no `+0xA84` object).
pub fn d750(matched: bool, state: i32) -> SpeedScale {
    if !matched {
        SpeedScale::Zero
    } else if state != 0x51 && state != 0x5d && state != 0x69 {
        SpeedScale::One
    } else {
        SpeedScale::Random(1.3, 1.5)
    }
}

/// Original: 0x0041D7C0. True when `+0xA90 <= 16.0` (posts state 0x20000).
pub fn d7c0(v_a90: f32) -> bool {
    v_a90 <= 16.0
}

/// Original: 0x0041D8B0. Returns `(clear_1098, v10b4)`. The `0x30000` branch
/// of the original is unreachable (the id was already limited to three other
/// values) and is not ported.
pub fn d8b0(id: u32) -> (bool, i32) {
    if id != 0x100000 && id != 0x10000 && id != 0x20000 {
        (true, 1)
    } else {
        (false, 0)
    }
}

/// Original: 0x0041D920. `bea090` is `DAT_01BEA090`; `in_subphase` is the
/// R-00 sub-phase test; `d171e0` the `FUN_004171E0` answer.
pub fn d920(id: u32, bea090: u8, in_subphase: bool, d171e0: bool) -> bool {
    if bea090 & 0x10 != 0 {
        return false;
    }
    if matches!(id, 0x30020 | 0x30021 | 0x10006 | 0x3002a | 0x30025) {
        return true;
    }
    !in_subphase && d171e0
}

/// Writes of the pre-state bookkeeping in 0x0041DC50.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct PreState {
    /// `+0x50/+0x54/+0x58` overwrite and the clamped z.
    pub set_xy: Option<(f32, f32)>,
    pub new_z: Option<f32>,
    pub clear_1218: bool,
    /// `+0x1214 = 0` always.
    pub clear_1214: bool,
    /// `d8b0(id & 0xFFFF0000)` result.
    pub d8b0: (bool, i32),
    /// `Some(n)`: `+0x108C = n` (`None` leaves it).
    pub v108c: Option<i32>,
    /// `+0x1380 = 1.0`, `+0x10BC = 0`.
    pub v1380: f32,
    pub v10bc: i32,
}

/// Original: 0x0041DC50 (request pre-state). `z` is `+0x58`, `cur_state` is
/// `FUN_00a8cab0`, `v108c` is `+0x108C`.
pub fn pre_state(id: u32, z: f32, cur_state: u32, v108c: i32, bea090: u8, in_subphase: bool, d171e0: bool) -> PreState {
    let mut p = PreState { clear_1214: true, v1380: 1.0, v10bc: 0, ..Default::default() };
    if id != 0x70000 {
        if id == 0x200000 {
            p.set_xy = Some((-0.185, 1.737472));
            p.new_z = Some(if z > -67.0 { if z >= -50.0 { -50.0 } else { z } } else { -67.0 });
        } else if !d920(id, bea090, in_subphase, d171e0) {
            p.clear_1218 = true;
        }
    }
    p.d8b0 = d8b0(id & 0xffff_0000);
    p.v108c = Some(if id == cur_state { v108c + 1 } else { 0 });
    p
}

/// Stats written by 0x0041EC40 outside the sub-phase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpawnStats {
    pub v874: i32,
    pub v870: i32,
    pub v12b4: i32,
    pub v12b8: i32,
    pub v12bc: i32,
    pub v12c0: i32,
}

/// Original: 0x0041EC40. `base` is `FUN_0041B760(0x40)` (used for both
/// `+0x874` and `+0x870`); `q44/q47/q45/q46` are the table reads 0x44, 0x47,
/// 0x45, 0x46. In the R-00 sub-phase the original posts 0x10006 and sets
/// both to 3000 and `+0x12B4/+0x12B8` to 0 (`sub_phase_stats`).
pub fn spawn_stats(base: i32, q44: i32, q47: i32, q45: i32, q46: i32) -> SpawnStats {
    let pct = base / 100;
    SpawnStats { v874: base, v870: base, v12b4: q44 * pct, v12b8: q47 * pct, v12bc: q45 * pct, v12c0: q46 * pct }
}

/// Sub-phase branch of 0x0041EC40: `(+0x874 = +0x870, +0x12B4 = +0x12B8)`.
pub fn sub_phase_stats() -> (i32, i32) {
    (3000, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_and_flags() {
        let s = spawn_setup(1, 2, true);
        assert!(s.post_200002 && s.v121c == Some(1) && s.v1414 == Some(200.0));
        assert_eq!(spawn_setup(0, 0, false), SpawnSetup { pos_w: 1.0, ..Default::default() });
        assert!(d6b0(9, Some(0x10)) && !d6b0(9, Some(0)) && !d6b0(2, Some(0x10)));
        assert_eq!(d750(true, 0x51), SpeedScale::Random(1.3, 1.5));
        assert_eq!(d750(true, 0), SpeedScale::One);
        assert_eq!(d750(false, 0x51), SpeedScale::Zero);
        assert!(d7c0(16.0) && !d7c0(16.5));
        assert_eq!(d8b0(0x20000), (false, 0));
        assert_eq!(d8b0(0x70000), (true, 1));
        assert!(d920(0x30020, 0, true, false));
        assert!(!d920(0x30020, 0x10, true, false));
        assert!(d920(1, 0, false, true) && !d920(1, 0, true, true));
    }

    #[test]
    fn pre_state_clamp() {
        let p = pre_state(0x200000, -10.0, 0, 3, 0, false, false);
        assert_eq!(p.new_z, Some(-50.0));
        assert_eq!(pre_state(0x200000, -80.0, 0, 3, 0, false, false).new_z, Some(-67.0));
        assert_eq!(pre_state(0x200000, -60.0, 0, 3, 0, false, false).new_z, Some(-60.0));
        let p = pre_state(0x30001, 0.0, 0x30001, 3, 0, false, false);
        assert_eq!(p.v108c, Some(4));
        assert!(p.clear_1218);
        assert_eq!(pre_state(0x70000, 0.0, 1, 3, 0, false, false).v108c, Some(0));
    }

    #[test]
    fn stats() {
        let s = spawn_stats(250, 2, 3, 4, 5);
        assert_eq!((s.v12b4, s.v12b8, s.v12bc, s.v12c0), (4, 6, 8, 10));
    }
}
