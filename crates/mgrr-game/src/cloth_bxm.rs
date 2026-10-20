//! Cloth setup readers over a binary XML (cXmlBinary) tree (`Engine: Object
//! base`). The tree itself is not ported; its accessors come in through
//! [`Bxm`]. Node indices are `i32`, -1 meaning "none".
#![allow(dead_code)]

use crate::cloth_work::settings_init;

/// cXmlBinary accessors used by the cloth readers.
pub trait Bxm {
    /// 0x00E041C0: root node (-1 = none).
    fn root(&self) -> i32;
    /// 0x00E06390: child named `name` under `node` (-1 = none).
    fn find(&self, node: i32, name: &str) -> i32;
    /// 0x00E053E0: child count.
    fn child_count(&self, node: i32) -> u32;
    /// 0x00E05410: child `i` (-1 = failure).
    fn child_at(&self, node: i32, i: u32) -> i32;
    /// Value readers of a found node.
    fn read_u32(&self, node: i32) -> u32;
    fn read_f32(&self, node: i32) -> f32;
    fn read_vec3(&self, node: i32) -> [f32; 3];
}

fn field<B: Bxm>(x: &B, node: i32, name: &str) -> Option<i32> {
    let n = x.find(node, name);
    (n != -1).then_some(n)
}

/// Original: 0x009FC640 (read CLOTH_HEADER into the 28-word settings block,
/// after 0x009FAC50 defaults). Missing fields keep their defaults.
pub fn read_settings<B: Bxm>(x: &B, header: i32) -> [u32; 28] {
    let mut s = settings_init();
    let word = |s: &mut [u32; 28], o: usize, v: u32| s[o / 4] = v;
    const U32: &[(&str, usize)] = &[
        ("m_Num", 0),
        ("m_GravityPartsNo", 0x24),
        ("m_WindPartsNo", 0x38),
        ("m_ParentGravity", 0x54),
        ("m_FixAxis", 0x58),
        ("m_bNoStretchy", 0x5C),
        ("m_bWorldWindEnable", 0x60),
        ("m_bAtCenter", 0x64),
        ("m_bLateAddMode", 0x68),
    ];
    const F32: &[(&str, usize)] = &[
        ("m_LimitSpringRate", 4),
        ("m_SpdRate", 8),
        ("m_Stretchy", 0xC),
        ("m_Thick", 0x14),
        ("m_FirstBundleRate", 0x28),
        ("m_WindSin", 0x48),
        ("m_HitAdjustRate", 0x4C),
        ("m_OriginalRate", 0x50),
        ("m_ExpandMax", 0x6C),
    ];
    const VEC: &[(&str, usize)] = &[("m_GravityVec", 0x18), ("m_WindVec", 0x2C), ("m_WindOffset", 0x3C)];
    // Read in the exe's field order (by offset).
    let mut order: Vec<(usize, &str, u8)> = Vec::new();
    order.extend(U32.iter().map(|&(n, o)| (o, n, 0)));
    order.extend(F32.iter().map(|&(n, o)| (o, n, 1)));
    order.extend(VEC.iter().map(|&(n, o)| (o, n, 2)));
    order.push((0x10, "m_BundleNum", 3));
    order.push((0x12, "m_BundleNum2", 3));
    order.sort_by_key(|e| e.0);
    for (o, name, kind) in order {
        let Some(n) = field(x, header, name) else { continue };
        match kind {
            0 => word(&mut s, o, x.read_u32(n)),
            1 => word(&mut s, o, x.read_f32(n).to_bits()),
            2 => {
                for (k, v) in x.read_vec3(n).iter().enumerate() {
                    word(&mut s, o + 4 * k, v.to_bits());
                }
            }
            _ => {
                let v = x.read_u32(n) & 0xFFFF;
                let sh = if o & 2 != 0 { 16 } else { 0 };
                s[o / 4] = (s[o / 4] & !(0xFFFF << sh)) | (v << sh);
            }
        }
    }
    s
}

/// A 0x20-byte cloth node record (CLOTH_WK_LIST element).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodeRec {
    pub no: u16,
    pub no_up: u16,
    pub no_down: u16,
    pub no_side: u16,
    pub no_poly: u16,
    pub no_fix: u16,
    pub rot_limit: f32,
    pub offset: [f32; 3],
    pub original_rate: f32,
}

