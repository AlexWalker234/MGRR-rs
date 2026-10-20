//! Input: the game's virtual pad, its PC key config, XInput layout, and
//! deterministic input scripts.
//!
//! The original polls every device once per frame in the pad update
//! (`0x00A1E8A0`): XInput pads become a 12-dword pad block (`0x00DDAAC0`:
//! held / pressed / released / repeat bits, sticks scaled to ±1000 with a
//! radial dead zone of 200 and a digital threshold of 600, triggers at 1000 /
//! 50 / 100), then the keyboard and mouse are merged into pad 0
//! (`0x00A1D9E0`): W/S/A/D push the left stick to ±1000 (±500 while the walk
//! key is held), each bound action key sets the pad bit of its action
//! (`0x00B79F30`), the mouse moves the right stick by 100 per pixel. The
//! default key config is `0x009C42F0` (see `docs/player.md`); the player then
//! tests its action masks (`0x00B79E20`) on the pad block (`0x00A9A4C0`).
//!
//! Bevy updates `ButtonInput` once per rendered frame while the game logic
//! runs in the 60 Hz fixed step, so device state is gathered every frame
//! (`PreUpdate`) and turned into exactly one pad block per tick
//! (`GameSet::Input`). With `--input-script` the devices are ignored and the
//! script drives the pad (deterministic captures); `--record-input` writes
//! what was played in the same format.

use crate::cli::Cli;
use crate::game::{AppState, GameClock, GameSet};
use anyhow::{bail, Context as ContextExt, Result};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::input::InputSystems;
use bevy::prelude::*;
use std::collections::BTreeSet;
use std::io::Write;

/// Menu actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAction {
    /// Any key or button (title: PRESS ANY KEY).
    Any,
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Cancel,
    /// Esc / pad Start in game: the pause menu.
    Pause,
    /// Pad Back: quit (dev).
    Quit,
    /// DEVIATION (temporary): Enter / pad Back skips the current movie or
    /// in-engine event straight away, because the event pause menu's UI
    /// (`cEventPauseMenu`) is not drawn yet. Remove once that menu is.
    SkipCutscene,
}

/// Virtual pad bits (XInput → pad block, `0x00DD9BF0` / `0x00DDAAC0`).
pub mod pad {
    pub const DPAD_LEFT: u32 = 0x1;
    pub const DPAD_RIGHT: u32 = 0x2;
    pub const DPAD_DOWN: u32 = 0x4;
    pub const DPAD_UP: u32 = 0x8;
    pub const A: u32 = 0x10;
    pub const B: u32 = 0x20;
    pub const X: u32 = 0x40;
    pub const Y: u32 = 0x80;
    pub const START: u32 = 0x100;
    pub const BACK: u32 = 0x200;
    pub const LB: u32 = 0x400;
    pub const LT: u32 = 0x800;
    pub const L3: u32 = 0x1000;
    pub const RB: u32 = 0x2000;
    pub const RT: u32 = 0x4000;
    pub const R3: u32 = 0x8000;
    /// Left stick past the digital threshold (left / right / up / down).
    pub const LS_LEFT: u32 = 0x10000;
    pub const LS_RIGHT: u32 = 0x20000;
    pub const LS_UP: u32 = 0x40000;
    pub const LS_DOWN: u32 = 0x80000;
    /// Right stick past the digital threshold (`0x00DDAAC0`; the keyboard and
    /// mouse path `0x00A1D9E0` sets the same group, see `pad_from_raw`):
    /// left / right are the flick bits `0x00B856E0` reads as `+0xCFC`
    /// `0x100000` / `0x200000` to switch the lock-on target.
    pub const RS_LEFT: u32 = 0x10_0000;
    pub const RS_RIGHT: u32 = 0x20_0000;
    pub const RS_UP: u32 = 0x40_0000;
    pub const RS_DOWN: u32 = 0x80_0000;
}

/// Raiden's action masks on the pad block (`0x00B79E20`, control type 0).
pub mod action {
    use super::pad;
    /// `+0xE18` jump.
    pub const JUMP: u32 = pad::A;
    /// `+0xE20` light attack.
    pub const LIGHT_ATTACK: u32 = pad::X;
    /// `+0xE24` strong attack.
    pub const STRONG_ATTACK: u32 = pad::Y;
    /// `+0xE38` Zandatsu / grab / interact.
    pub const INTERACT: u32 = pad::B;
    /// `+0xE50` Blade Mode (hold).
    pub const BLADE_MODE: u32 = pad::LT;
    /// `+0xE48` Ninja Run (hold).
    pub const NINJA_RUN: u32 = pad::RT;
    /// `+0xE3C` sub-weapon (the custom-weapon stance, held; key config entry 13).
    pub const SUB_WEAPON: u32 = pad::LB;
    /// `+0xE08` lock-on (a press toggles `+0xE0C`, `0x00B93790`; key config
    /// entry 12; the pad layouts 2 / 3 swap LB and RB, `0x00B79E20`).
    pub const LOCK_ON: u32 = pad::RB;
    /// `+0xE58` use item.
    pub const ITEM: u32 = pad::DPAD_DOWN;
    pub const CAMERA_RESET: u32 = pad::R3;
}

/// Pad scaling (`0x00A1D860`: `Pad_setStickParams(1000, 200, 600)` for the
/// sticks, `(1000, 50, 100)` for the triggers).
/// Original: 0x00A1D860 (input init: stick parameters)
pub const STICK_SCALE: f32 = 1000.0;
pub const STICK_DEADZONE: f32 = 200.0;
pub const STICK_DIGITAL: f32 = 600.0;
pub const TRIGGER_DIGITAL: f32 = 100.0;
/// Keyboard stick value; with the walk key held (`0x00A1D9E0`).
pub const KEY_STICK: f32 = 1000.0;
pub const KEY_STICK_WALK: f32 = 500.0;
/// Mouse pixels → right-stick units.
pub const MOUSE_TO_STICK: f32 = 100.0;

