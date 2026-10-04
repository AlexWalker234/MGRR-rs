//! CRI Sofdec2 movies (`.usm`): a chunked container of video (`@SFV`),
//! alpha (`@ALP`), audio (`@SFA`) and info (`CRID`) streams.
//!
//! ```text
//! chunk header (0x20, big-endian):
//!   0x00 char[4] stream   0x04 u32 size of everything after 0x08
//!   0x09 u8 payload offset (from 0x08)   0x0A u16 padding at the end
//!   0x0C u8 channel   0x0F u8 kind: 0 data, 1 header (@UTF), 2 section
//!                                   end / metadata, 3 seek table (@UTF)
//!   0x10 u32 frame time   0x14 u32 time base (seconds = time / base; the
//!                         movies step 100 per frame at 3000 = 30 fps)
//! ```
//! MGR:R's movies are MPEG-1 video (`mpeg_codec` 1); `movie_ui/Title_Alpha.usm`
//! carries a second MPEG-1 stream (`@ALP`, `alpha_type` 1) with the logo's
//! alpha. Every video payload starts with 0x40 zero bytes before the
//! elementary-stream data. Nothing here decodes MPEG (subsystem 9).
//! See `docs/formats/usm.md`.

use crate::error::{slice, Error, Result};
use crate::utf::UtfTable;
use byteorder::{BigEndian as BE, ByteOrder};

pub const CHUNK_HEADER: usize = 0x20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsmChunkHeader {
    pub stream: [u8; 4],
    /// Bytes after the first 8 (header rest + payload + padding).
    pub size: u32,
    pub payload_offset: u8,
    pub padding: u16,
    pub channel: u8,
    pub kind: u8,
    pub frame_time: u32,
    pub frame_rate: u32,
}

impl UsmChunkHeader {
    pub fn parse(b: &[u8]) -> Result<Self> {
        let b = slice(b, 0, CHUNK_HEADER)?;
        let h = UsmChunkHeader {
            stream: b[..4].try_into().unwrap(),
            size: BE::read_u32(&b[4..]),
            payload_offset: b[9],
            padding: BE::read_u16(&b[0xA..]),
            channel: b[0xC],
            kind: b[0xF],
            frame_time: BE::read_u32(&b[0x10..]),
            frame_rate: BE::read_u32(&b[0x14..]),
        };
        if !h.stream.iter().all(|c| c.is_ascii_graphic()) {
            return Err(Error::Invalid(format!("USM: bad chunk signature {:02x?}", h.stream)));
        }
        if (h.payload_offset as u32) + (h.padding as u32) > h.size || (h.payload_offset as usize) < 0x18 {
            return Err(Error::Invalid(format!("USM: bad chunk layout {h:?}")));
        }
        Ok(h)
    }

    /// Total chunk length including the 8-byte prefix.
    pub fn total_len(&self) -> usize {
        8 + self.size as usize
    }

    /// Payload range relative to the chunk start.
    pub fn payload_range(&self) -> std::ops::Range<usize> {
        let start = 8 + self.payload_offset as usize;
        start..(self.total_len() - self.padding as usize)
    }

    /// Presentation time in seconds (`frame_time / frame_rate`).
    pub fn seconds(&self) -> f64 {
        if self.frame_rate == 0 {
            0.0
        } else {
            self.frame_time as f64 / self.frame_rate as f64
        }
    }
}

#[derive(Debug, Clone)]
pub struct UsmChunk<'a> {
    pub header: UsmChunkHeader,
    pub offset: usize,
    pub payload: &'a [u8],
}

