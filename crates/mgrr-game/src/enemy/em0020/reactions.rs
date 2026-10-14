//! Sam (`Em0020`): the step-chain execs of the reaction actions
//! (0x00430940..0x00434870). Each tick returns a [`Tick`] describing the
//! engine calls in order; the caller performs them.
#![allow(dead_code, clippy::too_many_arguments)]

use super::events::{Turn, BATTLE_WAIT};

/// Blend of the 30 fps units (`1/30`).
pub const BLEND_30: f32 = 0.033_333_335;
/// Default blend.
pub const BLEND_DEFAULT: f32 = 0.2;

/// Scale argument of `FUN_00ac80a0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UpdateScale {
    One,
    /// `+0x13A0`.
    V13a0,
    /// `+0x141C` (float index `0x507`).
    V141c,
}

/// Field and virtual-call writes that are not motion calls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Write {
    V894(f32),
    Va24(f32),
    Va20(i32),
    /// `+0x122C = 0`.
    V122cZero,
    /// Virtual call `+0x1D4(arg)`.
    Vt1d4(i32),
    /// Virtual call `+0x314`.
    Vt314,
    /// Virtual call `+0x318`.
    Vt318,
    /// `yaw +0x94 = Raiden yaw + pi` (only when `FUN_0041C960` is non-null).
    YawRaidenPlusPi,
}

/// What one tick of a chain exec asks the engine to do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tick {
    /// `+0x6B8 = 1`.
    pub set_6b8: bool,
    /// Unit and blend of `FUN_00aa4080` (`FUN_00aa4120` when `alt_play`).
    pub play: Option<(u32, f32)>,
    pub alt_play: bool,
    /// `FUN_00a96070(0, 0x8000000, 1)`.
    pub set_flag: bool,
    /// Writes in order, performed before `new_step`.
    pub writes: Vec<Write>,
    /// Number of `FUN_00a8ccb0(1)` calls.
    pub advances: u8,
    /// Direct write of the step `+0x61C`.
    pub new_step: Option<u32>,
    /// `FUN_00ac80a0(scale, 1)`.
    pub update: Option<UpdateScale>,
    /// `FUN_00420b80(id, ...)`.
    pub request: Option<u32>,
    /// Chooser `FUN_0042D970(id)`.
    pub chooser: Option<u32>,
    /// Picker `FUN_004334E0`.
    pub pick: bool,
    pub turn: Option<Turn>,
}

fn play(t: &mut Tick, unit: u32, blend: f32, flag: bool) {
    t.play = Some((unit, blend));
    t.set_flag = flag;
}

/// Original: 0x00430940 (action `0x4000F`): three motions `0x155..0x157`,
/// step set directly; the last request is `0x40012`.
pub fn exec_4000f(step: u32, finished: bool) -> Tick {
    let mut t = Tick::default();
    match step {
        0 | 1 => {
            if step == 0 {
                play(&mut t, 0x155, BLEND_30, true);
                t.writes = vec![Write::V894(0.25), Write::Va24(15.0), Write::Va20(1), Write::Vt1d4(1)];
                t.new_step = Some(1);
            }
            t.update = Some(UpdateScale::One);
            if finished {
                t.new_step = Some(2);
            }
        }
        2 | 3 => {
            if step == 2 {
                play(&mut t, 0x156, BLEND_30, false);
                t.new_step = Some(3);
            }
            t.update = Some(UpdateScale::One);
            if finished {
                t.new_step = Some(4);
            }
        }
        4 | 5 => {
            if step == 4 {
                play(&mut t, 0x157, BLEND_30, true);
                t.writes = vec![Write::Vt1d4(0)];
                t.new_step = Some(5);
            }
            t.update = Some(UpdateScale::One);
            if finished {
                t.request = Some(0x40012);
            }
        }
        _ => {}
    }
    t
}

