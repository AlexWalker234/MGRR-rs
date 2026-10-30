//! The engine's low-level pad / mouse device layer (`0x00DD9800..0x00DDB430`,
//! `0x00DFD140`): XInput pads read into 0x38-byte device records
//! (`DAT_01DD05F0`, four of them), converted into the 0x30-byte engine pad
//! records the main loop's pad update (`0x00A1E8A0`) consumes, the vibration
//! blend, and the mouse record. The keyboard half is in `keyboard.rs`.
//!
//! The OS calls (`XInputGetState` / `XInputSetState`, the window-active test
//! `0x00DF8590`, the cursor move) are closures; the values are the exe's.

/// XInput button bits (`XINPUT_GAMEPAD_*`).
pub mod xbtn {
    pub const DPAD_UP: u16 = 0x0001;
    pub const DPAD_DOWN: u16 = 0x0002;
    pub const DPAD_LEFT: u16 = 0x0004;
    pub const DPAD_RIGHT: u16 = 0x0008;
    pub const START: u16 = 0x0010;
    pub const BACK: u16 = 0x0020;
    pub const LTHUMB: u16 = 0x0040;
    pub const RTHUMB: u16 = 0x0080;
    pub const LSHOULDER: u16 = 0x0100;
    pub const RSHOULDER: u16 = 0x0200;
    pub const A: u16 = 0x1000;
    pub const B: u16 = 0x2000;
    pub const X: u16 = 0x4000;
    pub const Y: u16 = 0x8000;
}

/// `XINPUT_STATE` as stored at `+0x00` of a device record.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct XInputState {
    pub packet: u32,
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub lx: i16,
    pub ly: i16,
    pub rx: i16,
    pub ry: i16,
}

/// One 0x38-byte pad device record (`DAT_01DD05F0 + pad * 0x38`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadDevice {
    /// `+0x00`
    pub state: XInputState,
    /// `+0x10`: `XInputGetState` succeeded.
    pub connected: u32,
    /// `+0x14` / `+0x18`: left motor end / start value.
    pub motor_l: [f32; 2],
    /// `+0x1C` / `+0x20`: right motor end / start value.
    pub motor_r: [f32; 2],
    /// `+0x24` / `+0x28`: the last values sent.
    pub sent: [f32; 2],
    /// `+0x2C`: frames left.
    pub vib_timer: i32,
    /// `+0x30`: total frames.
    pub vib_frames: i32,
    /// `+0x34`: vibration enabled.
    pub vib_enabled: u32,
}

/// The stick / trigger parameters and repeat timing (`DAT_01DD05B8..05EC`).
/// Index 0 / 1 are the left / right stick, 2 / 3 the left / right trigger.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PadConfig {
    /// `DAT_01DD05E0..05EC`
    pub range: [f32; 4],
    /// `DAT_01DD05D0..05DC`
    pub dead_zone: [f32; 4],
    /// `DAT_01DD05C0..05CC`: digital threshold.
    pub digital: [f32; 4],
    /// `DAT_01DD05BC`
    pub repeat_delay: u32,
    /// `DAT_01DD05B8`
    pub repeat_interval: u32,
}

impl Default for PadConfig {
    /// Original: 0x00DDB2A0 (input defaults).
    fn default() -> Self {
        PadConfig {
            range: [1000.0; 4],
            dead_zone: [400.0; 4],
            digital: [600.0; 4],
            repeat_delay: 10,
            repeat_interval: 3,
        }
    }
}

impl PadConfig {
    /// Original: 0x00DD99F0, 0x00DDA270 (thunk): range / dead zone / digital
    /// threshold of one input (0..3), or of all four when `which` is 5. Any
    /// other index writes past the tables in the exe; ignored here.
    pub fn set_stick(&mut self, range: f32, dead_zone: f32, digital: f32, which: i32) {
        if which == 5 {
            self.range = [range; 4];
            self.dead_zone = [dead_zone; 4];
            self.digital = [digital; 4];
        } else if (0..4).contains(&which) {
            let i = which as usize;
            self.range[i] = range;
            self.dead_zone[i] = dead_zone;
            self.digital[i] = digital;
        }
    }

    /// Original: 0x00DD9A70 (button repeat delay / interval).
    pub fn set_repeat(&mut self, delay: u32, interval: u32) {
        self.repeat_delay = delay;
        self.repeat_interval = interval;
    }
}

