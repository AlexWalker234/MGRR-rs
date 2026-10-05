//! Colour + alpha pictures → straight-alpha RGBA (the title logo,
//! `movie_ui/Title_Alpha.usm`: `alpha_type` 1, the alpha is the luma of a
//! second MPEG-1 picture in limited range 16–235).

use crate::mpeg1::Picture;

/// Limited-range alpha luma → 0..255.
#[inline]
pub fn alpha_level(y: u8) -> u8 {
    ((y as f32 - 16.0) * (255.0 / 219.0)).clamp(0.0, 255.0) as u8
}

/// RGBA of `color` with `alpha`'s luma as the alpha channel, cropped to
/// `crop` = (x, y, w, h) in pixels.
pub fn merge(color: &Picture, alpha: Option<&Picture>, crop: [u32; 4], out: &mut Vec<u8>) {
    let mut rgba = Vec::new();
    color.to_rgba(&mut rgba);
    let w = color.width as usize;
    let [x0, y0, cw, ch] = crop.map(|v| v as usize);
    out.clear();
    out.reserve(cw * ch * 4);
    for y in y0..y0 + ch {
        let row = &rgba[(y * w + x0) * 4..(y * w + x0 + cw) * 4];
        out.extend_from_slice(row);
        if let Some(a) = alpha {
            let n = out.len();
            let arow = &a.y[y * a.y_stride + x0..y * a.y_stride + x0 + cw];
            for (i, &av) in arow.iter().enumerate() {
                out[n - cw * 4 + i * 4 + 3] = alpha_level(av);
            }
        }
    }
}

/// Bounding box of alpha above `threshold` (raw luma) in `a`, or `None`.
pub fn bounds(a: &Picture, threshold: u8) -> Option<[u32; 4]> {
    let (w, h) = (a.width as usize, a.height as usize);
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
    for y in 0..h {
        let row = &a.y[y * a.y_stride..y * a.y_stride + w];
        if let (Some(l), Some(r)) = (row.iter().position(|&v| v > threshold), row.iter().rposition(|&v| v > threshold)) {
            x0 = x0.min(l);
            x1 = x1.max(r + 1);
            y0 = y0.min(y);
            y1 = y1.max(y + 1);
        }
    }
    (x1 > x0 && y1 > y0).then(|| [x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32])
}
