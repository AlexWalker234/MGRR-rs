//! Movies with an alpha stream (the title logo, `movie_ui/Title_Alpha.usm`,
//! played by `0x009B6670`): the USM's two MPEG-1 streams (`@SFV` colour,
//! `@ALP` alpha = limited-range luma) decoded by `mgrr-movie` (pure Rust)
//! and merged to straight-alpha RGBA.
//!
//! The frames are cropped to the union of the alpha's visible area (+8 px
//! for the glow) to keep memory low; the title draws the crop at its place
//! in the 1280x720 frame.

use anyhow::{bail, Result};
use mgrr_movie::{alpha, MovieStream};

pub struct AlphaMovie {
    /// Full frame size (the 1280x720 screen for the title logo).
    pub frame_size: [u32; 2],
    /// Stored crop: origin and size inside the frame.
    pub crop: [u32; 4],
    pub fps: f64,
    /// Straight-alpha RGBA, `crop[2] * crop[3] * 4` bytes each.
    pub frames: Vec<Vec<u8>>,
}

impl AlphaMovie {
    /// Decodes a USM with `@SFV` + `@ALP` streams (bytes of the whole file).
    pub fn decode(usm_bytes: &[u8]) -> Result<AlphaMovie> {
        let mut m = MovieStream::from_bytes(usm_bytes.to_vec())?;
        if !m.info.has_alpha {
            bail!("movie has no alpha stream");
        }
        let (w, h) = (m.info.width, m.info.height);
        let mut decoded = Vec::new();
        while let Some(f) = m.next_frame()? {
            decoded.push(f);
        }
        // Union of the visible alpha over every frame (raw luma > 24).
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0u32, 0u32);
        for f in &decoded {
            if let Some([x, y, bw, bh]) = f.alpha.as_ref().and_then(|a| alpha::bounds(a, 24)) {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + bw);
                y1 = y1.max(y + bh);
            }
        }
        if x1 <= x0 || y1 <= y0 {
            bail!("alpha stream is empty");
        }
        // Margin for the soft glow edge.
        let (x0, y0) = (x0.saturating_sub(8), y0.saturating_sub(8));
        let (x1, y1) = ((x1 + 8).min(w), (y1 + 8).min(h));
        let crop = [x0, y0, x1 - x0, y1 - y0];
        let frames = decoded
            .iter()
            .map(|f| {
                let mut rgba = Vec::new();
                alpha::merge(&f.picture, f.alpha.as_ref(), crop, &mut rgba);
                rgba
            })
            .collect();
        Ok(AlphaMovie { frame_size: [w, h], crop, fps: m.info.fps, frames })
    }

    pub fn duration(&self) -> f64 {
        self.frames.len() as f64 / self.fps.max(1.0)
    }

    /// Frame index at `t` seconds (holds the last frame).
    pub fn frame_index(&self, t: f64) -> usize {
        ((t.max(0.0) * self.fps) as usize).min(self.frames.len().saturating_sub(1))
    }
}
