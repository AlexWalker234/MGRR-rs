//! The phase-area loader: the `PRIM` children of a phase's area XML become
//! one buffer of area shapes plus one 0x18-byte list record per shape (the
//! nodes [`crate::enemy::zan_query::find_phase_area`] walks).

use crate::area_shape::{record_size, AreaShape};
use crate::cloth_bxm::Bxm;

/// The node name `0x00C13030` reads into `+5` (`DAT_016A31D8`; only its
/// first four bytes, `soId`, were read from the exe).
pub const SO_ID5: &str = "soId";

/// The typed value readers of the XML object (vtable slots). Each leaves the
/// value untouched when it fails.
pub trait SoRead {
    /// vt+0x6C.
    fn read_u16(&mut self, node: i32, out: &mut u16);
    /// vt+0x5C.
    fn read_i16(&mut self, node: i32, out: &mut i16);
    /// vt+0x70.
    fn read_u8(&mut self, node: i32, out: &mut u8);
}

/// One 0x18-byte list record (built on the stack, then inserted).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhaseAreaRecord {
    /// `+0x00` `soFlag` (default 0).
    pub flag: u16,
    /// `+0x02` `soParentPartsNo`: the bone (default −1).
    pub parent_parts: i16,
    /// `+0x04` `soDir` (default 0).
    pub dir: u8,
    /// `+0x05` [`SO_ID5`] (default 0xFF).
    pub id5: u8,
    /// `+0x06` `soLinkId` (default 0xFF).
    pub link_id: u8,
    /// `+0x07` `soModeNo` (default 0xFF).
    pub mode_no: u8,
    /// `+0x08` `soActionNo` (default 0xFF).
    pub action_no: u8,
    /// `+0x0C`: the shape record (byte offset in the buffer; the exe stores
    /// the pointer).
    pub shape: u32,
    /// `+0x10`: the owner handle (`0x00A7C7F0(arg)`, copied with
    /// `0x00A7C960`).
    pub handle: u32,
    /// `+0x14`: always 1 (armed).
    pub flags: u32,
}

impl PhaseAreaRecord {
    fn new(handle: u32) -> Self {
        Self {
            flag: 0,
            parent_parts: -1,
            dir: 0,
            id5: 0xFF,
            link_id: 0xFF,
            mode_no: 0xFF,
            action_no: 0xFF,
            shape: 0,
            handle,
            flags: 1,
        }
    }
}

/// Read the `so*` properties of `node` into `rec`; each only when its node
/// exists.
///
/// Original: 0x00C13030
pub fn read_so_props<B: Bxm>(rec: &mut PhaseAreaRecord, xml: &B, r: &mut dyn SoRead, node: i32) {
    let u8_field = |name: &str, out: &mut u8, r: &mut dyn SoRead| {
        let n = xml.find(node, name);
        if n != -1 {
            r.read_u8(n, out);
        }
    };
    let n = xml.find(node, "soFlag");
    if n != -1 {
        r.read_u16(n, &mut rec.flag);
    }
    u8_field(SO_ID5, &mut rec.id5, r);
    u8_field("soLinkId", &mut rec.link_id, r);
    u8_field("soModeNo", &mut rec.mode_no, r);
    u8_field("soActionNo", &mut rec.action_no, r);
    let n = xml.find(node, "soParentPartsNo");
    if n != -1 {
        r.read_i16(n, &mut rec.parent_parts);
    }
    u8_field("soDir", &mut rec.dir, r);
}

/// The loaded buffer (`this+0x1C`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PhaseAreaBuffer {
    /// The sum of [`record_size`] over every child.
    pub bytes: u32,
    pub shapes: Vec<(u32, u8, AreaShape)>,
}

