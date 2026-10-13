//! Raiden's glow sphere (`+0x39E8..`): the machine `0x00BC3DC0` (from the
//! pre-update `0x00BF2740` and `0x00AA2060`), its start / stop (`Pl0000`
//! slots `+0x1E8` `0x00B7D9E0` / `+0x1EC` `0x00B7DA00`) and the "inside"
//! test the other objects make (`0x00B89380`).
//!
//! The start / stop callers: the game work's AR toggle (`0x00C2C1B0`,
//! ported in `controller::ar_mode`: never on in R-00, the prologue skips
//! it) and the Zangeki exit `0x00BD2F70` (`+0x1EC`). The start sets phase
//! 2; the stop phase 0 and stops the fader `+0x39F0` (a `cEspControler`,
//! built by `0x00EAA060`) over 30 frames, ending effect 7, which phases 2
//! / 6 start in it (`0x00DFFB20` binds the request to the controller: it
//! is not a colour). Phase 0 calls the controller's `vtable +0xC` (not
//! traced) and moves to 1.
//!
//! Not found: a writer of phase 6 (no store of 6 to `+0x39E8`: the only
//! writers are the start / stop and this machine), so the Blade Mode
//! sphere (6 / 7 and the shader values `+0x3A4C..`) is unreachable. The
//! behaviours' reaction `0x00A8E350` (phase `+0x6B0`; calls their own
//! `+0x1E8` once the sphere `0x00B89380` holds them while Raiden is in
//! Blade Mode or his `+0x39E0` is set) has no caller and no table entry
//! (no word `0x00A8E350` in the image), and `+0x39E0` is only ever cleared:
//! R-00 objects do nothing when the sphere reaches them.

use bevy::math::Vec3;

/// `DAT_0163D198`: growth per frame of the value.
pub const GROW: f32 = 3.2;
/// `DAT_0163C7B0`: the free sphere's end value (phase 3).
pub const END: f32 = 300.0;
/// `DAT_0163B764`: the Blade Mode sphere's end value (phase 7).
pub const END_BLADE: f32 = 100.0;
/// `DAT_0163CF78`: the hold count after the growth (phase 4).
pub const HOLD: f32 = 30.0;
/// Effect started at Raiden by phases 2 and 6 (`0x004039A0(7)`).
pub const EFFECT: u32 = 7;

/// `+0x39E8` (phase byte) and `+0x39EC` (value).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Glow {
    pub phase: u8,
    pub value: f32,
    /// `+0x3A4C` / `+0x3A50` (the value, phase 7 only); `+0x3A58 |= 0x10`
    /// marks them written.
    pub shader: Option<f32>,
}

/// What a frame asks of the rest of the game.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GlowOut {
    /// Effect 7 at Raiden with the fader's colour (`0x00A8C930`).
    pub effect: bool,
}

impl Glow {
    /// Original: 0x00B7D9E0 (Pl0000 +0x1E8: glow start)
    pub fn start(&mut self) {
        self.phase = 2;
    }

    /// Original: 0x00B7DA00 (Pl0000 +0x1EC: glow stop)
    pub fn stop(&mut self) {
        self.phase = 0;
    }

    /// One frame: `frames` = the timer's frame step (`DAT_01BE942C` for the
    /// growth, `0x00E049B0` for the hold: the same clock), `in_blade` =
    /// Raiden's `vtable +0x32C`.
    /// Original: 0x00BC3DC0 (Pl0000_glowTick)
    pub fn tick(&mut self, frames: f32, in_blade: bool) -> GlowOut {
        let mut out = GlowOut::default();
        match self.phase {
            0 => self.phase = 1,
            2 | 3 => {
                if self.phase == 2 {
                    self.value = 1.0;
                    self.phase = 3;
                    out.effect = true;
                }
                self.value += frames * GROW;
                if self.value > END {
                    self.phase = 4;
                }
            }
            4 | 5 => {
                if self.phase == 4 {
                    self.value = HOLD;
                    self.phase = 5;
                }
                self.value -= frames;
            }
            6 | 7 => {
                if self.phase == 6 {
                    self.value = 1.0;
                    self.phase = 7;
                    out.effect = true;
                }
                self.value += frames * GROW;
                if self.value > END_BLADE || !in_blade {
                    self.phase = 4;
                }
                self.shader = Some(self.value);
            }
            _ => {}
        }
        out
    }

    /// `pos` is inside the growing sphere (phase 3 or 7, radius = value / 2).
    /// Original: 0x00B89380 (Pl0000_glowContains)
    pub fn contains(&self, centre: Vec3, pos: Vec3) -> bool {
        matches!(self.phase, 3 | 7) && (centre - pos).length_squared() < (self.value * 0.5).powi(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grows_then_holds() {
        let mut g = Glow::default();
        assert!(!g.tick(1.0, false).effect);
        assert_eq!(g.phase, 1);
        g.start();
        assert!(g.tick(1.0, false).effect);
        assert_eq!((g.phase, g.value), (3, 4.2));
        assert!(g.contains(Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0)));
        assert!(!g.contains(Vec3::ZERO, Vec3::new(2.2, 0.0, 0.0)));
        let mut n = 1;
        while g.phase == 3 {
            g.tick(1.0, false);
            n += 1;
        }
        // 1 + 3.2 n > 300 → n = 94.
        assert_eq!(n, 94);
        g.tick(1.0, false);
        assert_eq!((g.phase, g.value), (5, 29.0));
        assert!(!g.contains(Vec3::ZERO, Vec3::ZERO));
        g.stop();
        assert_eq!(g.phase, 0);
    }

    #[test]
    fn blade_sphere_ends_out_of_blade_mode() {
        let mut g = Glow { phase: 6, ..Default::default() };
        g.tick(1.0, true);
        assert_eq!((g.phase, g.shader), (7, Some(4.2)));
        g.tick(1.0, false);
        assert_eq!(g.phase, 4);
    }
}
