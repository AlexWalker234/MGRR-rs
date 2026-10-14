//! Sam (`Em0020`): the thinks of the held-button actions (0x00432570..
//! 0x00432BD0). While Raiden is held in a quick-time prompt each think either
//! hands over to the next stage action, resets, or finishes. The caller
//! applies the field writes in the order they are listed here.
#![allow(dead_code, clippy::too_many_arguments)]

/// What a think reads this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct QteIn {
    /// Current step (`FUN_00A8CAC0`); the think only runs for step > 0.
    pub step: i32,
    /// `+0x10BC`: the hold already started.
    pub held: bool,
    /// Motion flag `0x33`.
    pub flag33: bool,
    /// `+0x13AC`.
    pub v13ac: bool,
    /// Motion flag `0x30`.
    pub flag30: bool,
    /// Low byte of `DAT_01B7B914`.
    pub buttons: u8,
    /// `DAT_01B7B910`.
    pub bits: u32,
    /// `FUN_00A94CE0(0)`.
    pub finished: bool,
    /// `+0x10C0`.
    pub v10c0: bool,
}

/// How the tick ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum QteEnd {
    /// Nothing more this tick.
    None,
    /// `FUN_00425200`.
    Abort,
    /// `FUN_00420B80(id)`.
    Request(u32),
}

impl Default for QteEnd {
    fn default() -> Self {
        QteEnd::None
    }
}

/// Writes and calls of one tick, in the order the original performs them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct QteOut {
    /// Spawn the effect `0x20020` (`FUN_004039A0(6, ..)` and friends).
    pub spawn_effect: bool,
    pub set_13ac: bool,
    pub set_10c4: bool,
    pub set_10bc: bool,
    pub set_10c0: bool,
    pub set_13e0: bool,
    pub set_1110: bool,
    pub set_13e4: bool,
    pub set_13d4: bool,
    pub set_13d8: bool,
    pub end: QteEnd,
}

/// What differs between the generic holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QteSpec {
    /// Next action when the hold goes on.
    pub go: u32,
    /// Buttons that cancel (`0xB0`, or `0x70` for the long one).
    pub cancel_mask: u8,
    /// Button that starts the hold (`0x40`, or `0x80`).
    pub go_bit: u8,
    /// Whether the motion flag `0x33` spawns the prompt effect.
    pub effect: bool,
    /// Extra bit of `DAT_01B7B910` the hold also needs.
    pub gate: Option<u32>,
    /// When the motion ends without the button: request the wait with the
    /// flags `+0x13E4` and `+0x13E0` set, instead of aborting.
    pub finish_to_wait: bool,
    /// Whether `+0x1110` is set on every finished held tick (otherwise only
    /// when the hold goes on).
    pub held_sets_1110_always: bool,
}

/// The five generic holds.
pub const HOLD_432570: QteSpec = QteSpec {
    go: 0x7000E,
    cancel_mask: 0xB0,
    go_bit: 0x40,
    effect: true,
    gate: None,
    finish_to_wait: false,
    held_sets_1110_always: true,
};
pub const HOLD_4326A0: QteSpec = QteSpec { go: 0x70011, ..HOLD_432570 };
pub const HOLD_4329F0: QteSpec =
    QteSpec { go: 0x70017, cancel_mask: 0x70, go_bit: 0x80, effect: false, ..HOLD_432570 };
pub const HOLD_432AB0: QteSpec =
    QteSpec { go: 0x7001D, gate: Some(0x20000), held_sets_1110_always: false, ..HOLD_432570 };
pub const HOLD_432BD0: QteSpec = QteSpec {
    go: 0x70021,
    gate: Some(0x10000),
    finish_to_wait: true,
    held_sets_1110_always: false,
    ..HOLD_432570
};

/// Effect and `+0x10C4` bookkeeping shared by the not-yet-held half.
fn prelude(i: &QteIn, effect: bool, o: &mut QteOut) {
    if effect && i.flag33 && !i.v13ac {
        o.spawn_effect = true;
        o.set_13ac = true;
    }
    if i.flag30 {
        o.set_10c4 = true;
    }
}

/// Original: 0x00432570, 0x004326A0, 0x004329F0, 0x00432AB0 and 0x00432BD0.
pub fn think_hold(spec: &QteSpec, i: &QteIn) -> QteOut {
    let mut o = QteOut::default();
    if i.step <= 0 {
        return o;
    }
    if !i.held {
        prelude(i, spec.effect, &mut o);
        if i.buttons & spec.cancel_mask != 0 {
            o.end = QteEnd::Abort;
            return o;
        }
        let pressed = if spec.go_bit == 0x80 { i.buttons & 0x80 != 0 } else { i.buttons & 0x40 != 0 };
        if pressed {
            if spec.gate.map_or(true, |g| i.bits & g != 0) {
                o.set_10bc = true;
                o.set_10c0 = true;
                o.set_13e0 = true;
                o.end = QteEnd::Request(spec.go);
            } else {
                o.end = QteEnd::Abort;
            }
        } else if i.finished {
            if spec.finish_to_wait {
                o.set_13e4 = true;
                o.set_13e0 = true;
                o.end = QteEnd::Request(super::events::BATTLE_WAIT);
            } else {
                o.end = QteEnd::Abort;
            }
        }
        return o;
    }
    if !i.finished {
        return o;
    }
    o.set_13e0 = true;
    if spec.held_sets_1110_always {
        o.set_1110 = true;
    }
    if i.v10c0 {
        o.set_1110 = true;
        o.end = QteEnd::Request(spec.go);
    } else {
        o.end = QteEnd::Abort;
    }
    o
}