impl Default for NodeRec {
    fn default() -> Self {
        Self {
            no: 0xFFF,
            no_up: 0xFFF,
            no_down: 0xFFF,
            no_side: 0xFFF,
            no_poly: 0xFFF,
            no_fix: 0xFFF,
            rot_limit: 3.141_592_7,
            offset: [0.0, -0.1, 0.0],
            original_rate: 0.0,
        }
    }
}

/// Original: 0x009FC970 (read one CLOTH_WK_LIST element).
pub fn read_node<B: Bxm>(x: &B, node: i32) -> NodeRec {
    let mut r = NodeRec::default();
    let ids: [(&str, &mut u16); 6] = [
        ("no", &mut r.no),
        ("noUp", &mut r.no_up),
        ("noDown", &mut r.no_down),
        ("noSide", &mut r.no_side),
        ("noPoly", &mut r.no_poly),
        ("noFix", &mut r.no_fix),
    ];
    for (name, dst) in ids {
        if let Some(n) = field(x, node, name) {
            *dst = x.read_u32(n) as u16;
        }
    }
    if let Some(n) = field(x, node, "rotLimit") {
        r.rot_limit = x.read_f32(n);
    }
    if let Some(n) = field(x, node, "offset") {
        r.offset = x.read_vec3(n);
    }
    if let Some(n) = field(x, node, "m_OriginalRate") {
        r.original_rate = x.read_f32(n);
    }
    r
}

/// Original: 0x009FCDB0 (read one CLOTH_WIND_WK_LIST element into the
/// 17-word record consumed by 0x009FBB20).
pub fn read_wind<B: Bxm>(x: &B, node: i32) -> [u32; 17] {
    let mut r = [0u32; 17];
    r[1] = 0xFFF;
    r[8] = 0.1f32.to_bits();
    r[9] = 0.01f32.to_bits();
    r[10] = 60.0f32.to_bits();
    const F: [(&str, usize); 8] = [
        ("Radius", 8),
        ("Power", 9),
        ("Timer", 10),
        ("SwingRate", 11),
        ("SwingSpd", 12),
        ("DelayMax", 13),
        ("RotMax", 14),
        ("RotSpd", 15),
    ];
    if let Some(n) = field(x, node, "WindType") {
        r[0] = x.read_u32(n);
    }
    if let Some(n) = field(x, node, "PartsNo") {
        r[1] = x.read_u32(n);
    }
    for (name, o) in [("Offset", 2), ("Offset2", 5)] {
        if let Some(n) = field(x, node, name) {
            for (k, v) in x.read_vec3(n).iter().enumerate() {
                r[o + k] = v.to_bits();
            }
        }
    }
    for (name, o) in F {
        if let Some(n) = field(x, node, name) {
            r[o] = x.read_f32(n).to_bits();
        }
    }
    if let Some(n) = field(x, node, "RotType") {
        r[16] = x.read_u32(n);
    }
    r
}

fn root_of<B: Bxm>(x: Option<&B>) -> Option<(&B, i32)> {
    let x = x?;
    let r = x.root();
    (r != -1).then_some((x, r))
}

/// Original: 0x009FFAE0 (read the CLOTH_HEADER settings). `None` = the exe's
/// return 0 (no data, no root or no header).
pub fn load_settings<B: Bxm>(x: Option<&B>) -> Option<[u32; 28]> {
    let (x, root) = root_of(x)?;
    let h = field(x, root, "CLOTH_HEADER")?;
    Some(read_settings(x, h))
}

/// Original: 0x009FFB90 (read up to `out.len()` CLOTH_WK_LIST elements).
/// Returns 1, or 0 on missing data / list / element (earlier elements stay
/// written).
pub fn load_nodes<B: Bxm>(x: Option<&B>, out: &mut [NodeRec]) -> u32 {
    let Some((x, root)) = root_of(x) else { return 0 };
    let Some(list) = field(x, root, "CLOTH_WK_LIST") else { return 0 };
    let n = x.child_count(list).min(out.len() as u32);
    for i in 0..n {
        let c = x.child_at(list, i);
        if c == -1 {
            return 0;
        }
        out[i as usize] = read_node(x, c);
    }
    1
}

