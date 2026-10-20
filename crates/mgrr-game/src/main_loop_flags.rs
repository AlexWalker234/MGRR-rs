//! The game logic decisions of the exe's main loop, startup and pause steps
//! (0x00A4D610..0x00A53360, "Main loop, startup / cleanup").
//!
//! The loop itself (`0x00A52510`), the startup (`0x00A52F10`) and the
//! cleanup (`0x00A52AD0`) mostly drive engine services the port replaces
//! (D3D9 → wgpu, Wwise → the port's audio, the job threads → the port's
//! scheduler; see `game.rs`). What decides behaviour from the game's global
//! flags is ported here.
#![allow(dead_code)]

/// The global flag words the loop reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoopFlags {
    /// `DAT_01BEA060`.
    pub f060: u32,
    /// `DAT_01BEA064`.
    pub f064: u32,
    /// `DAT_01BEA084`.
    pub f084: u32,
    /// `DAT_01BEA09C`.
    pub f09c: u32,
}

impl LoopFlags {
    /// The pause state the loop tests: `DAT_01BEA064 & 0x4000` with
    /// `DAT_01BEA060 & 0x40000000`.
    pub fn paused(&self) -> bool {
        self.f064 & 0x4000 != 0 && self.f060 & 0x4000_0000 != 0
    }
}

/// Per-frame arguments of `0x00A52510`: the frame-time measure flag
/// (`0x00E03970(measure, 1.0)`: measure unless paused), the
/// post chain hold (`0x00F98AD0`: `DAT_01BEA084 & 0x200000` or paused), the
/// exposure feed (`0x00EAE710` unless `DAT_01BEA060 & 0x8000`), the debug
/// draw pair (`0x00DFCB40` / `0x00DFCAD0` unless `DAT_01BEA09C &
/// 0x2000000`) and the clear set (5 entries `DAT_01BE92E8`, or 2 entries
/// `DAT_01BE9228` with `DAT_01BEA060 & 0x8000`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoopFrameArgs {
    pub measure_frame_time: bool,
    pub hold_post_chain: bool,
    pub feed_exposure: bool,
    pub debug_draw: bool,
    pub clear_entries: u32,
}

/// Original: 0x00A52510 (main loop: the flag-driven arguments of one
/// iteration; the engine calls themselves are the port's).
pub fn loop_frame_args(f: &LoopFlags) -> LoopFrameArgs {
    let paused = f.paused();
    LoopFrameArgs {
        measure_frame_time: !paused,
        hold_post_chain: f.f084 & 0x20_0000 != 0 || paused,
        feed_exposure: f.f060 & 0x8000 == 0,
        debug_draw: f.f09c & 0x200_0000 == 0,
        clear_entries: if f.f060 & 0x8000 == 0 { 5 } else { 2 },
    }
}

/// The steps `0x00A4F560` (the game update step of the loop) runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateStep {
    /// Both job lists (`0x00A4D130` / `0x00A4D150`) and `0x00DD79A0(2)`.
    Jobs,
    /// `0x00A1E8A0` + `0x00D20CF0` (paused, not yet in the 0x8000 state).
    PauseEnter,
    /// `0x00A4A4E0` + `0x00DECB90` (paused).
    PausedTick,
    /// `0x00A21750` (bit 0x4000 of `DAT_01BEA060` newly set).
    Latch,
}

/// Original: 0x00A4F560 (game update step): while paused `DAT_01BEA064`
/// carries 0x2000 during the job lists; paused frames then run the pause
/// steps; afterwards `DAT_01BEA060` bit 0x8000 follows bit 0x4000 (set
/// once with `0x00A21750`, cleared when 0x4000 drops).
pub fn update_step(f: &mut LoopFlags) -> Vec<UpdateStep> {
    let mut out = Vec::new();
    let paused = f.paused();
    if paused {
        f.f064 |= 0x2000;
    }
    out.push(UpdateStep::Jobs);
    f.f064 &= !0x2000;
    if paused {
        if f.f060 & 0x8000 == 0 {
            out.push(UpdateStep::PauseEnter);
        }
        out.push(UpdateStep::PausedTick);
    }
    let bit = f.f060 & 0x4000 != 0;
    if bit && f.f060 & 0x8000 == 0 {
        f.f060 |= 0x8000;
        out.push(UpdateStep::Latch);
    } else if !bit && f.f060 & 0x8000 != 0 {
        f.f060 &= !0x8000;
    }
    out
}

