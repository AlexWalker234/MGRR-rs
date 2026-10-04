//! `Codec_<phase>.rad` / `Codec_<n>st.rad`: the radio ("codec") sequences
//! of a phase or of the codec call menu, in the `ckmsg/ckmsg_*.dat` DATs
//! next to the subtitles (`docs/radio.md`).
//!
//! Loaded with the phase's `ckmsg_p%03x.mcd` by `0x00CCA3F0` and played by
//! the codec manager (`0x01B36100`, start `0x00938DB0`, the talk step
//! `0x0093A7A0`, the wait `0x0093A6C0`, the window step `0x0093A590`).
//!
//! ```text
//! 0x00 "RAD\0"
//! 0x04 u32 record count
//! 0x08 u32 version (1: waits are seconds.millis, see `Entry::wait_ms`)
//! 0x0C u32 0
//! 0x10 records × 0x24 { u32 number, u32 kind, u32 entries offset, u32 entry count,
//!                       u32 hash, char name[16] }     (offsets from 0x10)
//!      entries × 0x20  { u32 0, u32 command, u32 a, u32 b, u32 c, u32 d, u32 e, u32 f }
//!                       (version 0: 0x18 bytes, up to `d`)
//!      strings          (offsets from 0x10)
//! ```
//! `hash` = `crc32(lowercase name) & 0x7FFFFFFF` (the trigger actions name
//! sequences by this hash, `0x00E03EA0`). Commands:
//!
//! | Command | Fields | Exe |
//! |---|---|---|
//! | 0 window | `a` 1 open / 0 close, `b` character, `d` placement | `0x0093A590` → `0x00985D60` / `0x00984680` |
//! | 1 talk | `a` character, `b` → line id string, `c` / `e` face expression, `d` 1 = stop the voice at the end | `0x0093A7A0` |
//! | 2 wait | `a` time | `0x0093A6C0` |
//!
//! The talk line id is both the Wwise event (`plffff.bnk`, `pl/plffff_us.dat`)
//! and, hashed, the subtitle's MCD event id. Ids without a voice event
//! (`PG0003`: tutorial pages) show no voice.

use crate::error::{check_magic, slice, Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};

/// A record's kind (`+4`, the codec manager's `+0x4C`): what the display
/// manager `0x00985920` does with it.
pub mod kind {
    /// Not a display (debug / internal).
    pub const NONE: u32 = 0;
    /// Real-time radio over gameplay (`cCodecRealTimeDisp`, `hud0016`).
    pub const REALTIME: u32 = 1;
    /// Forced codec window (`cCodecForcedDisp`).
    pub const FORCED: u32 = 2;
}

/// One step of a sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Open / close a character's face window.
    Window { open: bool, character: u32, placement: u32 },
    /// A line: voice event + subtitle.
    Talk {
        character: u32,
        /// The line id (version 1; empty in version 0).
        line: String,
        /// Version 1: `crc32(lowercase line) & 0x7FFFFFFF` (the subtitle's MCD
        /// event); version 0: the stored hash.
        line_hash: u32,
        /// Face expression (`c`); the exe uses `e` instead when game flag
        /// 0x30 is set (`0x00416910(0x30)`).
        expression: u32,
        expression_alt: u32,
        /// `d` = 1: stop the voice and reset the face when the step ends.
        stop_at_end: bool,
    },
    /// Wait (raw `a`; see `Entry::wait_ms`).
    Wait { raw: u32 },
    /// Commands not used by the realtime radio (pages, menu steps).
    Other { command: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub raw: [u32; 8],
    pub command: Command,
}