/// Original: 0x00430B20 (action `0x40010`). The virtual call `+0x318` runs
/// every tick; when motion `0x159` finishes the action hands over to
/// `0x4000F`, sets the step to 2 and calls `+0x314`.
pub fn exec_40010(step: u32, finished: bool) -> Tick {
    let mut t = Tick { writes: vec![Write::Vt318], ..Default::default() };
    if step == 0 {
        play(&mut t, 0x159, BLEND_30, true);
        t.writes.push(Write::Vt1d4(1));
        t.advances = 1;
    } else if step != 1 {
        return t;
    }
    t.update = Some(UpdateScale::One);
    if finished {
        t.request = Some(0x4000F);
        t.new_step = Some(2);
        t.writes.push(Write::Vt314);
    }
    t
}

/// Original: 0x00430BF0 (action `0x40011`): motions `0x15B`, `0x15C`.
/// Step 2 replays `0x15C` each tick until something else moves the step.
pub fn exec_40011(step: u32, finished: bool) -> Tick {
    let mut t = Tick::default();
    match step {
        0 | 1 => {
            if step == 0 {
                play(&mut t, 0x15B, BLEND_30, true);
                t.advances = 1;
            }
            t.update = Some(UpdateScale::One);
            if finished {
                t.new_step = Some(2);
            }
        }
        2 | 3 => {
            if step == 2 {
                play(&mut t, 0x15C, BLEND_30, true);
            }
            t.update = Some(UpdateScale::One);
            if finished {
                t.request = Some(0x40012);
            }
        }
        _ => {}
    }
    t
}

/// Original: 0x00430DB0 (action `0x10000F`): motions `0x140..0x142`.
/// The middle motion also ends on motion flag 4.
pub fn exec_10000f(step: u32, finished: bool, flag4: bool) -> Tick {
    let mut t = Tick::default();
    match step {
        0 | 1 => {
            if step == 0 {
                t.writes = vec![Write::V122cZero];
                play(&mut t, 0x140, BLEND_DEFAULT, true);
                t.new_step = Some(1);
            }
            t.update = Some(UpdateScale::One);
            if finished {
                t.new_step = Some(2);
            }
        }
        2 | 3 => {
            if step == 2 {
                play(&mut t, 0x141, BLEND_DEFAULT, false);
                t.new_step = Some(3);
            }
            t.update = Some(UpdateScale::One);
            if finished || flag4 {
                t.new_step = Some(4);
            }
        }
        4 | 5 => {
            if step == 4 {
                play(&mut t, 0x142, BLEND_DEFAULT, true);
                t.new_step = Some(5);
            }
            t.update = Some(UpdateScale::One);
            if finished {
                t.request = Some(0x10008);
            }
        }
        _ => {}
    }
    t
}

/// Original: 0x00431CB0 (action `0x1000C`): motion `0x1E`, then the chooser
/// with `0x80003`.
pub fn exec_1000c(step: u32, finished: bool) -> Tick {
    let mut t = Tick::default();
    if step == 0 {
        play(&mut t, 0x1E, BLEND_DEFAULT, true);
        t.advances = 1;
    } else if step != 1 {
        return t;
    }
    t.update = Some(UpdateScale::One);
    if finished {
        t.chooser = Some(0x80003);
    }
    t
}

/// Turn of 0x00433C90: rate 0.4, up to 5 degrees.
pub const TURN_433C90: Turn = Turn { rate: 0.4, min: 0.000_174_532_92, max: 0.087_266_46 };
/// Turn of 0x00433DE0 / 0x00433FB0: rate 0.4, up to 20 degrees.
pub const TURN_433DE0: Turn = Turn { rate: 0.4, min: 0.000_174_532_92, max: 0.349_065_84 };