/// A key of the default PC key config (`0x009C42F0`, VK-style codes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    W,
    S,
    A,
    D,
    Tab,
    Space,
    Lmb,
    Rmb,
    Mmb,
    Shift,
    Ctrl,
    F,
    R,
    E,
    C,
    Q,
    D1,
    D2,
    D3,
    Esc,
    X,
    Z,
}

impl Key {
    pub const ALL: [Key; 22] = [
        Key::W,
        Key::S,
        Key::A,
        Key::D,
        Key::Tab,
        Key::Space,
        Key::Lmb,
        Key::Rmb,
        Key::Mmb,
        Key::Shift,
        Key::Ctrl,
        Key::F,
        Key::R,
        Key::E,
        Key::C,
        Key::Q,
        Key::D1,
        Key::D2,
        Key::D3,
        Key::Esc,
        Key::X,
        Key::Z,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Key::W => "W",
            Key::S => "S",
            Key::A => "A",
            Key::D => "D",
            Key::Tab => "Tab",
            Key::Space => "Space",
            Key::Lmb => "LMB",
            Key::Rmb => "RMB",
            Key::Mmb => "MMB",
            Key::Shift => "Shift",
            Key::Ctrl => "Ctrl",
            Key::F => "F",
            Key::R => "R",
            Key::E => "E",
            Key::C => "C",
            Key::Q => "Q",
            Key::D1 => "1",
            Key::D2 => "2",
            Key::D3 => "3",
            Key::Esc => "Esc",
            Key::X => "X",
            Key::Z => "Z",
        }
    }

    pub fn parse(s: &str) -> Option<Key> {
        Key::ALL.iter().copied().find(|k| k.name().eq_ignore_ascii_case(s))
    }

    /// The pad bit this key's action sets (key config index → `0x00B79F30`).
    /// W/S/A/D and the walk key drive the stick instead; R (Ripper Mode), X
    /// (execution) and Z (Defensive Offense) are handled by the player
    /// directly in the game and have no pad bit here.
    pub fn pad_bit(self) -> u32 {
        match self {
            Key::Space => action::JUMP,
            Key::Lmb => action::LIGHT_ATTACK,
            Key::Rmb => action::STRONG_ATTACK,
            Key::Shift => action::BLADE_MODE,
            Key::Ctrl => action::NINJA_RUN,
            Key::F => action::INTERACT,
            Key::E => action::LOCK_ON,
            Key::C => action::SUB_WEAPON,
            Key::Q => action::ITEM,
            Key::D1 => pad::DPAD_UP,
            Key::D2 => pad::DPAD_LEFT,
            Key::D3 => pad::BACK,
            Key::Esc => pad::START,
            Key::Mmb => action::CAMERA_RESET,
            _ => 0,
        }
    }

    fn held(self, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>) -> bool {
        let k = |c: &[KeyCode]| c.iter().any(|c| keys.pressed(*c));
        match self {
            Key::W => k(&[KeyCode::KeyW]),
            Key::S => k(&[KeyCode::KeyS]),
            Key::A => k(&[KeyCode::KeyA]),
            Key::D => k(&[KeyCode::KeyD]),
            Key::Tab => k(&[KeyCode::Tab]),
            Key::Space => k(&[KeyCode::Space]),
            Key::Lmb => mouse.pressed(MouseButton::Left),
            Key::Rmb => mouse.pressed(MouseButton::Right),
            Key::Mmb => mouse.pressed(MouseButton::Middle),
            Key::Shift => k(&[KeyCode::ShiftLeft, KeyCode::ShiftRight]),
            Key::Ctrl => k(&[KeyCode::ControlLeft, KeyCode::ControlRight]),
            Key::F => k(&[KeyCode::KeyF]),
            Key::R => k(&[KeyCode::KeyR]),
            Key::E => k(&[KeyCode::KeyE]),
            Key::C => k(&[KeyCode::KeyC]),
            Key::Q => k(&[KeyCode::KeyQ]),
            Key::D1 => k(&[KeyCode::Digit1]),
            Key::D2 => k(&[KeyCode::Digit2]),
            Key::D3 => k(&[KeyCode::Digit3]),
            Key::Esc => k(&[KeyCode::Escape]),
            Key::X => k(&[KeyCode::KeyX]),
            Key::Z => k(&[KeyCode::KeyZ]),
        }
    }
}

/// Device state of one tick, before it becomes a pad block: what an input
/// script line describes and what the recorder writes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RawInput {
    pub keys: BTreeSet<Key>,
    /// Gamepad buttons (pad bits).
    pub buttons: u32,
    /// Mouse movement this tick (pixels).
    pub mouse: Vec2,
    /// Left / right stick overrides in pad units (±1000, +y = down).
    pub stick: Option<Vec2>,
    pub cam_stick: Option<Vec2>,
}

/// The pad block of the current tick (`DAT_01B7B910`, as the player copies
/// it to `+0xCF8`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PadState {
    pub held: u32,
    pub pressed: u32,
    pub released: u32,
    /// Left stick, ±1000, +y = down (the pad block's convention).
    pub left: Vec2,
    /// Right stick (camera), ±1000 from the pad, unbounded from the mouse.
    pub right: Vec2,
    /// Keys without pad bits (R, X, Z) held / pressed this tick.
    pub extra_held: u32,
    pub extra_pressed: u32,
    /// The input came from a mouse (camera speed differs from a stick).
    pub mouse_camera: bool,
    /// The mouse's stick value of this tick (x, y in pad units): the exe
    /// keeps it (`DAT_01B7B868` / `+0x6C`) to compare the next tick's against.
    pub mouse_stick: Vec2,
}