/// The device layer's globals: the four pad devices, the parameters, the
/// "only while the window is active" flag and the forced pad.
#[derive(Clone, Debug, PartialEq)]
pub struct PadSystem {
    pub devices: [PadDevice; 4],
    pub config: PadConfig,
    /// `DAT_01DD0810`: read pads / vibrate only while the window is active.
    pub active_only: u32,
    /// `DAT_018CEA10`: the pad that plays as pad 0 (−1 none).
    pub forced_pad: i32,
}

impl Default for PadSystem {
    fn default() -> Self {
        let mut s = PadSystem { devices: [PadDevice::default(); 4], config: PadConfig::default(), active_only: 0, forced_pad: -1 };
        s.reset_defaults();
        s
    }
}

/// XInput stick scale for positive / negative values (`DAT_016C4E68`,
/// `DAT_016C4E70`).
pub const STICK_POS_DIV: f32 = 32767.0;
pub const STICK_NEG_MUL: f32 = 1.0 / 32768.0;
/// Trigger divisor (`DAT_016C4E78`).
pub const TRIGGER_DIV: f32 = 255.0;
/// Motor scale (`DAT_016C4EA8`).
pub const MOTOR_SCALE: f32 = 65535.0;

/// Pad bits produced from the XInput buttons (`0x00DD9BF0`).
pub mod pbtn {
    pub const A: u32 = 0x10;
    pub const B: u32 = 0x20;
    pub const X: u32 = 0x40;
    pub const Y: u32 = 0x80;
    pub const START: u32 = 0x100;
    pub const BACK: u32 = 0x200;
    pub const LB: u32 = 0x400;
    pub const LT: u32 = 0x800;
    pub const LTHUMB: u32 = 0x1000;
    pub const RB: u32 = 0x2000;
    pub const RT: u32 = 0x4000;
    pub const RTHUMB: u32 = 0x8000;
    pub const LS_LEFT: u32 = 0x1_0000;
    pub const LS_RIGHT: u32 = 0x2_0000;
    pub const LS_UP: u32 = 0x4_0000;
    pub const LS_DOWN: u32 = 0x8_0000;
    pub const RS_LEFT: u32 = 0x10_0000;
    pub const RS_RIGHT: u32 = 0x20_0000;
    pub const RS_UP: u32 = 0x40_0000;
    pub const RS_DOWN: u32 = 0x80_0000;
    pub const DPAD_LEFT: u32 = 0x100_0000;
    pub const DPAD_RIGHT: u32 = 0x200_0000;
    pub const DPAD_DOWN: u32 = 0x400_0000;
    pub const DPAD_UP: u32 = 0x800_0000;
}

/// The intermediate pad of `0x00DD9BF0`: sticks with y negated, triggers,
/// the button word.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RawPad {
    pub lx: i32,
    pub ly: i32,
    pub rx: i32,
    pub ry: i32,
    pub buttons: u32,
    pub left_trigger: u8,
    pub right_trigger: u8,
}

/// Original: 0x00DD9BF0 (XInput state → engine pad bits). The low nibble
/// holds one D-pad direction code (up 8, down 4, left 1, right 2, first in
/// that order); the D-pad is also mapped to bits 0x1000000..0x8000000.
pub fn raw_pad(s: &XInputState) -> RawPad {
    let b = s.buttons;
    let mut w = if b & xbtn::DPAD_UP != 0 {
        8
    } else if b & xbtn::DPAD_DOWN != 0 {
        4
    } else if b & xbtn::DPAD_LEFT != 0 {
        1
    } else if b & xbtn::DPAD_RIGHT != 0 {
        2
    } else {
        0
    };
    let map: [(u16, u32); 14] = [
        (xbtn::DPAD_UP, pbtn::DPAD_UP),
        (xbtn::DPAD_DOWN, pbtn::DPAD_DOWN),
        (xbtn::DPAD_LEFT, pbtn::DPAD_LEFT),
        (xbtn::DPAD_RIGHT, pbtn::DPAD_RIGHT),
        (xbtn::START, pbtn::START),
        (xbtn::BACK, pbtn::BACK),
        (xbtn::LTHUMB, pbtn::LTHUMB),
        (xbtn::RTHUMB, pbtn::RTHUMB),
        (xbtn::LSHOULDER, pbtn::LB),
        (xbtn::RSHOULDER, pbtn::RB),
        (xbtn::A, pbtn::A),
        (xbtn::B, pbtn::B),
        (xbtn::X, pbtn::X),
        (xbtn::Y, pbtn::Y),
    ];
    for (x, p) in map {
        if b & x != 0 {
            w |= p;
        }
    }
    RawPad {
        lx: s.lx as i32,
        ly: -(s.ly as i32),
        rx: s.rx as i32,
        ry: -(s.ry as i32),
        buttons: w,
        left_trigger: s.left_trigger,
        right_trigger: s.right_trigger,
    }
}