/// Extra state of the random hold.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Qte4327d0In {
    pub base: QteIn,
    /// `+0x1200`: wall run.
    pub wall: bool,
    /// `+0x58`.
    pub v58: f32,
    /// `+0x13D4`.
    pub v13d4: bool,
    /// `+0x13D8`.
    pub v13d8: bool,
}

/// Original: 0x004327D0. Starting the hold draws `rand(0, 4)` (forced to 4
/// during a wall run with `|+0x58| >= 5`); 0 or 1 asks for `0x7001B`, 2 or 3
/// for `0x7001F` (each once, then `0x70014`), anything else `0x70014`. The
/// held half draws the same way without the wall override.
pub fn think_4327d0(i: &Qte4327d0In, mut rand: impl FnMut(i32, i32) -> i32) -> QteOut {
    let b = &i.base;
    let mut o = QteOut::default();
    if b.step <= 0 {
        return o;
    }
    let roll;
    if !b.held {
        prelude(b, true, &mut o);
        if b.buttons & 0xB0 != 0 {
            o.end = QteEnd::Abort;
            return o;
        }
        if b.buttons & 0x40 == 0 {
            if b.finished {
                o.end = QteEnd::Abort;
            }
            return o;
        }
        o.set_10bc = true;
        o.set_10c0 = true;
        o.set_13e0 = true;
        let mut r = rand(0, 4);
        if i.wall && (i.v58 >= 5.0 || i.v58 <= -5.0) {
            r = 4;
        }
        roll = r;
    } else {
        if !b.finished {
            return o;
        }
        o.set_13e0 = true;
        if !b.v10c0 {
            o.end = QteEnd::Abort;
            return o;
        }
        o.set_10bc = true;
        o.set_1110 = true;
        roll = rand(0, 4);
    }
    let free = !i.v13d4 && !i.v13d8;
    o.end = match roll {
        0 | 1 if free => {
            o.set_13d4 = true;
            QteEnd::Request(0x7001B)
        }
        2 | 3 if free => {
            o.set_13d8 = true;
            QteEnd::Request(0x7001F)
        }
        _ => QteEnd::Request(0x70014),
    };
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> QteIn {
        QteIn { step: 1, ..Default::default() }
    }

    #[test]
    fn cancel_button_aborts() {
        let i = QteIn { buttons: 0x10, ..input() };
        assert_eq!(think_hold(&HOLD_432570, &i).end, QteEnd::Abort);
        assert_eq!(think_hold(&HOLD_4329F0, &i).end, QteEnd::Abort);
        assert_eq!(think_hold(&HOLD_432570, &QteIn { step: 0, ..i }).end, QteEnd::None);
    }

    #[test]
    fn go_button_starts_hold() {
        let i = QteIn { buttons: 0x40, ..input() };
        let o = think_hold(&HOLD_432570, &i);
        assert_eq!(o.end, QteEnd::Request(0x7000E));
        assert!(o.set_10bc && o.set_10c0 && o.set_13e0);
        // The gated hold falls back to the reset without its extra bit.
        assert_eq!(think_hold(&HOLD_432AB0, &i).end, QteEnd::Abort);
        let j = QteIn { bits: 0x20000, ..i };
        assert_eq!(think_hold(&HOLD_432AB0, &j).end, QteEnd::Request(0x7001D));
        let k = QteIn { buttons: 0x80, ..input() };
        assert_eq!(think_hold(&HOLD_4329F0, &k).end, QteEnd::Request(0x70017));
    }

    #[test]
    fn finish_paths() {
        let i = QteIn { finished: true, ..input() };
        assert_eq!(think_hold(&HOLD_432570, &i).end, QteEnd::Abort);
        let o = think_hold(&HOLD_432BD0, &i);
        assert_eq!(o.end, QteEnd::Request(0x20000));
        assert!(o.set_13e4 && o.set_13e0);
        let held = QteIn { held: true, finished: true, v10c0: true, ..input() };
        let o = think_hold(&HOLD_432AB0, &held);
        assert_eq!(o.end, QteEnd::Request(0x7001D));
        assert!(o.set_1110);
        let held = QteIn { v10c0: false, ..held };
        assert_eq!(think_hold(&HOLD_432AB0, &held).end, QteEnd::Abort);
    }

    #[test]
    fn random_hold_dispatch() {
        let base = QteIn { buttons: 0x40, ..input() };
        let i = Qte4327d0In { base, ..Default::default() };
        assert_eq!(think_4327d0(&i, |_, _| 1).end, QteEnd::Request(0x7001B));
        assert_eq!(think_4327d0(&i, |_, _| 3).end, QteEnd::Request(0x7001F));
        assert_eq!(think_4327d0(&i, |_, _| 4).end, QteEnd::Request(0x70014));
        let used = Qte4327d0In { v13d4: true, ..i };
        assert_eq!(think_4327d0(&used, |_, _| 0).end, QteEnd::Request(0x70014));
        let wall = Qte4327d0In { wall: true, v58: 6.0, ..i };
        assert_eq!(think_4327d0(&wall, |_, _| 0).end, QteEnd::Request(0x70014));
    }
}
