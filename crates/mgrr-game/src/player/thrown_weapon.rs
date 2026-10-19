//! Raiden's thrown weapon (the Sai): the flight phase machine, the hold-charge
//! timer, the glow switch, and the small effect and Ripper-exit helpers around
//! them (`docs/re/functions.md`, "Raiden: energy gain, thrown weapon, parkour
//! executes"). The engine calls (effects, motion restarts, the handle lookups)
//! come back as request structs; the caller performs them.

/// The weapon object's fields these functions use (offsets are the original's).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThrownWeapon {
    /// `+0x61C` phase.
    pub phase: u32,
    /// `+0x980`.
    pub f980: u32,
    /// `+0x984`.
    pub f984: u32,
    /// `+0x988`.
    pub f988: u32,
    /// `+0xA40` charged.
    pub charged: u32,
    /// `+0xA44` charge timer.
    pub charge_time: f32,
    /// `+0xB60..+0xB6C` direction (x, y, z, w).
    pub dir: [f32; 4],
    /// `+0xB70` phase timer.
    pub timer: f32,
    /// `+0xB74` frame step.
    pub dt: f32,
    /// `+0xDC4` flight speed.
    pub speed: f32,
    /// `+0xDC8` outbound flight time.
    pub flight_time: f32,
    /// `+0xDD8` (a hit/cancel was registered).
    pub cancelled: u32,
}

/// The engine work one phase step asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThrowRequests {
    /// `0x00B901D0`.
    pub restart_effect: bool,
    /// `0x00A8D280` + `0x00A9DD90` (motion restart).
    pub restart_motion: bool,
    /// Object 0 `+0xA2`: `Some(true)` sets bit 2, `Some(false)` clears it.
    pub body_flag: Option<bool>,
    /// Object 1 `+0x94` = 0.
    pub clear_second: bool,
    /// `0x00BC89D0(charged, weapon)`: the charge effect state.
    pub charge_effect: Option<bool>,
    /// `0x00A8CAF0(0, 0, 0, 0)`.
    pub clear_attach: bool,
}

/// The inputs of one [`step_flight`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlightIn {
    /// The target position (object `+0xB7C` when it exists, else the handle's);
    /// `None` = no target.
    pub target: Option<[f32; 4]>,
    /// The squared-length floor under which the direction is not normalised
    /// (`[0x0163B564]`).
    pub eps: f32,
}

fn normalize3(v: &mut [f32; 4], eps: f32) {
    let d2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if d2 > eps {
        let l = d2.sqrt();
        v[0] /= l;
        v[1] /= l;
        v[2] /= l;
    } else {
        v[0] = 0.0;
        v[1] = 1.0;
        v[2] = 0.0;
    }
}

/// Original: 0x00BDC370 (SaiWeapon flight)
///
/// Phases: 0 start (step back 0.3 along the direction), 1 outbound (move along
/// the direction for `flight_time`), 2/3 hold in place (5.0) until the target
/// is within 0.5 or the timer ends, 4/5 return (up to 120.0, homing on the
/// target at `speed`, `+0x980` / `+0x984` set by the distance), 6 finish. A
/// registered cancel (`cancelled`) before phase 4 jumps to 4. `pos` is object
/// 0's position (`+0x40..+0x4C`).
pub fn step_flight(w: &mut ThrownWeapon, pos: &mut [f32; 4], i: &FlightIn) -> ThrowRequests {
    let mut r = ThrowRequests::default();
    if w.cancelled != 0 && w.phase < 4 {
        w.phase = 4;
    }
    let mut phase = w.phase;
    loop {
        match phase {
            0 => {
                w.phase = 1;
                r.restart_effect = true;
                r.body_flag = Some(true);
                w.timer = w.flight_time;
                w.f980 = 0;
                w.f984 = 0;
                r.charge_effect = Some(w.charged != 0);
                for k in 0..3 {
                    pos[k] += w.dir[k] * -0.3;
                }
                w.f988 = 1;
                return r;
            }
            1 => {
                w.f988 = 1;
                for k in 0..3 {
                    pos[k] += w.dir[k] * w.dt;
                }
                w.timer -= w.dt;
                if w.timer < 0.0 {
                    w.phase += 1;
                }
                return r;
            }
            2 => {
                w.timer = 5.0;
                w.phase = 3;
                r.restart_motion = true;
                r.restart_effect = true;
                phase = 3;
            }
            3 => {
                w.f988 = 1;
                let Some(t) = i.target else {
                    w.phase = 6;
                    return r;
                };
                let d = [pos[0] - t[0], pos[1] - t[1], pos[2] - t[2]];
                w.timer -= w.dt;
                if w.timer < 0.0 {
                    w.phase = 4;
                    return r;
                }
                if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] > 0.25 {
                    return r;
                }
                w.phase = 6;
                return r;
            }
            4 => {
                w.timer = 120.0;
                w.phase = 5;
                r.restart_motion = true;
                phase = 5;
            }
            5 => {
                let Some(t) = i.target else {
                    w.phase = 6;
                    return r;
                };
                w.dir = [t[0] - pos[0], t[1] - pos[1], t[2] - pos[2], t[3] - pos[3]];
                normalize3(&mut w.dir, i.eps);
                for k in 0..4 {
                    w.dir[k] *= w.speed;
                }
                for k in 0..3 {
                    pos[k] += w.dir[k] * w.dt;
                }
                let d = [pos[0] - t[0], pos[1] - t[1], pos[2] - t[2]];
                let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                w.timer -= w.dt;
                let step = w.dt * w.speed;
                if w.timer < 0.0 || d2 <= (step + 0.1) * (step + 0.1) {
                    w.phase = 6;
                    w.f980 = 1;
                    return r;
                }
                let near = step * 2.5 + 0.1;
                if d2 <= near * near {
                    w.f980 = 1;
                }
                let far = step * 5.5 + 0.1;
                if far * far < d2 {
                    return r;
                }
                w.f984 = 1;
                return r;
            }
            6 => {
                w.phase = 7;
                r.clear_attach = true;
                r.body_flag = Some(false);
                r.restart_motion = true;
                r.clear_second = true;
                w.f984 = 0;
                w.f980 = 1;
                return r;
            }
            _ => return r,
        }
    }
}