/// The 0x30-byte engine pad record.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EnginePad {
    pub held: u32,
    pub pressed: u32,
    pub released: u32,
    pub repeat: u32,
    /// `+0x10..+0x1C`
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    /// `+0x20` / `+0x24`
    pub lt: f32,
    pub rt: f32,
    /// `+0x28`
    pub connected: u32,
    /// `+0x2C`: frames the button word stayed the same.
    pub repeat_count: u32,
}

/// Held / pressed / released / repeat from a new button word, with the
/// repeat counter at `count` (shared by `0x00DDA210`, `0x00DDAAC0` and the
/// mouse `0x00DD9800`): repeat fires on the press, at `delay` frames of the
/// same word, then every `interval`.
pub fn edges(words: &mut [u32; 4], count: &mut u32, new: u32, delay: u32, interval: u32) {
    let old = words[0];
    let pressed = (old ^ new) & new;
    words[0] = new;
    words[1] = pressed;
    words[2] = (old ^ new) & old;
    words[3] = pressed;
    if old != new {
        *count = 0;
        return;
    }
    *count = count.wrapping_add(1);
    let c = *count;
    if c != delay {
        if c < delay.wrapping_add(interval) {
            return;
        }
        *count = c.wrapping_sub(interval);
    }
    words[3] = pressed | new;
}

impl EnginePad {
    fn words(&self) -> [u32; 4] {
        [self.held, self.pressed, self.released, self.repeat]
    }
    fn set_words(&mut self, w: [u32; 4]) {
        self.held = w[0];
        self.pressed = w[1];
        self.released = w[2];
        self.repeat = w[3];
    }

    /// Original: 0x00DDA210 (button word → held / pressed / released /
    /// repeat).
    pub fn set_buttons(&mut self, new: u32, cfg: &PadConfig) {
        let mut w = self.words();
        edges(&mut w, &mut self.repeat_count, new, cfg.repeat_delay, cfg.repeat_interval);
        self.set_words(w);
    }

    /// Original: 0x00DDAFC0 (clear the record).
    pub fn clear(&mut self) {
        *self = EnginePad::default();
    }
}

fn scale_axis(v: i32, range: f32) -> f32 {
    if v < 0 {
        v as f32 * range * STICK_NEG_MUL
    } else {
        v as f32 * range / STICK_POS_DIV
    }
}

impl PadSystem {
    /// Original: 0x00DDB2A0 (input defaults): device records cleared, stick
    /// range 1000, dead zone 400, digital 600, repeat after 10 every 3,
    /// vibration enabled on all four pads.
    // DEVIATION: the exe also calls 0x00DDB140 here, the DirectInput device
    // setup (cooperative level, data format, device enumeration through
    // `0x00DDA0E0`); the port's OS input layer replaces DirectInput.
    pub fn reset_defaults(&mut self) {
        self.devices = [PadDevice::default(); 4];
        self.config = PadConfig::default();
        for d in &mut self.devices {
            d.vib_enabled = 1;
        }
    }

    /// Original: 0x00DFD140 (pad index remap).
    pub fn remap(&self, pad: i32) -> i32 {
        remap_pad(self.forced_pad, pad)
    }

    fn dev(&mut self, pad: i32) -> &mut PadDevice {
        let i = self.remap(pad) as usize;
        &mut self.devices[i & 3]
    }

    /// Original: 0x00DDA2F0 (vibration enable of all four pads).
    pub fn set_vibration_enabled(&mut self, on: u32) {
        for p in 0..4 {
            self.dev(p).vib_enabled = on;
        }
    }

    /// Original: 0x00DDA340 (connected word of a pad).
    pub fn connected(&self, pad: i32) -> u32 {
        self.devices[(self.remap(pad) as usize) & 3].connected
    }

    /// Original: 0x00DDA360 (start a vibration: both values of each motor,
    /// the timer and its length).
    pub fn vibrate(&mut self, pad: i32, left: f32, right: f32, frames: i32) {
        let d = self.dev(pad);
        d.motor_l = [left, left];
        d.vib_timer = frames;
        d.vib_frames = frames;
        d.motor_r = [right, right];
    }

