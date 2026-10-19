//! Motion sequence track records: the BXM readers that fill the per-track
//! record arrays (effect, SE, flags, speed, attack, vibration, mesh) and
//! the array housekeeping around them (0x00E41770..0x00E46170).
//!
//! The exe reads every field through a reader object's vtable; here that
//! object is the [`SeqReader`] trait. Each field is looked up by child name
//! (vtable `+0x9C`, -1 when absent) and only written when present, so the
//! record keeps its default otherwise.

use crate::motion_play::Warn;

/// Seconds-to-ticks factor of the start-time snap (`DAT_016CCF88`).
const SNAP_TICKS: f32 = 30720.0;
/// Rounding term of the snap (`DAT_01646BC0`).
const SNAP_ROUND: f32 = 0.5;

/// Warning printed when a record array cannot grow (`DAT_016CDBA0`).
pub const WARN_SEQ_RESIZE: Warn = Warn(0x016C_DBA0);

/// Shared tail of every track reader: rounds a start time to the nearest
/// 1/30720 s (product in f32, then floored).
pub fn snap_start_time(t: f32) -> f32 {
    let scaled = t * SNAP_TICKS + SNAP_ROUND;
    scaled.floor() / SNAP_TICKS
}

/// The BXM reader vtable slots the track readers use.
pub trait SeqReader {
    type Node: Copy;
    /// `+0x14`: record `idx` of a track node.
    fn record(&self, track: Self::Node, idx: i32) -> Self::Node;
    /// `+0x18`: the sequence's track-list node.
    fn track_list(&self, root: Self::Node) -> Self::Node;
    /// `+0x9C`: named child, `None` for the exe's -1.
    fn child(&self, node: Self::Node, name: &str) -> Option<Self::Node>;
    /// `+0xD4`
    fn f32(&self, node: Self::Node) -> f32;
    /// `+0xD8`
    fn i32(&self, node: Self::Node) -> i32;
    /// `+0xDC`
    fn i16(&self, node: Self::Node) -> i16;
    /// `+0xE0`
    fn i8(&self, node: Self::Node) -> i8;
    /// `+0xE8`
    fn u32(&self, node: Self::Node) -> u32;
    /// `+0xEC`
    fn u16(&self, node: Self::Node) -> u16;
    /// `+0xF0`
    fn u8(&self, node: Self::Node) -> u8;
    /// `+0xC4`
    fn vec3(&self, node: Self::Node) -> [f32; 3];
    /// `+0xA4` with a 0x30-byte destination.
    fn string(&self, node: Self::Node, out: &mut [u8; 0x30]);
    /// `+0x100` with count 4 (dword elements).
    fn i32x4(&self, node: Self::Node, out: &mut [i32; 4]);
    /// `+0x108` with count 4 into an 8-byte field (two-byte elements).
    fn u16x4(&self, node: Self::Node, out: &mut [u16; 4]);
    /// `+0x114` with count 4 into a 4-byte field (byte elements).
    fn u8x4(&self, node: Self::Node, out: &mut [u8; 4]);
}

/// Reads the optional `LayerNo` byte: a non-negative layer overrides the
/// layer flag with its single bit.
fn read_layer_no<R: SeqReader>(r: &R, rec: R::Node, layer_flag: &mut u32) {
    if let Some(n) = r.child(rec, "LayerNo") {
        let layer = r.i8(n);
        if layer >= 0 {
            *layer_flag = 1u32 << layer;
        }
    }
}

macro_rules! field {
    ($r:ident, $rec:ident, $name:literal, $f:ident, $dst:expr) => {
        if let Some(n) = $r.child($rec, $name) {
            $dst = $r.$f(n);
        }
    };
}

/// EffectTrack record (0x30 bytes).
#[derive(Debug, Clone, PartialEq)]
pub struct EffectRec {
    pub layer_flag: u32,
    pub start_time: f32,
    pub seq_flag: u16,
    pub eff_data_type: i32,
    pub eff_data_id: i32,
    pub eff_no: u32,
    pub parts_no: i32,
    pub control_type: u32,
    pub scale: f32,
    pub offset: [f32; 3],
}