/// Shared shape of 0x009FCBD0 / 0x009FFCA0: the list's child count must equal
/// the `num_tag` value; returns the number of elements read (0 on failure).
fn load_counted<B: Bxm, T>(
    x: Option<&B>,
    num_tag: &str,
    list_tag: &str,
    out: &mut [T],
    read: impl Fn(&B, i32) -> T,
) -> u32 {
    let Some((x, root)) = root_of(x) else { return 0 };
    // The exe reads the number without checking the find; a missing tag
    // compares against an unrelated value, i.e. never matches.
    let num = field(x, root, num_tag).map(|n| x.read_u32(n));
    let Some(list) = field(x, root, list_tag) else { return 0 };
    let count = x.child_count(list);
    if num != Some(count) {
        return 0;
    }
    let n = count.min(out.len() as u32);
    for i in 0..n {
        let c = x.child_at(list, i);
        if c == -1 {
            return 0;
        }
        out[i as usize] = read(x, c);
    }
    n
}

fn read_num<B: Bxm>(x: Option<&B>, tag: &str) -> u32 {
    root_of(x)
        .and_then(|(x, r)| field(x, r, tag).map(|n| x.read_u32(n)))
        .unwrap_or(0)
}

/// Original: 0x009FCB40 (CLOTH_AT_NUM, 0 when missing).
pub fn at_num<B: Bxm>(x: Option<&B>) -> u32 {
    read_num(x, "CLOTH_AT_NUM")
}

/// Original: 0x009FCD20 (CLOTH_WIND_NUM, 0 when missing).
pub fn wind_num<B: Bxm>(x: Option<&B>) -> u32 {
    read_num(x, "CLOTH_WIND_NUM")
}

/// Original: 0x009FCBD0 (read the CLOTH_AT_WK_LIST 0x24-byte records; `read`
/// is the element reader 0x009F82E0).
pub fn load_ats<B: Bxm, T>(x: Option<&B>, out: &mut [T], read: impl Fn(&B, i32) -> T) -> u32 {
    load_counted(x, "CLOTH_AT_NUM", "CLOTH_AT_WK_LIST", out, read)
}

/// Original: 0x009F82E0 (read one CLOTH_AT_WK_LIST element): `p1` / `p2`
/// bone ids, `weight`, `radius`, `offset1`, `offset2`; missing tags keep
/// the record's zero.
pub fn read_at<B: Bxm>(x: &B, node: i32) -> crate::chain_setup::ShapeRec {
    let mut r = crate::chain_setup::ShapeRec::default();
    if let Some(n) = field(x, node, "p1") {
        r.bone_a = x.read_u32(n) as u16;
    }
    if let Some(n) = field(x, node, "p2") {
        r.bone_b = x.read_u32(n) as u16;
    }
    if let Some(n) = field(x, node, "weight") {
        r.w4 = x.read_f32(n).to_bits();
    }
    if let Some(n) = field(x, node, "radius") {
        r.w8 = x.read_f32(n).to_bits();
    }
    if let Some(n) = field(x, node, "offset1") {
        r.v10 = x.read_vec3(n);
    }
    if let Some(n) = field(x, node, "offset2") {
        r.v20 = x.read_vec3(n);
    }
    r
}