/// The engine work [`hold_charge`] asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HoldRequests {
    pub body_flag_clear: bool,
    pub clear_second: bool,
    /// Effect kind started on entering the hold (`0x004039A0(2)`).
    pub start_effect: Option<u32>,
    /// The weapon effect `+0x8` call with 10.0.
    pub fade_effect: bool,
    /// `0x00BC89D0(3 / 4, weapon)`.
    pub charge_effects: [Option<u32>; 2],
}

/// Original: 0x00BDC120 (SaiWeapon hold-charge)
///
/// Phase 0 -> 1 (body flag cleared, second object `+0x94` cleared, `+0x980` =
/// `+0x984` = 1, effect 2, charge reset); in phase 1 the timer grows by the
/// frame step unless `DAT_01BEA064 & 0x1000` (`blocked`); past 300.0 the charge
/// is flagged, the first time with the two charge effects (3 and 4) when not
/// blocked. Other phases do nothing.
pub fn hold_charge(w: &mut ThrownWeapon, blocked: bool) -> HoldRequests {
    let mut r = HoldRequests::default();
    if w.phase == 0 {
        w.phase = 1;
        r.body_flag_clear = true;
        r.clear_second = true;
        w.f980 = 1;
        w.f984 = 1;
        r.start_effect = Some(2);
        w.charge_time = 0.0;
        w.charged = 0;
    } else if w.phase != 1 {
        return r;
    }
    if !blocked {
        w.charge_time += w.dt;
    }
    if w.charge_time <= 300.0 {
        return r;
    }
    if w.charged == 0 {
        r.fade_effect = true;
        if !blocked {
            r.charge_effects = [Some(3), Some(4)];
        }
    }
    w.charged = 1;
    r
}

/// Original: 0x00BDC2A0 (SaiWeapon reset)
///
/// With the phase word `+0x618` 0: effects 5 and 2 are restarted and the
/// charge cleared. Returns the effect kinds in the order started.
pub fn reset(w: &mut ThrownWeapon, phase_618: u32) -> [Option<u32>; 2] {
    if phase_618 != 0 {
        return [None, None];
    }
    w.charge_time = 0.0;
    w.charged = 0;
    [Some(5), Some(2)]
}

/// Original: 0x00BDC0F0 (SaiWeapon frame step)
///
/// Stores the frame step (`0x00E049B0`) in `+0xB74`; the other three calls
/// (`0x00A92FB0`, `0x00BC8A30`, `0x00A9D2F0`) are engine refreshes.
pub fn set_frame_step(w: &mut ThrownWeapon, dt: f32) {
    w.dt = dt;
}

/// The action routine [`sai_update`] dispatches to on `+0x618`.
#[allow(dead_code)] // tested pure port; the weapon object is not ticked through it yet
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaiAction {
    /// 0: `0x00BDC120` ([`hold_charge`]).
    Hold,
    /// 1: `0x00BDC370` ([`step_flight`]).
    Flight,
    /// 2: `0x00B90050` (carried, `raiden_inputs::cut_state_step`).
    Carried,
    /// 3: `0x00BA5E90` (swing).
    Swing,
}

