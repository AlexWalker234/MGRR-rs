//! The screen-fade manager of the filter pass: the fade colour and its
//! full-screen quad (`0x00EB4040`), the running / done queries
//! (`0x00EB4300`, `0x00EB4340`), the frame tick (`0x00EBDCC0`) and the
//! teardown (`0x00EC1A50`).
//!
//! The exe keeps the fades in an intrusive list (`+0x7C..+0x80`, count
//! `+0x74`, free nodes `+0x78`); here a `Vec` in list order holds the same
//! items and the node pool is implicit. The quad draw goes through
//! `FadeDraw`.
#![allow(dead_code)] // tested pure ports; the live fade is `render::fade`

/// One fade item.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ScreenFade {
    /// `+0x0`.
    pub id: i32,
    /// `+0x8`: bit 0 = hold after the last frame, bit 1 = weight from `t`.
    pub flags: u32,
    /// `+0xC..+0xF`: start colour, bytes B, G, R, A.
    pub start: [u8; 4],
    /// `+0x10..+0x13`: end colour, bytes B, G, R, A.
    pub end: [u8; 4],
    /// `+0x14`: frames left (counts down).
    pub frame: u32,
    /// `+0x18`: total frames.
    pub frames: u32,
    /// `+0x1C`: explicit weight (flag 2).
    pub t: f32,
    /// `+0x20` / `+0x24`: blend source / destination.
    pub blend: [u32; 2],
}

pub const FADE_HOLD: u32 = 1;
pub const FADE_USE_T: u32 = 2;

impl ScreenFade {
    /// The current colour as `0xAARRGGBB`: weight `w` on the end colour,
    /// `w = 1 - t` with flag 2, else `frame / (frames - 1)` (1 when
    /// `frames` is 0); each byte truncated and clamped to 0..255.
    /// Colour part of 0x00EB4040.
    pub fn colour(&self) -> u32 {
        let w = if self.flags & FADE_USE_T != 0 {
            1.0 - self.t
        } else if self.frames == 0 {
            1.0
        } else {
            self.frame as f32 / (self.frames as f32 - 1.0)
        };
        let ch = |k: usize| -> u32 {
            let v = self.start[k] as f32 * (1.0 - w) + self.end[k] as f32 * w;
            (v as i32).clamp(0, 255) as u32
        };
        ch(3) << 24 | ch(2) << 16 | ch(1) << 8 | ch(0)
    }
}

/// The draw side of `0x00EB4040`.
pub trait FadeDraw {
    /// Screen size (`0x00F98A90` / `0x00F98AA0`).
    fn screen_size(&self) -> (f32, f32);
    /// Full-screen quad, draw type 5, colour, identity matrix, blend
    /// `src` / `dst` (`0x009327A0`).
    fn quad(&mut self, w: f32, h: f32, colour: u32, src: u32, dst: u32);
}

/// The fade manager.
#[derive(Debug, Clone, Default)]
pub struct ScreenFades {
    /// The list in order.
    pub items: Vec<ScreenFade>,
    /// `+0x6C`: the node pool exists.
    pub pool: bool,
    /// `+0x70`.
    pub w_70: u32,
}

impl ScreenFades {
    fn find(&self, id: i32) -> Option<&ScreenFade> {
        self.items.iter().find(|f| f.id == id)
    }

    /// Draws one fade: nothing when its alpha is 0.
    /// Original: 0x00EB4040
    pub fn draw(fade: &ScreenFade, d: &mut impl FadeDraw) {
        let c = fade.colour();
        if c >> 24 == 0 {
            return;
        }
        let (w, h) = d.screen_size();
        d.quad(w, h, c, fade.blend[0], fade.blend[1]);
    }

    /// Whether fade `id` is still showing (frames left or held).
    /// Original: 0x00EB4300
    pub fn is_running(&self, id: i32) -> bool {
        self.find(id).is_some_and(|f| f.frame != 0 || f.flags & FADE_HOLD != 0)
    }

    /// Whether fade `id` has finished (missing counts as finished).
    /// Original: 0x00EB4340
    pub fn is_done(&self, id: i32) -> bool {
        self.find(id).is_none_or(|f| f.frame < 1)
    }

    /// One frame: counts each fade down; a finished fade without the hold
    /// flag is unlinked and freed.
    /// Original: 0x00EBDCC0
    pub fn tick(&mut self) {
        self.items.retain_mut(|f| {
            if f.frame != 0 {
                f.frame -= 1;
                true
            } else {
                f.flags & FADE_HOLD != 0
            }
        });
    }

    /// Teardown: when `owns_items` (vtable `+0xC`) the items are deleted
    /// (`0x00EC3B70`, then vtable `+0x8`); the pool is freed and the list
    /// reset to empty.
    /// Original: 0x00EC1A50
    pub fn teardown(&mut self, owns_items: bool) {
        if owns_items {
            self.items.clear();
        }
        if self.pool {
            self.pool = false;
            self.w_70 = 0;
            self.items.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct D(Vec<(u32, u32, u32)>);
    impl FadeDraw for D {
        fn screen_size(&self) -> (f32, f32) {
            (1280.0, 720.0)
        }
        fn quad(&mut self, _: f32, _: f32, c: u32, s: u32, d: u32) {
            self.0.push((c, s, d));
        }
    }

    fn fade(id: i32, frame: u32, frames: u32, flags: u32) -> ScreenFade {
        ScreenFade { id, flags, start: [0, 0, 0, 0], end: [255, 128, 10, 255], frame, frames, blend: [5, 6], ..Default::default() }
    }

    #[test]
    fn colour_weights_end_by_frames_left() {
        assert_eq!(fade(0, 0, 0, 0).colour(), 0xFF0A80FF);
        assert_eq!(fade(0, 0, 5, 0).colour(), 0);
        // frame 2 of 5: w = 0.5
        assert_eq!(fade(0, 2, 5, 0).colour(), 0x7F05407F);
        let mut f = fade(0, 9, 5, FADE_USE_T);
        f.t = 1.0;
        assert_eq!(f.colour(), 0);
        // w > 1 clamps
        assert_eq!(fade(0, 8, 5, 0).colour() >> 24, 255);
    }

    #[test]
    fn draw_skips_zero_alpha() {
        let mut d = D(vec![]);
        ScreenFades::draw(&fade(0, 0, 5, 0), &mut d);
        assert!(d.0.is_empty());
        ScreenFades::draw(&fade(0, 4, 5, 0), &mut d);
        assert_eq!(d.0, vec![(0xFF0A80FF, 5, 6)]);
    }

    #[test]
    fn queries_and_tick() {
        let mut m = ScreenFades { items: vec![fade(1, 1, 2, 0), fade(2, 0, 2, FADE_HOLD), fade(3, 0, 2, 0)], pool: true, w_70: 4 };
        assert!(m.is_running(1) && m.is_running(2) && !m.is_running(3) && !m.is_running(9));
        assert!(!m.is_done(1) && m.is_done(2) && m.is_done(9));
        m.tick();
        assert_eq!(m.items.iter().map(|f| (f.id, f.frame)).collect::<Vec<_>>(), vec![(1, 0), (2, 0)]);
        m.tick();
        assert_eq!(m.items.len(), 1);
        m.teardown(false);
        assert!(m.items.is_empty() && !m.pool && m.w_70 == 0);
    }
}