impl Default for EffectRec {
    fn default() -> Self {
        Self {
            layer_flag: u32::MAX,
            start_time: 0.0,
            seq_flag: 0,
            eff_data_type: 0,
            eff_data_id: -1,
            eff_no: 0,
            parts_no: -1,
            control_type: 0,
            scale: 1.0,
            offset: [0.0; 3],
        }
    }
}

/// Original: 0x00E41D00
pub fn read_effect<R: SeqReader>(r: &R, track: R::Node, idx: i32) -> Option<EffectRec> {
    let rec = r.record(track, idx);
    let mut e = EffectRec::default();
    field!(r, rec, "LayerFlag", u32, e.layer_flag);
    field!(r, rec, "StartTime", f32, e.start_time);
    field!(r, rec, "SeqFlag", u16, e.seq_flag);
    field!(r, rec, "EffDataType", i32, e.eff_data_type);
    field!(r, rec, "EffDataId", i32, e.eff_data_id);
    field!(r, rec, "EffNo", u32, e.eff_no);
    field!(r, rec, "PartsNo", i32, e.parts_no);
    field!(r, rec, "ControlType", u32, e.control_type);
    field!(r, rec, "Scale", f32, e.scale);
    field!(r, rec, "OffsetX", f32, e.offset[0]);
    field!(r, rec, "OffsetY", f32, e.offset[1]);
    field!(r, rec, "OffsetZ", f32, e.offset[2]);
    read_layer_no(r, rec, &mut e.layer_flag);
    e.start_time = snap_start_time(e.start_time);
    Some(e)
}

/// SeTrack record (0x44 bytes).
#[derive(Debug, Clone, PartialEq)]
pub struct SeRec {
    pub layer_flag: u32,
    pub start_time: f32,
    pub seq_flag: u16,
    pub event_name: [u8; 0x30],
    pub parts_no: i32,
    pub flag: u32,
}

impl Default for SeRec {
    fn default() -> Self {
        Self {
            layer_flag: u32::MAX,
            start_time: 0.0,
            seq_flag: 0,
            event_name: [0; 0x30],
            parts_no: -1,
            flag: 0,
        }
    }
}

/// Original: 0x00E41FC0
pub fn read_se<R: SeqReader>(r: &R, track: R::Node, idx: i32) -> Option<SeRec> {
    let rec = r.record(track, idx);
    let mut s = SeRec::default();
    field!(r, rec, "LayerFlag", u32, s.layer_flag);
    field!(r, rec, "StartTime", f32, s.start_time);
    field!(r, rec, "SeqFlag", u16, s.seq_flag);
    if let Some(n) = r.child(rec, "EventName") {
        r.string(n, &mut s.event_name);
    }
    field!(r, rec, "PartsNo", i32, s.parts_no);
    field!(r, rec, "Flag", u32, s.flag);
    read_layer_no(r, rec, &mut s.layer_flag);
    s.start_time = snap_start_time(s.start_time);
    Some(s)
}

/// FlagsTrack record (0x20 bytes).
#[derive(Debug, Clone, PartialEq)]
pub struct FlagsRec {
    pub layer_flag: u32,
    pub start_time: f32,
    pub end_time: f32,
    pub config: u16,
    /// Byte `+0xE`, cleared and never read here.
    pub byte_e: u8,
    pub flag0: u32,
    pub flag1: u32,
    pub free_arg: [u16; 4],
}

impl Default for FlagsRec {
    fn default() -> Self {
        Self {
            layer_flag: u32::MAX,
            start_time: 0.0,
            end_time: 0.0,
            config: 0,
            byte_e: 0,
            flag0: 0,
            flag1: 0,
            free_arg: [0; 4],
        }
    }
}

