//! Raiden's attack selection, translated from the exe's `Pl0000` actions
//! (dispatcher `0x00C104B0`, behaviours through the jump table at
//! `0x00C05000`; `docs/player.md` "Attacks").
//!
//! * **Light attack (X)** — `0x00C059E0`: the light string is a random walk
//!   over a graph of 35 combo nodes (`PTR_DAT_018A8010`, 0x18 bytes each:
//!   map unit, node id, three next ids, three link units). A string starts
//!   at one of three roots (`0x018A809C`, picked with the game's LCG), each
//!   further press in the combo window picks one of the node's successors
//!   at random (`Pl0000_pickRandomComboNode` `0x00B7E9B0`); when the chosen
//!   branch has a link unit, action `0x50` (`0x00B97F00`) plays it before
//!   action `0x4F` (`0x00B97C70`) plays the new node's unit.
//! * **Strong attack (Y)** — action `0x51` (`0x00B98190`) runs the state
//!   `+0x263C` through a fixed tree; the next press decides the branch
//!   (`0x00C08CA0`: Y = deeper, X = the light branch, windows by `FlagsTrack`
//!   bits 1 and 25); state 3 + Y is the rush `0x52` (`0x00B986A0`); a Y in
//!   the bit-25 window is `0x6B` (`0x00B9B1D0`), an X in a light node's
//!   bit-25 window `0x6C` (`0x00C088E0`).

/// One light-combo node (`0x018A80F8` + 0x18·n).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComboNode {
    /// Animation map unit the node plays (action `0x4F`).
    pub map: u32,
    /// Successor node ids (−1 = none).
    pub next: [i8; 3],
    /// Link unit played (action `0x50`) when going through branch `i`.
    pub link: [Option<u32>; 3],
}

const fn l(v: u32) -> Option<u32> {
    if v == 0 {
        None
    } else {
        Some(v)
    }
}

const fn n(map: u32, next: [i8; 3], link: [u32; 3]) -> ComboNode {
    ComboNode { map, next, link: [l(link[0]), l(link[1]), l(link[2])] }
}

/// The exe's node table; the index is the node id (`+0x08`).
pub const NODES: [ComboNode; 35] = [
    n(0x1C6, [4, 5, 7], [0, 0, 0x1FA]),
    n(0x1A3, [4, 6, 7], [0x1FB, 0x1FC, 0]),
    n(0x1A4, [5, 6, 7], [0, 0, 0]),
    n(0x1A4, [5, 6, 7], [0x1FE, 0x1FF, 0x200]),
    n(0x1C7, [8, 9, -1], [0, 0, 0]),
    n(0x1A5, [10, 11, -1], [0x1E1, 0x1E6, 0]),
    n(0x1B1, [12, 13, -1], [0, 0x1EB, 0]),
    n(0x1A7, [14, 15, -1], [0, 0x1EF, 0]),
    n(0x1C9, [16, 17, -1], [0, 0, 0]),
    n(0x1B4, [18, 19, -1], [0, 0x1E0, 0]),
    n(0x1AB, [20, 21, -1], [0x1E2, 0x1E3, 0]),
    n(0x1B2, [22, 23, -1], [0x1E7, 0x1E8, 0]),
    n(0x1AA, [4, 24, -1], [0x20A, 0x1EC, 0]),
    n(0x1B5, [25, 4, -1], [0x1ED, 0x206, 0]),
    n(0x1A9, [5, 26, -1], [0, 0x1F0, 0]),
    n(0x1C9, [27, 5, -1], [0, 0, 0]),
    n(0x1CA, [28, 5, -1], [0, 0x202, 0]),
    n(0x1A9, [7, -1, -1], [0x203, 0, 0]),
    n(0x1B1, [29, 30, -1], [0x1DA, 0, 0]),
    n(0x1AD, [31, 7, -1], [0x1DD, 0x1DE, 0]),
    n(0x1A7, [32, 33, -1], [0, 0x1E5, 0]),
    n(0x1A9, [6, -1, -1], [0x207, 0, 0]),
    n(0x1B5, [6, 34, -1], [0x208, 0x1E9, 0]),
    n(0x1AA, [4, -1, -1], [0x20A, 0, 0]),
    n(0x1A6, [4, -1, -1], [0, 0, 0]),
    n(0x1A8, [4, -1, -1], [0x20C, 0, 0]),
    n(0x1B4, [5, -1, -1], [0x20D, 0, 0]),
    n(0x1CA, [5, -1, -1], [0x202, 0, 0]),
    n(0x1C8, [5, -1, -1], [0x201, 0, 0]),
    n(0x1AC, [6, -1, -1], [0x204, 0, 0]),
    n(0x1A9, [7, -1, -1], [0x203, 0, 0]),
    n(0x1CA, [5, -1, -1], [0x202, 0, 0]),
    n(0x1AA, [6, -1, -1], [0x205, 0, 0]),
    n(0x1B5, [4, -1, -1], [0x206, 0, 0]),
    n(0x1C8, [7, -1, -1], [0x209, 0, 0]),
];

/// The three string roots (`0x018A809C`: nodes 0, 1, 3).
pub const ROOTS: [usize; 3] = [0, 1, 3];

/// The game's LCG (`0x00DDE2D0`): `x = x·0x19660D + 0x3C6EF35F`, a value in
/// `lo..=hi` from the high 16 bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lcg(pub u32);

