//! Em0010 patrol / goal-walk steps (`0x00B42230`, `0x00B425B0`, `0x00B426F0`).

use super::b3b_chains::ThinkRng;
use super::eff::*;

const NOTICE_ANIMS: [i32; 8] = [0x28, 0x29, 0x2a, 0x2b, 0x8a, 0x8a, 0x8a, 0x8a];

/// Inputs of `0x00B42230`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NoticeIn {
    pub step: i32,
    /// goal (+0x16C0) minus own position
    pub delta: [f32; 3],
    pub fwd: [f32; 3],
    pub right: [f32; 3],
    pub w4f7: i32,
    pub w377: u32,
    pub w1718: i32,
    pub finished: bool,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Original: 0x00B42230 (notice reaction: pick a facing animation, shout, walk to the goal)
pub fn notice_b42230(i: &NoticeIn, rng: &mut dyn ThinkRng) -> Out {
    let mut o = Out::new(i.step);
    let mut s = i.step;
    let big = i.w377 & 0x8000 != 0;
    if s == 0 {
        let r = dot(i.right, i.delta);
        let idx = if r > 0.5 {
            1
        } else if r < -0.5 {
            2
        } else if dot(i.fwd, i.delta) <= 0.0 {
            3
        } else {
            0
        };
        o.push(Eff::Set(0x1380, 1));
        let id = NOTICE_ANIMS[idx + if i.w4f7 == 2 { 4 } else { 0 }];
        o.push(play(id, B_2_15, 0));
        o.push(Eff::Set(0x1718, 0));
        if rng.int(1, 1000) & 1 == 0 {
            o.push(Eff::CallStr(0x00E5_E0C0, "em0010_vo_line_nortice1"));
        } else {
            o.push(Eff::CallStr(0x00E5_E0C0, "em0010_vo_line_action_nortice"));
        }
        s = 1;
    }
    if s == 1 {
        o.push(Eff::Update);
        if i.finished {
            s = 2;
        }
    }
    if s == 2 {
        let id = if i.w4f7 == 2 { 0x8e } else if big { 0x463 } else { 0x2c };
        o.push(play(id, 0.05, 0));
        s = 3;
    }
    if s == 3 {
        o.push(Eff::Update);
        if i.w1718 != 0 || dot(i.delta, i.delta) <= 1.0 {
            s = 4;
            if big {
                o.push(Eff::Request(5));
            }
        }
    }
    if s == 4 {
        let id = if i.w4f7 == 2 { 0x8f } else { 0x2d };
        o.push(play(id, B_2_15, 0));
        s = 5;
    }
    if s == 5 {
        o.push(Eff::Update);
        if i.finished && big {
            o.push(Eff::Request(5));
        }
    }
    o.step = s;
    o.push(Eff::Turn { a: 0.1, b: 0.0017453292, c: 0.08726646 });
    o
}

/// Store the walk goal: the saved point when `b08_unset`, else the engine vector with w = 1.
fn goal_store(o: &mut Out, b08_unset: bool, vec: [f32; 3]) {
    if b08_unset {
        o.push(Eff::Copy4 { from: 0x1750, to: 0x16C0 });
    } else {
        o.push(Eff::SetF(0x16C0, vec[0]));
        o.push(Eff::SetF(0x16C4, vec[1]));
        o.push(Eff::SetF(0x16C8, vec[2]));
        o.push(Eff::SetF(0x16CC, 1.0));
    }
    o.push(Eff::Request(7));
}

/// Inputs of `0x00B425B0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GoalIn {
    pub has_target: bool,
    pub step: i32,
    pub w1b64: f32,
    pub w1960_set: bool,
    pub d2: f32,
    pub b08_unset: bool,
    pub vec: [f32; 3],
}

/// Original: 0x00B425B0 (decide between nearing the goal and committing to the walk)
pub fn goal_b425b0(i: &GoalIn) -> Out {
    let mut o = Out::new(i.step);
    if i.has_target && i.step != 0 && i.step < 2 && i.w1b64 < 0.01 && i.w1960_set {
        if i.d2 <= 4.0 {
            o.step = i.step + 1;
            o.push(Eff::Set(0x940, 1));
            return o;
        }
        goal_store(&mut o, i.b08_unset, i.vec);
    }
    o
}

/// Inputs of `0x00B426F0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WalkIn {
    pub step: i32,
    pub has_target: bool,
    pub w4f7: i32,
    pub wfa4: i32,
    pub w940: i32,
    pub d2: f32,
    pub w920: f32,
    pub dt: f32,
    pub finished: bool,
    pub a81330: bool,
    pub b08_unset: bool,
    pub vec: [f32; 3],
}

