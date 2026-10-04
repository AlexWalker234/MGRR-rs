//! Message containers (`.mcd`): UI strings, subtitles and codec text with
//! the glyphs to draw them (`ui/*.dat` `mess*.mcd`, `ckmsg/*.dat`,
//! `core/coreui.dat` `MessCommon.mcd`).
//!
//! ```text
//! header (0x28): (u32 offset, u32 count) for messages, symbols, glyphs,
//!                fonts, events
//! message (0x10):   u32 → paragraphs, u32 paragraph count, u32 sequence
//!                   number, u32 event id
//! paragraph (0x14): u32 → lines, u32 line count, u32 variant index,
//!                   u32 character count, u32 font id
//! line (0x18):      u32 → text, u32 0, u32 characters, u32 characters + 1,
//!                   i32 line height (= font height), i32 0
//! text: u16 stream; a glyph is (u16 code, i16 kerning); 0x8000 ends the
//!       line, 0x8001 f is a space as wide as font f, other 0x80xx c are
//!       controls (`0x00D11C90`: 3 inserted value, 6 c / 7 highlight colour
//!       c on / off, 8, 9, 0xFFFE, 0xFFFF seen).
//!       code < 0x4000: glyph index in this file; 0x4000 + i: glyph i of
//!       the shared MessCommon.mcd (core/coreui.dat).
//! symbol (8):  u16 font id, u16 character (UTF-16), u32 glyph index
//! glyph (0x28): u32 texture id (WTB), f32 u0, v0, u1, v1, f32 width,
//!               height, above, below, horizontal
//! font (0x14):  u32 id, f32 width, height, below, horizontal
//! event (8):    u32 id, u32 message index (sorted by id)
//! ```
//! Event ids are `crc32(lowercase label) & 0x7FFFFFFF` (`OPTION_MSG_31` →
//! 0x1C2EE6D2). See `docs/formats/mcd.md`.

use crate::error::{slice, Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};
use std::collections::HashMap;