impl Lcg {
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        self.0 = self.0.wrapping_mul(0x0019_660D).wrapping_add(0x3C6E_F35F);
        (((hi - lo + 1) as i64 * (self.0 >> 16) as i64) >> 16) as i32 + lo
    }
}

/// `Pl0000_pickRandomComboNode`: one of `node`'s successors at random;
/// returns (next node, branch index).
pub fn pick_next(node: usize, rng: &mut Lcg) -> Option<(usize, usize)> {
    let nd = NODES.get(node)?;
    let cands: Vec<(usize, i8)> = nd.next.iter().enumerate().filter(|(_, &id)| id >= 0).map(|(b, &id)| (b, id)).collect();
    if cands.is_empty() {
        return None;
    }
    let k = rng.range(0, cands.len() as i32 - 1) as usize;
    let (branch, id) = cands[k.min(cands.len() - 1)];
    ((id as usize) < NODES.len()).then_some((id as usize, branch))
}

/// The strong tree's next state when action `0x51` starts (`0x00B98190`):
/// `x_link` = the press came from X (`+0x2630`), `x_first` = X in the first
/// node's bit-25 window (`+0x2638`).
pub fn strong_next(state: i32, x_link: bool, x_first: bool) -> i32 {
    match state {
        -1 => 0,
        0 => {
            if x_first {
                0xC
            } else if x_link {
                2
            } else {
                1
            }
        }
        1 => {
            if x_link {
                5
            } else {
                3
            }
        }
        2 => 4,
        3 => {
            if x_link {
                10
            } else {
                3
            }
        }
        5 => 6,
        10 => 0xB,
        0xC => 0xD,
        s => s,
    }
}

/// The map unit of a strong-tree state.
pub fn strong_map(state: i32) -> u32 {
    match state {
        0 => 0x188,
        1 => 0x189,
        2 => 0x18B,
        3 => 0x18A,
        4 => 0x18C,
        5 => 0x18D,
        6 => 0x18E,
        7 | 0xC => 0x18F,
        8 | 0xD => 0x190,
        10 => 0x194,
        0xB => 0x195,
        _ => 0x188,
    }
}

/// What a press inside the strong tree starts (`0x00C08CA0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrongStep {
    /// Action `0x51` with (`+0x2630` X link, `+0x2638` X first).
    Next { x_link: bool, x_first: bool },
    /// Action `0x52`, the rush.
    Rush,
    /// Action `0x6B`.
    Special,
}

/// `0x00C08CA0`: the tree's transitions. `w25` / `w1` = `FlagsTrack` bit 25
/// / bit 1 windows, `x` / `y` = light / strong pressed (or buffered).
pub fn strong_step(state: i32, w25: bool, w1: bool, x: bool, y: bool) -> Option<StrongStep> {
    match state {
        0 => {
            if w25 && x {
                Some(StrongStep::Next { x_link: false, x_first: true })
            } else if w25 && y {
                Some(StrongStep::Special)
            } else if w1 && y {
                Some(StrongStep::Next { x_link: false, x_first: false })
            } else if w1 && x {
                Some(StrongStep::Next { x_link: true, x_first: false })
            } else {
                None
            }
        }
        1 => {
            if w25 && y {
                Some(StrongStep::Special)
            } else if w1 && x {
                Some(StrongStep::Next { x_link: true, x_first: false })
            } else if w1 && y {
                Some(StrongStep::Next { x_link: false, x_first: false })
            } else {
                None
            }
        }
        2 | 5 | 10 | 0xC => (w1 && y).then_some(StrongStep::Next { x_link: false, x_first: false }),
        3 => {
            if w25 && y {
                Some(StrongStep::Special)
            } else if w1 && y {
                Some(StrongStep::Rush)
            } else if w1 && x {
                Some(StrongStep::Next { x_link: true, x_first: false })
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Rush (`0x52`) units: start, loop (60 frames, 30 more per Y while the
/// 120-frame budget lasts) and finish.
pub const RUSH: [u32; 3] = [0x191, 0x192, 0x193];
/// `0x6B` (Y) and `0x6C` (X) specials.
pub const SPECIAL_Y: u32 = 0x294;
pub const SPECIAL_X: u32 = 0x269;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lcg_matches_the_exe() {
        let mut r = Lcg(0);
        // x1 = 0x3C6EF35F: high 16 bits 0x3C6E → 3 · 0x3C6E >> 16 = 0.
        assert_eq!(r.range(0, 2), 0);
        assert_eq!(r.0, 0x3C6E_F35F);
    }

    #[test]
    fn graph_is_closed() {
        for nd in &NODES {
            for &id in &nd.next {
                assert!(id < NODES.len() as i8);
            }
        }
        let mut r = Lcg(1);
        let mut node = ROOTS[0];
        for _ in 0..200 {
            node = pick_next(node, &mut r).unwrap().0;
        }
    }

    #[test]
    fn strong_tree() {
        assert_eq!(strong_map(strong_next(-1, false, false)), 0x188);
        assert_eq!(strong_next(0, false, true), 0xC);
        assert_eq!(strong_next(1, false, false), 3);
        assert_eq!(strong_step(3, false, true, false, true), Some(StrongStep::Rush));
    }
}
