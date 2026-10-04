//! Havok binary tagfile reader (`hkBinaryTagfile`, format version 3, as
//! written by Havok 2010.2).
//!
//! ```text
//! u32 0xCAB00D1E, u32 0xD011FACE, then a stream of tags until FILE_END.
//! int    : 1 byte = continue(7) | value bits 6..1 | sign(0), then 7 bits per
//!          byte (bit 7 = continue); value = low 6 bits | next << 6 | ...
//! string : int n; n > 0: n bytes (added to the string table), else the
//!          string table entry -n (table starts as ["", null])
//! tag 1 FILE_INFO  int version (3)
//! tag 2 METADATA   string name, int version, int parent class (0 = none),
//!                  int member count, members: string name, int type
//!                  [, int tuple size if type & 0x20] [, string class name if
//!                  the base type is OBJECT or STRUCT]
//! tag 4 OBJECT     int class index, then the struct body; objects are numbered
//!                  1.. in file order, references are those numbers (0 = null)
//! tag 7 FILE_END
//! struct body: a bit field (ceil(n/8) bytes, bit i = member i present) over
//!              all members of the class and its parents (parents first),
//!              then each present member's value.
//! types: 0 void (never stored), 1 byte, 2 int, 3 real (f32), 4/5/6/7 vec
//!        4/8/12/16 floats, 8 object ref (int), 9 struct, 10 string;
//!        | 0x10 array (int count, then elements), | 0x20 tuple (fixed count).
//! arrays: ints and vec4s start with an extra int (bytes per int, 4; floats
//!         stored per vec4: 3 or 4, the rest are zero); arrays of structs
//!         are stored column-wise: one bit field for the struct class, then
//!         each present member as a run of `count` values.
//! ```
//! Reverse-engineered from the files (no Havok code involved); see
//! `docs/formats/hkx.md`.

use super::{Container, HkxFile, Struct, Value};
use crate::error::{Error, Result};

const T_VOID: u32 = 0;
const T_BYTE: u32 = 1;
const T_INT: u32 = 2;
const T_REAL: u32 = 3;
const T_VEC4: u32 = 4;
const T_VEC8: u32 = 5;
const T_VEC12: u32 = 6;
const T_VEC16: u32 = 7;
const T_OBJECT: u32 = 8;
const T_STRUCT: u32 = 9;
const T_CSTRING: u32 = 10;
const ARRAY: u32 = 0x10;
const TUPLE: u32 = 0x20;

const TAG_FILE_INFO: i64 = 1;
const TAG_METADATA: i64 = 2;
const TAG_OBJECT: i64 = 3;
const TAG_OBJECT_REMEMBER: i64 = 4;
const TAG_FILE_END: i64 = 7;

#[derive(Debug, Clone)]
struct Member {
    name: String,
    ty: u32,
    tuple: usize,
    class: Option<String>,
}

/// A class definition (its members, parents first, are in `Reader::flat`).
#[derive(Debug, Clone)]
struct Class {
    name: String,
}

struct Reader<'a> {
    d: &'a [u8],
    o: usize,
    strings: Vec<Option<String>>,
    classes: Vec<Class>,
    /// All members (parents first) per class index, built on definition.
    flat: Vec<Vec<Member>>,
}

impl<'a> Reader<'a> {
    fn byte(&mut self) -> Result<u8> {
        let b = *self.d.get(self.o).ok_or(Error::Eof(self.o))?;
        self.o += 1;
        Ok(b)
    }

    fn int(&mut self) -> Result<i64> {
        let mut b = self.byte()?;
        let neg = b & 1 != 0;
        let mut v = ((b >> 1) & 0x3F) as i64;
        let mut shift = 6;
        while b & 0x80 != 0 {
            b = self.byte()?;
            if shift > 62 {
                return Err(Error::Invalid(format!("tagfile int too long at {:#x}", self.o)));
            }
            v |= ((b & 0x7F) as i64) << shift;
            shift += 7;
        }
        Ok(if neg { -v } else { v })
    }