impl PadState {
    pub const EXTRA_RIPPER: u32 = 1;
    pub const EXTRA_EXECUTION: u32 = 2;
    pub const EXTRA_DEFENSIVE: u32 = 4;

    pub fn held(&self, mask: u32) -> bool {
        self.held & mask != 0
    }
    pub fn pressed(&self, mask: u32) -> bool {
        self.pressed & mask != 0
    }
    /// Squared stick length (`+0xD28`).
    pub fn stick_len2(&self) -> f32 {
        self.left.length_squared()
    }
}

/// `pad_from_raw` without the previous tick's mouse value (tests, tools).
pub fn pad_from_raw(raw: &RawInput, prev_held: u32, pressed_keys: &BTreeSet<Key>) -> PadState {
    pad_from_raw_prev(raw, prev_held, Vec2::ZERO, pressed_keys)
}

/// Converts a tick's devices into the pad block (`0x00A1D9E0` for the
/// keyboard and mouse; `0x00DDAAC0` for the pad sticks).
///
/// The right-stick digital bits (`pad::RS_*`, the flicks):
///
/// * the pad stick (`0x00DDAAC0`): past ±600 per axis, as the left stick's;
/// * the keyboard (`0x00A1D9E0`, normal mode): W / S / A / D set the *right*
///   group (`RS_UP` / `RS_DOWN` / `RS_LEFT` / `RS_RIGHT`) while their value
///   goes into the left stick, as the exe's masks do in the mode where the
///   mouse is not the aim (the aim mode, `DAT_01B77E30` 1 / 3 with the aim
///   key, uses the other group and is not modelled);
/// * the mouse: while the window has the focus, an axis whose magnitude is
///   larger than the previous tick's sets its bit by the sign (x >= 0 right;
///   y >= 0 `RS_UP`, y < 0 `RS_DOWN`: the exe's y is the other way round),
///   so a flick raises the bit on the frames its speed grows.
/// Original: 0x00A1D9E0 (keyboard / mouse → pad), 0x00A1E8A0 (pad update)
pub fn pad_from_raw_prev(raw: &RawInput, prev_held: u32, prev_mouse: Vec2, pressed_keys: &BTreeSet<Key>) -> PadState {
    let mut held = raw.buttons;
    let mut extra_held = 0;
    let mut extra_pressed = 0;
    for k in &raw.keys {
        held |= k.pad_bit();
        extra_held |= extra_bit(*k);
    }
    for k in pressed_keys {
        extra_pressed |= extra_bit(*k);
    }
    // Keyboard stick: W up (-y), S down, A left, D right (A wins over D only
    // when D is not held, as the exe tests D first then A without D).
    let amount = if raw.keys.contains(&Key::Tab) { KEY_STICK_WALK } else { KEY_STICK };
    let mut kb = Vec2::ZERO;
    if raw.keys.contains(&Key::W) {
        kb.y = -amount;
    } else if raw.keys.contains(&Key::S) {
        kb.y = amount;
    }
    if raw.keys.contains(&Key::D) && !raw.keys.contains(&Key::A) {
        kb.x = amount;
    } else if raw.keys.contains(&Key::A) {
        kb.x = -amount;
    }
    let pad_left = raw.stick.unwrap_or(Vec2::ZERO);
    // The pad stick and the keyboard: the larger magnitude per axis wins.
    let left = Vec2::new(if kb.x.abs() > pad_left.x.abs() { kb.x } else { pad_left.x }, if kb.y.abs() > pad_left.y.abs() { kb.y } else { pad_left.y });
    let mouse = raw.mouse * MOUSE_TO_STICK;
    let pad_right = raw.cam_stick.unwrap_or(Vec2::ZERO);
    let right = if mouse.length_squared() > pad_right.length_squared() { mouse } else { pad_right };
    // The right stick's digital bits.
    if pad_right.x <= -STICK_DIGITAL {
        held |= pad::RS_LEFT;
    }
    if pad_right.x >= STICK_DIGITAL {
        held |= pad::RS_RIGHT;
    }
    if pad_right.y <= -STICK_DIGITAL {
        held |= pad::RS_UP;
    }
    if pad_right.y >= STICK_DIGITAL {
        held |= pad::RS_DOWN;
    }
    if kb.x < 0.0 {
        held |= pad::RS_LEFT;
    } else if kb.x > 0.0 {
        held |= pad::RS_RIGHT;
    }
    if kb.y < 0.0 {
        held |= pad::RS_UP;
    } else if kb.y > 0.0 {
        held |= pad::RS_DOWN;
    }
    if mouse.x.abs() > prev_mouse.x.abs() {
        held |= if mouse.x >= 0.0 { pad::RS_RIGHT } else { pad::RS_LEFT };
    }
    if mouse.y.abs() > prev_mouse.y.abs() {
        held |= if mouse.y >= 0.0 { pad::RS_UP } else { pad::RS_DOWN };
    }
    // Digital stick directions.
    if left.x <= -STICK_DIGITAL {
        held |= pad::LS_LEFT;
    }
    if left.x >= STICK_DIGITAL {
        held |= pad::LS_RIGHT;
    }
    if left.y <= -STICK_DIGITAL {
        held |= pad::LS_UP;
    }
    if left.y >= STICK_DIGITAL {
        held |= pad::LS_DOWN;
    }
    // Edges; a key tapped between two ticks still counts as pressed.
    let mut pressed = held & !prev_held;
    for k in pressed_keys {
        pressed |= k.pad_bit();
    }
    PadState { held, pressed, released: prev_held & !held, left, right, extra_held, extra_pressed, mouse_camera: mouse.length_squared() > 0.0, mouse_stick: mouse }
}

