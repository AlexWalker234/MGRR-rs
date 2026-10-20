//! Raiden's parkour foot effects: the four helpers every parkour execute ends with
//! (`0x00BD3730`, `0x00BD37F0`, `0x00BD3910`, `0x00BD39D0`), called in that order
//! as `(0xD, 0xC)`, `(0xD)`, `(0xB, 10)`, `(10)`.
//!
//! Each reads two of the actor's four contact flags (`+0x594`, `+0x598`, `+0x59C`,
//! `+0x5A0`; set to 1 on a touch-down) and starts an EST of Raiden's pack
//! (`0x004039A0`): the "attached" pair (`0x00BD3730` / `0x00BD3910`, through
//! `0x00A963E0`, only while `+0xCF8 & +0xE48`, the ninja-run button) at the actor,
//! the "placed" pair (`0x00BD37F0` / `0x00BD39D0`, through `0x00A8C930`) at the
//! contact point of that flag (`+0x5B0`, `+0x5C0`, `+0x5D0`, `+0x5E0`).
//!
//! Only `Pl0010::GroundTest` (`0x00B95720`, through `0x00A92B10`) sets flags, and
//! only the first pair (`+0x594` / `+0x598`, points `+0x5B0` / `+0x5C0`). The second
//! pair is zeroed by the constructor (`0x00890CF0`) and the context reset
//! (`0x00BD3340`) and copied by `0x00A3E950`; no writer sets it to 1 in the exe
//! (instruction search 2026-10-19), so the `0xC` / `0xD` effects never start in
//! retail. The port keeps them for fidelity; the controller passes them as false.

/// The contact flags `+0x594`, `+0x598`, `+0x59C`, `+0x5A0`.
pub type Contacts = [bool; 4];

/// Where a foot effect starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FootAt {
    /// At the actor (`0x00A963E0`).
    Actor,
    /// At contact point `i` (`+0x5B0 + 0x10·i`, `0x00A8C930`).
    Point(u8),
}

/// One effect start: EST id of Raiden's pack and its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FootFx {
    pub est: u32,
    pub at: FootAt,
}

/// The attached pair over flags `lo` / `lo + 1`: the first flag starts `est_first`,
/// the second `est_second`, only with the button held.
fn attached(c: &Contacts, held: bool, lo: usize, est_second: u32, est_first: u32, out: &mut Vec<FootFx>) {
    if !held {
        return;
    }
    if c[lo] {
        out.push(FootFx { est: est_first, at: FootAt::Actor });
    }
    if c[lo + 1] {
        out.push(FootFx { est: est_second, at: FootAt::Actor });
    }
}

/// The placed pair over flags `lo` / `lo + 1`: `est` at each touching point.
fn placed(c: &Contacts, lo: usize, est: u32, out: &mut Vec<FootFx>) {
    for i in [lo, lo + 1] {
        if c[i] {
            out.push(FootFx { est, at: FootAt::Point(i as u8) });
        }
    }
}

/// Original: 0x00BD3730 (parkour foot effects, second pair attached)
///
/// With the button held: `+0x59C` starts `est_first` (the exe's 4th argument),
/// `+0x5A0` starts `est_second` (3rd), both at the actor.
pub fn second_attached(c: &Contacts, held: bool, est_second: u32, est_first: u32, out: &mut Vec<FootFx>) {
    attached(c, held, 2, est_second, est_first, out);
}

/// Original: 0x00BD37F0 (parkour foot effects, second pair placed)
///
/// `+0x59C` / `+0x5A0` start `est` at `+0x5D0` / `+0x5E0`; no button test.
pub fn second_placed(c: &Contacts, est: u32, out: &mut Vec<FootFx>) {
    placed(c, 2, est, out);
}

/// Original: 0x00BD3910 (parkour foot effects, feet attached)
///
/// With the button held: `+0x594` starts `est_first` (4th argument), `+0x598`
/// starts `est_second` (3rd), both at the actor.
pub fn feet_attached(c: &Contacts, held: bool, est_second: u32, est_first: u32, out: &mut Vec<FootFx>) {
    attached(c, held, 0, est_second, est_first, out);
}

/// Original: 0x00BD39D0 (parkour foot effects, feet placed)
///
/// `+0x594` / `+0x598` start `est` at `+0x5B0` / `+0x5C0`; no button test.
pub fn feet_placed(c: &Contacts, est: u32, out: &mut Vec<FootFx>) {
    placed(c, 0, est, out);
}

/// The executes' tail: `0x00BD3730(0xD, 0xC)`, `0x00BD37F0(0xD)`,
/// `0x00BD3910(0xB, 10)`, `0x00BD39D0(10)`.
pub fn parkour_tail(c: &Contacts, held: bool) -> Vec<FootFx> {
    let mut out = Vec::new();
    second_attached(c, held, 0xD, 0xC, &mut out);
    second_placed(c, 0xD, &mut out);
    feet_attached(c, held, 0xB, 10, &mut out);
    feet_placed(c, 10, &mut out);
    out
}

/// Whether an execute runs its tail this frame. `LowOverJump` (`0x00BDF470`) and
/// `MiddleCatLeap` (`0x00BDF590`) wrap all four calls in the button test; the
/// others (DiveRoll `0x00BDE500`, CatLeap `0x00BDD2F0`, UnevenCliff `0x00BE0E30`,
/// MiddleOverJump `0x00BDF6E0`, ...) call them unconditionally.
pub fn tail_runs(button_wrapped: bool, held: bool) -> bool {
    !button_wrapped || held
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_order_and_ids() {
        let all = parkour_tail(&[true; 4], true);
        let ids: Vec<(u32, FootAt)> = all.iter().map(|f| (f.est, f.at)).collect();
        assert_eq!(
            ids,
            [
                (0xC, FootAt::Actor),
                (0xD, FootAt::Actor),
                (0xD, FootAt::Point(2)),
                (0xD, FootAt::Point(3)),
                (10, FootAt::Actor),
                (11, FootAt::Actor),
                (10, FootAt::Point(0)),
                (10, FootAt::Point(1)),
            ]
        );
    }

    #[test]
    fn attached_needs_button() {
        let c = [true, false, false, true];
        let v = parkour_tail(&c, false);
        assert_eq!(v, [FootFx { est: 0xD, at: FootAt::Point(3) }, FootFx { est: 10, at: FootAt::Point(0) }]);
    }

    #[test]
    fn retail_flags_only_feet() {
        // The second pair is never set: only the feet effects remain.
        let v = parkour_tail(&[false, true, false, false], true);
        assert_eq!(v, [FootFx { est: 11, at: FootAt::Actor }, FootFx { est: 10, at: FootAt::Point(1) }]);
        assert!(tail_runs(false, false) && !tail_runs(true, false) && tail_runs(true, true));
    }
}