    fn count(&mut self) -> Result<usize> {
        let n = self.int()?;
        if n < 0 || n as usize > self.d.len() * 8 {
            return Err(Error::Invalid(format!("bad count {n} at {:#x}", self.o)));
        }
        Ok(n as usize)
    }

    fn string(&mut self) -> Result<Option<String>> {
        let n = self.int()?;
        if n > 0 {
            let n = n as usize;
            let s = self.d.get(self.o..self.o + n).ok_or(Error::Eof(self.o))?;
            self.o += n;
            let s = String::from_utf8_lossy(s).into_owned();
            self.strings.push(Some(s.clone()));
            Ok(Some(s))
        } else {
            self.strings
                .get((-n) as usize)
                .cloned()
                .ok_or_else(|| Error::Invalid(format!("string index {} out of range at {:#x}", -n, self.o)))
        }
    }

    fn f32s(&mut self, n: usize) -> Result<Vec<f32>> {
        let b = self.d.get(self.o..self.o + 4 * n).ok_or(Error::Eof(self.o))?;
        self.o += 4 * n;
        Ok(b.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect())
    }

    fn metadata(&mut self) -> Result<()> {
        let name = self.string()?.unwrap_or_default();
        let _version = self.int()?;
        let parent = self.count()?;
        let n = self.count()?;
        let mut members = Vec::with_capacity(n);
        for _ in 0..n {
            let mname = self.string()?.unwrap_or_default();
            let ty = self.int()? as u32;
            let tuple = if ty & TUPLE != 0 { self.count()? } else { 0 };
            let class = if matches!(ty & 0xF, T_OBJECT | T_STRUCT) { self.string()? } else { None };
            members.push(Member { name: mname, ty, tuple, class });
        }
        if parent > self.classes.len() {
            return Err(Error::Invalid(format!("class {name}: parent {parent} not defined yet")));
        }
        let mut flat = if parent > 0 { self.flat[parent - 1].clone() } else { Vec::new() };
        flat.extend(members);
        self.classes.push(Class { name });
        self.flat.push(flat);
        Ok(())
    }

    fn class_by_name(&self, name: &str) -> Result<usize> {
        // Later definitions win (a file defines each class once).
        self.classes
            .iter()
            .rposition(|c| c.name == name)
            .ok_or_else(|| Error::Invalid(format!("struct class {name} not defined")))
    }

    fn bits(&mut self, n: usize) -> Result<Vec<bool>> {
        let nb = n.div_ceil(8);
        let b = self.d.get(self.o..self.o + nb).ok_or(Error::Eof(self.o))?;
        self.o += nb;
        Ok((0..n).map(|i| b[i / 8] >> (i % 8) & 1 != 0).collect())
    }

    fn struct_body(&mut self, class: usize) -> Result<Struct> {
        let members = self.flat[class].clone();
        let present = self.bits(members.len())?;
        let mut fields = Vec::new();
        for (m, p) in members.iter().zip(present) {
            if p {
                let v = self.value(m.ty, m.tuple, m.class.as_deref())?;
                fields.push((m.name.clone(), v));
            }
        }
        Ok(Struct { class: self.classes[class].name.clone(), fields })
    }

    fn object_ref(&mut self) -> Result<Value> {
        let i = self.int()?;
        Ok(Value::Object(if i > 0 { Some(i as usize - 1) } else { None }))
    }

    fn basic(&mut self, base: u32, class: Option<&str>) -> Result<Value> {
        Ok(match base {
            T_BYTE => Value::Byte(self.byte()?),
            T_INT => Value::Int(self.int()?),
            T_REAL => Value::Real(self.f32s(1)?[0]),
            T_VEC4 => Value::Vec(self.f32s(4)?),
            T_VEC8 => Value::Vec(self.f32s(8)?),
            T_VEC12 => Value::Vec(self.f32s(12)?),
            T_VEC16 => Value::Vec(self.f32s(16)?),
            T_OBJECT => self.object_ref()?,
            T_STRUCT => {
                let c = self.class_by_name(class.unwrap_or_default())?;
                Value::Struct(self.struct_body(c)?)
            }
            T_CSTRING => Value::Str(self.string()?),
            T_VOID => Value::Int(0),
            t => return Err(Error::Invalid(format!("tagfile type {t} at {:#x}", self.o))),
        })
    }