    /// Original: 0x00DDA410 (only while the window is active).
    pub fn set_active_only(&mut self, on: u32) {
        self.active_only = on;
    }

    /// Original: 0x00DDB350 (poll the four pads): connected flag, the
    /// vibration step, then the timer countdown (motors cleared at 0).
    pub fn poll(
        &mut self,
        window_active: bool,
        mut get_state: impl FnMut(i32, &mut XInputState) -> u32,
        mut set_state: impl FnMut(i32, u16, u16) -> u32,
    ) {
        for p in 0..4 {
            let idx = self.remap(p);
            let active_only = self.active_only;
            let d = &mut self.devices[(idx as usize) & 3];
            d.connected = (get_state(idx, &mut d.state) == 0) as u32;
            vibration_step(d, active_only != 0 && !window_active, |l, r| set_state(idx, l, r));
            let t = d.vib_timer;
            if t == 0 {
                d.vib_frames = 0;
                d.motor_l = [0.0; 2];
                d.motor_r = [0.0; 2];
            }
            if t > 0 {
                d.vib_timer = t - 1;
            }
        }
    }

    /// Original: 0x00DDAAC0, 0x00DDAFE0 (thunk): one pad's device record →
    /// its engine pad. Returns the connected word (0 while the window is
    /// inactive under `active_only`).
    pub fn read_pad(&self, pad: i32, out: &mut EnginePad, window_active: bool) -> u32 {
        let d = &self.devices[(self.remap(pad) as usize) & 3];
        let mut connected = d.connected;
        let c = &self.config;
        let mut bits = 0;
        let mut rt = 0.0;
        if self.active_only != 0 && !window_active {
            connected = 0;
        }
        if connected != 0 {
            let r = raw_pad(&d.state);
            bits = r.buttons;
            let lx = scale_axis(r.lx, c.range[0]);
            let ly = scale_axis(r.ly, c.range[0]);
            let rx = scale_axis(r.rx, c.range[1]);
            let ry = scale_axis(r.ry, c.range[1]);
            out.lx = lx;
            out.ly = ly;
            out.rx = rx;
            out.ry = ry;
            if ly * ly + lx * lx < c.dead_zone[0] * c.dead_zone[0] {
                out.lx = 0.0;
                out.ly = 0.0;
            }
            if ry * ry + rx * rx < c.dead_zone[1] * c.dead_zone[1] {
                out.rx = 0.0;
                out.ry = 0.0;
            }
            let dirs = |x: f32, y: f32, t: f32, base: u32| {
                let mut b = 0;
                if x <= -t {
                    b |= base;
                }
                if t <= x {
                    b |= base << 1;
                }
                if y <= -t {
                    b |= base << 2;
                }
                if t <= y {
                    b |= base << 3;
                }
                b
            };
            bits |= dirs(out.lx, out.ly, c.digital[0], pbtn::LS_LEFT);
            bits |= dirs(out.rx, out.ry, c.digital[1], pbtn::RS_LEFT);
            let mut lt = r.left_trigger as f32 * c.range[2] / TRIGGER_DIV;
            rt = r.right_trigger as f32 * c.range[3] / TRIGGER_DIV;
            if lt.abs() < c.dead_zone[2] {
                lt = 0.0;
            }
            if rt.abs() < c.dead_zone[3] {
                rt = 0.0;
            }
            if c.digital[2] <= lt {
                bits |= pbtn::LT;
            }
            if c.digital[3] <= rt {
                bits |= pbtn::RT;
            }
            out.lt = lt;
            out.connected = 1;
        } else {
            out.lx = 0.0;
            out.ly = 0.0;
            out.rx = 0.0;
            out.ry = 0.0;
            out.lt = 0.0;
            out.connected = 0;
        }
        out.rt = rt;
        out.set_buttons(bits, c);
        connected
    }
}

/// Original: 0x00DFD140 (pad index remap): with a forced pad, pad 0 reads it
/// and the forced pad reads pad 0 (the two swap).
pub fn remap_pad(forced: i32, pad: i32) -> i32 {
    if forced == -1 {
        return pad;
    }
    if pad == 0 {
        return forced;
    }
    if forced == pad {
        return 0;
    }
    pad
}

