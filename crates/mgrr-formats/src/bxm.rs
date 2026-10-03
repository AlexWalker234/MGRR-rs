//! PlatinumGames binary XML: `.bxm` and the `XML\0` variant (`.gad`, ...).
//!
//! Everything in the header and tables is **big-endian**, even on PC.
//!
//! ```text
//! 0x00 "BXM\0" or "XML\0"
//! 0x04 u32 flags (0)
//! 0x08 u16 node count      0x0A u16 data count
//! 0x0C u32 string table size
//! 0x10 node table, 8 bytes per node:
//!        u16 child count, u16 first child index, u16 attribute count, u16 data index
//!      data table, 4 bytes per entry:
//!        u16 name offset, u16 value offset (into the string table, 0xFFFF = none)
//!      string table: NUL-terminated Shift-JIS strings
//! ```
//! A node's name/value is data entry `data index`; its attributes are the
//! `attribute count` entries that follow. Children are consecutive nodes
//! starting at `first child index`. Node 0 is the root. See `docs/formats/bxm.md`.

use crate::error::{slice, Error, Result};
use byteorder::{BigEndian as BE, ByteOrder};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Node {
    pub name: String,
    /// Text content (`None` when the value offset is 0xFFFF).
    pub value: Option<String>,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Node>,
}

impl Node {
    /// Text content, or "" when absent.
    pub fn text(&self) -> &str {
        self.value.as_deref().unwrap_or("")
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    /// First direct child with this name.
    pub fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    /// All direct children with this name.
    pub fn children_named<'s>(&'s self, name: &'s str) -> impl Iterator<Item = &'s Node> + 's {
        self.children.iter().filter(move |c| c.name == name)
    }

    /// Text of the first child with this name.
    pub fn child_text(&self, name: &str) -> Option<&str> {
        self.child(name).map(Node::text)
    }

    /// Whitespace-separated floats in the text (unparsable tokens are skipped).
    pub fn floats(&self) -> Vec<f32> {
        self.text().split_whitespace().filter_map(|t| t.parse().ok()).collect()
    }

    /// Depth-first search for the first descendant (or self) with this name.
    pub fn find(&self, name: &str) -> Option<&Node> {
        if self.name == name {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(name))
    }

    /// Writes the node as indented pseudo-XML (for tools).
    pub fn dump(&self, indent: usize, out: &mut String) {
        use std::fmt::Write as _;
        let pad = "  ".repeat(indent);
        let attrs: String = self.attributes.iter().map(|(k, v)| format!(" {k}=\"{v}\"")).collect();
        let _ = write!(out, "{pad}<{}{attrs}>", self.name);
        if let Some(v) = &self.value {
            let _ = write!(out, "{v}");
        }
        if self.children.is_empty() {
            let _ = writeln!(out, "</{}>", self.name);
        } else {
            out.push('\n');
            for c in &self.children {
                c.dump(indent + 1, out);
            }
            let _ = writeln!(out, "{pad}</{}>", self.name);
        }
    }
}

#[derive(Debug, Clone)]
pub struct Bxm {
    /// `b"BXM\0"` or `b"XML\0"`.
    pub magic: [u8; 4],
    pub root: Node,
}

fn decode(raw: &[u8]) -> String {
    if raw.is_ascii() {
        return String::from_utf8_lossy(raw).into_owned();
    }
    encoding_rs::SHIFT_JIS.decode(raw).0.into_owned()
}

impl Bxm {
    pub fn is_bxm(data: &[u8]) -> bool {
        data.len() >= 4 && (&data[..4] == b"BXM\0" || &data[..4] == b"XML\0")
    }