fn extra_bit(k: Key) -> u32 {
    match k {
        Key::R => PadState::EXTRA_RIPPER,
        Key::X => PadState::EXTRA_EXECUTION,
        Key::Z => PadState::EXTRA_DEFENSIVE,
        _ => 0,
    }
}

/// Applies the pad's radial dead zone and scale to a Bevy stick (±1, +y up).
pub fn stick_from_gamepad(v: Vec2) -> Vec2 {
    let s = Vec2::new(v.x, -v.y) * STICK_SCALE;
    if s.length_squared() < STICK_DEADZONE * STICK_DEADZONE {
        Vec2::ZERO
    } else {
        s
    }
}

// --- Input scripts ---------------------------------------------------------

/// One line of an input script: items active over `[from, to)` ticks.
#[derive(Debug, Clone, PartialEq)]
struct ScriptLine {
    from: u64,
    to: u64,
    keys: Vec<Key>,
    buttons: u32,
    mouse: Option<Vec2>,
    stick: Option<Vec2>,
    cam: Option<Vec2>,
}

/// A deterministic input script (`--input-script`).
///
/// ```text
/// # seconds of stage time; a range holds, a single time is a one-tick tap
/// 0.5-3.0   W
/// 3.0-6.0   W Ctrl            # ninja run
/// 4.2       Space
/// 6.5-7.0   mouse 12 0        # pixels per tick
/// 7.0-8.0   stick 0 -700      # left stick, pad units (+y = down)
/// 8.0-9.0   cam 600 0         # right stick
/// 9.0       pad:X             # gamepad button (A B X Y LB RB LT RT ...)
/// ```
#[derive(Debug, Clone, Default)]
pub struct InputScript {
    lines: Vec<ScriptLine>,
}

fn pad_button(name: &str) -> Option<u32> {
    Some(match name.to_ascii_uppercase().as_str() {
        "A" => pad::A,
        "B" => pad::B,
        "X" => pad::X,
        "Y" => pad::Y,
        "LB" => pad::LB,
        "RB" => pad::RB,
        "LT" => pad::LT,
        "RT" => pad::RT,
        "START" => pad::START,
        "BACK" => pad::BACK,
        "L3" => pad::L3,
        "R3" => pad::R3,
        "UP" => pad::DPAD_UP,
        "DOWN" => pad::DPAD_DOWN,
        "LEFT" => pad::DPAD_LEFT,
        "RIGHT" => pad::DPAD_RIGHT,
        _ => return None,
    })
}

fn pad_button_name(bit: u32) -> &'static str {
    match bit {
        pad::A => "A",
        pad::B => "B",
        pad::X => "X",
        pad::Y => "Y",
        pad::LB => "LB",
        pad::RB => "RB",
        pad::LT => "LT",
        pad::RT => "RT",
        pad::START => "Start",
        pad::BACK => "Back",
        pad::L3 => "L3",
        pad::R3 => "R3",
        pad::DPAD_UP => "Up",
        pad::DPAD_DOWN => "Down",
        pad::DPAD_LEFT => "Left",
        _ => "Right",
    }
}

fn tick_of(s: &str) -> Result<u64> {
    let t: f32 = s.trim().parse().with_context(|| format!("bad time {s:?}"))?;
    if t < 0.0 {
        bail!("negative time {s:?}");
    }
    Ok((t * GameClock::HZ).round() as u64)
}

impl InputScript {
    pub fn parse(text: &str) -> Result<InputScript> {
        // Windows editors / PowerShell may prepend a BOM.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut lines = Vec::new();
        for (no, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let ctx = || format!("input script line {}: {raw:?}", no + 1);
            let mut words = line.split_whitespace();
            let time = words.next().unwrap_or_default();
            let (from, to) = match time.split_once('-') {
                Some((a, b)) => (tick_of(a).with_context(ctx)?, tick_of(b).with_context(ctx)?),
                None => {
                    let t = tick_of(time).with_context(ctx)?;
                    (t, t + 1)
                }
            };
            let mut l = ScriptLine { from, to: to.max(from + 1), keys: Vec::new(), buttons: 0, mouse: None, stick: None, cam: None };
            let rest: Vec<&str> = words.collect();
            let mut i = 0;
            while i < rest.len() {
                let w = rest[i];
                let two = |i: usize| -> Result<Vec2> {
                    let x: f32 = rest.get(i + 1).with_context(ctx)?.parse().with_context(ctx)?;
                    let y: f32 = rest.get(i + 2).with_context(ctx)?.parse().with_context(ctx)?;
                    Ok(Vec2::new(x, y))
                };
                match w.to_ascii_lowercase().as_str() {
                    "mouse" => {
                        l.mouse = Some(two(i)?);
                        i += 3;
                    }
                    "stick" => {
                        l.stick = Some(two(i)?);
                        i += 3;
                    }
                    "cam" => {
                        l.cam = Some(two(i)?);
                        i += 3;
                    }
                    lw if lw.starts_with("pad:") => {
                        l.buttons |= pad_button(&w[4..]).with_context(|| format!("unknown pad button {w:?} ({})", ctx()))?;
                        i += 1;
                    }
                    _ => {
                        l.keys.push(Key::parse(w).with_context(|| format!("unknown key {w:?} ({})", ctx()))?);
                        i += 1;
                    }
                }
            }
            lines.push(l);
        }
        Ok(InputScript { lines })
    }