/// Iterates the chunks of a whole file in memory.
pub fn chunks(data: &[u8]) -> impl Iterator<Item = Result<UsmChunk<'_>>> {
    let mut pos = 0usize;
    let mut done = false;
    std::iter::from_fn(move || {
        if done || pos + CHUNK_HEADER > data.len() {
            return None;
        }
        let r = (|| {
            let header = UsmChunkHeader::parse(&data[pos..])?;
            let chunk = slice(data, pos, header.total_len())?;
            let payload = &chunk[header.payload_range()];
            let c = UsmChunk { header, offset: pos, payload };
            pos += header.total_len();
            Ok(c)
        })();
        if r.is_err() {
            done = true;
        }
        Some(r)
    })
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct UsmVideoInfo {
    pub width: u32,
    pub height: u32,
    /// Displayed size (may be smaller than the coded size).
    pub display: [u32; 2],
    pub frames: u32,
    pub framerate: f64,
    /// 1 = MPEG-1/2 (Sofdec 1 style); 5 = H.264; 9 = VP9.
    pub codec: u32,
    /// 0 colour stream, 1 alpha stream.
    pub alpha_type: u32,
}

/// `VIDEO_HDRINFO` of a video/alpha stream header chunk.
pub fn video_info(header_payload: &[u8]) -> Result<UsmVideoInfo> {
    let t = UtfTable::parse(header_payload)?;
    let g = |n: &str| t.get_u64(0, n).unwrap_or(0) as u32;
    let fd = g("framerate_d").max(1);
    Ok(UsmVideoInfo {
        width: g("width"),
        height: g("height"),
        display: [g("disp_width"), g("disp_height")],
        frames: g("total_frames"),
        framerate: g("framerate_n") as f64 / fd as f64,
        codec: g("mpeg_codec"),
        alpha_type: g("alpha_type"),
    })
}

/// A video stream pulled out of a USM: its info and the elementary stream
/// (payloads concatenated, the 0x40-byte zero prefix of each removed).
#[derive(Debug, Clone, Default)]
pub struct UsmVideoStream {
    pub info: UsmVideoInfo,
    pub elementary: Vec<u8>,
    pub frames: u32,
}

/// Extracts the `@SFV` (or `@ALP`) stream of channel 0.
pub fn video_stream(data: &[u8], stream: &[u8; 4]) -> Result<UsmVideoStream> {
    let mut out = UsmVideoStream::default();
    let mut have_info = false;
    for c in chunks(data) {
        let c = c?;
        if &c.header.stream != stream || c.header.channel != 0 {
            continue;
        }
        match c.header.kind {
            1 if !have_info && c.payload.starts_with(b"@UTF") => {
                out.info = video_info(c.payload)?;
                have_info = true;
            }
            0 => {
                let p = c.payload;
                let skip = if p.len() >= 0x40 && p[..0x40].iter().all(|&b| b == 0) { 0x40 } else { 0 };
                // The section-end marker chunk is a short text payload.
                if p[skip..].starts_with(b"#") {
                    continue;
                }
                out.elementary.extend_from_slice(&p[skip..]);
                out.frames += 1;
            }
            _ => {}
        }
    }
    if !have_info {
        return Err(Error::Invalid(format!("USM: no {} header", String::from_utf8_lossy(stream))));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(stream: &[u8; 4], kind: u8, time: u32, payload: &[u8]) -> Vec<u8> {
        let mut c = vec![0u8; CHUNK_HEADER];
        c[..4].copy_from_slice(stream);
        BE::write_u32(&mut c[4..], (0x18 + payload.len()) as u32);
        c[9] = 0x18;
        c[0xF] = kind;
        BE::write_u32(&mut c[0x10..], time);
        BE::write_u32(&mut c[0x14..], 3000);
        c.extend_from_slice(payload);
        c
    }

    #[test]
    fn walk_and_extract() {
        let mut data = chunk(b"CRID", 1, 0, b"xx");
        let mut p = vec![0u8; 0x40];
        p.extend_from_slice(&[0, 0, 1, 0xB3, 1, 2]);
        data.extend(chunk(b"@SFV", 0, 100, &p));
        data.extend(chunk(b"@ALP", 0, 100, &[0, 0, 1, 0xB3]));
        let all: Vec<_> = chunks(&data).collect::<Result<_>>().unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[1].header.stream, *b"@SFV");
        assert!((all[1].header.seconds() - 1.0 / 30.0).abs() < 1e-9);
        assert_eq!(all[1].payload.len(), 0x46);
        // No header chunk → error.
        assert!(video_stream(&data, b"@SFV").is_err());
    }
}
