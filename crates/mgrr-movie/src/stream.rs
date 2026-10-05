//! Streaming playback of a USM from disk: chunks are read one at a time
//! (the cutscenes are up to 1.2 GB), video access units go through the
//! MPEG-1 decoder, `@SFA` channels through ADX decoders and the `@ALP`
//! stream (the title logo) through a second MPEG-1 decoder.

use crate::adx::{AdxDecoder, AdxHeader};
use crate::mpeg1::{Decoder, Picture};
use mgrr_formats::usm::{self, UsmChunkHeader, CHUNK_HEADER};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum MovieError {
    #[error("movie I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Format(#[from] mgrr_formats::Error),
    #[error("{0}")]
    Video(#[from] crate::mpeg1::DecodeError),
    #[error("{0}")]
    Audio(#[from] crate::adx::AdxError),
    #[error("movie: {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, MovieError>;

/// What the USM's headers say.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MovieInfo {
    pub width: u32,
    pub height: u32,
    /// `VIDEO_HDRINFO.total_frames`.
    pub frames: u32,
    /// `framerate_n / framerate_d` (29.97 for the cutscenes).
    pub fps: f64,
    pub has_alpha: bool,
    /// Per `@SFA` channel: (channels, sample rate, total samples).
    pub audio: Vec<(u32, u32, u32)>,
}

impl MovieInfo {
    pub fn duration(&self) -> f64 {
        self.frames as f64 / self.fps.max(1.0)
    }
}

/// Reads chunks sequentially from any reader.
pub struct ChunkReader<R> {
    r: R,
    pub offset: u64,
    len: u64,
}

impl<R: Read + Seek> ChunkReader<R> {
    pub fn new(mut r: R) -> Result<Self> {
        let len = r.seek(SeekFrom::End(0))?;
        r.seek(SeekFrom::Start(0))?;
        Ok(ChunkReader { r, offset: 0, len })
    }

    /// Next chunk: its header and payload bytes (`None` at the end).
    pub fn next_chunk(&mut self, buf: &mut Vec<u8>) -> Result<Option<UsmChunkHeader>> {
        if self.offset + CHUNK_HEADER as u64 > self.len {
            return Ok(None);
        }
        let mut h = [0u8; CHUNK_HEADER];
        self.r.read_exact(&mut h)?;
        let header = UsmChunkHeader::parse(&h)?;
        let total = header.total_len();
        buf.resize(total, 0);
        buf[..CHUNK_HEADER].copy_from_slice(&h);
        self.r.read_exact(&mut buf[CHUNK_HEADER..])?;
        let range = header.payload_range();
        buf.copy_within(range.clone(), 0);
        buf.truncate(range.len());
        self.offset += total as u64;
        Ok(Some(header))
    }
}

/// One decoded video frame in display order.
pub struct VideoFrame {
    pub index: u32,
    pub picture: Picture,
    /// Alpha plane (luma of the `@ALP` picture, limited range) when the
    /// movie has one.
    pub alpha: Option<Picture>,
}

/// Any seekable byte source (a file on disk, an in-memory USM).
pub trait ReadSeek: Read + Seek + Send {}
impl<T: Read + Seek + Send> ReadSeek for T {}

/// A movie being decoded front to back.
pub struct MovieStream {
    reader: ChunkReader<Box<dyn ReadSeek>>,
    pub info: MovieInfo,
    video: Decoder,
    alpha: Decoder,
    audio: Vec<Option<AdxDecoder>>,
    /// Decoded, not yet taken: frames (colour) and alpha pictures.
    frames: VecDeque<Picture>,
    alphas: VecDeque<Picture>,
    /// Interleaved samples per `@SFA` channel, not yet taken.
    pub pcm: Vec<VecDeque<i16>>,
    next_index: u32,
    buf: Vec<u8>,
    pub ended: bool,
    /// False: video chunks are skipped (audio-only analysis).
    pub decode_video: bool,
}

fn stream_is(h: &UsmChunkHeader, s: &[u8; 4]) -> bool {
    &h.stream == s
}

impl MovieStream {
    /// Opens `path` and reads the stream headers.
    pub fn open(path: &Path) -> Result<MovieStream> {
        Self::from_reader(Box::new(BufReader::with_capacity(1 << 20, File::open(path)?)))
    }

    /// A USM already in memory.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<MovieStream> {
        Self::from_reader(Box::new(std::io::Cursor::new(bytes)))
    }

    pub fn from_reader(r: Box<dyn ReadSeek>) -> Result<MovieStream> {
        let mut s = MovieStream {
            reader: ChunkReader::new(r)?,
            info: MovieInfo::default(),
            video: Decoder::new(),
            alpha: Decoder::new(),
            audio: Vec::new(),
            frames: VecDeque::new(),
            alphas: VecDeque::new(),
            pcm: Vec::new(),
            next_index: 0,
            buf: Vec::new(),
            ended: false,
            decode_video: true,
        };
        s.read_headers()?;
        Ok(s)
    }

    fn read_headers(&mut self) -> Result<()> {
        // Header chunks (kind 1) come first; stop at the first data chunk
        // but keep it (rewind to it).
        loop {
            let at = self.reader.offset;
            let mut buf = std::mem::take(&mut self.buf);
            let Some(h) = self.reader.next_chunk(&mut buf)? else { break };
            if h.kind == 0 {
                self.reader.r.seek(SeekFrom::Start(at))?;
                self.reader.offset = at;
                self.buf = buf;
                break;
            }
            if h.kind == 1 && buf.starts_with(b"@UTF") {
                if stream_is(&h, b"@SFV") || stream_is(&h, b"@ALP") {
                    // `mpeg_dcprec` (11 on every MGR:R movie); the streams'
                    // `IDCPREC` user data says the same.
                    let t = mgrr_formats::utf::UtfTable::parse(&buf)?;
                    if let Some(p) = t.get_u64(0, "mpeg_dcprec").filter(|p| (8..=11).contains(p)) {
                        let d = if stream_is(&h, b"@SFV") { &mut self.video } else { &mut self.alpha };
                        d.set_dc_precision(p as u32);
                    }
                }
                if stream_is(&h, b"@SFV") && h.channel == 0 {
                    let v = usm::video_info(&buf)?;
                    self.info.width = v.width;
                    self.info.height = v.height;
                    self.info.frames = v.frames;
                    self.info.fps = v.framerate;
                } else if stream_is(&h, b"@ALP") {
                    self.info.has_alpha = true;
                } else if stream_is(&h, b"@SFA") {
                    let t = mgrr_formats::utf::UtfTable::parse(&buf)?;
                    let g = |n: &str| t.get_u64(0, n).unwrap_or(0) as u32;
                    let ch = h.channel as usize;
                    if self.info.audio.len() <= ch {
                        self.info.audio.resize(ch + 1, (0, 0, 0));
                    }
                    self.info.audio[ch] = (g("num_channels"), g("sampling_rate"), g("total_samples"));
                }
            }
            self.buf = buf;
        }
        if self.info.width == 0 {
            return Err(MovieError::Invalid("no @SFV header".into()));
        }
        self.audio = (0..self.info.audio.len()).map(|_| None).collect();
        self.pcm = (0..self.info.audio.len()).map(|_| VecDeque::new()).collect();
        Ok(())
    }

    /// Reads and decodes one chunk. Returns false at the end of the file.
    pub fn pump(&mut self) -> Result<bool> {
        if self.ended {
            return Ok(false);
        }
        let mut buf = std::mem::take(&mut self.buf);
        let r = self.pump_chunk(&mut buf);
        self.buf = buf;
        r
    }

    fn pump_chunk(&mut self, buf: &mut Vec<u8>) -> Result<bool> {
        let Some(h) = self.reader.next_chunk(buf)? else {
            if let Some(p) = self.video.flush() {
                self.frames.push_back(p);
            }
            if let Some(p) = self.alpha.flush() {
                self.alphas.push_back(p);
            }
            self.ended = true;
            return Ok(false);
        };
        if h.kind != 0 {
            return Ok(true);
        }
        let payload: &[u8] = buf;
        if stream_is(&h, b"@SFV") || stream_is(&h, b"@ALP") {
            if payload.starts_with(b"#") {
                return Ok(true);
            }
            let skip = if payload.len() >= 0x40 && payload[..0x40].iter().all(|&b| b == 0) { 0x40 } else { 0 };
            if !self.decode_video {
                return Ok(true);
            }
            if stream_is(&h, b"@SFV") {
                let out = self.video.decode(&payload[skip..])?;
                self.frames.extend(out);
            } else {
                let out = self.alpha.decode(&payload[skip..])?;
                self.alphas.extend(out);
            }
        } else if stream_is(&h, b"@SFA") {
            let ch = h.channel as usize;
            if ch >= self.audio.len() || payload.starts_with(b"#") {
                return Ok(true);
            }
            if self.audio[ch].is_none() {
                if payload.len() >= 2 && payload[0] == 0x80 && payload[1] == 0 {
                    let hd = AdxHeader::parse(payload)?;
                    let data = payload.get(hd.data_offset..).unwrap_or(&[]);
                    let mut d = AdxDecoder::new(hd);
                    let mut tmp = Vec::new();
                    d.push(data, &mut tmp);
                    self.pcm[ch].extend(tmp);
                    self.audio[ch] = Some(d);
                }
                return Ok(true);
            }
            let mut tmp = Vec::new();
            if let Some(d) = self.audio[ch].as_mut() {
                d.push(payload, &mut tmp);
            }
            self.pcm[ch].extend(tmp);
        }
        Ok(true)
    }

    /// The next frame in display order, decoding as needed (`None` at the end).
    pub fn next_frame(&mut self) -> Result<Option<VideoFrame>> {
        loop {
            let alpha_ready = !self.info.has_alpha || !self.alphas.is_empty() || self.ended;
            if !self.frames.is_empty() && alpha_ready {
                let picture = self.frames.pop_front().unwrap();
                let alpha = if self.info.has_alpha { self.alphas.pop_front() } else { None };
                let index = self.next_index;
                self.next_index += 1;
                return Ok(Some(VideoFrame { index, picture, alpha }));
            }
            if !self.pump()? && self.frames.is_empty() {
                return Ok(None);
            }
        }
    }

    /// Decodes until `channel` has at least `frames` sample frames queued
    /// (or the file ended).
    pub fn fill_audio(&mut self, channel: usize, frames: usize) -> Result<()> {
        let n = self.info.audio.get(channel).map_or(1, |a| a.0.max(1)) as usize;
        while self.pcm.get(channel).is_some_and(|q| q.len() < frames * n) && self.pump()? {}
        Ok(())
    }

    /// Frames decoded but not yet taken.
    pub fn queued_frames(&self) -> usize {
        self.frames.len()
    }

    /// Bytes read so far.
    pub fn offset(&self) -> u64 {
        self.reader.offset
    }

    pub fn pictures_decoded(&self) -> u64 {
        self.video.pictures_decoded
    }
}
