//! Havok 2010.2 files (`.hkx`): the collision of rooms, map objects,
//! enemies and the player (`<room>_<n>_col.hkx`, `<obj>_col.hkx`).
//!
//! Two containers exist in the install (`docs/formats/hkx.md`):
//!
//! * **binary tagfiles** (`1E 0D B0 CA CE FA 11 D0`, 1,204 files): a
//!   self-describing stream of class definitions and objects
//!   ([`tagfile`]);
//! * **packfiles** (`57 E0 E0 57 10 C0 C0 10`, 34 files, `hk_2010.2.0-r1`,
//!   32-bit layout): memory images with fixup tables and the reflection
//!   classes (`hkClass`) embedded in the data section ([`packfile`]).
//!
//! Both are decoded into the same generic object model ([`HkxFile`]: objects
//! of named classes with named members), from which [`physics`] extracts the
//! rigid bodies and their shapes.

pub mod packfile;
pub mod physics;
pub mod tagfile;

use crate::error::{Error, Result};

/// Tagfile magic (`0xCAB00D1E 0xD011FACE`).
pub const TAGFILE_MAGIC: [u8; 8] = [0x1E, 0x0D, 0xB0, 0xCA, 0xCE, 0xFA, 0x11, 0xD0];
/// Packfile magic (`0x57E0E057 0x10C0C010`).
pub const PACKFILE_MAGIC: [u8; 8] = [0x57, 0xE0, 0xE0, 0x57, 0x10, 0xC0, 0xC0, 0x10];

/// A member value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// `hkBool`, `hkUint8`, `char`.
    Byte(u8),
    /// Any integer, enum or flags field.
    Int(i64),
    Real(f32),
    /// `hkVector4` / `hkQuaternion` (4), `hkMatrix3` / `hkQsTransform`
    /// (12), `hkMatrix4` / `hkTransform` (16 floats), column-major as stored.
    Vec(Vec<f32>),
    /// Reference to an object of [`HkxFile::objects`] (`None` = null).
    Object(Option<usize>),
    /// Inline struct.
    Struct(Struct),
    /// C string (`None` = null pointer).
    Str(Option<String>),
    /// `hkArray`, `hkSimpleArray` or fixed-size tuple.
    Array(Vec<Value>),
}

impl Value {
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(v) => Some(*v),
            Value::Byte(b) => Some(*b as i64),
            _ => None,
        }
    }

    pub fn as_real(&self) -> Option<f32> {
        match self {
            Value::Real(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_vec(&self) -> Option<&[f32]> {
        match self {
            Value::Vec(v) => Some(v),
            _ => None,
        }
    }

    /// The first three components of a vector.
    pub fn as_vec3(&self) -> Option<[f32; 3]> {
        let v = self.as_vec()?;
        (v.len() >= 3).then(|| [v[0], v[1], v[2]])
    }

    pub fn as_object(&self) -> Option<usize> {
        match self {
            Value::Object(o) => *o,
            _ => None,
        }
    }

    pub fn as_struct(&self) -> Option<&Struct> {
        match self {
            Value::Struct(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => s.as_deref(),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(a) => Some(a),
            _ => None,
        }
    }

    /// Integer array (`hkArray<hkUint16>` and friends).
    pub fn ints(&self) -> Vec<i64> {
        self.as_array().map(|a| a.iter().filter_map(Value::as_int).collect()).unwrap_or_default()
    }
}

/// An object or inline struct: its class name and the members that were
/// stored (members missing from the file keep their class default).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Struct {
    pub class: String,
    pub fields: Vec<(String, Value)>,
}

impl Struct {
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.fields.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    pub fn int(&self, name: &str) -> Option<i64> {
        self.get(name)?.as_int()
    }

    pub fn real(&self, name: &str) -> Option<f32> {
        self.get(name)?.as_real()
    }

    pub fn vec3(&self, name: &str) -> Option<[f32; 3]> {
        self.get(name)?.as_vec3()
    }

    pub fn object(&self, name: &str) -> Option<usize> {
        self.get(name)?.as_object()
    }

    pub fn child(&self, name: &str) -> Option<&Struct> {
        self.get(name)?.as_struct()
    }

    pub fn str(&self, name: &str) -> Option<&str> {
        self.get(name)?.as_str()
    }

    pub fn array(&self, name: &str) -> &[Value] {
        self.get(name).and_then(Value::as_array).unwrap_or(&[])
    }
}

/// Which container a file came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Container {
    Tagfile,
    Packfile,
}

/// A decoded `.hkx`: every object in file order.
#[derive(Debug, Clone)]
pub struct HkxFile {
    pub container: Container,
    /// Havok version string (`hk_2010.2.0-r1` for packfiles; tagfiles store
    /// only the tag format version, 3).
    pub version: String,
    pub objects: Vec<Struct>,
}

impl HkxFile {
    /// Whether `data` starts with either Havok magic.
    pub fn is_hkx(data: &[u8]) -> bool {
        data.len() >= 8 && (data[..8] == TAGFILE_MAGIC || data[..8] == PACKFILE_MAGIC)
    }

    pub fn parse(data: &[u8]) -> Result<HkxFile> {
        if data.len() < 8 {
            return Err(Error::Eof(0));
        }
        if data[..8] == TAGFILE_MAGIC {
            tagfile::parse(data)
        } else if data[..8] == PACKFILE_MAGIC {
            packfile::parse(data)
        } else {
            Err(Error::BadMagic { expected: "Havok tagfile or packfile", found: data[..8].to_vec() })
        }
    }

    pub fn object(&self, index: usize) -> Option<&Struct> {
        self.objects.get(index)
    }

    /// Objects of one class (exact name).
    pub fn of_class<'a>(&'a self, class: &'a str) -> impl Iterator<Item = (usize, &'a Struct)> + 'a {
        self.objects.iter().enumerate().filter(move |(_, o)| o.class == class)
    }
}