/// Original: 0x009FFCA0 (read the CLOTH_WIND_WK_LIST records).
pub fn load_winds<B: Bxm>(x: Option<&B>, out: &mut [[u32; 17]]) -> u32 {
    load_counted(x, "CLOTH_WIND_NUM", "CLOTH_WIND_WK_LIST", out, |x, n| read_wind(x, n))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tiny tree: node 0 root; named children; values stored per node.
    struct T {
        kids: Vec<(i32, &'static str, i32)>,
        vals: Vec<(i32, [f32; 3], u32)>,
        lists: Vec<(i32, Vec<i32>)>,
    }
    impl Bxm for T {
        fn root(&self) -> i32 {
            0
        }
        fn find(&self, node: i32, name: &str) -> i32 {
            self.kids.iter().find(|k| k.0 == node && k.1 == name).map_or(-1, |k| k.2)
        }
        fn child_count(&self, node: i32) -> u32 {
            self.lists.iter().find(|l| l.0 == node).map_or(0, |l| l.1.len() as u32)
        }
        fn child_at(&self, node: i32, i: u32) -> i32 {
            self.lists.iter().find(|l| l.0 == node).and_then(|l| l.1.get(i as usize).copied()).unwrap_or(-1)
        }
        fn read_u32(&self, node: i32) -> u32 {
            self.vals.iter().find(|v| v.0 == node).map_or(0, |v| v.2)
        }
        fn read_f32(&self, node: i32) -> f32 {
            self.vals.iter().find(|v| v.0 == node).map_or(0.0, |v| v.1[0])
        }
        fn read_vec3(&self, node: i32) -> [f32; 3] {
            self.vals.iter().find(|v| v.0 == node).map_or([0.0; 3], |v| v.1)
        }
    }

    #[test]
    fn header_and_lists() {
        let t = T {
            kids: vec![
                (0, "CLOTH_HEADER", 1),
                (1, "m_Num", 2),
                (1, "m_BundleNum2", 3),
                (1, "m_WindVec", 4),
                (0, "CLOTH_WIND_NUM", 5),
                (0, "CLOTH_WIND_WK_LIST", 6),
                (7, "Power", 8),
                (0, "CLOTH_WK_LIST", 9),
                (10, "noUp", 11),
            ],
            vals: vec![(2, [0.0; 3], 12), (3, [0.0; 3], 5), (4, [1.0, 2.0, 3.0], 0), (5, [0.0; 3], 1), (8, [0.5; 3], 0), (11, [0.0; 3], 4)],
            lists: vec![(6, vec![7]), (9, vec![10, -1])],
        };
        let s = load_settings(Some(&t)).unwrap();
        assert_eq!((s[0], s[4], f32::from_bits(s[0xC])), (12, 0x0005_0001, 2.0));
        assert_eq!(f32::from_bits(s[1]), 0.7);
        assert_eq!(load_settings::<T>(None), None);
        let mut w = [[0u32; 17]; 4];
        assert_eq!(load_winds(Some(&t), &mut w), 1);
        assert_eq!((w[0][1], f32::from_bits(w[0][9]), f32::from_bits(w[0][10])), (0xFFF, 0.5, 60.0));
        assert_eq!(wind_num(Some(&t)), 1);
        assert_eq!(at_num(Some(&t)), 0);
        let mut n = [NodeRec::default(); 1];
        assert_eq!(load_nodes(Some(&t), &mut n), 1);
        assert_eq!((n[0].no, n[0].no_up), (0xFFF, 4));
        let mut n2 = [NodeRec::default(); 2];
        assert_eq!(load_nodes(Some(&t), &mut n2), 0);
    }

    #[test]
    fn hit_shape_records() {
        let t = T {
            kids: vec![
                (0, "CLOTH_AT_NUM", 1),
                (0, "CLOTH_AT_WK_LIST", 2),
                (3, "p1", 4),
                (3, "p2", 5),
                (3, "weight", 6),
                (3, "radius", 7),
                (3, "offset1", 8),
                (9, "p1", 10),
            ],
            vals: vec![(1, [0.0; 3], 2), (4, [0.0; 3], 0x600), (5, [0.0; 3], 0x601), (6, [0.25; 3], 0), (7, [0.1; 3], 0), (8, [1.0, 2.0, 3.0], 0), (10, [0.0; 3], 0x10)],
            lists: vec![(2, vec![3, 9])],
        };
        assert_eq!(at_num(Some(&t)), 2);
        let mut r = [crate::chain_setup::ShapeRec::default(); 2];
        assert_eq!(load_ats(Some(&t), &mut r, |x, n| read_at(x, n)), 2);
        assert_eq!((r[0].bone_a, r[0].bone_b, f32::from_bits(r[0].w4), f32::from_bits(r[0].w8)), (0x600, 0x601, 0.25, 0.1));
        assert_eq!((r[0].v10, r[0].v20), ([1.0, 2.0, 3.0], [0.0; 3]));
        // missing tags keep the zeroed record
        assert_eq!((r[1].bone_a, r[1].bone_b, r[1].w4), (0x10, 0, 0));
    }
}