impl Entry {
    /// Wait length in milliseconds (`0x0093A6C0`): with version 1 the value
    /// is `seconds << 16 | milliseconds` (`0x10000` = 1 s, `300` = 0.3 s),
    /// with version 0 whole seconds.
    pub fn wait_ms(&self, version: u32) -> Option<f32> {
        let Command::Wait { raw } = self.command else { return None };
        Some(if version == 0 { raw as f32 * 1000.0 } else { ((raw >> 16) as f32 + (raw & 0xFFFF) as f32 * 0.001) * 1000.0 })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub number: u32,
    pub kind: u32,
    pub hash: u32,
    pub name: String,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rad {
    pub version: u32,
    pub records: Vec<Record>,
}

const BASE: usize = 0x10;

fn cstr(d: &[u8], off: usize) -> String {
    let s = d.get(off..).unwrap_or(&[]);
    let end = s.iter().position(|&b| b == 0).unwrap_or(s.len());
    String::from_utf8_lossy(&s[..end]).into_owned()
}

impl Rad {
    pub fn parse(d: &[u8]) -> Result<Rad> {
        check_magic(d, b"RAD\0", "RAD")?;
        let h = slice(d, 0, BASE)?;
        let n = LE::read_u32(&h[4..]) as usize;
        let version = LE::read_u32(&h[8..]);
        let table = slice(d, BASE, n.checked_mul(0x24).ok_or(Error::Eof(BASE))?)?;
        // Version 0 (older phases) has 0x18-byte entries whose talk line is
        // the line id's hash (`ckmsg_<phase>_lineid_list.dat` names it), not
        // a string offset.
        let stride = if version == 0 { 0x18 } else { 0x20 };
        let mut records = Vec::with_capacity(n);
        for r in table.as_chunks::<0x24>().0 {
            let (off, count) = (LE::read_u32(&r[8..]) as usize, LE::read_u32(&r[12..]) as usize);
            let body = slice(d, BASE + off, count.checked_mul(stride).ok_or(Error::Eof(off))?)?;
            let mut entries = Vec::with_capacity(count);
            for e in body.chunks(stride) {
                let mut raw = [0u32; 8];
                LE::read_u32_into(e, &mut raw[..stride / 4]);
                let command = match raw[1] {
                    0 => Command::Window { open: raw[2] != 0, character: raw[3], placement: raw[5] },
                    1 if version == 0 => Command::Talk { character: raw[2], line: String::new(), line_hash: raw[3], expression: raw[4], expression_alt: raw[4], stop_at_end: raw[5] == 1 },
                    1 => {
                        let at = BASE + raw[3] as usize;
                        if at >= d.len() {
                            return Err(Error::Invalid(format!("rad: line string at {at:#x} out of range")));
                        }
                        let line = cstr(d, at);
                        Command::Talk { character: raw[2], line_hash: crate::mcd::label_hash(&line), line, expression: raw[4], expression_alt: raw[6], stop_at_end: raw[5] == 1 }
                    }
                    2 => Command::Wait { raw: raw[2] },
                    c => Command::Other { command: c },
                };
                entries.push(Entry { raw, command });
            }
            let name_bytes = &r[0x14..0x24];
            let end = name_bytes.iter().position(|&b| b == 0).unwrap_or(16);
            records.push(Record {
                number: LE::read_u32(r),
                kind: LE::read_u32(&r[4..]),
                hash: LE::read_u32(&r[16..]),
                name: String::from_utf8_lossy(&name_bytes[..end]).into_owned(),
                entries,
            });
        }
        Ok(Rad { version, records })
    }

    /// A sequence by name hash (`0x00937370`).
    pub fn by_hash(&self, hash: u32) -> Option<&Record> {
        self.records.iter().find(|r| r.hash == hash)
    }

    pub fn by_name(&self, name: &str) -> Option<&Record> {
        self.by_hash(crate::mcd::label_hash(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic file: one record `x_000` = open, talk, wait 0.3 s.
    #[test]
    fn parse_synthetic() {
        let mut d = Vec::new();
        d.extend_from_slice(b"RAD\0");
        for v in [1u32, 1, 0] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        let h = crate::mcd::label_hash("x_000");
        for v in [0u32, 1, 0x24, 3, h] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        let mut name = [0u8; 16];
        name[..5].copy_from_slice(b"x_000");
        d.extend_from_slice(&name);
        let str_off = 0x24 + 3 * 0x20;
        for e in [[0u32, 0, 1, 1, 1, 0, 0, 0], [0, 1, 1, str_off, 2, 1, 99, u32::MAX], [0, 2, 300, 0, 0, 0, 0, 0]] {
            for v in e {
                d.extend_from_slice(&v.to_le_bytes());
            }
        }
        d.extend_from_slice(b"R00h1000_101010\0");
        let r = Rad::parse(&d).unwrap();
        let rec = r.by_name("X_000").unwrap();
        assert_eq!(rec.entries.len(), 3);
        assert_eq!(rec.entries[0].command, Command::Window { open: true, character: 1, placement: 0 });
        assert!(matches!(&rec.entries[1].command, Command::Talk { line, character: 1, stop_at_end: true, .. } if line == "R00h1000_101010"));
        assert_eq!(rec.entries[2].wait_ms(r.version), Some(300.0));
    }
}