/// Original: 0x00E42180
pub fn read_flags<R: SeqReader>(r: &R, track: R::Node, idx: i32) -> Option<FlagsRec> {
    let rec = r.record(track, idx);
    let mut f = FlagsRec::default();
    field!(r, rec, "LayerFlag", u32, f.layer_flag);
    field!(r, rec, "StartTime", f32, f.start_time);
    field!(r, rec, "EndTime", f32, f.end_time);
    field!(r, rec, "Config", u16, f.config);
    field!(r, rec, "Flag0", u32, f.flag0);
    field!(r, rec, "Flag1", u32, f.flag1);
    if let Some(n) = r.child(rec, "FreeArg") {
        r.u16x4(n, &mut f.free_arg);
    }
    read_layer_no(r, rec, &mut f.layer_flag);
    f.start_time = snap_start_time(f.start_time);
    Some(f)
}

/// SpeedTrack record (0x14 bytes).
#[derive(Debug, Clone, PartialEq)]
pub struct SpeedRec {
    pub layer_flag: u32,
    pub start_time: f32,
    pub end_time: f32,
    pub seq_flag: u16,
    pub speed: f32,
}

impl Default for SpeedRec {
    fn default() -> Self {
        Self { layer_flag: u32::MAX, start_time: 0.0, end_time: 0.0, seq_flag: 0, speed: 1.0 }
    }
}

/// Original: 0x00E42370
pub fn read_speed<R: SeqReader>(r: &R, track: R::Node, idx: i32) -> Option<SpeedRec> {
    let rec = r.record(track, idx);
    let mut s = SpeedRec::default();
    field!(r, rec, "LayerFlag", u32, s.layer_flag);
    field!(r, rec, "StartTime", f32, s.start_time);
    field!(r, rec, "EndTime", f32, s.end_time);
    field!(r, rec, "SeqFlag", u16, s.seq_flag);
    field!(r, rec, "Speed", f32, s.speed);
    read_layer_no(r, rec, &mut s.layer_flag);
    s.start_time = snap_start_time(s.start_time);
    Some(s)
}

/// AttackTrack record (0x40 bytes).
#[derive(Debug, Clone, PartialEq)]
pub struct AttackRec {
    pub layer_flag: u32,
    pub start_time: f32,
    pub end_time: f32,
    pub seq_flag: u16,
    pub no: u16,
    pub shape: u8,
    pub dir: u8,
    pub power: u16,
    pub parts_no: i16,
    pub offset: [f32; 3],
    pub rot: [f32; 3],
    pub size: [f32; 3],
}

impl Default for AttackRec {
    fn default() -> Self {
        Self {
            layer_flag: u32::MAX,
            start_time: 0.0,
            end_time: 0.0,
            seq_flag: 0,
            no: 0,
            shape: 0,
            dir: 0,
            power: 0,
            parts_no: -1,
            offset: [0.0; 3],
            rot: [0.0; 3],
            size: [1.0; 3],
        }
    }
}

/// Original: 0x00E42550
pub fn read_attack<R: SeqReader>(r: &R, track: R::Node, idx: i32) -> Option<AttackRec> {
    let rec = r.record(track, idx);
    let mut a = AttackRec::default();
    field!(r, rec, "LayerFlag", u32, a.layer_flag);
    field!(r, rec, "StartTime", f32, a.start_time);
    field!(r, rec, "EndTime", f32, a.end_time);
    field!(r, rec, "SeqFlag", u16, a.seq_flag);
    field!(r, rec, "No", u16, a.no);
    field!(r, rec, "Shape", u8, a.shape);
    field!(r, rec, "Dir", u8, a.dir);
    field!(r, rec, "Power", u16, a.power);
    field!(r, rec, "PartsNo", i16, a.parts_no);
    field!(r, rec, "Offset", vec3, a.offset);
    field!(r, rec, "Rot", vec3, a.rot);
    field!(r, rec, "Size", vec3, a.size);
    read_layer_no(r, rec, &mut a.layer_flag);
    a.start_time = snap_start_time(a.start_time);
    Some(a)
}

/// VibTrack record (0x1C bytes).
#[derive(Debug, Clone, PartialEq)]
pub struct VibRec {
    pub layer_flag: u32,
    pub start_time: f32,
    pub seq_flag: u16,
    pub length: i16,
    pub left_begin: f32,
    pub left_end: f32,
    pub right_begin: f32,
    pub right_end: f32,
}