/// The engine calls of [`sai_update`].
#[allow(dead_code)] // tested pure port; the weapon object is not ticked through it yet
pub trait SaiUpdateEngine {
    /// `0x00A92FB0`.
    fn refresh(&mut self);
    /// `0x00E049B0`: the frame step.
    fn frame_step(&mut self) -> f32;
    /// `0x00AA9D00`.
    fn motion_update(&mut self);
    /// The weapon's `vtable +0x64`.
    fn vcall_64(&mut self);
    /// The action routine for this frame.
    fn run(&mut self, w: &mut ThrownWeapon, action: SaiAction);
}

/// Original: 0x00BEC5A0 (SaiWeapon update, vtable slot 19)
///
/// The refresh, the frame step into `+0xB74`, `0x00AA9D00` and `vtable +0x64`,
/// `+0x988` cleared, then the routine for the action word `+0x618` (0 hold,
/// 1 flight, 2 carried, 3 swing; other values run nothing).
#[allow(dead_code)] // tested pure port; the weapon object is not ticked through it yet
pub fn sai_update(w: &mut ThrownWeapon, action_618: u32, e: &mut impl SaiUpdateEngine) {
    e.refresh();
    w.dt = e.frame_step();
    e.motion_update();
    e.vcall_64();
    w.f988 = 0;
    let a = match action_618 {
        0 => SaiAction::Hold,
        1 => SaiAction::Flight,
        2 => SaiAction::Carried,
        3 => SaiAction::Swing,
        _ => return,
    };
    e.run(w, a);
}

/// The glow switch (`+0x8C0` on, `+0x8C4` off).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GlowSwitch {
    pub on: u32,
    pub off: u32,
}

impl GlowSwitch {
    /// Original: 0x00BDBFD0 (SaiWeapon glow on)
    ///
    /// When it was not on: returns effect kind 0x33 (after the 10.0 fade call).
    pub fn turn_on(&mut self) -> Option<u32> {
        let r = (self.on == 0).then_some(0x33);
        self.on = 1;
        self.off = 0;
        r
    }

    /// Original: 0x00BDC060 (SaiWeapon glow off)
    ///
    /// When it was not off: returns effect kind 0x32.
    pub fn turn_off(&mut self) -> Option<u32> {
        let r = (self.off == 0).then_some(0x32);
        self.on = 0;
        self.off = 1;
        r
    }
}

/// Original: 0x00BD9220 (weapon effect kind), 0x00BD9360 (weapon effect kind, by handle)
///
/// Kind 0 when the weapon exists (`valid`) and either of its `+0x52C` /
/// `+0x530` words is set, else kind 2.
pub fn weapon_effect_kind(valid: bool, w52c: u32, w530: u32) -> u32 {
    if valid && (w530 != 0 || w52c != 0) {
        0
    } else {
        2
    }
}

/// The Ripper-mode fields `0x00BD9590` clears.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RipperState {
    /// `[0xC61]`.
    pub active: u32,
    /// `[0xC65]`.
    pub c65: u32,
    /// `[0xC68]`.
    pub c68: f32,
    /// `[0xC69]`.
    pub c69: u32,
}

/// What leaving Ripper mode asks the audio and slot layers for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RipperExit {
    pub bgm: Vec<&'static str>,
    /// `0x00EAA6E0` fade time (0.1 normally, 30.0 when `param`).
    pub fade: f32,
    /// vtable `+0x3E0(0x66, 0)` (only with `param`).
    pub slot_3e0: Option<u32>,
    pub se: Option<&'static str>,
}

/// Original: 0x00BD9590 (Ripper exit)
///
/// `param` = the caller's flag; `energy_ok` = `0x00BC3230(0)`;
/// `se_blocked` = `DAT_01BEA064 & 0x1000`. `None` when Ripper mode was off.
pub fn ripper_exit(s: &mut RipperState, param: bool, energy_ok: bool, se_blocked: bool) -> Option<RipperExit> {
    if s.active == 0 {
        return None;
    }
    s.c69 = 0;
    s.c68 = 20.0;
    let mut out = RipperExit { bgm: vec!["bgm_Ripper_Exit2"], ..Default::default() };
    if !energy_ok {
        out.bgm.push("bgm_Ripper_Exit1");
    }
    if param {
        out.fade = 30.0;
        out.slot_3e0 = Some(0x66);
    } else {
        out.fade = 0.1;
    }
    s.active = 0;
    s.c65 = 0;
    if !se_blocked {
        out.se = Some("core_se_btl_ripper_out");
    }
    Some(out)
}

/// Original: 0x00BD9E50 (fuel cell pickup effect)
///
/// The effect id: `0x2A5686E6`, or `0x4B211EB7` when the mode (`0x00C13920`
/// vtable `+0x6C`) is 9.
pub fn fuel_effect_id(mode: i32) -> u32 {
    if mode == 9 {
        0x4B21_1EB7
    } else {
        0x2A56_86E6
    }
}