/// Load the phase areas:
/// 1. under the root's `PRIM` node, sum the record size (`0x00D90360`) of
///    each child's `Type` byte (0xFF when absent);
/// 2. allocate that many bytes (`0x00DD29B0(size, 0x20, 0, 0)`, no failure
///    check) as the buffer at `this+0x1C`;
/// 3. for each child: read `Type` again, build a [`PhaseAreaRecord`] (its
///    defaults, the `so*` properties via [`read_so_props`], the owner
///    `handle`, `+0x0C` = the current buffer offset), `insert` it into the
///    fixed list at `0x01C78C68` (`0x00C56920`), read the shape
///    (`0x00D95780(ptr, kind, xml, node)`, here `read_shape`) and advance
///    by its record size.
///
/// The exe holds the critical section at `this+0x28` around all of this
/// when `this+0x40` is set; `&mut` access stands in for it here. Always
/// returns 1 in the exe.
///
/// Original: 0x00C5E700
pub fn load_phase_areas<B: Bxm>(
    xml: &B,
    r: &mut dyn SoRead,
    handle: u32,
    insert: &mut dyn FnMut(PhaseAreaRecord),
    read_shape: &mut dyn FnMut(u8, i32) -> AreaShape,
) -> PhaseAreaBuffer {
    let prim = xml.find(xml.root(), "PRIM");
    let kind_of = |child: i32, r: &mut dyn SoRead| {
        let mut k = 0xFF;
        r.read_u8(xml.find(child, "Type"), &mut k);
        k
    };
    let mut buf = PhaseAreaBuffer::default();
    let mut i = 0;
    while i < xml.child_count(prim) {
        buf.bytes += record_size(kind_of(xml.child_at(prim, i), r));
        i += 1;
    }
    let mut offset = 0;
    let mut i = 0;
    while i < xml.child_count(prim) {
        let child = xml.child_at(prim, i);
        let kind = kind_of(child, r);
        let mut rec = PhaseAreaRecord::new(handle);
        read_so_props(&mut rec, xml, r, child);
        rec.shape = offset;
        insert(rec);
        buf.shapes.push((offset, kind, read_shape(kind, child)));
        offset += record_size(kind);
        i += 1;
    }
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Root 0 → PRIM 1 → children 10.. ; field nodes are `child * 100 + k`.
    struct Xml(Vec<(Option<u8>, bool)>);
    const NAMES: [&str; 8] = ["Type", "soFlag", "soId", "soLinkId", "soModeNo", "soActionNo", "soParentPartsNo", "soDir"];
    impl Bxm for Xml {
        fn root(&self) -> i32 {
            0
        }
        fn find(&self, node: i32, name: &str) -> i32 {
            if node == 0 && name == "PRIM" {
                return 1;
            }
            if node < 10 {
                return -1;
            }
            let (ty, props) = self.0[(node - 10) as usize];
            let k = NAMES.iter().position(|n| *n == name).unwrap() as i32;
            if (k == 0 && ty.is_some()) || (k > 0 && props) {
                node * 100 + k
            } else {
                -1
            }
        }
        fn child_count(&self, node: i32) -> u32 {
            if node == 1 { self.0.len() as u32 } else { 0 }
        }
        fn child_at(&self, _: i32, i: u32) -> i32 {
            10 + i as i32
        }
        fn read_u32(&self, _: i32) -> u32 {
            0
        }
        fn read_f32(&self, _: i32) -> f32 {
            0.0
        }
        fn read_vec3(&self, _: i32) -> [f32; 3] {
            [0.0; 3]
        }
    }

    /// Writes `node % 100 + 10 * kind-of-node` style values; `Type` gives the
    /// child's configured kind.
    struct R<'a>(&'a Xml);
    impl SoRead for R<'_> {
        fn read_u16(&mut self, n: i32, o: &mut u16) {
            *o = (n % 100) as u16 + 0x100;
        }
        fn read_i16(&mut self, n: i32, o: &mut i16) {
            *o = (n % 100) as i16 + 20;
        }
        fn read_u8(&mut self, n: i32, o: &mut u8) {
            if n == -1 {
                return;
            }
            if n % 100 == 0 {
                *o = self.0 .0[(n / 100 - 10) as usize].0.unwrap();
            } else {
                *o = (n % 100) as u8 + 30;
            }
        }
    }

    #[test]
    fn loads_records_and_shapes() {
        let xml = Xml(vec![(Some(0), false), (Some(3), true), (None, false)]);
        let mut r = R(&xml);
        let mut recs = Vec::new();
        let mut reads = Vec::new();
        let buf = load_phase_areas(&xml, &mut r, 9, &mut |rec| recs.push(rec), &mut |k, n| {
            reads.push((k, n));
            AreaShape { kind: k, ..Default::default() }
        });
        assert_eq!(buf.bytes, 0x60 + 0x460);
        assert_eq!(buf.shapes.iter().map(|s| (s.0, s.1)).collect::<Vec<_>>(), vec![(0, 0), (0x60, 3), (0x4C0, 0xFF)]);
        assert_eq!(reads, vec![(0, 10), (3, 11), (0xFF, 12)]);
        // Defaults when no property nodes exist.
        assert_eq!(recs[0], PhaseAreaRecord { shape: 0, ..PhaseAreaRecord::new(9) });
        assert_eq!(recs[0].parent_parts, -1);
        assert_eq!(recs[0].flags, 1);
        // Every property read when present.
        let p = recs[1];
        assert_eq!((p.flag, p.id5, p.link_id, p.mode_no, p.action_no, p.parent_parts, p.dir), (0x101, 32, 33, 34, 35, 26, 37));
        assert_eq!((p.shape, p.handle), (0x60, 9));
        assert_eq!(recs[2].shape, 0x4C0);
    }
}