/// Original: 0x00433C90. Motion `0xB2` through `FUN_00AA4120`; step 1 runs
/// at scale `+0x141C` and advances after frame `0x12`; steps 2/3 run at 1.0
/// (step 2 first calls the picker) and return to the wait. The turn needs
/// Raiden and motion flag 0.
pub fn exec_433c90(step: u32, finished: bool, frame: u32, raiden: bool, flag0: bool) -> Tick {
    let mut t = Tick::default();
    match step {
        0 | 1 => {
            if step == 0 {
                play(&mut t, 0xB2, BLEND_DEFAULT, true);
                t.alt_play = true;
                t.advances = 1;
            }
            t.update = Some(UpdateScale::V141c);
            if frame > 0x12 {
                t.advances += 1;
            }
        }
        2 | 3 => {
            t.pick = step == 2;
            t.update = Some(UpdateScale::One);
            if finished {
                t.request = Some(BATTLE_WAIT);
            }
        }
        _ => {}
    }
    if raiden && flag0 {
        t.turn = Some(TURN_433C90);
    }
    t
}

/// Original: 0x00433DE0 (`unit_a` `0xAF`, `unit_b` `0x4F`) and 0x00433FB0
/// (`0xB0`, `0x50`). `dist` is the distance to Raiden; within 2.0 the
/// picker runs, otherwise `unit_b` plays and the step advances. Steps 2
/// and 3 then update and return to the wait.
pub fn exec_dodge_pair(
    unit_a: u32,
    unit_b: u32,
    step: u32,
    flag4: bool,
    dist: f32,
    finished: bool,
    raiden: bool,
    flag0: bool,
) -> Tick {
    let mut t = Tick::default();
    match step {
        0 | 1 => {
            if step == 0 {
                play(&mut t, unit_a, BLEND_DEFAULT, true);
                t.advances = 1;
            }
            t.update = Some(UpdateScale::V141c);
            if flag4 {
                t.advances += 1;
            }
        }
        2 | 3 => {
            if step == 2 {
                if dist <= 2.0 {
                    t.pick = true;
                } else {
                    play(&mut t, unit_b, BLEND_DEFAULT, true);
                    t.advances = 1;
                }
            }
            t.update = Some(UpdateScale::One);
            if finished {
                t.request = Some(BATTLE_WAIT);
            }
        }
        _ => {}
    }
    if raiden && flag0 {
        t.turn = Some(TURN_433DE0);
    }
    t
}

/// Unit and gate of one of the eight step-start execs 0x004341B0..0x004347B0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RollExec {
    pub unit: u32,
    /// Finishing needs `boss_stage || !(+0x10E4 > 0) || +0x10E8 == 0`.
    pub gated: bool,
}

/// The eight execs in address order: 0x4341B0, 0x434270, 0x434360, 0x434450,
/// 0x434540, 0x434630, 0x4346F0, 0x4347B0.
pub const ROLL_EXECS: [RollExec; 8] = [
    RollExec { unit: 0xD4, gated: false },
    RollExec { unit: 0xD6, gated: true },
    RollExec { unit: 0xD7, gated: true },
    RollExec { unit: 0xD8, gated: true },
    RollExec { unit: 0xE2, gated: true },
    RollExec { unit: 0xE3, gated: false },
    RollExec { unit: 0xE4, gated: false },
    RollExec { unit: 0xE5, gated: false },
];

/// Gate of the gated execs.
pub fn roll_gate(boss_stage: bool, v10e4: f32, v10e8: i32) -> bool {
    boss_stage || !(v10e4 > 0.0) || v10e8 == 0
}

/// Original: 0x004341B0, 0x00434270, 0x00434360, 0x00434450, 0x00434540,
/// 0x00434630, 0x004346F0, 0x004347B0. Sets `+0x6B8`, plays the unit, and on
/// finish draws `rand(0, 1)`: 0 chooses `0x80001`, 1 chooses `0x80002`.
pub fn exec_roll(
    index: usize,
    step: u32,
    finished: bool,
    gate: bool,
    mut rand: impl FnMut(i32, i32) -> i32,
) -> Tick {
    let e = ROLL_EXECS[index];
    let mut t = Tick { set_6b8: true, ..Default::default() };
    if step == 0 {
        play(&mut t, e.unit, BLEND_30, true);
        t.advances = 1;
    } else if step != 1 {
        return t;
    }
    t.update = Some(UpdateScale::One);
    if finished && (!e.gated || gate) {
        match rand(0, 1) {
            0 => t.chooser = Some(0x80001),
            1 => t.chooser = Some(0x80002),
            _ => {}
        }
    }
    t
}