/// Original: 0x00DDA900 (vibration step of one device): motors zeroed when
/// `blocked` (inactive window under the flag) or vibration is off; each
/// motor blends from its start to its end value over the timer, clamped to
/// 0..1, and is sent (×65535) only when it changed; the sent values are kept
/// only when `send` succeeds (returns 0).
pub fn vibration_step(d: &mut PadDevice, blocked: bool, send: impl FnOnce(u16, u16) -> u32) {
    if blocked || d.vib_enabled == 0 {
        d.motor_l = [0.0; 2];
        d.motor_r = [0.0; 2];
    }
    let t = if d.vib_frames as f32 <= 0.0 { 0.0 } else { d.vib_timer as f32 / d.vib_frames as f32 };
    let l = d.motor_l[1] * (1.0 - t) + d.motor_l[0] * t;
    let r = (1.0 - t) * d.motor_r[1] + d.motor_r[0] * t;
    let clamp = |v: f32| if v >= 0.0 { v.min(1.0) } else { 0.0 };
    let (l, r) = (clamp(l), clamp(r));
    if d.sent[0] != l || d.sent[1] != r {
        let lw = (l * MOTOR_SCALE).round_ties_even() as i32 as u16;
        let rw = (r * MOTOR_SCALE).round_ties_even() as i32 as u16;
        if send(lw, rw) == 0 {
            d.sent = [l, r];
        }
    }
}

/// The mouse device globals read by `0x00DD9800`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MouseDevice {
    /// `DAT_01DD07F8`
    pub present: bool,
    /// `DAT_018CDDF4` / `DAT_018CDDF8`
    pub pos: [i32; 2],
    /// `DAT_018CDDFC` / `DAT_018CDE00` (−1 after a forgetful cursor move).
    pub cursor: [i32; 2],
    /// `DAT_01DD06DC..06DE` (DirectInput button bytes).
    pub buttons: [u8; 3],
    /// `DAT_01DD06D8`
    pub wheel: i32,
    /// `DAT_01DD07FC`
    pub wheel_enabled: bool,
}

/// Mouse repeat delay / interval (`DAT_018CDDEC` / `DAT_018CDDF0`).
pub const MOUSE_REPEAT_DELAY: u32 = 10;
pub const MOUSE_REPEAT_INTERVAL: u32 = 3;

/// The 0x28-byte mouse record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MouseRecord {
    pub held: u32,
    pub pressed: u32,
    pub released: u32,
    pub repeat: u32,
    /// `+0x10` / `+0x14`
    pub pos: [f32; 2],
    /// `+0x18`
    pub wheel: i32,
    /// `+0x1C`
    pub repeat_count: u32,
    /// `+0x20` / `+0x24`
    pub cursor: [f32; 2],
}

impl Default for MouseRecord {
    /// Original: 0x00DDB020 (clear; position −1).
    fn default() -> Self {
        MouseRecord { held: 0, pressed: 0, released: 0, repeat: 0, pos: [-1.0; 2], wheel: 0, repeat_count: 0, cursor: [0.0; 2] }
    }
}

impl MouseRecord {
    /// Original: 0x00DD9800, 0x00DDA450 (thunk): mouse state update. Left 1,
    /// right 2, middle 4; the wheel only when enabled. Returns `present`.
    pub fn update(&mut self, m: &MouseDevice) -> bool {
        self.cursor = [m.cursor[0] as f32, m.cursor[1] as f32];
        let mut b = 0;
        if m.present {
            self.pos = [m.pos[0] as f32, m.pos[1] as f32];
            for (i, byte) in m.buttons.iter().enumerate() {
                if byte & 0x80 != 0 {
                    b |= 1 << i;
                }
            }
            self.wheel = if m.wheel_enabled { m.wheel } else { 0 };
        } else {
            self.wheel = 0;
            self.pos = [0.0; 2];
        }
        let mut w = [self.held, self.pressed, self.released, self.repeat];
        edges(&mut w, &mut self.repeat_count, b, MOUSE_REPEAT_DELAY, MOUSE_REPEAT_INTERVAL);
        [self.held, self.pressed, self.released, self.repeat] = w;
        m.present
    }
}

/// Original: 0x00DDA460 (set the cursor position): moves the OS cursor
/// (through `0x00FDBC60` / `0x00DF85E0`); without `keep` the stored cursor
/// becomes −1.
pub fn set_cursor(m: &mut MouseDevice, x: i32, y: i32, keep: bool, move_cursor: impl FnOnce(i32, i32)) {
    move_cursor(x, y);
    if !keep {
        m.cursor = [-1, -1];
    }
}