/// First glyph code that refers to MessCommon's glyph table.
pub const COMMON_BASE: u16 = 0x4000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McdChar {
    /// Glyph code (local index, or `COMMON_BASE` + MessCommon index) and the
    /// kerning added after it.
    Glyph { code: u16, kerning: i16 },
    /// 0x8001: a space; the argument is a font id and the space is that
    /// font's width wide (`0x00D11C90`).
    Space { font: u16 },
    /// Any other 0x80xx control with its argument.
    Control { code: u16, arg: u16 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct McdLine {
    pub chars: Vec<McdChar>,
    /// Character count as stored (glyphs + spaces).
    pub length: u32,
    /// Line height in pixels (the font height).
    pub height: i32,
    pub unknown: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct McdParagraph {
    /// Variant index (0, 1, ...): one paragraph per font size of the text.
    pub variant: u32,
    pub char_count: u32,
    pub font: u32,
    pub lines: Vec<McdLine>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct McdMessage {
    pub seq: u32,
    pub event: u32,
    pub paragraphs: Vec<McdParagraph>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct McdSymbol {
    pub font: u16,
    pub ch: u16,
    pub glyph: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct McdGlyph {
    pub texture: u32,
    /// u0, v0, u1, v1 (normalised).
    pub uv: [f32; 4],
    pub width: f32,
    pub height: f32,
    pub above: f32,
    pub below: f32,
    pub horizontal: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct McdFont {
    pub id: u32,
    pub width: f32,
    pub height: f32,
    pub below: f32,
    pub horizontal: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mcd {
    pub messages: Vec<McdMessage>,
    pub symbols: Vec<McdSymbol>,
    pub glyphs: Vec<McdGlyph>,
    pub fonts: Vec<McdFont>,
    /// (event id, message index)
    pub events: Vec<(u32, u32)>,
}

/// CRC-32 (IEEE, reflected), as zlib's `crc32`.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// Id of a message label / atlas entry / texture name:
/// `crc32(lowercase(name)) & 0x7FFFFFFF`.
pub fn label_hash(label: &str) -> u32 {
    crc32(label.to_ascii_lowercase().as_bytes()) & 0x7FFF_FFFF
}

impl Mcd {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let h = slice(data, 0, 0x28)?;
        let table = |i: usize, size: usize| -> Result<&[u8]> {
            let off = LE::read_u32(&h[i * 8..]) as usize;
            let n = LE::read_u32(&h[i * 8 + 4..]) as usize;
            if n > 0x40000 {
                return Err(Error::Invalid(format!("MCD: implausible count {n}")));
            }
            if n == 0 {
                return Ok(&[]);
            }
            slice(data, off, n * size)
        };
        let symbols = table(1, 8)?
            .as_chunks::<8>()
            .0
            .iter()
            .map(|s| McdSymbol { font: LE::read_u16(s), ch: LE::read_u16(&s[2..]), glyph: LE::read_u32(&s[4..]) })
            .collect();
        let glyphs = table(2, 0x28)?
            .as_chunks::<0x28>()
            .0
            .iter()
            .map(|g| {
                let f = |o: usize| LE::read_f32(&g[o..]);
                McdGlyph {
                    texture: LE::read_u32(g),
                    uv: [f(4), f(8), f(0xC), f(0x10)],
                    width: f(0x14),
                    height: f(0x18),
                    above: f(0x1C),
                    below: f(0x20),
                    horizontal: f(0x24),
                }
            })
            .collect();
        let fonts = table(3, 0x14)?
            .as_chunks::<0x14>()
            .0
            .iter()
            .map(|f| McdFont {
                id: LE::read_u32(f),
                width: LE::read_f32(&f[4..]),
                height: LE::read_f32(&f[8..]),
                below: LE::read_f32(&f[0xC..]),
                horizontal: LE::read_f32(&f[0x10..]),
            })
            .collect();
        let events = table(4, 8)?.as_chunks::<8>().0.iter().map(|e| (LE::read_u32(e), LE::read_u32(&e[4..]))).collect();
        let mut messages = Vec::new();
        for m in table(0, 0x10)?.as_chunks::<0x10>().0 {
            let n = LE::read_u32(&m[4..]) as usize;
            if n > 64 {
                return Err(Error::Invalid(format!("MCD: {n} paragraphs")));
            }
            let mut paragraphs = Vec::with_capacity(n);
            for p in slice(data, LE::read_u32(m) as usize, n * 0x14)?.as_chunks::<0x14>().0 {
                let nl = LE::read_u32(&p[4..]) as usize;
                if nl > 256 {
                    return Err(Error::Invalid(format!("MCD: {nl} lines")));
                }
                let mut lines = Vec::with_capacity(nl);
                for l in slice(data, LE::read_u32(p) as usize, nl * 0x18)?.as_chunks::<0x18>().0 {
                    let length = LE::read_u32(&l[8..]);
                    lines.push(McdLine {
                        chars: Self::parse_text(data, LE::read_u32(l) as usize, length as usize)?,
                        length,
                        height: LE::read_i32(&l[0x10..]),
                        unknown: LE::read_i32(&l[0x14..]),
                    });
                }
                paragraphs.push(McdParagraph {
                    variant: LE::read_u32(&p[8..]),
                    char_count: LE::read_u32(&p[0xC..]),
                    font: LE::read_u32(&p[0x10..]),
                    lines,
                });
            }
            messages.push(McdMessage { seq: LE::read_u32(&m[8..]), event: LE::read_u32(&m[0xC..]), paragraphs });
        }
        Ok(Mcd { messages, symbols, glyphs, fonts, events })
    }

    fn parse_text(data: &[u8], off: usize, length: usize) -> Result<Vec<McdChar>> {
        let mut out = Vec::with_capacity(length);
        let mut p = off;
        let read = |p: usize| -> Result<u16> { Ok(LE::read_u16(slice(data, p, 2)?)) };
        // A line holds `length` characters; guard against runaway text.
        for _ in 0..=length.max(1) * 4 + 16 {
            let c = read(p)?;
            p += 2;
            if c == 0x8000 {
                return Ok(out);
            }
            let arg = read(p)?;
            p += 2;
            out.push(match c {
                0x8001 => McdChar::Space { font: arg },
                c if c & 0x8000 != 0 => McdChar::Control { code: c, arg },
                c => McdChar::Glyph { code: c, kerning: arg as i16 },
            });
        }
        Err(Error::Invalid(format!("MCD: unterminated text at {off:#x}")))
    }

    pub fn message_by_event(&self, event: u32) -> Option<&McdMessage> {
        let i = self.events.iter().find(|e| e.0 == event)?.1 as usize;
        self.messages.get(i)
    }

    pub fn message_by_seq(&self, seq: u32) -> Option<&McdMessage> {
        self.messages.iter().find(|m| m.seq == seq)
    }

    pub fn message_by_label(&self, label: &str) -> Option<&McdMessage> {
        self.message_by_event(label_hash(label))
    }

    pub fn font(&self, id: u32) -> Option<&McdFont> {
        self.fonts.iter().find(|f| f.id == id)
    }

    /// glyph index → (font, character), from the symbol table.
    pub fn glyph_chars(&self) -> HashMap<u32, (u16, char)> {
        self.symbols
            .iter()
            .map(|s| (s.glyph, (s.font, char::from_u32(s.ch as u32).unwrap_or('\u{FFFD}'))))
            .collect()
    }
}

/// Decodes MCD lines to text: local glyph codes through the file's own
/// symbol table, `COMMON_BASE` codes through MessCommon's.
pub struct TextDecoder {
    local: HashMap<u32, (u16, char)>,
    common: HashMap<u32, (u16, char)>,
}

impl TextDecoder {
    pub fn new(mcd: &Mcd, common: Option<&Mcd>) -> Self {
        TextDecoder { local: mcd.glyph_chars(), common: common.map(Mcd::glyph_chars).unwrap_or_default() }
    }

    pub fn char_of(&self, code: u16) -> Option<char> {
        if code >= COMMON_BASE {
            self.common.get(&((code - COMMON_BASE) as u32)).map(|c| c.1)
        } else {
            self.local.get(&(code as u32)).map(|c| c.1)
        }
    }

    pub fn line(&self, line: &McdLine) -> String {
        let mut s = String::new();
        for c in &line.chars {
            match *c {
                McdChar::Glyph { code, .. } => s.push(self.char_of(code).unwrap_or('\u{FFFD}')),
                McdChar::Space { .. } => s.push(' '),
                McdChar::Control { code, arg } => s.push_str(&format!("{{{code:04x}:{arg}}}")),
            }
        }
        s
    }

    /// The paragraph's lines joined with '\n'.
    pub fn paragraph(&self, p: &McdParagraph) -> String {
        p.lines.iter().map(|l| self.line(l)).collect::<Vec<_>>().join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        // Confirmed against messoption.mcd's event table.
        assert_eq!(label_hash("OPTION_MSG_31"), 0x1C2E_E6D2);
        assert_eq!(label_hash("copylight"), 0x6751_3C10);
    }

    #[test]
    fn one_message() {
        // header, message, paragraph, line, text, symbol, glyph, font, event
        let mut d = vec![0u8; 0x200];
        let w = |d: &mut Vec<u8>, o: usize, v: u32| LE::write_u32(&mut d[o..], v);
        for (i, (off, n)) in [(0x28, 1), (0x100, 1), (0x108, 1), (0x130, 1), (0x144, 1)].iter().enumerate() {
            w(&mut d, i * 8, *off);
            w(&mut d, i * 8 + 4, *n);
        }
        w(&mut d, 0x28, 0x38); // message → paragraph
        w(&mut d, 0x2C, 1);
        w(&mut d, 0x30, 5);
        w(&mut d, 0x34, 0xBEEF);
        w(&mut d, 0x38, 0x4C); // paragraph → line
        w(&mut d, 0x3C, 1);
        w(&mut d, 0x44, 2);
        w(&mut d, 0x48, 8);
        w(&mut d, 0x4C, 0x64); // line → text
        w(&mut d, 0x54, 2);
        w(&mut d, 0x58, 3);
        w(&mut d, 0x5C, 39);
        for (i, v) in [0x0000u16, 0xFFFE, 0x8001, 8, 0x4002, 0, 0x8000].iter().enumerate() {
            LE::write_u16(&mut d[0x64 + 2 * i..], *v);
        }
        LE::write_u16(&mut d[0x100..], 8);
        LE::write_u16(&mut d[0x102..], b'(' as u16);
        w(&mut d, 0x104, 0);
        w(&mut d, 0x130, 8);
        w(&mut d, 0x144, 0xBEEF);
        let m = Mcd::parse(&d).unwrap();
        let msg = m.message_by_event(0xBEEF).unwrap();
        assert_eq!(msg.seq, 5);
        let line = &msg.paragraphs[0].lines[0];
        assert_eq!(line.chars.len(), 3);
        assert_eq!(line.chars[0], McdChar::Glyph { code: 0, kerning: -2 });
        assert_eq!(line.chars[1], McdChar::Space { font: 8 });
        let mut common = Mcd::default();
        common.symbols.push(McdSymbol { font: 8, ch: b'A' as u16, glyph: 2 });
        let dec = TextDecoder::new(&m, Some(&common));
        assert_eq!(dec.line(line), "( A");
        assert_eq!(m.font(8).unwrap().id, 8);
    }
}