impl Default for VibRec {
    fn default() -> Self {
        Self {
            layer_flag: u32::MAX,
            start_time: 0.0,
            seq_flag: 0,
            length: 10,
            left_begin: 1.0,
            left_end: 0.0,
            right_begin: 1.0,
            right_end: 0.0,
        }
    }
}

/// Original: 0x00E42820
pub fn read_vib<R: SeqReader>(r: &R, track: R::Node, idx: i32) -> Option<VibRec> {
    let rec = r.record(track, idx);
    let mut v = VibRec::default();
    field!(r, rec, "LayerFlag", u32, v.layer_flag);
    field!(r, rec, "StartTime", f32, v.start_time);
    field!(r, rec, "SeqFlag", u16, v.seq_flag);
    field!(r, rec, "Length", i16, v.length);
    field!(r, rec, "LeftForceBegin", f32, v.left_begin);
    field!(r, rec, "LeftForceEnd", f32, v.left_end);
    field!(r, rec, "RightForceBegin", f32, v.right_begin);
    field!(r, rec, "RightForceEnd", f32, v.right_end);
    read_layer_no(r, rec, &mut v.layer_flag);
    v.start_time = snap_start_time(v.start_time);
    Some(v)
}

/// MeshTrack record (0x20 bytes). No `LayerNo` override.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshRec {
    pub layer_flag: u32,
    pub start_time: f32,
    pub seq_flag: u16,
    pub mesh_act: [u8; 4],
    pub mesh_no: [i32; 4],
}

impl Default for MeshRec {
    fn default() -> Self {
        Self { layer_flag: u32::MAX, start_time: 0.0, seq_flag: 0, mesh_act: [0; 4], mesh_no: [0; 4] }
    }
}

/// Original: 0x00E42A30
pub fn read_mesh<R: SeqReader>(r: &R, track: R::Node, idx: i32) -> Option<MeshRec> {
    let rec = r.record(track, idx);
    let mut m = MeshRec::default();
    field!(r, rec, "LayerFlag", u32, m.layer_flag);
    field!(r, rec, "StartTime", f32, m.start_time);
    field!(r, rec, "SeqFlag", u16, m.seq_flag);
    if let Some(n) = r.child(rec, "MeshAct") {
        r.u8x4(n, &mut m.mesh_act);
    }
    if let Some(n) = r.child(rec, "MeshNo") {
        r.i32x4(n, &mut m.mesh_no);
    }
    m.start_time = snap_start_time(m.start_time);
    Some(m)
}

/// The 0x30-byte attack entry copied field by field (bytes 0xA..0xB are
/// padding and not copied).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AttackEntry {
    pub w0: u16,
    pub b2: u8,
    pub b3: u8,
    pub w4: u16,
    pub w6: u16,
    pub w8: u16,
    pub pad_a: u16,
    pub d: [u32; 9],
}

/// Original: 0x00E41770
pub fn copy_attack_entry(dst: &mut AttackEntry, src: &AttackEntry) {
    dst.w0 = src.w0;
    dst.b2 = src.b2;
    dst.b3 = src.b3;
    dst.w4 = src.w4;
    dst.w6 = src.w6;
    dst.w8 = src.w8;
    dst.d = src.d;
}

/// One record array header (0x18 bytes): `+4` data, `+8` capacity,
/// `+0xC` count, `+0x10` owned, `+0x14` read flag.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackArray<T> {
    pub records: Vec<T>,
    pub cap: usize,
    pub owned: bool,
    pub flag: u32,
}

impl<T> Default for TrackArray<T> {
    fn default() -> Self {
        Self { records: Vec::new(), cap: 0, owned: false, flag: 1 }
    }
}

/// The two housekeeping operations shared by every array type.
pub trait ArrayHeader {
    fn free(&mut self);
    fn reset(&mut self);
}

impl<T> ArrayHeader for TrackArray<T> {
    /// Per-array body of 0x00E46040.
    fn free(&mut self) {
        if self.cap != 0 || !self.records.is_empty() {
            self.records.clear();
            if self.owned {
                self.owned = false;
            }
            self.records = Vec::new();
            self.cap = 0;
        }
    }

    /// Per-array body of 0x00E46170.
    fn reset(&mut self) {
        self.records = Vec::new();
        self.cap = 0;
        self.owned = false;
        self.flag = 1;
    }
}

