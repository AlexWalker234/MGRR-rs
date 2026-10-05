//! MPEG-1 video decoder (ISO/IEC 11172-2), written for MGR:R's Sofdec2
//! streams: 4:2:0, I/P/B pictures, half-pel motion compensation, MPEG-1
//! (mismatch "oddification") dequantisation, a double-precision-accurate
//! separable float IDCT.
//!
//! Feed it whole access units (`decode`: one USM video chunk = sequence /
//! GOP headers + one picture); it returns pictures in display order
//! (anchors are held back until the next anchor; `flush` at the end).
//!
//! The original game decodes with CRI Mana 1.57d (`0x012DF280`..), a closed
//! library; this is a from-the-standard decoder, checked against ffmpeg's
//! output on the install's movies (`tests/movies.rs`).

use crate::bits::Bits;
use crate::vlc::*;
use std::sync::OnceLock;

#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    #[error("MPEG-1: {0}")]
    Invalid(String),
    #[error("MPEG-1: no sequence header before the first picture")]
    NoSequence,
}

pub type Result<T> = std::result::Result<T, DecodeError>;

fn bad(s: impl Into<String>) -> DecodeError {
    DecodeError::Invalid(s.into())
}

/// A decoded YCbCr 4:2:0 picture (planes padded to whole macroblocks).
#[derive(Clone, Debug)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Plane strides: luma = macroblock width × 16, chroma = × 8.
    pub y: Vec<u8>,
    pub cb: Vec<u8>,
    pub cr: Vec<u8>,
    pub y_stride: usize,
    pub c_stride: usize,
    /// 1 = I, 2 = P, 3 = B.
    pub kind: u8,
    pub temporal_reference: u16,
}

impl Picture {
    fn new(mbw: usize, mbh: usize, width: u32, height: u32) -> Picture {
        Picture {
            width,
            height,
            y: vec![0; mbw * 16 * mbh * 16],
            cb: vec![128; mbw * 8 * mbh * 8],
            cr: vec![128; mbw * 8 * mbh * 8],
            y_stride: mbw * 16,
            c_stride: mbw * 8,
            kind: 0,
            temporal_reference: 0,
        }
    }

    /// Visible luma rows as a tightly packed `width × height` buffer.
    pub fn luma(&self) -> Vec<u8> {
        let (w, h) = (self.width as usize, self.height as usize);
        let mut out = Vec::with_capacity(w * h);
        for row in self.y.chunks(self.y_stride).take(h) {
            out.extend_from_slice(&row[..w]);
        }
        out
    }

    /// Visible planes packed as yuv420p (`width × height` luma, then the
    /// two quarter-size chroma planes), for comparisons with other decoders.
    pub fn yuv420p(&self) -> Vec<u8> {
        let (w, h) = (self.width as usize, self.height as usize);
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        let mut out = self.luma();
        for plane in [&self.cb, &self.cr] {
            for row in plane.chunks(self.c_stride).take(ch) {
                out.extend_from_slice(&row[..cw]);
            }
        }
        out
    }

