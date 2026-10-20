//! Two dispatchers of the mesh cutter (exe, traced 2026-10-19): which
//! builder a piece's cluster entry goes to, and which worker a cut job
//! stage runs. The builders and workers themselves are ported where their
//! rows say (`crate::wmb`, `crate::cap`, `crate` mesh cut).

/// The piece builder chosen for a cluster entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceBuild {
    /// `0x0097E810` (the cut-cluster builder) for side 0.
    CutSide0,
    /// `0x0097E810` for side 1.
    CutSide1,
    /// `0x0097BAF0` (the whole-cluster builder): side 3, the uncut clusters
    /// kept whole (`crate::wmb::CapGroups::uncut_models`).
    Whole,
    /// Neither flag set: nothing built (−1).
    None,
}

impl PieceBuild {
    /// The exe's return code: 0, 1, 2, −1.
    pub fn code(self) -> i32 {
        match self {
            PieceBuild::CutSide0 => 0,
            PieceBuild::CutSide1 => 1,
            PieceBuild::Whole => 2,
            PieceBuild::None => -1,
        }
    }
}

/// Choose the builder: with the context's `+0x94` flag set and the entry's
/// side (`+0x38`) 0 or 1, the cut builder of that side; else with `+0x90`
/// set the whole builder; else none.
///
/// Original: 0x00980430
pub fn piece_build(flag_94: bool, flag_90: bool, side: i32) -> PieceBuild {
    if flag_94 {
        match side {
            0 => return PieceBuild::CutSide0,
            1 => return PieceBuild::CutSide1,
            _ => {}
        }
    }
    if flag_90 {
        PieceBuild::Whole
    } else {
        PieceBuild::None
    }
}

/// The worker of a cut job by its kind word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobWorker {
    /// Kind 0: `0x00A1A8E0`.
    K0,
    /// Kind 1: `0x00A1A980`.
    K1,
    /// Kind 2: `0x00A1AA20`, the per-box cap (`crate::cap::box_cap`).
    BoxCap,
    /// Kind 3: `0x00A1AAA0`.
    K3,
    /// Kind 4 with argument 0: `0x00973F30`.
    K4,
    /// Kind 4 with another argument, or an unknown kind: nothing.
    None,
}

/// Dispatch a cut job stage by `kind` (`u16`); `arg` is the job's last
/// argument (read as `i16` for kind 4).
///
/// Original: 0x00A1AB40
pub fn job_worker(kind: u16, arg: u32) -> JobWorker {
    match kind {
        0 => JobWorker::K0,
        1 => JobWorker::K1,
        2 => JobWorker::BoxCap,
        3 => JobWorker::K3,
        4 if arg as u16 == 0 => JobWorker::K4,
        _ => JobWorker::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piece_build_codes() {
        assert_eq!(piece_build(true, true, 0).code(), 0);
        assert_eq!(piece_build(true, false, 1).code(), 1);
        assert_eq!(piece_build(true, true, 3), PieceBuild::Whole);
        assert_eq!(piece_build(true, false, 3).code(), -1);
        assert_eq!(piece_build(false, true, 0), PieceBuild::Whole);
        assert_eq!(piece_build(false, false, 0), PieceBuild::None);
    }

    #[test]
    fn job_kinds() {
        assert_eq!(job_worker(2, 7), JobWorker::BoxCap);
        assert_eq!(job_worker(4, 0x1_0000), JobWorker::K4);
        assert_eq!(job_worker(4, 1), JobWorker::None);
        assert_eq!(job_worker(9, 0), JobWorker::None);
    }
}
