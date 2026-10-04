//! Movies with an alpha stream (the title logo, `movie_ui/Title_Alpha.usm`):
//! the USM is demuxed here (`mgrr_formats::usm`), its two MPEG-1 elementary
//! streams decoded by ffmpeg into RGB / grey frames and merged to RGBA.
//!
//! DEVIATION: MPEG-1 decoding is delegated to the ffmpeg executable until
//! subsystem 9 (Movies) brings a decoder; the frames are cropped to the
//! bounding box of the alpha stream to keep memory low.

use anyhow::{bail, Context, Result};
use mgrr_formats::usm;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

pub struct AlphaMovie {
    /// Full frame size (the 1280x720 screen for the title logo).
    pub frame_size: [u32; 2],
    /// Stored crop: origin and size inside the frame.
    pub crop: [u32; 4],
    pub fps: f64,
    /// Straight-alpha RGBA, `crop[2] * crop[3] * 4` bytes each.
    pub frames: Vec<Vec<u8>>,
}

/// Decodes an MPEG-1 elementary stream to raw frames of `bytes_per_frame`.
fn decode(es: &Path, pix_fmt: &str, bytes_per_frame: usize, mut each: impl FnMut(&[u8])) -> Result<usize> {
    let mut child = Command::new("ffmpeg")
        .args(["-loglevel", "error", "-f", "mpegvideo", "-i"])
        .arg(es)
        .args(["-f", "rawvideo", "-pix_fmt", pix_fmt, "-"])
        .stdout(Stdio::piped())
        .spawn()
        .context("running ffmpeg (is it on PATH?)")?;
    let mut out = child.stdout.take().unwrap();
    let mut buf = vec![0u8; bytes_per_frame];
    let mut n = 0;
    while out.read_exact(&mut buf).is_ok() {
        each(&buf);
        n += 1;
    }
    let status = child.wait()?;
    if !status.success() {
        bail!("ffmpeg failed on {}: {status}", es.display());
    }
    Ok(n)
}

impl AlphaMovie {
    /// Decodes `usm` (a USM with `@SFV` + `@ALP`); `tmp` is a scratch folder
    /// for the elementary streams.
    pub fn decode(usm_bytes: &[u8], tmp: &Path) -> Result<AlphaMovie> {
        let color = usm::video_stream(usm_bytes, b"@SFV")?;
        let alpha = usm::video_stream(usm_bytes, b"@ALP")?;
        if color.info.codec != 1 {
            bail!("unsupported USM codec {}", color.info.codec);
        }
        std::fs::create_dir_all(tmp)?;
        let (vpath, apath) = (tmp.join("movie_color.m1v"), tmp.join("movie_alpha.m1v"));
        std::fs::write(&vpath, &color.elementary)?;
        std::fs::write(&apath, &alpha.elementary)?;
        let (w, h) = (color.info.width as usize, color.info.height as usize);
        // Alpha first: every frame, and the union of the visible area.
        let mut alphas = Vec::new();
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
        decode(&apath, "gray", w * h, |f| {
            for y in 0..h {
                let row = &f[y * w..(y + 1) * w];
                if let (Some(a), Some(b)) = (row.iter().position(|&v| v > 24), row.iter().rposition(|&v| v > 24)) {
                    x0 = x0.min(a);
                    x1 = x1.max(b + 1);
                    y0 = y0.min(y);
                    y1 = y1.max(y + 1);
                }
            }
            alphas.push(f.to_vec());
        })?;
        if x1 <= x0 || y1 <= y0 {
            bail!("alpha stream is empty");
        }
        // Margin for the soft glow edge.
        let (x0, y0) = (x0.saturating_sub(8), y0.saturating_sub(8));
        let (x1, y1) = ((x1 + 8).min(w), (y1 + 8).min(h));
        let (cw, ch) = (x1 - x0, y1 - y0);
        let mut frames = Vec::with_capacity(alphas.len());
        let mut k = 0;
        decode(&vpath, "rgb24", w * h * 3, |f| {
            let Some(a) = alphas.get(k) else { return };
            k += 1;
            let mut rgba = vec![0u8; cw * ch * 4];
            for y in 0..ch {
                for x in 0..cw {
                    let (sx, sy) = (x0 + x, y0 + y);
                    let s = (sy * w + sx) * 3;
                    let d = (y * cw + x) * 4;
                    rgba[d..d + 3].copy_from_slice(&f[s..s + 3]);
                    // The alpha stream is limited range (16..235).
                    let av = a[sy * w + sx] as f32;
                    rgba[d + 3] = ((av - 16.0) * (255.0 / 219.0)).clamp(0.0, 255.0) as u8;
                }
            }
            frames.push(rgba);
        })?;
        let _ = std::fs::remove_file(&vpath);
        let _ = std::fs::remove_file(&apath);
        Ok(AlphaMovie {
            frame_size: [w as u32, h as u32],
            crop: [x0 as u32, y0 as u32, cw as u32, ch as u32],
            fps: color.info.framerate,
            frames,
        })
    }

    pub fn duration(&self) -> f64 {
        self.frames.len() as f64 / self.fps.max(1.0)
    }

    /// Frame index at `t` seconds (holds the last frame).
    pub fn frame_index(&self, t: f64) -> usize {
        ((t.max(0.0) * self.fps) as usize).min(self.frames.len().saturating_sub(1))
    }
}