    /// RGBA (alpha 255) with BT.601 limited-range conversion and bilinear
    /// chroma (centre-sited, as MPEG-1 specifies).
    pub fn to_rgba(&self, out: &mut Vec<u8>) {
        let (w, h) = (self.width as usize, self.height as usize);
        out.resize(w * h * 4, 255);
        let cw = w.div_ceil(2);
        let ch = h.div_ceil(2);
        // Chroma rows interpolated per output row (vertical), then per pixel (horizontal).
        let mut cbr = vec![0i32; cw];
        let mut crr = vec![0i32; cw];
        for y in 0..h {
            // Chroma sample centres sit between luma rows 2k and 2k+1.
            let fy = (y as i32 * 2 - 1).max(0); // in quarter units relative to chroma row: (y - 0.5) / 2
            let cy0 = ((fy / 4) as usize).min(ch - 1);
            let cy1 = (cy0 + 1).min(ch - 1);
            let wy = if y == 0 { 0 } else { fy % 4 };
            for x in 0..cw {
                let a = self.cb[cy0 * self.c_stride + x] as i32;
                let b = self.cb[cy1 * self.c_stride + x] as i32;
                cbr[x] = a * (4 - wy) + b * wy;
                let a = self.cr[cy0 * self.c_stride + x] as i32;
                let b = self.cr[cy1 * self.c_stride + x] as i32;
                crr[x] = a * (4 - wy) + b * wy;
            }
            let yrow = &self.y[y * self.y_stride..];
            let orow = &mut out[y * w * 4..(y + 1) * w * 4];
            for x in 0..w {
                let fx = (x as i32 * 2 - 1).max(0);
                let cx0 = ((fx / 4) as usize).min(cw - 1);
                let cx1 = (cx0 + 1).min(cw - 1);
                let wx = if x == 0 { 0 } else { fx % 4 };
                // Chroma in 1/16 units.
                let u = (cbr[cx0] * (4 - wx) + cbr[cx1] * wx) as f32 / 16.0 - 128.0;
                let v = (crr[cx0] * (4 - wx) + crr[cx1] * wx) as f32 / 16.0 - 128.0;
                let yy = 1.164_383_6 * (yrow[x] as f32 - 16.0);
                let r = yy + 1.596_026_8 * v;
                let g = yy - 0.391_762_3 * u - 0.812_967_6 * v;
                let b = yy + 2.017_232_2 * u;
                let o = &mut orow[x * 4..x * 4 + 4];
                o[0] = (r + 0.5).clamp(0.0, 255.0) as u8;
                o[1] = (g + 0.5).clamp(0.0, 255.0) as u8;
                o[2] = (b + 0.5).clamp(0.0, 255.0) as u8;
                o[3] = 255;
            }
        }
    }
}

const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47,
    55, 62, 63,
];

/// Default intra quantiser matrix (natural order).
const DEFAULT_INTRA: [u8; 64] = [
    8, 16, 19, 22, 26, 27, 29, 34, 16, 16, 22, 24, 27, 29, 34, 37, 19, 22, 26, 27, 29, 34, 34, 38, 22, 22, 26, 27, 29,
    34, 37, 40, 22, 26, 27, 29, 32, 35, 40, 48, 26, 27, 29, 32, 35, 40, 48, 58, 26, 27, 29, 34, 38, 46, 56, 69, 27, 29,
    35, 38, 46, 56, 69, 83,
];