    pub fn load(path: &std::path::Path) -> Result<InputScript> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        InputScript::parse(&text)
    }

    /// Devices at `tick`.
    pub fn at(&self, tick: u64) -> RawInput {
        let mut r = RawInput::default();
        for l in self.lines.iter().filter(|l| l.from <= tick && tick < l.to) {
            r.keys.extend(l.keys.iter().copied());
            r.buttons |= l.buttons;
            if let Some(m) = l.mouse {
                r.mouse += m;
            }
            if l.stick.is_some() {
                r.stick = l.stick;
            }
            if l.cam.is_some() {
                r.cam_stick = l.cam;
            }
        }
        r
    }

    /// Last tick any line is active.
    pub fn end_tick(&self) -> u64 {
        self.lines.iter().map(|l| l.to).max().unwrap_or(0)
    }
}

/// Writes the devices of each tick as an input script (`--record-input`).
#[derive(Default)]
pub struct InputRecorder {
    path: std::path::PathBuf,
    /// (first tick, state) of the run being recorded.
    run: Option<(u64, String)>,
    out: String,
}

impl InputRecorder {
    pub fn new(path: std::path::PathBuf) -> Self {
        InputRecorder { path, run: None, out: String::from("# recorded by mgrr --record-input (seconds; ranges hold, single times are taps)\n") }
    }

    fn describe(raw: &RawInput) -> String {
        let mut items: Vec<String> = raw.keys.iter().map(|k| k.name().to_string()).collect();
        for b in 0..16 {
            if raw.buttons & (1 << b) != 0 {
                items.push(format!("pad:{}", pad_button_name(1 << b)));
            }
        }
        if raw.mouse != Vec2::ZERO {
            items.push(format!("mouse {} {}", raw.mouse.x.round(), raw.mouse.y.round()));
        }
        if let Some(s) = raw.stick.filter(|s| *s != Vec2::ZERO) {
            items.push(format!("stick {} {}", s.x.round(), s.y.round()));
        }
        if let Some(s) = raw.cam_stick.filter(|s| *s != Vec2::ZERO) {
            items.push(format!("cam {} {}", s.x.round(), s.y.round()));
        }
        items.join(" ")
    }

    pub fn push(&mut self, tick: u64, raw: &RawInput) {
        let d = Self::describe(raw);
        match &self.run {
            Some((_, cur)) if *cur == d => {}
            _ => {
                self.close(tick);
                self.run = Some((tick, d));
            }
        }
    }

    fn close(&mut self, tick: u64) {
        if let Some((from, d)) = self.run.take() {
            if !d.is_empty() {
                let s = |t: u64| format!("{:.4}", t as f32 / GameClock::HZ).trim_end_matches('0').trim_end_matches('.').to_string();
                if tick == from + 1 {
                    self.out.push_str(&format!("{} {d}\n", s(from)));
                } else {
                    self.out.push_str(&format!("{}-{} {d}\n", s(from), s(tick)));
                }
            }
        }
    }

    pub fn finish(&mut self, tick: u64) -> Result<()> {
        self.close(tick);
        let mut f = std::fs::File::create(&self.path).with_context(|| format!("creating {}", self.path.display()))?;
        f.write_all(self.out.as_bytes())?;
        info!("input recorded to {}", self.path.display());
        Ok(())
    }
}

// --- Systems ---------------------------------------------------------------

/// Menu actions gathered since the last fixed tick.
#[derive(Resource, Default)]
pub struct PendingInput {
    actions: Vec<UiAction>,
    /// Left-stick vertical state, for edge detection.
    stick: i8,
    /// Keys that went down since the last tick (taps shorter than a tick).
    keys_pressed: BTreeSet<Key>,
    /// Mouse movement since the last tick.
    mouse: Vec2,
}

/// The actions of the current fixed tick.
#[derive(Resource, Default, Debug)]
pub struct GameInput {
    pub actions: Vec<UiAction>,
    /// The state these frames count in.
    state: Option<AppState>,
    /// Ticks of the fixed step since the state was entered, paused or not.
    pub frames: u64,
    /// `--menu-at` (state, state seconds, action).
    pub script: Vec<(AppState, f32, UiAction)>,
}

/// Parses `--menu-at [title/]seconds:action[+action]` (`up`, `down`,
/// `left`, `right`, `confirm`, `cancel`, `pause`, `any`; seconds of the
/// stage, or of the title with `title/`).
pub fn parse_menu_script(specs: &[String]) -> anyhow::Result<Vec<(AppState, f32, UiAction)>> {
    let mut v = Vec::new();
    for s in specs {
        let (state, s) = match s.strip_prefix("title/") {
            Some(r) => (AppState::Title, r),
            None => (AppState::InGame, s.as_str()),
        };
        let (t, acts) = s.split_once(':').ok_or_else(|| anyhow::anyhow!("--menu-at seconds:action"))?;
        let t: f32 = t.trim().parse()?;
        for a in acts.split('+') {
            v.push((
                state,
                t,
                match a.trim() {
                    "up" => UiAction::Up,
                    "down" => UiAction::Down,
                    "left" => UiAction::Left,
                    "right" => UiAction::Right,
                    "confirm" => UiAction::Confirm,
                    "cancel" => UiAction::Cancel,
                    "pause" => UiAction::Pause,
                    "any" => UiAction::Any,
                    o => anyhow::bail!("--menu-at: unknown action {o}"),
                },
            ));
        }
    }
    Ok(v)
}

impl GameInput {
    pub fn has(&self, a: UiAction) -> bool {
        self.actions.contains(&a)
    }

    /// The tick's menu input (`mgrr-ui` menus and message windows).
    pub fn menu(&self) -> mgrr_ui::title::MenuInput {
        mgrr_ui::title::MenuInput {
            up: self.has(UiAction::Up),
            down: self.has(UiAction::Down),
            left: self.has(UiAction::Left),
            right: self.has(UiAction::Right),
            decide: self.has(UiAction::Confirm),
            cancel: self.has(UiAction::Cancel),
        }
    }
}

