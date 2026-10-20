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

impl JobWorker {
    /// The function a worker runs for a job `stage` (the worker's own
    /// `u16` switch; `None`: an unknown stage does nothing). Kind 0 works on
    /// a cut part (stage 0 `0x00971360`, the part's vertex sides), kind 1 on
    /// a cluster, kind 3 on a cap mesh's cap work; kind 4 (stage 0 only,
    /// [`job_worker`]) is `0x00973F30`, the new pieces' boxes
    /// ([`crate::render_cut::fit_box`]); kind 2 is `0x00A1AA20`
    /// ([`crate::cap::box_cap`]), which gets the stage itself.
    /// The stage functions themselves are ported where their rows say.
    ///
    /// Original: 0x00A1A8E0 (kind 0), 0x00A1A980 (kind 1), 0x00A1AAA0 (kind 3)
    pub fn stage_fn(self, stage: u16) -> Option<u32> {
        let table: &[u32] = match self {
            JobWorker::K0 => &[0x00971360, 0x00971440, 0x009741E0, 0x00974320, 0x00972D00, 0x009744E0, 0x00974580, 0x00972DA0],
            JobWorker::K1 => &[0x0097BA90, 0x0097E040, 0x00980C50, 0x00980140, 0x0097E0C0, 0x009803F0, 0x0097E1D0, 0x0097E210],
            JobWorker::K3 => &[0x00981200, 0x009812B0, 0x0097D450, 0x00981300, 0x00980980, 0x009800F0, 0x0097D4C0],
            JobWorker::BoxCap => &[0x00A1AA20],
            JobWorker::K4 => &[0x00973F30],
            JobWorker::None => &[],
        };
        match self {
            JobWorker::BoxCap | JobWorker::K4 => table.first().copied(),
            _ => table.get(stage as usize).copied(),
        }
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

    #[test]
    fn worker_stages() {
        assert_eq!(JobWorker::K0.stage_fn(0), Some(0x00971360));
        assert_eq!(JobWorker::K1.stage_fn(7), Some(0x0097E210));
        assert_eq!(JobWorker::K3.stage_fn(6), Some(0x0097D4C0));
        assert_eq!(JobWorker::K3.stage_fn(7), None);
        assert_eq!(JobWorker::K4.stage_fn(5), Some(0x00973F30));
        assert_eq!(JobWorker::None.stage_fn(0), None);
    }
}