/// Original: 0x00DDB430 (input poll): the pads (`0x00DDB350`), then the
/// keyboard and mouse device reads (`0x00DD9670`, `0x00DD9710`).
// DEVIATION: the keyboard / mouse reads are DirectInput `GetDeviceState`
// calls in the exe; here they are the caller's closures over the OS layer.
pub fn input_poll(pads: impl FnOnce(), keyboard: impl FnOnce(), mouse: impl FnOnce()) {
    pads();
    keyboard();
    mouse();
}

/// Original: 0x00DD93A0 (bit test in a big-endian bitset: bit 0 is the top
/// bit of word 0).
pub fn bit_test(words: &[u32], bit: i32) -> bool {
    words[(bit >> 5) as usize] & (0x8000_0000u32 >> (bit & 31)) != 0
}

/// Original: 0x00DDF520 (clear `DAT_01DD0814`; returns 1).
pub fn clear_word(w: &mut u32) -> u32 {
    *w = 0;
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remap_swaps_forced_pad() {
        assert_eq!(remap_pad(-1, 2), 2);
        assert_eq!(remap_pad(2, 0), 2);
        assert_eq!(remap_pad(2, 2), 0);
        assert_eq!(remap_pad(2, 1), 1);
    }

    #[test]
    fn raw_pad_bits() {
        let s = XInputState { buttons: xbtn::DPAD_LEFT | xbtn::A | xbtn::RTHUMB, ly: 100, ..Default::default() };
        let r = raw_pad(&s);
        assert_eq!(r.buttons, 1 | pbtn::DPAD_LEFT | pbtn::A | pbtn::RTHUMB);
        assert_eq!(r.ly, -100);
    }

    #[test]
    fn edges_repeat_after_delay_then_interval() {
        let mut w = [0; 4];
        let mut c = 0;
        edges(&mut w, &mut c, 1, 10, 3);
        assert_eq!(w, [1, 1, 0, 1]);
        let mut fired = vec![];
        for f in 1..=16 {
            edges(&mut w, &mut c, 1, 10, 3);
            if w[3] != 0 {
                fired.push(f);
            }
        }
        assert_eq!(fired, vec![10, 13, 16]);
    }

    #[test]
    fn read_pad_scales_and_dead_zone() {
        let mut s = PadSystem::default();
        s.devices[0].connected = 1;
        s.devices[0].state = XInputState { lx: 32767, ly: -32767, rx: 100, left_trigger: 255, ..Default::default() };
        let mut p = EnginePad::default();
        assert_eq!(s.read_pad(0, &mut p, true), 1);
        assert_eq!(p.lx, 1000.0);
        assert_eq!(p.ly, 1000.0);
        assert_eq!(p.rx, 0.0);
        assert_eq!(p.lt, 1000.0);
        assert_eq!(p.held & (pbtn::LS_RIGHT | pbtn::LS_DOWN | pbtn::LT), pbtn::LS_RIGHT | pbtn::LS_DOWN | pbtn::LT);
        s.active_only = 1;
        assert_eq!(s.read_pad(0, &mut p, false), 0);
        assert_eq!(p.connected, 0);
    }

    #[test]
    fn vibration_blend_and_countdown() {
        let mut s = PadSystem::default();
        s.vibrate(0, 1.0, 0.5, 2);
        let mut sent = vec![];
        s.poll(true, |_, _| 0, |_, l, r| {
            sent.push((l, r));
            0
        });
        assert_eq!(sent, vec![(65535, 32768)]);
        assert_eq!(s.devices[0].vib_timer, 1);
        s.poll(true, |_, _| 0, |_, _, _| 0);
        s.poll(true, |_, _| 0, |_, _, _| 0);
        assert_eq!(s.devices[0].motor_l, [0.0; 2]);
    }

    #[test]
    fn mouse_buttons() {
        let mut r = MouseRecord::default();
        let m = MouseDevice { present: true, buttons: [0x80, 0, 0x80], ..Default::default() };
        assert!(r.update(&m));
        assert_eq!((r.held, r.pressed), (5, 5));
    }

    #[test]
    fn bit_test_big_endian() {
        assert!(bit_test(&[0x8000_0000, 1], 0));
        assert!(bit_test(&[0, 1], 63));
        assert!(!bit_test(&[0, 1], 32));
    }
}