/// The player's pad of the current tick, and the script / recorder.
#[derive(Resource, Default)]
pub struct PlayerInput {
    pub pad: PadState,
    pub raw: RawInput,
    pub script: Option<InputScript>,
    pub recorder: Option<InputRecorder>,
    /// Gameplay input is read (false on the title).
    pub enabled: bool,
}

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PendingInput>()
            .init_resource::<GameInput>()
            .init_resource::<PlayerInput>()
            .add_systems(Startup, setup_player_input)
            .add_systems(PreUpdate, gather.after(InputSystems))
            .add_systems(FixedUpdate, hand_over.in_set(GameSet::Input))
            .add_systems(OnEnter(AppState::InGame), |mut p: ResMut<PlayerInput>| {
                p.enabled = true;
                p.pad = PadState::default();
            })
            .add_systems(OnExit(AppState::InGame), finish_recording)
            .add_systems(Update, capture_cursor);
    }
}

/// The game hides the mouse cursor and keeps it in the window while the
/// window has the focus (the camera reads the mouse's raw motion); it comes
/// back when the window loses the focus (Alt+Tab).
fn capture_cursor(mut windows: Query<(&Window, &mut bevy::window::CursorOptions), With<bevy::window::PrimaryWindow>>) {
    for (w, mut c) in &mut windows {
        let (visible, grab) = if w.focused { (false, bevy::window::CursorGrabMode::Confined) } else { (true, bevy::window::CursorGrabMode::None) };
        if c.visible != visible || c.grab_mode != grab {
            c.visible = visible;
            c.grab_mode = grab;
        }
    }
}

fn setup_player_input(cli: Res<Cli>, mut input: ResMut<PlayerInput>, mut menu: ResMut<GameInput>) {
    match parse_menu_script(&cli.menu_at) {
        Ok(s) => menu.script = s,
        Err(e) => error!("{e:#}"),
    }
    if let Some(p) = &cli.input_script {
        match InputScript::load(p) {
            Ok(s) => {
                info!("input script {}: {} lines, ends at {:.2} s", p.display(), s.lines.len(), s.end_tick() as f32 / GameClock::HZ);
                input.script = Some(s);
            }
            Err(e) => error!("input script: {e:#}"),
        }
    }
    if let Some(p) = &cli.record_input {
        input.recorder = Some(InputRecorder::new(p.clone()));
    }
}

fn finish_recording(clock: Res<GameClock>, mut input: ResMut<PlayerInput>) {
    input.enabled = false;
    if let Some(mut r) = input.recorder.take() {
        if let Err(e) = r.finish(clock.tick) {
            error!("{e:#}");
        }
    }
}

/// Flushes the recording when the app exits from the stage.
pub fn flush_recording_on_exit(clock: &GameClock, input: &mut PlayerInput) {
    if let Some(mut r) = input.recorder.take() {
        if let Err(e) = r.finish(clock.tick) {
            error!("{e:#}");
        }
    }
}

fn gather(keys: Res<ButtonInput<KeyCode>>, mouse_buttons: Res<ButtonInput<MouseButton>>, motion: Res<AccumulatedMouseMotion>, pads: Query<&Gamepad>, mut pending: ResMut<PendingInput>) {
    let push = |a: UiAction, p: &mut PendingInput| {
        if !p.actions.contains(&a) {
            p.actions.push(a);
        }
    };
    for k in keys.get_just_pressed() {
        push(UiAction::Any, &mut pending);
        match k {
            KeyCode::ArrowUp | KeyCode::KeyW => push(UiAction::Up, &mut pending),
            KeyCode::ArrowDown | KeyCode::KeyS => push(UiAction::Down, &mut pending),
            KeyCode::ArrowLeft | KeyCode::KeyA => push(UiAction::Left, &mut pending),
            KeyCode::ArrowRight | KeyCode::KeyD => push(UiAction::Right, &mut pending),
            KeyCode::Enter | KeyCode::NumpadEnter => {
                push(UiAction::Confirm, &mut pending);
                push(UiAction::SkipCutscene, &mut pending);
            }
            KeyCode::Space => push(UiAction::Confirm, &mut pending),
            KeyCode::Backspace => push(UiAction::Cancel, &mut pending),
            // The PC build's Esc: cancel in menus, pause in game.
            KeyCode::Escape => {
                push(UiAction::Cancel, &mut pending);
                push(UiAction::Pause, &mut pending);
            }
            _ => {}
        }
    }
    for k in Key::ALL {
        let just = match k {
            Key::Lmb => mouse_buttons.just_pressed(MouseButton::Left),
            Key::Rmb => mouse_buttons.just_pressed(MouseButton::Right),
            Key::Mmb => mouse_buttons.just_pressed(MouseButton::Middle),
            _ => key_just(k, &keys),
        };
        if just {
            pending.keys_pressed.insert(k);
        }
    }
    pending.mouse += motion.delta;
    for pad in &pads {
        for (b, a) in [
            (GamepadButton::South, Some(UiAction::Confirm)),
            (GamepadButton::Start, Some(UiAction::Pause)),
            (GamepadButton::East, Some(UiAction::Cancel)),
            (GamepadButton::DPadUp, Some(UiAction::Up)),
            (GamepadButton::DPadDown, Some(UiAction::Down)),
            (GamepadButton::DPadLeft, Some(UiAction::Left)),
            (GamepadButton::DPadRight, Some(UiAction::Right)),
            (GamepadButton::North, None),
            (GamepadButton::West, None),
            (GamepadButton::Select, Some(UiAction::Quit)),
        ] {
            if pad.just_pressed(b) {
                push(UiAction::Any, &mut pending);
                if let Some(a) = a {
                    push(a, &mut pending);
                }
                // Start also confirms on the title (PRESS START).
                if b == GamepadButton::Start {
                    push(UiAction::Confirm, &mut pending);
                }
                if b == GamepadButton::Select {
                    push(UiAction::SkipCutscene, &mut pending);
                }
            }
        }
        // Stick flicks move the menu cursor.
        let y = pad.left_stick().y;
        let s = if y > 0.6 { 1 } else if y < -0.6 { -1 } else { 0 };
        if s != pending.stick {
            if s > 0 {
                push(UiAction::Up, &mut pending);
            } else if s < 0 {
                push(UiAction::Down, &mut pending);
            }
            pending.stick = s;
        }
    }
}