/// Original: 0x00B426F0 (walk-to-goal motion chain, steps 0-9)
pub fn walk_b426f0(i: &WalkIn) -> Out {
    let mut o = Out::new(i.step);
    let alt = i.w940 != 0;
    let variant = |a: i32, b: i32| if alt { b } else { a };
    let mut s = i.step;
    let tail = |o: &mut Out, s: &mut i32| {
        o.push(Eff::Update);
        if i.finished {
            *s += 1;
        }
    };
    if s == 0 {
        let id = if i.w4f7 == 2 {
            0x3d
        } else if i.w4f7 == 3 && i.wfa4 == 0 {
            0x119
        } else if i.w4f7 == 5 && i.wfa4 == 0 {
            0x524
        } else {
            0x1ff
        };
        o.push(play(id, B_1_6, 0));
        s = 1;
    }
    if s == 1 {
        o.push(Eff::Update);
        if i.has_target {
            o.push(Eff::Call(0x00A8_E880));
            o.push(Eff::Turn { a: 0.1, b: 0.00017453292, c: 0.034906585 });
            if i.d2 > 1.0 {
                o.step = s;
                return o;
            }
            o.push(Eff::Set(0x940, 0));
            o.step = 2;
            return o;
        } else {
            goal_store(&mut o, i.b08_unset, i.vec);
            o.step = s;
            return o;
        }
    }
    if s == 2 {
        o.push(play(variant(0x30d, 0x312), B_1_6, MOT));
        s = 3;
    }
    if s == 3 {
        if i.has_target {
            o.push(Eff::Call(0x00A8_E880));
            o.push(Eff::Turn { a: 0.1, b: 0.00017453292, c: 0.05235988 });
        }
        tail(&mut o, &mut s);
    } else if s == 4 {
        o.push(play(variant(0x30e, 0x313), B_1_30, MOT));
        s = 5;
        tail(&mut o, &mut s);
    } else if s == 5 {
        tail(&mut o, &mut s);
    }
    if s == 6 && i.step == 6 {
        o.push(play(variant(0x30f, 0x314), B_1_30, 0));
        o.push(Eff::SetF(0x920, 1800.0));
        s = 7;
    }
    if s == 7 && (i.step == 6 || i.step == 7) {
        o.push(Eff::Update);
        let n = i.w920 - i.dt;
        o.push(Eff::SetF(0x920, n));
        if n >= 0.0 {
            if i.a81330 {
                o.step = s;
                return o;
            }
            s += 1;
        } else {
            s += 1;
        }
    }
    if s == 8 && i.step == 8 {
        o.push(play(variant(0x310, 0x315), B_1_6, MOT));
        s = 9;
    } else if s == 9 && i.step == 9 {
        o.push(Eff::Update);
        if i.finished {
            goal_store(&mut o, i.b08_unset, i.vec);
        }
    }
    o.step = s;
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    struct R(i32);
    impl ThinkRng for R {
        fn short(&mut self, _: i16, _: i16) -> i16 {
            0
        }
        fn int(&mut self, _: i32, _: i32) -> i32 {
            self.0
        }
    }
    #[test]
    fn notice_start() {
        let i = NoticeIn { right: [1.0, 0.0, 0.0], delta: [2.0, 0.0, 0.0], ..Default::default() };
        let o = notice_b42230(&i, &mut R(2));
        assert_eq!(o.step, 1);
        assert!(o.effs.contains(&play(0x29, B_2_15, 0)));
        assert!(o.effs.contains(&Eff::CallStr(0xE5_E0C0, "em0010_vo_line_nortice1")));
    }
    #[test]
    fn goal_and_walk() {
        let g = GoalIn { has_target: true, step: 1, w1960_set: true, d2: 1.0, ..Default::default() };
        assert_eq!(goal_b425b0(&g).step, 2);
        let g = GoalIn { d2: 9.0, b08_unset: true, ..g };
        assert_eq!(goal_b425b0(&g).effs.last(), Some(&Eff::Request(7)));
        let w = WalkIn { step: 7, w920: 1.0, dt: 2.0, ..Default::default() };
        assert_eq!(walk_b426f0(&w).step, 8);
        let w = WalkIn { step: 9, finished: true, ..Default::default() };
        assert_eq!(walk_b426f0(&w).effs.last(), Some(&Eff::Request(7)));
    }
}