/// The `DAT_01BEA010 % 4 != 1` test of `0x00BD9E50` (signed remainder).
pub fn fuel_effect_plays(counter: i32) -> bool {
    counter % 4 != 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Sai {
        log: Vec<String>,
    }

    impl SaiUpdateEngine for Sai {
        fn refresh(&mut self) {
            self.log.push("refresh".into());
        }
        fn frame_step(&mut self) -> f32 {
            0.5
        }
        fn motion_update(&mut self) {
            self.log.push("motion".into());
        }
        fn vcall_64(&mut self) {
            self.log.push("v64".into());
        }
        fn run(&mut self, w: &mut ThrownWeapon, a: SaiAction) {
            self.log.push(format!("{a:?} {}", w.f988));
        }
    }

    #[test]
    fn sai_update_dispatches_on_the_action_word() {
        for (act, want) in [(0, Some("Hold 0")), (1, Some("Flight 0")), (2, Some("Carried 0")), (3, Some("Swing 0")), (4, None)] {
            let mut w = ThrownWeapon { f988: 1, ..Default::default() };
            let mut e = Sai::default();
            sai_update(&mut w, act, &mut e);
            assert_eq!((w.dt, w.f988), (0.5, 0));
            assert_eq!(&e.log[..3], ["refresh", "motion", "v64"]);
            assert_eq!(e.log.get(3).map(String::as_str), want);
        }
    }

    #[test]
    fn flight_goes_out_then_home() {
        let mut w = ThrownWeapon { dt: 1.0, flight_time: 2.0, speed: 2.0, dir: [1.0, 0.0, 0.0, 0.0], ..Default::default() };
        let mut p = [0.0, 0.0, 0.0, 0.0];
        let i = FlightIn { target: Some([10.0, 0.0, 0.0, 0.0]), eps: 1e-6 };
        let r = step_flight(&mut w, &mut p, &i);
        assert_eq!(r.body_flag, Some(true));
        assert_eq!(w.phase, 1);
        assert!((p[0] + 0.3).abs() < 1e-6);
        step_flight(&mut w, &mut p, &i);
        step_flight(&mut w, &mut p, &i);
        step_flight(&mut w, &mut p, &i);
        assert_eq!(w.phase, 2);
        step_flight(&mut w, &mut p, &i);
        assert_eq!(w.phase, 3);
        for _ in 0..6 {
            step_flight(&mut w, &mut p, &i);
        }
        assert_eq!(w.phase, 5);
        for _ in 0..10 {
            step_flight(&mut w, &mut p, &i);
        }
        assert_eq!(w.phase, 7);
        assert_eq!(w.f980, 1);
    }

    #[test]
    fn cancel_jumps_to_return() {
        let mut w = ThrownWeapon { cancelled: 1, phase: 1, dt: 1.0, speed: 1.0, ..Default::default() };
        let mut p = [0.0; 4];
        step_flight(&mut w, &mut p, &FlightIn { target: None, eps: 1e-6 });
        assert_eq!(w.phase, 6);
    }

    #[test]
    fn charge_after_300() {
        let mut w = ThrownWeapon { dt: 150.0, ..Default::default() };
        let r = hold_charge(&mut w, false);
        assert_eq!(r.start_effect, Some(2));
        assert_eq!(w.charged, 0);
        let r = hold_charge(&mut w, false);
        assert_eq!(w.charged, 0);
        assert_eq!(r.charge_effects, [None, None]);
        let r = hold_charge(&mut w, false);
        assert_eq!(w.charged, 1);
        assert_eq!(r.charge_effects, [Some(3), Some(4)]);
    }

    #[test]
    fn glow_switch_and_ripper() {
        let mut g = GlowSwitch::default();
        assert_eq!(g.turn_on(), Some(0x33));
        assert_eq!(g.turn_on(), None);
        assert_eq!(g.turn_off(), Some(0x32));
        let mut s = RipperState { active: 1, ..Default::default() };
        let x = ripper_exit(&mut s, true, false, false).unwrap();
        assert_eq!(x.bgm, ["bgm_Ripper_Exit2", "bgm_Ripper_Exit1"]);
        assert_eq!(x.fade, 30.0);
        assert!(ripper_exit(&mut s, true, false, false).is_none());
        assert_eq!(weapon_effect_kind(true, 0, 1), 0);
        assert_eq!(weapon_effect_kind(false, 1, 1), 2);
        assert_eq!(fuel_effect_id(9), 0x4B21_1EB7);
        assert!(!fuel_effect_plays(5));
    }
}
