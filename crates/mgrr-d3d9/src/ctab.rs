//! The `CTAB` comment block: D3DX constant table (names, register sets,
//! registers, types, default values) written by the HLSL compiler.
//!
//! ```text
//! D3DXSHADER_CONSTANTTABLE   (offsets relative to the start of this struct)
//!   0x00 u32 size (28)  0x04 creator  0x08 version  0x0C constant count
//!   0x10 constant info offset  0x14 flags  0x18 target string offset
//! D3DXSHADER_CONSTANTINFO (20 bytes each)
//!   0x00 name offset  0x04 u16 register set  0x06 u16 register index
//!   0x08 u16 register count  0x0A reserved  0x0C type info  0x10 default value
//! D3DXSHADER_TYPEINFO
//!   0x00 u16 class  0x02 u16 type  0x04 rows  0x06 columns  0x08 elements
//!   0x0A struct members  0x0C member info offset
//! ```

use crate::{Error, Result};

/// D3DXREGISTER_SET.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegisterSet {
    Bool,
    Int4,
    Float4,
    Sampler,
    Unknown(u16),
}

/// D3DXPARAMETER_CLASS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParamClass {
    Scalar,
    Vector,
    MatrixRows,
    MatrixColumns,
    Object,
    Struct,
    Unknown(u16),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Constant {
    pub name: String,
    pub set: RegisterSet,
    pub register: u32,
    pub count: u32,
    pub class: ParamClass,
    /// D3DXPARAMETER_TYPE (0 void, 1 bool, 2 int, 3 float, 4 string,
    /// 5 texture, 10 sampler2D, 12 samplerCUBE, ...).
    pub type_id: u16,
    pub rows: u16,
    pub columns: u16,
    pub elements: u16,
    pub default: Option<Vec<f32>>,
}

impl Constant {
    /// Whether register `r` of this constant's set lies inside it.
    pub fn contains(&self, r: u32) -> bool {
        r >= self.register && r < self.register + self.count
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ConstantTable {
    pub creator: String,
    pub target: String,
    pub constants: Vec<Constant>,
}

fn u16_at(d: &[u8], o: usize) -> Result<u16> {
    d.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or(Error::BadCtab)
}

fn u32_at(d: &[u8], o: usize) -> Result<u32> {
    d.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or(Error::BadCtab)
}

fn cstr(d: &[u8], o: usize) -> Result<String> {
    let s = d.get(o..).ok_or(Error::BadCtab)?;
    let end = s.iter().position(|&b| b == 0).unwrap_or(s.len());
    Ok(String::from_utf8_lossy(&s[..end]).into_owned())
}

impl ConstantTable {
    pub fn parse(d: &[u8]) -> Result<ConstantTable> {
        let count = u32_at(d, 0x0C)? as usize;
        let info = u32_at(d, 0x10)? as usize;
        let creator = cstr(d, u32_at(d, 0x04)? as usize)?;
        let target = cstr(d, u32_at(d, 0x18)? as usize)?;
        let mut constants = Vec::with_capacity(count);
        for i in 0..count {
            let o = info + i * 20;
            let name = cstr(d, u32_at(d, o)? as usize)?;
            let set = match u16_at(d, o + 4)? {
                0 => RegisterSet::Bool,
                1 => RegisterSet::Int4,
                2 => RegisterSet::Float4,
                3 => RegisterSet::Sampler,
                x => RegisterSet::Unknown(x),
            };
            let register = u16_at(d, o + 6)? as u32;
            let rcount = u16_at(d, o + 8)? as u32;
            let ti = u32_at(d, o + 12)? as usize;
            let dv = u32_at(d, o + 16)? as usize;
            let class = match u16_at(d, ti)? {
                0 => ParamClass::Scalar,
                1 => ParamClass::Vector,
                2 => ParamClass::MatrixRows,
                3 => ParamClass::MatrixColumns,
                4 => ParamClass::Object,
                5 => ParamClass::Struct,
                x => ParamClass::Unknown(x),
            };
            let default = if dv != 0 && set == RegisterSet::Float4 {
                let n = rcount as usize * 4;
                let mut v = Vec::with_capacity(n);
                for k in 0..n {
                    v.push(f32::from_bits(u32_at(d, dv + k * 4)?));
                }
                Some(v)
            } else {
                None
            };
            constants.push(Constant {
                name,
                set,
                register,
                count: rcount,
                class,
                type_id: u16_at(d, ti + 2)?,
                rows: u16_at(d, ti + 4)?,
                columns: u16_at(d, ti + 6)?,
                elements: u16_at(d, ti + 8)?,
                default,
            });
        }
        Ok(ConstantTable { creator, target, constants })
    }

    /// The constant of `set` covering register `r`.
    pub fn find(&self, set: RegisterSet, r: u32) -> Option<&Constant> {
        self.constants.iter().find(|c| c.set == set && c.contains(r))
    }

    pub fn by_name(&self, name: &str) -> Option<&Constant> {
        self.constants.iter().find(|c| c.name == name)
    }
}