    /// `n` values of base type `base` (an array body without its count).
    fn run(&mut self, base: u32, class: Option<&str>, n: usize) -> Result<Vec<Value>> {
        if n == 0 {
            return Ok(Vec::new());
        }
        match base {
            T_BYTE => {
                let b = self.d.get(self.o..self.o + n).ok_or(Error::Eof(self.o))?;
                self.o += n;
                Ok(b.iter().map(|&x| Value::Byte(x)).collect())
            }
            T_INT => {
                let _bytes_per_int = self.int()?;
                (0..n).map(|_| self.int().map(Value::Int)).collect()
            }
            T_VEC4 => {
                let k = self.count()?.min(4);
                (0..n)
                    .map(|_| {
                        let mut v = self.f32s(k)?;
                        v.resize(4, 0.0);
                        Ok(Value::Vec(v))
                    })
                    .collect()
            }
            T_STRUCT => {
                let c = self.class_by_name(class.unwrap_or_default())?;
                let members = self.flat[c].clone();
                let present = self.bits(members.len())?;
                let mut rows: Vec<Vec<(String, Value)>> = vec![Vec::new(); n];
                for (m, p) in members.iter().zip(present) {
                    if !p {
                        continue;
                    }
                    let col = self.column(m, n)?;
                    for (row, v) in rows.iter_mut().zip(col) {
                        row.push((m.name.clone(), v));
                    }
                }
                let name = self.classes[c].name.clone();
                Ok(rows.into_iter().map(|fields| Value::Struct(Struct { class: name.clone(), fields })).collect())
            }
            _ => (0..n).map(|_| self.basic(base, class)).collect(),
        }
    }

    /// One member of a struct array: `n` values in a row.
    fn column(&mut self, m: &Member, n: usize) -> Result<Vec<Value>> {
        let base = m.ty & 0xF;
        if m.ty & ARRAY != 0 {
            (0..n)
                .map(|_| {
                    let k = self.count()?;
                    Ok(Value::Array(self.run(base, m.class.as_deref(), k)?))
                })
                .collect()
        } else if m.ty & TUPLE != 0 {
            (0..n).map(|_| Ok(Value::Array(self.run(base, m.class.as_deref(), m.tuple)?))).collect()
        } else {
            self.run(base, m.class.as_deref(), n)
        }
    }

    fn value(&mut self, ty: u32, tuple: usize, class: Option<&str>) -> Result<Value> {
        let base = ty & 0xF;
        if ty & ARRAY != 0 {
            let n = self.count()?;
            Ok(Value::Array(self.run(base, class, n)?))
        } else if ty & TUPLE != 0 {
            Ok(Value::Array(self.run(base, class, tuple)?))
        } else {
            self.basic(base, class)
        }
    }
}

/// Parses a binary tagfile.
pub fn parse(data: &[u8]) -> Result<HkxFile> {
    crate::error::check_magic(data, &super::TAGFILE_MAGIC, "Havok tagfile")?;
    let mut r = Reader { d: data, o: 8, strings: vec![Some(String::new()), None], classes: Vec::new(), flat: Vec::new() };
    let mut version = 0;
    let mut objects = Vec::new();
    while r.o < data.len() {
        let at = r.o;
        match r.int()? {
            TAG_FILE_INFO => version = r.int()?,
            TAG_METADATA => r.metadata()?,
            TAG_OBJECT | TAG_OBJECT_REMEMBER => {
                let c = r.count()?;
                if c == 0 || c > r.classes.len() {
                    return Err(Error::Invalid(format!("object of undefined class {c} at {at:#x}")));
                }
                objects.push(r.struct_body(c - 1)?);
            }
            TAG_FILE_END => break,
            t => return Err(Error::Invalid(format!("unknown tagfile tag {t} at {at:#x}"))),
        }
    }
    Ok(HkxFile { container: Container::Tagfile, version: format!("tagfile v{version}"), objects })
}