    pub fn parse(data: &[u8]) -> Result<Self> {
        if !Self::is_bxm(data) {
            return Err(Error::BadMagic { expected: "BXM/XML", found: data.iter().take(4).copied().collect() });
        }
        let h = slice(data, 0, 0x10)?;
        let node_count = BE::read_u16(&h[8..]) as usize;
        let data_count = BE::read_u16(&h[0xA..]) as usize;
        let str_size = BE::read_u32(&h[0xC..]) as usize;
        let nodes_raw = slice(data, 0x10, node_count * 8)?;
        let data_off = 0x10 + node_count * 8;
        let data_raw = slice(data, data_off, data_count * 4)?;
        let str_off = data_off + data_count * 4;
        // Some files' declared string size is short by padding; clamp to the file.
        let strings = data.get(str_off..).ok_or(Error::Eof(str_off))?;
        let strings = &strings[..str_size.min(strings.len())];
        let string = |o: u16| -> Result<Option<String>> {
            if o == 0xFFFF {
                return Ok(None);
            }
            let s = strings.get(o as usize..).ok_or(Error::Eof(str_off + o as usize))?;
            let end = s.iter().position(|&b| b == 0).unwrap_or(s.len());
            Ok(Some(decode(&s[..end])))
        };
        let entry = |i: usize| -> Result<(Option<String>, Option<String>)> {
            let e = data_raw.get(i * 4..i * 4 + 4).ok_or_else(|| Error::Invalid(format!("BXM: data index {i} out of range")))?;
            Ok((string(BE::read_u16(e))?, string(BE::read_u16(&e[2..]))?))
        };
        if node_count == 0 {
            return Err(Error::Invalid("BXM: no nodes".into()));
        }
        // Iterative build guards against cyclic/deep child links in bad data.
        fn build(
            i: usize,
            depth: usize,
            nodes_raw: &[u8],
            node_count: usize,
            entry: &dyn Fn(usize) -> Result<(Option<String>, Option<String>)>,
        ) -> Result<Node> {
            if depth > 256 {
                return Err(Error::Invalid("BXM: nesting too deep".into()));
            }
            let n = &nodes_raw[i * 8..i * 8 + 8];
            let (cc, fc, ac, di) =
                (BE::read_u16(n) as usize, BE::read_u16(&n[2..]) as usize, BE::read_u16(&n[4..]) as usize, BE::read_u16(&n[6..]) as usize);
            let (name, value) = entry(di)?;
            let mut attributes = Vec::with_capacity(ac);
            for k in 0..ac {
                let (an, av) = entry(di + 1 + k)?;
                attributes.push((an.unwrap_or_default(), av.unwrap_or_default()));
            }
            if cc > 0 && fc + cc > node_count {
                return Err(Error::Invalid(format!("BXM: node {i} children {fc}+{cc} out of range")));
            }
            let mut children = Vec::with_capacity(cc);
            for c in fc..fc + cc {
                if c == i {
                    return Err(Error::Invalid("BXM: node is its own child".into()));
                }
                children.push(build(c, depth + 1, nodes_raw, node_count, entry)?);
            }
            Ok(Node { name: name.unwrap_or_default(), value, attributes, children })
        }
        let root = build(0, 0, nodes_raw, node_count, &entry)?;
        Ok(Bxm { magic: data[..4].try_into().unwrap(), root })
    }

    pub fn to_text(&self) -> String {
        let mut s = String::new();
        self.root.dump(0, &mut s);
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiny_tree() {
        // <a x="1"><b>hi</b></a>
        let strings = b"a\0x\x001\0b\0hi\0";
        let mut d = Vec::new();
        d.extend_from_slice(b"BXM\0");
        d.extend_from_slice(&0u32.to_be_bytes());
        d.extend_from_slice(&2u16.to_be_bytes());
        d.extend_from_slice(&3u16.to_be_bytes());
        d.extend_from_slice(&(strings.len() as u32).to_be_bytes());
        for v in [1u16, 1, 1, 0, 0, 0, 0, 2] {
            d.extend_from_slice(&v.to_be_bytes());
        }
        for v in [0u16, 0xFFFF, 2, 4, 6, 8] {
            d.extend_from_slice(&v.to_be_bytes());
        }
        d.extend_from_slice(strings);
        let b = Bxm::parse(&d).unwrap();
        assert_eq!(b.root.name, "a");
        assert_eq!(b.root.attr("x"), Some("1"));
        assert_eq!(b.root.child_text("b"), Some("hi"));
    }
}
