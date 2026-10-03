//! CRI `@UTF` tables: the big-endian columnar tables CPK headers and TOCs
//! are stored in.
//!
//! Layout (offsets relative to the table start, all big-endian):
//! ```text
//! 0x00 "@UTF"        0x04 u32 table size (counted from 0x08)
//! 0x08 u16 version   0x0A u16 rows offset   0x0C u32 strings offset
//! 0x10 u32 data off  0x14 u32 name offset   0x18 u16 columns
//! 0x1A u16 row width 0x1C u32 rows          0x20 column schema...
//! ```
//! Rows/strings/data offsets are relative to 0x08.

use crate::error::{check_magic, slice, Error, Result};
use byteorder::{BigEndian as BE, ByteOrder};

const FLAG_NAME: u8 = 0x10;
const FLAG_DEFAULT: u8 = 0x20;
const FLAG_ROW: u8 = 0x40;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    U8(u8),
    I8(i8),
    U16(u16),
    I16(i16),
    U32(u32),
    I32(i32),
    U64(u64),
    I64(i64),
    F32(f32),
    F64(f64),
    Str(String),
    /// Offset/size of a blob inside the table's data area (resolved to bytes).
    Data(Vec<u8>),
    None,
}

impl Value {
    pub fn as_u64(&self) -> Option<u64> {
        Some(match *self {
            Value::U8(v) => v as u64,
            Value::I8(v) => v as u64,
            Value::U16(v) => v as u64,
            Value::I16(v) => v as u64,
            Value::U32(v) => v as u64,
            Value::I32(v) => v as u64,
            Value::U64(v) => v,
            Value::I64(v) => v as u64,
            _ => return None,
        })
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Column {
    pub name: String,
    pub flags: u8,
    pub ty: u8,
}

#[derive(Debug, Clone)]
pub struct UtfTable {
    pub name: String,
    pub columns: Vec<Column>,
    /// rows[r][c]
    pub rows: Vec<Vec<Value>>,
}

/// CPK tables can be XOR-obfuscated; this undoes it in place.
pub fn decrypt(buf: &mut [u8]) {
    let mut m: u32 = 0x0000_655f;
    let t: u32 = 0x0000_4115;
    for b in buf.iter_mut() {
        *b ^= (m & 0xff) as u8;
        m = m.wrapping_mul(t);
    }
}

fn read_cstr(strings: &[u8], off: usize) -> String {
    let s = strings.get(off..).unwrap_or(&[]);
    let end = s.iter().position(|&b| b == 0).unwrap_or(s.len());
    String::from_utf8_lossy(&s[..end]).into_owned()
}

impl UtfTable {
    /// Parses a table starting at `data[0]`, decrypting it first if needed.
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() >= 4 && &data[..4] != b"@UTF" {
            let mut copy = data.to_vec();
            decrypt(&mut copy);
            check_magic(&copy, b"@UTF", "@UTF")?;
            return Self::parse_plain(&copy);
        }
        Self::parse_plain(data)
    }

    fn parse_plain(data: &[u8]) -> Result<Self> {
        check_magic(data, b"@UTF", "@UTF")?;
        let hdr = slice(data, 0, 0x20)?;
        let table_size = BE::read_u32(&hdr[4..]) as usize;
        let body = slice(data, 8, table_size)?;
        let rows_offset = BE::read_u16(&hdr[0x0A..]) as usize;
        let strings_offset = BE::read_u32(&hdr[0x0C..]) as usize;
        let data_offset = BE::read_u32(&hdr[0x10..]) as usize;
        let name_offset = BE::read_u32(&hdr[0x14..]) as usize;
        let ncols = BE::read_u16(&hdr[0x18..]) as usize;
        let row_width = BE::read_u16(&hdr[0x1A..]) as usize;
        let nrows = BE::read_u32(&hdr[0x1C..]) as usize;

        let strings = body.get(strings_offset..data_offset).unwrap_or(&[]);
        let blob = body.get(data_offset..).unwrap_or(&[]);
        let name = read_cstr(strings, name_offset);

        // Schema starts at body + 0x18 (== table + 0x20).
        let mut pos = 0x18usize;
        let mut columns = Vec::with_capacity(ncols);
        let mut defaults = Vec::with_capacity(ncols);
        for _ in 0..ncols {
            let fb = *body.get(pos).ok_or(Error::Eof(pos))?;
            pos += 1;
            let flags = fb & 0xF0;
            let ty = fb & 0x0F;
            let mut cname = String::new();
            if flags & FLAG_NAME != 0 {
                let off = BE::read_u32(slice(body, pos, 4)?) as usize;
                pos += 4;
                cname = read_cstr(strings, off);
            }
            let mut def = Value::None;
            if flags & FLAG_DEFAULT != 0 {
                let (v, n) = read_value(body, pos, ty, strings, blob)?;
                def = v;
                pos += n;
            }
            columns.push(Column { name: cname, flags, ty });
            defaults.push(def);
        }

        let mut rows = Vec::with_capacity(nrows);
        for r in 0..nrows {
            let mut p = rows_offset + r * row_width;
            let mut row = Vec::with_capacity(ncols);
            for (c, col) in columns.iter().enumerate() {
                if col.flags & FLAG_ROW != 0 {
                    let (v, n) = read_value(body, p, col.ty, strings, blob)?;
                    p += n;
                    row.push(v);
                } else {
                    row.push(defaults[c].clone());
                }
            }
            rows.push(row);
        }
        Ok(UtfTable { name, columns, rows })
    }

    pub fn column(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|c| c.name == name)
    }

    pub fn get(&self, row: usize, name: &str) -> Option<&Value> {
        self.rows.get(row)?.get(self.column(name)?)
    }

    pub fn get_u64(&self, row: usize, name: &str) -> Option<u64> {
        self.get(row, name)?.as_u64()
    }

    pub fn get_str(&self, row: usize, name: &str) -> Option<&str> {
        self.get(row, name)?.as_str()
    }
}

fn read_value(body: &[u8], p: usize, ty: u8, strings: &[u8], blob: &[u8]) -> Result<(Value, usize)> {
    Ok(match ty {
        0x0 => (Value::U8(slice(body, p, 1)?[0]), 1),
        0x1 => (Value::I8(slice(body, p, 1)?[0] as i8), 1),
        0x2 => (Value::U16(BE::read_u16(slice(body, p, 2)?)), 2),
        0x3 => (Value::I16(BE::read_i16(slice(body, p, 2)?)), 2),
        0x4 => (Value::U32(BE::read_u32(slice(body, p, 4)?)), 4),
        0x5 => (Value::I32(BE::read_i32(slice(body, p, 4)?)), 4),
        0x6 => (Value::U64(BE::read_u64(slice(body, p, 8)?)), 8),
        0x7 => (Value::I64(BE::read_i64(slice(body, p, 8)?)), 8),
        0x8 => (Value::F32(BE::read_f32(slice(body, p, 4)?)), 4),
        0x9 => (Value::F64(BE::read_f64(slice(body, p, 8)?)), 8),
        0xA => {
            let off = BE::read_u32(slice(body, p, 4)?) as usize;
            (Value::Str(read_cstr(strings, off)), 4)
        }
        0xB => {
            let s = slice(body, p, 8)?;
            let off = BE::read_u32(s) as usize;
            let len = BE::read_u32(&s[4..]) as usize;
            (Value::Data(blob.get(off..off + len).unwrap_or(&[]).to_vec()), 8)
        }
        _ => return Err(Error::Invalid(format!("unknown @UTF column type {ty:#x}"))),
    })
}