#[cfg(test)]
mod tests {
    use super::super::TAGFILE_MAGIC;
    use super::*;

    /// Encodes an int the way the tagfile does.
    fn enc(v: i64) -> Vec<u8> {
        let neg = v < 0;
        let mut a = v.unsigned_abs();
        let mut out = vec![(((a & 0x3F) << 1) as u8) | neg as u8];
        a >>= 6;
        while a > 0 {
            *out.last_mut().unwrap() |= 0x80;
            out.push((a & 0x7F) as u8);
            a >>= 7;
        }
        out
    }

    fn s(t: &str) -> Vec<u8> {
        let mut v = enc(t.len() as i64);
        v.extend(t.as_bytes());
        v
    }

    #[test]
    fn ints() {
        for v in [0i64, 1, -1, 63, 64, -65535, 65535, 0xC000, 1 << 30] {
            let b = enc(v);
            let mut r = Reader { d: &b, o: 0, strings: vec![], classes: vec![], flat: vec![] };
            assert_eq!(r.int().unwrap(), v);
            assert_eq!(r.o, b.len());
        }
        // Bytes seen in the files: FE FF 07 = 65535, 03 = -1, 80 80 06 = 0xC000.
        let mut r = Reader { d: &[0xFE, 0xFF, 0x07, 0x03, 0x80, 0x80, 0x06], o: 0, strings: vec![], classes: vec![], flat: vec![] };
        assert_eq!(r.int().unwrap(), 65535);
        assert_eq!(r.int().unwrap(), -1);
        assert_eq!(r.int().unwrap(), 0xC000);
    }

    #[test]
    fn tiny_file() {
        // class 1 "Box" { halfExtents: vec4, verts: array<vec4>, name: string, next: object "Box" }
        let mut d = TAGFILE_MAGIC.to_vec();
        d.extend(enc(TAG_FILE_INFO));
        d.extend(enc(3));
        d.extend(enc(TAG_METADATA));
        d.extend(s("Box"));
        d.extend(enc(0));
        d.extend(enc(0));
        d.extend(enc(4));
        d.extend(s("halfExtents"));
        d.extend(enc(T_VEC4 as i64));
        d.extend(s("verts"));
        d.extend(enc((T_VEC4 | ARRAY) as i64));
        d.extend(s("name"));
        d.extend(enc(T_CSTRING as i64));
        d.extend(s("next"));
        d.extend(enc(T_OBJECT as i64));
        d.extend(enc(-2)); // "Box" (table: "", null, Box, ...)
        // object 1
        d.extend(enc(TAG_OBJECT_REMEMBER));
        d.extend(enc(1));
        d.push(0b1111);
        for f in [1.0f32, 2.0, 3.0, 0.0] {
            d.extend(f.to_le_bytes());
        }
        d.extend(enc(2)); // 2 verts
        d.extend(enc(3)); // 3 floats each
        for f in [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0] {
            d.extend(f.to_le_bytes());
        }
        d.extend(s("a"));
        d.extend(enc(2)); // -> object 2
        // object 2: only name
        d.extend(enc(TAG_OBJECT_REMEMBER));
        d.extend(enc(1));
        d.push(0b0100);
        d.extend(enc(-7)); // "a" ("", null, Box, halfExtents, verts, name, next, a)
        d.extend(enc(TAG_FILE_END));
        let f = parse(&d).unwrap();
        assert_eq!(f.objects.len(), 2);
        let o = &f.objects[0];
        assert_eq!(o.class, "Box");
        assert_eq!(o.vec3("halfExtents"), Some([1.0, 2.0, 3.0]));
        assert_eq!(o.array("verts")[1], Value::Vec(vec![4.0, 5.0, 6.0, 0.0]));
        assert_eq!(o.object("next"), Some(1));
        assert_eq!(f.objects[1].str("name"), Some("a"));
    }
}