/// Original: 0x00E46040. Arrays in offset order (`+0x04, +0x28, +0x40,
/// +0x60, +0x78, +0xBC, +0xD4`); freed last to first.
pub fn free_all(arrays: [&mut dyn ArrayHeader; 7]) {
    for a in arrays.into_iter().rev() {
        a.free();
    }
}

/// Original: 0x00E46170. Same arrays, reset first to last.
pub fn reset_all(arrays: [&mut dyn ArrayHeader; 7]) {
    for a in arrays {
        a.reset();
    }
}

/// Shared body of the per-track sequence readers 0x00E456F0 (Effect),
/// 0x00E457C0 (Se), 0x00E45890 (Flags), 0x00E45960 (Speed), 0x00E45A30
/// (Vib), 0x00E45B00 (Mesh) and 0x00E45E70 (Attack): finds the named track,
/// sizes the array to `SeqNum` and reads every record. An absent track
/// leaves the array untouched and succeeds; a failing record returns
/// false (no warning).
pub fn read_track<R: SeqReader, T>(
    arr: &mut TrackArray<T>,
    r: &R,
    root: R::Node,
    track_name: &str,
    read: impl Fn(&R, R::Node, i32) -> Option<T>,
) -> bool {
    arr.flag = 1;
    let list = r.track_list(root);
    let Some(track) = r.child(list, track_name) else {
        return true;
    };
    let count = r.i32(track).max(0) as usize;
    if count > arr.cap {
        // DEVIATION: the exe grows the array through a heap resize
        // (0x00E43710 and siblings) that can fail with WARN_SEQ_RESIZE;
        // a Vec reservation cannot fail here.
        arr.records.reserve(count.saturating_sub(arr.records.len()));
        arr.cap = count;
    }
    arr.records.clear();
    for i in 0..count {
        match read(r, list, i as i32) {
            Some(rec) => arr.records.push(rec),
            None => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Node 0 = root/list, node 1 = track, node 100+i = record i, leaves
    /// are keyed by (parent, name).
    struct Fake {
        leaves: HashMap<(u32, &'static str), u32>,
        floats: HashMap<u32, f32>,
        ints: HashMap<u32, i64>,
    }

    impl Fake {
        fn new() -> Self {
            Self { leaves: HashMap::new(), floats: HashMap::new(), ints: HashMap::new() }
        }
        fn f(&mut self, parent: u32, name: &'static str, v: f32) {
            let id = 1000 + self.leaves.len() as u32;
            self.leaves.insert((parent, name), id);
            self.floats.insert(id, v);
        }
        fn i(&mut self, parent: u32, name: &'static str, v: i64) {
            let id = 1000 + self.leaves.len() as u32;
            self.leaves.insert((parent, name), id);
            self.ints.insert(id, v);
        }
    }

    impl SeqReader for Fake {
        type Node = u32;
        fn record(&self, _t: u32, idx: i32) -> u32 {
            100 + idx as u32
        }
        fn track_list(&self, _root: u32) -> u32 {
            0
        }
        fn child(&self, node: u32, name: &str) -> Option<u32> {
            self.leaves.iter().find(|((p, n), _)| *p == node && *n == name).map(|(_, v)| *v)
        }
        fn f32(&self, n: u32) -> f32 {
            self.floats[&n]
        }
        fn i32(&self, n: u32) -> i32 {
            self.ints[&n] as i32
        }
        fn i16(&self, n: u32) -> i16 {
            self.ints[&n] as i16
        }
        fn i8(&self, n: u32) -> i8 {
            self.ints[&n] as i8
        }
        fn u32(&self, n: u32) -> u32 {
            self.ints[&n] as u32
        }
        fn u16(&self, n: u32) -> u16 {
            self.ints[&n] as u16
        }
        fn u8(&self, n: u32) -> u8 {
            self.ints[&n] as u8
        }
        fn vec3(&self, n: u32) -> [f32; 3] {
            [self.floats[&n]; 3]
        }
        fn string(&self, _n: u32, out: &mut [u8; 0x30]) {
            out[..3].copy_from_slice(b"se0");
        }
        fn i32x4(&self, n: u32, out: &mut [i32; 4]) {
            *out = [self.ints[&n] as i32; 4];
        }
        fn u16x4(&self, n: u32, out: &mut [u16; 4]) {
            *out = [self.ints[&n] as u16; 4];
        }
        fn u8x4(&self, n: u32, out: &mut [u8; 4]) {
            *out = [self.ints[&n] as u8; 4];
        }
    }

    #[test]
    fn snap_rounds_to_ticks() {
        assert_eq!(snap_start_time(0.0), 0.0);
        assert_eq!(snap_start_time(1.0), 1.0);
        let t = snap_start_time(0.123_456);
        assert_eq!((t * 30720.0).fract(), 0.0);
    }

    #[test]
    fn defaults_kept_when_fields_absent() {
        let r = Fake::new();
        assert_eq!(read_effect(&r, 0, 0).unwrap(), EffectRec::default());
        let v = read_vib(&r, 0, 0).unwrap();
        assert_eq!((v.length, v.left_begin, v.right_begin), (10, 1.0, 1.0));
        assert_eq!(read_attack(&r, 0, 0).unwrap().size, [1.0; 3]);
    }

    #[test]
    fn layer_no_overrides_flag() {
        let mut r = Fake::new();
        r.i(100, "LayerFlag", 0x55);
        r.i(100, "LayerNo", 3);
        r.i(101, "LayerFlag", 0x55);
        r.i(101, "LayerNo", -1);
        assert_eq!(read_speed(&r, 0, 0).unwrap().layer_flag, 8);
        assert_eq!(read_speed(&r, 0, 1).unwrap().layer_flag, 0x55);
        // MeshTrack has no LayerNo read.
        assert_eq!(read_mesh(&r, 0, 0).unwrap().layer_flag, 0x55);
    }

    #[test]
    fn track_reader_fills_array() {
        let mut r = Fake::new();
        r.i(0, "SpeedTrack", 2);
        r.f(100, "Speed", 2.0);
        r.f(101, "StartTime", 0.5);
        let mut arr = TrackArray::<SpeedRec>::default();
        arr.flag = 0;
        assert!(read_track(&mut arr, &r, 0, "SpeedTrack", read_speed));
        assert_eq!(arr.flag, 1);
        assert_eq!(arr.records.len(), 2);
        assert_eq!(arr.records[0].speed, 2.0);
        assert_eq!(arr.records[1].start_time, 0.5);
        // Absent track: untouched, still success.
        let mut other = TrackArray::<VibRec>::default();
        assert!(read_track(&mut other, &r, 0, "VibTrack", read_vib));
        assert!(other.records.is_empty());
    }

    #[test]
    fn free_and_reset() {
        let mut a = TrackArray::<SpeedRec> {
            records: vec![SpeedRec::default()],
            cap: 4,
            owned: true,
            flag: 0,
        };
        let mut b = TrackArray::<VibRec>::default();
        let (mut c, mut d, mut e, mut f, mut g) = (
            TrackArray::<MeshRec>::default(),
            TrackArray::<SeRec>::default(),
            TrackArray::<FlagsRec>::default(),
            TrackArray::<EffectRec>::default(),
            TrackArray::<AttackRec>::default(),
        );
        free_all([&mut a, &mut b, &mut c, &mut d, &mut e, &mut f, &mut g]);
        assert!(a.records.is_empty() && a.cap == 0 && !a.owned && a.flag == 0);
        reset_all([&mut a, &mut b, &mut c, &mut d, &mut e, &mut f, &mut g]);
        assert_eq!(a.flag, 1);
    }

    #[test]
    fn attack_entry_copy_skips_padding() {
        let src = AttackEntry { w0: 1, b2: 2, b3: 3, w4: 4, w6: 6, w8: 8, pad_a: 9, d: [7; 9] };
        let mut dst = AttackEntry::default();
        copy_attack_entry(&mut dst, &src);
        assert_eq!(dst.pad_a, 0);
        assert_eq!(dst.d, [7; 9]);
        assert_eq!(dst.w8, 8);
    }
}