fn key_just(k: Key, keys: &ButtonInput<KeyCode>) -> bool {
    let codes: &[KeyCode] = match k {
        Key::W => &[KeyCode::KeyW],
        Key::S => &[KeyCode::KeyS],
        Key::A => &[KeyCode::KeyA],
        Key::D => &[KeyCode::KeyD],
        Key::Tab => &[KeyCode::Tab],
        Key::Space => &[KeyCode::Space],
        Key::Shift => &[KeyCode::ShiftLeft, KeyCode::ShiftRight],
        Key::Ctrl => &[KeyCode::ControlLeft, KeyCode::ControlRight],
        Key::F => &[KeyCode::KeyF],
        Key::R => &[KeyCode::KeyR],
        Key::E => &[KeyCode::KeyE],
        Key::C => &[KeyCode::KeyC],
        Key::Q => &[KeyCode::KeyQ],
        Key::D1 => &[KeyCode::Digit1],
        Key::D2 => &[KeyCode::Digit2],
        Key::D3 => &[KeyCode::Digit3],
        Key::Esc => &[KeyCode::Escape],
        Key::X => &[KeyCode::KeyX],
        Key::Z => &[KeyCode::KeyZ],
        Key::Lmb | Key::Rmb | Key::Mmb => &[],
    };
    codes.iter().any(|c| keys.just_pressed(*c))
}

/// XInput-style pad bits of a Bevy gamepad (`0x00DD9BF0` layout).
fn gamepad_bits(p: &Gamepad) -> u32 {
    let mut bits = 0;
    for (b, bit) in [
        (GamepadButton::DPadLeft, pad::DPAD_LEFT),
        (GamepadButton::DPadRight, pad::DPAD_RIGHT),
        (GamepadButton::DPadDown, pad::DPAD_DOWN),
        (GamepadButton::DPadUp, pad::DPAD_UP),
        (GamepadButton::South, pad::A),
        (GamepadButton::East, pad::B),
        (GamepadButton::West, pad::X),
        (GamepadButton::North, pad::Y),
        (GamepadButton::Start, pad::START),
        (GamepadButton::Select, pad::BACK),
        (GamepadButton::LeftTrigger, pad::LB),
        (GamepadButton::LeftThumb, pad::L3),
        (GamepadButton::RightTrigger, pad::RB),
        (GamepadButton::RightThumb, pad::R3),
    ] {
        if p.pressed(b) {
            bits |= bit;
        }
    }
    // Triggers are analog: digital past 100 of 1000.
    if p.get(GamepadButton::LeftTrigger2).unwrap_or(0.0) * STICK_SCALE > TRIGGER_DIGITAL {
        bits |= pad::LT;
    }
    if p.get(GamepadButton::RightTrigger2).unwrap_or(0.0) * STICK_SCALE > TRIGGER_DIGITAL {
        bits |= pad::RT;
    }
    bits
}