struct Tables {
    mba: Vlc,
    mb_i: Vlc,
    mb_p: Vlc,
    mb_b: Vlc,
    cbp: Vlc,
    motion: Vlc,
    dc_luma: Vlc,
    dc_chroma: Vlc,
    dct: Vlc,
    /// IDCT basis: `[x][u] = C(u)/2 · cos((2x+1)uπ/16)`.
    idct: [[f32; 8]; 8],
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let mc = motion_codes();
        let mc: Vec<(&str, i32)> = mc.iter().map(|(c, v)| (c.as_str(), *v)).collect();
        let mut idct = [[0f32; 8]; 8];
        for (x, row) in idct.iter_mut().enumerate() {
            for (u, e) in row.iter_mut().enumerate() {
                let c = if u == 0 { std::f64::consts::FRAC_1_SQRT_2 } else { 1.0 };
                *e = (c / 2.0 * ((2 * x + 1) as f64 * u as f64 * std::f64::consts::PI / 16.0).cos()) as f32;
            }
        }
        Tables {
            mba: Vlc::build(MBA),
            mb_i: Vlc::build(MB_TYPE_I),
            mb_p: Vlc::build(MB_TYPE_P),
            mb_b: Vlc::build(MB_TYPE_B),
            cbp: Vlc::build(CBP),
            motion: Vlc::build(&mc),
            dc_luma: Vlc::build(DC_LUMA),
            dc_chroma: Vlc::build(DC_CHROMA),
            dct: Vlc::build(DCT_NEXT),
            idct,
        }
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SequenceInfo {
    pub width: u32,
    pub height: u32,
    pub frame_rate_code: u8,
    pub aspect_code: u8,
}

impl SequenceInfo {
    /// Frames per second for `frame_rate_code` (Table 2-D.4).
    pub fn fps(&self) -> f64 {
        match self.frame_rate_code {
            1 => 24000.0 / 1001.0,
            2 => 24.0,
            3 => 25.0,
            4 => 30000.0 / 1001.0,
            5 => 30.0,
            6 => 50.0,
            7 => 60000.0 / 1001.0,
            8 => 60.0,
            _ => 30.0,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Motion {
    full_pel: bool,
    r_size: u32,
    h: i32,
    v: i32,
}

pub struct Decoder {
    seq: Option<SequenceInfo>,
    mb_w: usize,
    mb_h: usize,
    intra_q: [u8; 64],
    non_intra_q: [u8; 64],
    /// Older and newer reference (anchor) pictures.
    fwd: Option<Picture>,
    bwd: Option<Picture>,
    /// Whether `bwd` was already returned (it is shown when the next anchor arrives).
    bwd_pending: bool,
    // Per-picture state.
    kind: u8,
    temporal_reference: u16,
    mf: Motion,
    mb: Motion,
    qscale: i32,
    dc_pred: [i32; 3],
    mb_addr: i64,
    mb_row: usize,
    mb_col: usize,
    mb_type: i32,
    /// Spare buffer reused for the next picture.
    spare: Option<Picture>,
    pub pictures_decoded: u64,
    /// Intra DC precision − 8 (0..=3; MPEG-1 proper is 0).
    dc_precision: u32,
}

impl Default for Decoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Decoder {
    pub fn new() -> Decoder {
        Decoder {
            seq: None,
            mb_w: 0,
            mb_h: 0,
            intra_q: DEFAULT_INTRA,
            non_intra_q: [16; 64],
            fwd: None,
            bwd: None,
            bwd_pending: false,
            kind: 0,
            temporal_reference: 0,
            mf: Motion::default(),
            mb: Motion::default(),
            qscale: 1,
            dc_pred: [128; 3],
            mb_addr: 0,
            mb_row: 0,
            mb_col: 0,
            mb_type: 0,
            spare: None,
            pictures_decoded: 0,
            dc_precision: 0,
        }
    }

    fn dc_reset(&self) -> [i32; 3] {
        [1 << (7 + self.dc_precision); 3]
    }

    pub fn sequence(&self) -> Option<SequenceInfo> {
        self.seq
    }

    /// Decodes every picture in `data` (whole units: headers + pictures).
    /// Returns the pictures that became displayable, in display order.
    pub fn decode(&mut self, data: &[u8]) -> Result<Vec<Picture>> {
        let mut out = Vec::new();
        let mut b = Bits::new(data);
        let mut code = b.next_start_code();
        while let Some(c) = code {
            match c {
                0xB3 => {
                    self.sequence_header(&mut b)?;
                    code = b.next_start_code();
                }
                0x00 => {
                    let start = b.pos() / 8;
                    // The picture runs to the next picture / sequence / GOP / end code.
                    let mut end = data.len();
                    let mut i = start;
                    while i + 3 < data.len() {
                        if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 && matches!(data[i + 3], 0x00 | 0xB3 | 0xB7 | 0xB8) {
                            end = i;
                            break;
                        }
                        i += 1;
                    }
                    self.picture(&data[..end], start, &mut out)?;
                    b = Bits::at_byte(data, end);
                    code = b.next_start_code();
                }
                0xB2 => {
                    self.user_data(data, b.pos() / 8);
                    code = b.next_start_code();
                }
                _ => code = b.next_start_code(),
            }
        }
        Ok(out)
    }

    /// Intra DC precision in bits (8..=11). Sofdec2 encodes MGR:R's movies
    /// with 11 (`VIDEO_HDRINFO.mpeg_dcprec`, and a TMPGEnc `IDCPREC` user
    /// data block in every sequence header: an MPEG-2 feature inside an
    /// MPEG-1 stream).
    pub fn set_dc_precision(&mut self, bits: u32) {
        self.dc_precision = bits.clamp(8, 11) - 8;
    }

    pub fn dc_precision(&self) -> u32 {
        self.dc_precision + 8
    }

    /// TMPGEnc user data: `"IDCPREC\0" "00000008" "0000000N"` sets the
    /// intra DC precision to 8 + N.
    fn user_data(&mut self, data: &[u8], start: usize) {
        let end = data[start..].windows(3).position(|w| w == [0, 0, 1]).map_or(data.len(), |p| start + p);
        let u = &data[start..end];
        if let Some(p) = u.windows(8).position(|w| w == b"IDCPREC\0") {
            let v = u.get(p + 16..p + 24).and_then(|s| std::str::from_utf8(s).ok()).and_then(|s| s.parse::<u32>().ok());
            if let Some(n) = v.filter(|n| *n <= 3) {
                self.dc_precision = n;
            }
        }
    }

    /// The last anchor, once the stream has ended.
    pub fn flush(&mut self) -> Option<Picture> {
        if self.bwd_pending {
            self.bwd_pending = false;
            return self.bwd.clone();
        }
        None
    }

    fn sequence_header(&mut self, b: &mut Bits) -> Result<()> {
        let width = b.read(12);
        let height = b.read(12);
        let aspect_code = b.read(4) as u8;
        let frame_rate_code = b.read(4) as u8;
        b.skip(18 + 1 + 10 + 1); // bit rate, marker, vbv buffer, constrained
        if b.read_bit() {
            for &z in ZIGZAG.iter() {
                self.intra_q[z] = b.read(8) as u8;
            }
        } else {
            self.intra_q = DEFAULT_INTRA;
        }
        if b.read_bit() {
            for &z in ZIGZAG.iter() {
                self.non_intra_q[z] = b.read(8) as u8;
            }
        } else {
            self.non_intra_q = [16; 64];
        }
        if width == 0 || height == 0 {
            return Err(bad("zero picture size"));
        }
        let info = SequenceInfo { width, height, frame_rate_code, aspect_code };
        if self.seq.map(|s| (s.width, s.height)) != Some((width, height)) {
            self.mb_w = (width as usize).div_ceil(16);
            self.mb_h = (height as usize).div_ceil(16);
            self.fwd = None;
            self.bwd = None;
            self.bwd_pending = false;
            self.spare = None;
        }
        self.seq = Some(info);
        Ok(())
    }

    fn picture(&mut self, data: &[u8], start: usize, out: &mut Vec<Picture>) -> Result<()> {
        let seq = self.seq.ok_or(DecodeError::NoSequence)?;
        let mut b = Bits::at_byte(data, start);
        self.temporal_reference = b.read(10) as u16;
        self.kind = b.read(3) as u8;
        b.skip(16); // vbv_delay
        if self.kind == 2 || self.kind == 3 {
            self.mf.full_pel = b.read_bit();
            let f = b.read(3);
            if f == 0 {
                return Err(bad("forward_f_code 0"));
            }
            self.mf.r_size = f - 1;
        }
        if self.kind == 3 {
            self.mb.full_pel = b.read_bit();
            let f = b.read(3);
            if f == 0 {
                return Err(bad("backward_f_code 0"));
            }
            self.mb.r_size = f - 1;
        }
        if !(1..=3).contains(&self.kind) {
            // D pictures (4) never appear in MGR:R's movies.
            return Err(bad(format!("unsupported picture type {}", self.kind)));
        }
        // A B picture before two anchors (open GOP after a cut) cannot be shown.
        if self.kind == 3 && (self.fwd.is_none() || self.bwd.is_none()) {
            return Ok(());
        }
        if self.kind == 2 && self.bwd.is_none() {
            return Ok(());
        }
        let mut cur = self.spare.take().unwrap_or_else(|| Picture::new(self.mb_w, self.mb_h, seq.width, seq.height));
        cur.kind = self.kind;
        cur.temporal_reference = self.temporal_reference;
        // Slices.
        let mut code = b.next_start_code();
        while let Some(c) = code {
            if (0x01..=0xAF).contains(&c) {
                self.slice(&mut b, c as usize, &mut cur).map_err(|e| bad(format!("{e} (picture {} type {} slice {c} mb {})", self.pictures_decoded, self.kind, self.mb_addr)))?;
                code = b.next_start_code();
            } else if c == 0x00 || c == 0xB3 || c == 0xB7 || c == 0xB8 {
                break;
            } else {
                code = b.next_start_code();
            }
        }
        self.pictures_decoded += 1;
        if self.kind == 3 {
            out.push(cur.clone());
            self.spare = Some(cur);
        } else {
            // New anchor: the previous one becomes displayable.
            if self.bwd_pending {
                if let Some(p) = &self.bwd {
                    out.push(p.clone());
                }
            }
            self.spare = self.fwd.take();
            self.fwd = self.bwd.take();
            self.bwd = Some(cur);
            self.bwd_pending = true;
        }
        Ok(())
    }

    fn slice(&mut self, b: &mut Bits, vertical: usize, cur: &mut Picture) -> Result<()> {
        if vertical > self.mb_h {
            return Err(bad("slice below the picture"));
        }
        self.qscale = b.read(5) as i32;
        while b.read_bit() {
            b.skip(8);
        }
        self.dc_pred = self.dc_reset();
        self.mf.h = 0;
        self.mf.v = 0;
        self.mb.h = 0;
        self.mb.v = 0;
        self.mb_addr = ((vertical - 1) * self.mb_w) as i64 - 1;
        let mut first = true;
        loop {
            self.macroblock(b, cur, first)?;
            first = false;
            if b.start_code_ahead() {
                break;
            }
        }
        Ok(())
    }

    fn macroblock(&mut self, b: &mut Bits, cur: &mut Picture, first: bool) -> Result<()> {
        let t = tables();
        let mut increment = 0i64;
        let mut v = t.mba.read(b).ok_or_else(|| bad("bad macroblock address increment"))?;
        loop {
            match v {
                MBA_STUFFING => {}
                MBA_ESCAPE => increment += 33,
                _ => break,
            }
            v = t.mba.read(b).ok_or_else(|| bad("bad macroblock address increment"))?;
        }
        increment += v as i64;
        let count = (self.mb_w * self.mb_h) as i64;
        if first {
            self.mb_addr += increment;
        } else {
            if self.mb_addr + increment >= count {
                return Err(bad("macroblock address past the picture"));
            }
            if increment > 1 {
                // Skipped macroblocks.
                self.dc_pred = self.dc_reset();
                if self.kind == 2 {
                    self.mf.h = 0;
                    self.mf.v = 0;
                }
                while increment > 1 {
                    self.mb_addr += 1;
                    self.set_rowcol();
                    self.predict(cur);
                    increment -= 1;
                }
            }
            self.mb_addr += 1;
        }
        if self.mb_addr < 0 || self.mb_addr >= count {
            return Err(bad("macroblock address out of range"));
        }
        self.set_rowcol();
        let table = match self.kind {
            1 => &t.mb_i,
            2 => &t.mb_p,
            _ => &t.mb_b,
        };
        self.mb_type = table.read(b).ok_or_else(|| bad("bad macroblock type"))?;
        if self.mb_type & MB_QUANT != 0 {
            self.qscale = b.read(5) as i32;
        }
        let intra = self.mb_type & MB_INTRA != 0;
        if intra {
            self.mf.h = 0;
            self.mf.v = 0;
            self.mb.h = 0;
            self.mb.v = 0;
        } else {
            self.dc_pred = self.dc_reset();
            if self.mb_type & MB_FORWARD != 0 {
                self.mf.h = decode_motion(b, &t.motion, self.mf.r_size, self.mf.h)?;
                self.mf.v = decode_motion(b, &t.motion, self.mf.r_size, self.mf.v)?;
            } else if self.kind == 2 {
                self.mf.h = 0;
                self.mf.v = 0;
            }
            if self.mb_type & MB_BACKWARD != 0 {
                self.mb.h = decode_motion(b, &t.motion, self.mb.r_size, self.mb.h)?;
                self.mb.v = decode_motion(b, &t.motion, self.mb.r_size, self.mb.v)?;
            }
            self.predict(cur);
        }
        let cbp = if self.mb_type & MB_PATTERN != 0 {
            t.cbp.read(b).ok_or_else(|| bad("bad coded block pattern"))?
        } else if intra {
            0x3F
        } else {
            0
        };
        for blk in 0..6 {
            if cbp & (0x20 >> blk) != 0 {
                self.block(b, cur, blk, intra)?;
            }
        }
        Ok(())
    }

    fn set_rowcol(&mut self) {
        self.mb_row = self.mb_addr as usize / self.mb_w;
        self.mb_col = self.mb_addr as usize % self.mb_w;
    }

    /// Motion-compensated prediction of the current macroblock into `cur`.
    fn predict(&mut self, cur: &mut Picture) {
        let (mut fwd, mut bwd) = (false, false);
        if self.kind == 2 {
            fwd = true;
        } else if self.kind == 3 {
            fwd = self.mb_type & MB_FORWARD != 0;
            bwd = self.mb_type & MB_BACKWARD != 0;
        }
        // P pictures predict from the newest anchor (`bwd` until this one is stored).
        let (fref, bref) = if self.kind == 2 { (self.bwd.as_ref(), None) } else { (self.fwd.as_ref(), self.bwd.as_ref()) };
        let mut any = false;
        if fwd {
            if let Some(r) = fref {
                let (h, v) = if self.mf.full_pel { (self.mf.h << 1, self.mf.v << 1) } else { (self.mf.h, self.mf.v) };
                mc_macroblock(cur, r, self.mb_col, self.mb_row, h, v, false);
                any = true;
            }
        }
        if bwd {
            if let Some(r) = bref {
                let (h, v) = if self.mb.full_pel { (self.mb.h << 1, self.mb.v << 1) } else { (self.mb.h, self.mb.v) };
                mc_macroblock(cur, r, self.mb_col, self.mb_row, h, v, any);
            }
        }
    }

    fn block(&mut self, b: &mut Bits, cur: &mut Picture, blk: usize, intra: bool) -> Result<()> {
        let t = tables();
        let mut coef = [0i32; 64];
        let mut n = 0usize;
        let mut nonzero_ac = false;
        if intra {
            let (vlc, k) = if blk < 4 { (&t.dc_luma, 0) } else { (&t.dc_chroma, blk - 3) };
            let size = vlc.read(b).ok_or_else(|| bad("bad dc size"))? as u32;
            if size > 0 {
                let v = b.read(size) as i32;
                let diff = if v & (1 << (size - 1)) != 0 { v } else { v - (1 << size) + 1 };
                self.dc_pred[k] += diff;
            }
            coef[0] = self.dc_pred[k] << (3 - self.dc_precision);
            n = 1;
        }
        let q = if intra { &self.intra_q } else { &self.non_intra_q };
        loop {
            let (run, level);
            if !intra && n == 0 && b.peek(1) == 1 {
                // dct_coeff_first: `1s` = (0, ±1).
                b.skip(1);
                run = 0;
                level = if b.read_bit() { -1 } else { 1 };
            } else {
                let v = t.dct.read(b).ok_or_else(|| bad("bad dct coefficient"))?;
                if v == DCT_EOB {
                    break;
                }
                if v == DCT_ESCAPE {
                    run = b.read(6) as i32;
                    let l = b.read(8) as i32;
                    level = match l {
                        0 => b.read(8) as i32,
                        128 => b.read(8) as i32 - 256,
                        l if l > 128 => l - 256,
                        l => l,
                    };
                } else {
                    run = v >> 8;
                    let l = v & 0xFF;
                    level = if b.read_bit() { -l } else { l };
                }
            }
            n += run as usize;
            if n > 63 {
                return Err(bad("coefficient index past 63"));
            }
            let z = ZIGZAG[n];
            let w = q[z] as i32;
            let mut l = if intra {
                (2 * level * self.qscale * w) / 16
            } else {
                ((2 * level + level.signum()) * self.qscale * w) / 16
            };
            if l & 1 == 0 && l != 0 {
                l -= l.signum();
            }
            coef[z] = l.clamp(-2048, 2047);
            if z != 0 {
                nonzero_ac = true;
            }
            n += 1;
        }
        // Destination.
        let (plane, stride, x, y) = match blk {
            0..=3 => (&mut cur.y, cur.y_stride, self.mb_col * 16 + (blk & 1) * 8, self.mb_row * 16 + (blk >> 1) * 8),
            4 => (&mut cur.cb, cur.c_stride, self.mb_col * 8, self.mb_row * 8),
            _ => (&mut cur.cr, cur.c_stride, self.mb_col * 8, self.mb_row * 8),
        };
        let mut px = [0i32; 64];
        if nonzero_ac {
            idct(&coef, &mut px, &t.idct);
        } else {
            // DC only: a flat block of DC / 8, rounded.
            let v = ((coef[0] as f32) / 8.0).round() as i32;
            px = [v.clamp(-256, 255); 64];
        }
        for r in 0..8 {
            let row = &mut plane[(y + r) * stride + x..(y + r) * stride + x + 8];
            for c in 0..8 {
                let v = if intra { px[r * 8 + c] } else { row[c] as i32 + px[r * 8 + c] };
                row[c] = v.clamp(0, 255) as u8;
            }
        }
        Ok(())
    }
}

fn decode_motion(b: &mut Bits, vlc: &Vlc, r_size: u32, pred: i32) -> Result<i32> {
    let f = 1i32 << r_size;
    let code = vlc.read(b).ok_or_else(|| bad("bad motion code"))?;
    let d = if code != 0 && f != 1 {
        let r = b.read(r_size) as i32;
        let d = ((code.abs() - 1) << r_size) + r + 1;
        if code < 0 {
            -d
        } else {
            d
        }
    } else {
        code
    };
    let mut m = pred + d;
    if m > (f << 4) - 1 {
        m -= f << 5;
    } else if m < -(f << 4) {
        m += f << 5;
    }
    Ok(m)
}

/// Separable float IDCT (f32, 8×8), output rounded and saturated to [-256, 255].
fn idct(coef: &[i32; 64], out: &mut [i32; 64], basis: &[[f32; 8]; 8]) {
    // basis_t[u][x] = T[x][u]: rows of 8 lanes for vectorised accumulation.
    let mut bt = [[0f32; 8]; 8];
    for (x, row) in basis.iter().enumerate() {
        for (u, &v) in row.iter().enumerate() {
            bt[u][x] = v;
        }
    }
    let mut tmp = [[0f32; 8]; 8];
    let mut rows_used = [false; 8];
    // Rows: G[v][·] = Σ_u F[v][u] · T[·][u].
    for v in 0..8 {
        let row = &coef[v * 8..v * 8 + 8];
        if row.iter().all(|&c| c == 0) {
            continue;
        }
        rows_used[v] = true;
        let mut acc = [0f32; 8];
        for u in 0..8 {
            if row[u] != 0 {
                let f = row[u] as f32;
                for x in 0..8 {
                    acc[x] += f * bt[u][x];
                }
            }
        }
        tmp[v] = acc;
    }
    // Columns: p[y][·] = Σ_v T[y][v] · G[v][·].
    for y in 0..8 {
        let mut acc = [0f32; 8];
        for v in 0..8 {
            if rows_used[v] {
                let t = basis[y][v];
                for x in 0..8 {
                    acc[x] += t * tmp[v][x];
                }
            }
        }
        for x in 0..8 {
            out[y * 8 + x] = (acc[x].round() as i32).clamp(-256, 255);
        }
    }
}

/// Half-pel prediction of one macroblock (16×16 luma, 8×8 chroma) from
/// `r` into `cur`; `avg` averages with what `cur` already holds (bidirectional).
fn mc_macroblock(cur: &mut Picture, r: &Picture, col: usize, row: usize, h: i32, v: i32, avg: bool) {
    mc_block(&mut cur.y, &r.y, cur.y_stride, col * 16, row * 16, 16, h, v, avg);
    // Chroma vectors: luma / 2, truncated toward zero.
    let (ch, cv) = (h / 2, v / 2);
    mc_block(&mut cur.cb, &r.cb, cur.c_stride, col * 8, row * 8, 8, ch, cv, avg);
    mc_block(&mut cur.cr, &r.cr, cur.c_stride, col * 8, row * 8, 8, ch, cv, avg);
}

#[allow(clippy::too_many_arguments)]
fn mc_block(dst: &mut [u8], src: &[u8], stride: usize, x: usize, y: usize, size: usize, h: i32, v: i32, avg: bool) {
    let rows = src.len() / stride;
    let sx = x as i32 + (h >> 1);
    let sy = y as i32 + (v >> 1);
    let (oh, ov) = ((h & 1) as usize, (v & 1) as usize);
    let inside = sx >= 0 && sy >= 0 && (sx as usize + size + oh) <= stride && (sy as usize + size + ov) <= rows;
    if inside {
        // Fast path: whole rows, one loop per half-pel case.
        let (sx, sy) = (sx as usize, sy as usize);
        for j in 0..size {
            let s0 = &src[(sy + j) * stride + sx..][..size + oh];
            let s1 = if ov == 1 { &src[(sy + j + 1) * stride + sx..][..size + oh] } else { s0 };
            let d = &mut dst[(y + j) * stride + x..(y + j) * stride + x + size];
            let mut p = [0u8; 16];
            match (oh, ov) {
                (0, 0) => p[..size].copy_from_slice(&s0[..size]),
                (1, 0) => {
                    for i in 0..size {
                        p[i] = ((s0[i] as u16 + s0[i + 1] as u16 + 1) >> 1) as u8;
                    }
                }
                (0, 1) => {
                    for i in 0..size {
                        p[i] = ((s0[i] as u16 + s1[i] as u16 + 1) >> 1) as u8;
                    }
                }
                _ => {
                    for i in 0..size {
                        p[i] = ((s0[i] as u16 + s0[i + 1] as u16 + s1[i] as u16 + s1[i + 1] as u16 + 2) >> 2) as u8;
                    }
                }
            }
            if avg {
                for i in 0..size {
                    d[i] = ((d[i] as u16 + p[i] as u16 + 1) >> 1) as u8;
                }
            } else {
                d.copy_from_slice(&p[..size]);
            }
        }
        return;
    }
    let at = |xx: i32, yy: i32| -> u32 {
        if inside {
            src[yy as usize * stride + xx as usize] as u32
        } else {
            let xx = xx.clamp(0, stride as i32 - 1) as usize;
            let yy = yy.clamp(0, rows as i32 - 1) as usize;
            src[yy * stride + xx] as u32
        }
    };
    for j in 0..size {
        let d = &mut dst[(y + j) * stride + x..(y + j) * stride + x + size];
        let yy = sy + j as i32;
        for (i, o) in d.iter_mut().enumerate() {
            let xx = sx + i as i32;
            let p = match (oh, ov) {
                (0, 0) => at(xx, yy),
                (1, 0) => (at(xx, yy) + at(xx + 1, yy) + 1) >> 1,
                (0, 1) => (at(xx, yy) + at(xx, yy + 1) + 1) >> 1,
                _ => (at(xx, yy) + at(xx + 1, yy) + at(xx, yy + 1) + at(xx + 1, yy + 1) + 2) >> 2,
            };
            *o = if avg { ((*o as u32 + p + 1) >> 1) as u8 } else { p as u8 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idct_dc_matches_flat() {
        let t = tables();
        let mut c = [0i32; 64];
        c[0] = 800;
        c[1] = 0;
        let mut o = [0i32; 64];
        idct(&c, &mut o, &t.idct);
        assert!(o.iter().all(|&v| v == 100));
    }

    #[test]
    fn motion_wraps() {
        // pred 15, +2 with f = 1 wraps at 16 to -16 + 1.
        let mc = motion_codes();
        let refs: Vec<(&str, i32)> = mc.iter().map(|(c, v)| (c.as_str(), *v)).collect();
        let vlc = Vlc::build(&refs);
        let data = [0b0010_0000u8, 0, 0, 0]; // "0010" = +2
        let mut b = Bits::new(&data);
        assert_eq!(decode_motion(&mut b, &vlc, 0, 15).unwrap(), -15);
    }
}