/// Original: 0x00A4D610 (run `0x00A4C980` when the word's 0xF00 bits are
/// set).
pub fn needs_a4c980(word: u32) -> bool {
    word & 0xF00 != 0
}

/// Original: 0x00A4D630 (effect system active: false while `0x00C1D6D0`
/// reports, else bit 1 of `+8`).
pub fn effects_active(c1d6d0: bool, flags_8: u8) -> bool {
    !c1d6d0 && (flags_8 >> 1) & 1 != 0
}

/// The calls `0x00A50660` makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderPrep {
    /// `0x00A4B080`.
    A4B080,
    /// `0x00A0DA20` then `0x00A15E90(5, 0)`.
    Default,
    /// `0x00A4ED40` (`+0x8C`).
    A4ED40,
    /// `0x00CF72D0` (`+0x90`).
    CF72D0,
}

/// Original: 0x00A50660 (`0x00A4B080` when `0x00C1D6D0` is off and
/// `DAT_01BE8E48` bit 1, else the default pair; then `+0x8C` / `+0x90`).
pub fn render_prep(c1d6d0: bool, be8e48: u32, has_8c: bool, has_90: bool) -> Vec<RenderPrep> {
    let mut v = vec![if !c1d6d0 && (be8e48 >> 1) & 1 != 0 { RenderPrep::A4B080 } else { RenderPrep::Default }];
    if has_8c {
        v.push(RenderPrep::A4ED40);
    }
    if has_90 {
        v.push(RenderPrep::CF72D0);
    }
    v
}

/// Original: 0x00A52F10 (startup): the data root is `<drive><dir>GameData\`
/// of the exe path (`GetModuleFileNameA` + `_splitpath_s`).
pub fn game_data_root(exe_path: &str) -> String {
    let cut = exe_path.rfind(['\\', '/']).map(|i| i + 1).unwrap_or(0);
    format!("{}GameData\\", &exe_path[..cut])
}

/// Original: 0x00A52F10 (startup): the setting `DAT_01B6EFCC` to the
/// `0x00A30E20` mode: 0 → 0, 1 → 2, 3 → 8, else 4.
pub fn startup_render_mode(setting: u32) -> u32 {
    match setting {
        0 => 0,
        1 => 2,
        3 => 8,
        _ => 4,
    }
}

/// Original: 0x00A52F10: the job thread processors (`MainJob0`: 0, 2, 3,
/// 5, 1; `MainUpdate`: 0, 1) and the three heap sizes of `0x00EAF5E0`.
pub const MAIN_JOB_CPUS: [u32; 5] = [0, 2, 3, 5, 1];
pub const MAIN_UPDATE_CPUS: [u32; 2] = [0, 1];
pub const STARTUP_HEAPS: [u32; 3] = [0x28_0000, 0x34_A000, 0x20_B000];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_flags() {
        let mut f = LoopFlags { f060: 0x4000_4000, f064: 0x4000, ..Default::default() };
        assert!(!loop_frame_args(&f).measure_frame_time);
        let s = update_step(&mut f);
        assert_eq!(s, vec![UpdateStep::Jobs, UpdateStep::PauseEnter, UpdateStep::PausedTick, UpdateStep::Latch]);
        assert_eq!(f.f064 & 0x2000, 0);
        assert!(f.f060 & 0x8000 != 0);
        assert_eq!(loop_frame_args(&f).clear_entries, 2);
        f.f060 &= !0x4000;
        update_step(&mut f);
        assert_eq!(f.f060 & 0x8000, 0);
    }

    #[test]
    fn startup_helpers() {
        assert_eq!(game_data_root("C:\\Games\\MGR\\mgr.exe"), "C:\\Games\\MGR\\GameData\\");
        assert_eq!(startup_render_mode(3), 8);
        assert_eq!(startup_render_mode(2), 4);
        assert!(effects_active(false, 2));
        assert!(!effects_active(true, 2));
        assert_eq!(render_prep(false, 2, true, false), vec![RenderPrep::A4B080, RenderPrep::A4ED40]);
    }
}