#[allow(clippy::too_many_arguments)]
fn hand_over(
    clock: Res<GameClock>,
    state: Res<State<AppState>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    pads: Query<&Gamepad>,
    mut pending: ResMut<PendingInput>,
    mut input: ResMut<GameInput>,
    mut player: ResMut<PlayerInput>,
) {
    input.actions = std::mem::take(&mut pending.actions);
    // Menu frames of the state (they run while the game is paused) and the
    // scripted menu input of captures (`--menu-at`).
    if input.state != Some(*state.get()) {
        input.state = Some(*state.get());
        input.frames = 0;
    } else {
        input.frames += 1;
    }
    let (f0, f1) = (input.frames as f32 / GameClock::HZ, (input.frames + 1) as f32 / GameClock::HZ);
    let st = *state.get();
    let scripted: Vec<UiAction> = input.script.iter().filter(|(s, t, _)| *s == st && *t >= f0 - 1e-4 && *t < f1 - 1e-4).map(|(_, _, a)| *a).collect();
    input.actions.extend(scripted);
    let mouse = std::mem::take(&mut pending.mouse);
    let pressed_keys = std::mem::take(&mut pending.keys_pressed);
    if *state.get() != AppState::InGame || !player.enabled {
        player.pad = PadState::default();
        return;
    }
    let tick = clock.tick;
    let (raw, pressed_keys) = if let Some(script) = &player.script {
        let raw = script.at(tick);
        let prev = if tick > 0 { script.at(tick - 1).keys } else { BTreeSet::new() };
        let pressed: BTreeSet<Key> = raw.keys.difference(&prev).copied().collect();
        (raw, pressed)
    } else {
        let mut raw = RawInput { mouse, ..Default::default() };
        for k in Key::ALL {
            if k.held(&keys, &mouse_buttons) {
                raw.keys.insert(k);
            }
        }
        if let Some(p) = pads.iter().next() {
            raw.buttons = gamepad_bits(p);
            let l = stick_from_gamepad(p.left_stick());
            let r = stick_from_gamepad(p.right_stick());
            raw.stick = (l != Vec2::ZERO).then_some(l);
            raw.cam_stick = (r != Vec2::ZERO).then_some(r);
        }
        (raw, pressed_keys)
    };
    let (prev, prev_mouse) = (player.pad.held, player.pad.mouse_stick);
    player.pad = pad_from_raw_prev(&raw, prev, prev_mouse, &pressed_keys);
    if let Some(r) = player.recorder.as_mut() {
        r.push(tick, &raw);
    }
    player.raw = raw;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pc_execution_is_a_press_not_a_hold_repeat() {
        let raw = RawInput { keys: BTreeSet::from([Key::X]), ..Default::default() };
        let pressed = pad_from_raw(&raw, 0, &BTreeSet::from([Key::X]));
        assert_ne!(pressed.extra_pressed & PadState::EXTRA_EXECUTION, 0);
        let held = pad_from_raw(&raw, pressed.held, &BTreeSet::new());
        assert_eq!(held.extra_pressed & PadState::EXTRA_EXECUTION, 0);
        assert_ne!(held.extra_held & PadState::EXTRA_EXECUTION, 0);
    }

    #[test]
    fn script_parses_and_plays() {
        let s = InputScript::parse(
            "# demo\n0.5-1.0 W Ctrl\n0.75 Space\n1.0-1.1 mouse 10 -2\n2.0-3.0 stick 0 -700 # comment\n3.0 pad:x\n",
        )
        .unwrap();
        assert_eq!(s.lines.len(), 5);
        let r = s.at(30);
        assert!(r.keys.contains(&Key::W) && r.keys.contains(&Key::Ctrl));
        assert!(s.at(45).keys.contains(&Key::Space));
        assert!(!s.at(46).keys.contains(&Key::Space));
        assert_eq!(s.at(60).mouse, Vec2::new(10.0, -2.0));
        assert_eq!(s.at(150).stick, Some(Vec2::new(0.0, -700.0)));
        assert_eq!(s.at(180).buttons, pad::X);
        assert_eq!(s.end_tick(), 181);
        assert!(InputScript::parse("1.0 Nope").is_err());
    }

    #[test]
    fn keyboard_becomes_pad() {
        let mut raw = RawInput::default();
        raw.keys.insert(Key::W);
        raw.keys.insert(Key::Ctrl);
        raw.keys.insert(Key::Lmb);
        let p = pad_from_raw(&raw, 0, &BTreeSet::new());
        assert_eq!(p.left, Vec2::new(0.0, -1000.0));
        assert!(p.held(action::NINJA_RUN) && p.pressed(action::LIGHT_ATTACK));
        assert!(p.held(pad::LS_UP));
        // Walk key halves the stick; held bits are not pressed again.
        raw.keys.insert(Key::Tab);
        let q = pad_from_raw(&raw, p.held, &BTreeSet::new());
        assert_eq!(q.left.y, -500.0);
        assert!(!q.pressed(action::LIGHT_ATTACK));
        // Mouse: 100 stick units per pixel.
        raw.mouse = Vec2::new(3.0, 0.0);
        assert_eq!(pad_from_raw(&raw, 0, &BTreeSet::new()).right.x, 300.0);
    }

    #[test]
    fn right_stick_flicks_set_the_target_switch_bits() {
        // The pad's right stick past 600: held bits, one press on the edge.
        let mut raw = RawInput::default();
        raw.cam_stick = Some(Vec2::new(-800.0, 0.0));
        let a = pad_from_raw(&raw, 0, &BTreeSet::new());
        assert!(a.pressed(pad::RS_LEFT) && !a.pressed(pad::RS_RIGHT));
        let b = pad_from_raw(&raw, a.held, &BTreeSet::new());
        assert!(b.held(pad::RS_LEFT) && !b.pressed(pad::RS_LEFT));
        raw.cam_stick = Some(Vec2::new(500.0, 0.0));
        assert_eq!(pad_from_raw(&raw, 0, &BTreeSet::new()).held & (pad::RS_LEFT | pad::RS_RIGHT), 0);
        // The mouse: the bit rises when the speed on the axis grows.
        let mut raw = RawInput::default();
        raw.mouse = Vec2::new(3.0, 0.0);
        let m1 = pad_from_raw_prev(&raw, 0, Vec2::ZERO, &BTreeSet::new());
        assert!(m1.pressed(pad::RS_RIGHT));
        assert_eq!(m1.mouse_stick, Vec2::new(300.0, 0.0));
        let m2 = pad_from_raw_prev(&raw, m1.held, m1.mouse_stick, &BTreeSet::new());
        assert!(!m2.held(pad::RS_RIGHT)); // same speed: no bit
        raw.mouse = Vec2::new(-5.0, 0.0);
        assert!(pad_from_raw_prev(&raw, m2.held, m2.mouse_stick, &BTreeSet::new()).pressed(pad::RS_LEFT));
        // Keyboard A / D (the exe's masks put them in the right group).
        let mut raw = RawInput::default();
        raw.keys.insert(Key::D);
        assert!(pad_from_raw(&raw, 0, &BTreeSet::new()).pressed(pad::RS_RIGHT));
    }

    #[test]
    fn recorder_round_trips() {
        let mut rec = InputRecorder::new(std::path::PathBuf::new());
        let mut a = RawInput::default();
        a.keys.insert(Key::W);
        for t in 0..30 {
            rec.push(t, &a);
        }
        let mut b = a.clone();
        b.keys.insert(Key::Space);
        rec.push(30, &b);
        for t in 31..40 {
            rec.push(t, &a);
        }
        rec.push(40, &RawInput::default());
        rec.close(41);
        let s = InputScript::parse(&rec.out).unwrap();
        for t in 0..41 {
            let want = if t == 30 { &b } else if t < 40 { &a } else { &RawInput::default() };
            assert_eq!(&s.at(t).keys, &want.keys, "tick {t}");
        }
    }
}