/// Original: 0x00434870 (motion chain `0xDA`, `0xDB`, `0xDC`). `ang_a8c` is
/// `+0xA8C` (compared with 9.0), `raiden_obj` is the result of
/// `FUN_0041C960` being non-null, `raiden_down` is `[0x2DE] != 0` on it.
pub fn exec_434870(
    step: u32,
    flag4: bool,
    ang_a8c: f32,
    raiden_obj: bool,
    raiden_down: bool,
    finished: bool,
) -> Tick {
    let mut t = Tick { set_6b8: true, ..Default::default() };
    match step {
        0 => {
            play(&mut t, 0xDA, BLEND_30, true);
            t.new_step = Some(1);
            if raiden_obj {
                t.writes.push(Write::YawRaidenPlusPi);
            }
        }
        1 | 3 => {}
        2 => {
            play(&mut t, 0xDB, 0.0, true);
            t.new_step = Some(3);
        }
        4 | 5 => {
            if step == 4 {
                play(&mut t, 0xDC, 0.0, true);
                t.new_step = Some(5);
            }
            t.update = Some(UpdateScale::One);
            if flag4 && ang_a8c <= 9.0 {
                if raiden_obj && raiden_down {
                    t.request = Some(0x20005);
                    return t;
                }
                t.request = Some(0x10000E);
            }
            if finished {
                t.chooser = Some(0x80003);
            }
            return t;
        }
        _ => return t,
    }
    t.update = Some(UpdateScale::One);
    if finished {
        t.new_step = Some(4);
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_4000f_walks_its_steps() {
        let t = exec_4000f(0, true);
        assert_eq!(t.play, Some((0x155, BLEND_30)));
        assert_eq!(t.new_step, Some(2));
        assert_eq!(t.writes.len(), 4);
        assert_eq!(exec_4000f(5, true).request, Some(0x40012));
        assert_eq!(exec_4000f(6, true), Tick::default());
    }

    #[test]
    fn exec_40010_hands_over() {
        let t = exec_40010(1, true);
        assert_eq!(t.request, Some(0x4000F));
        assert_eq!(t.new_step, Some(2));
        assert_eq!(t.writes, vec![Write::Vt318, Write::Vt314]);
        assert_eq!(exec_40010(2, true).writes, vec![Write::Vt318]);
    }

    #[test]
    fn exec_10000f_flag4_skips() {
        assert_eq!(exec_10000f(3, false, true).new_step, Some(4));
        assert_eq!(exec_10000f(3, false, false).new_step, None);
    }

    #[test]
    fn dodge_pair_picks_when_close() {
        let t = exec_dodge_pair(0xAF, 0x4F, 2, false, 1.5, false, true, true);
        assert!(t.pick && t.play.is_none());
        let t = exec_dodge_pair(0xAF, 0x4F, 2, false, 3.0, true, false, false);
        assert_eq!(t.play, Some((0x4F, BLEND_DEFAULT)));
        assert_eq!(t.request, Some(BATTLE_WAIT));
    }

    #[test]
    fn roll_gate_blocks_chooser() {
        let t = exec_roll(1, 1, true, false, |_, _| 0);
        assert_eq!(t.chooser, None);
        let t = exec_roll(1, 1, true, roll_gate(false, 0.0, 5), |_, _| 1);
        assert_eq!(t.chooser, Some(0x80002));
        assert_eq!(exec_roll(0, 1, true, false, |_, _| 0).chooser, Some(0x80001));
    }

    #[test]
    fn exec_434870_branches() {
        let t = exec_434870(5, true, 5.0, true, true, true);
        assert_eq!(t.request, Some(0x20005));
        assert_eq!(t.chooser, None);
        let t = exec_434870(5, true, 5.0, true, false, true);
        assert_eq!(t.request, Some(0x10000E));
        assert_eq!(t.chooser, Some(0x80003));
        assert_eq!(exec_434870(3, false, 0.0, false, false, true).new_step, Some(4));
    }
}
