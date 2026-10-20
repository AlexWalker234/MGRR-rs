//! Shared helpers around the target / lock-on part manager
//! (`0x00C11AC0`..`0x00C4DF80`): the pick-up mesh passes with their `+0x930` latch, the
//! radar init, lock-part record resets / copy / compare, the 32-list index gates, the
//! on-screen test and the nearest-part search.
//!
//! The mesh name sets are `"_IM"` (`DAT_016A2D1C`), `"_GM"` (`DAT_016A2D18`) and `"_BM"`
//! (`DAT_016A2D14`), matched by `0x00FDBBD0` against each part's mesh name.

use super::raiden_gates::{entity_list_offset, mesh_pass_c11ac0, mesh_pass_c11be0, mesh_pass_c11fd0, MeshPart};

/// Mesh-owner calls of the three passes.
pub trait MeshOwner {
    /// `(+0x880)->vtable +8(1.0, 0, 0)`.
    fn reset_880(&mut self) {}
    /// `0x004039A0(5, this, 0)`, `0x00DFFB20(this + 0x880)`, `0x00A8C8B0(+0x4B0, buf)`.
    fn init_880(&mut self) {}
}

/// Original: 0x00C11AC0 (mesh set "_IM" off, "_GM" on, "_BM" off; `+0x930` latch reset)
pub fn mesh_c11ac0(latch_930: &mut u32, parts: &mut [MeshPart], o: &mut impl MeshOwner) {
    if *latch_930 != 0 {
        o.reset_880();
    }
    *latch_930 = 0;
    mesh_pass_c11ac0(parts);
}

/// Original: 0x00C11BE0 (mesh set "_IM" off, "_GM" / "_BM" on; the reset call is made
/// once more unconditionally)
pub fn mesh_c11be0(latch_930: &mut u32, parts: &mut [MeshPart], o: &mut impl MeshOwner) {
    if *latch_930 != 0 {
        o.reset_880();
    }
    *latch_930 = 0;
    o.reset_880();
    mesh_pass_c11be0(parts);
}

/// Original: 0x00C11FD0 (mesh set "_IM" on, the others off; the first call sets up `+0x880`)
pub fn mesh_c11fd0(latch_930: &mut u32, parts: &mut [MeshPart], o: &mut impl MeshOwner) {
    mesh_pass_c11fd0(parts);
    if *latch_930 == 0 {
        o.init_880();
        *latch_930 = 1;
    }
}

/// Radar object calls of `0x00C12690`.
pub trait RadarInit {
    /// `vtable +8`.
    fn vt8(&mut self) {}
    /// `0x00DA8390` (called three times).
    fn da8390(&mut self) {}
    /// `0x00DB1DB0`.
    fn db1db0(&mut self) {}
}

/// The radar object's words `0x00C12690` initialises.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RadarWork {
    /// `+0x16F0`: the owner (`this`).
    pub owner: u32,
    pub f1010: u32,
    pub f1370: u32,
    pub f16e0: u32,
    pub f16e4: u32,
    /// `+0x16F4` (-1).
    pub f16f4: i32,
    /// `+0x16F8` (-1.0).
    pub f16f8: f32,
    pub f16fc: u32,
    pub f1700: u32,
    /// `+0x1704` (1.0).
    pub f1704: f32,
}

impl RadarWork {
    /// Original: 0x00C12690 (radar object init)
    pub fn init(&mut self, this: u32, e: &mut impl RadarInit) {
        self.owner = this;
        e.vt8();
        for _ in 0..3 {
            e.da8390();
        }
        self.f1010 = 0;
        self.f1370 = 0;
        e.db1db0();
        self.f16f8 = -1.0;
        self.f16e0 = 0;
        self.f16e4 = 0;
        self.f16fc = 0;
        self.f1704 = 1.0;
        self.f1700 = 0;
        self.f16f4 = -1;
    }
}

/// The record `0x00C14F90` resets (after the base reset `0x00A7C950`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PartRecord {
    /// `+4` (u16, 0xFFFF = none) and the other half `+6` (kept).
    pub index: u16,
    pub f6: u16,
    pub f8: u32,
    pub fc: u32,
    pub f34: u32,
    /// `+0x38` (u16) and `+0x3A` (kept).
    pub f38: u16,
    pub f3a: u16,
}

impl PartRecord {
    /// Original: 0x00C14F90 (record reset after the base `0x00A7C950`)
    pub fn reset(&mut self) {
        self.index = 0xFFFF;
        self.f38 = 0;
        self.f34 = 0;
        self.f8 = 0;
        self.fc = 0;
    }
}

/// The lock-part record `0x00C15320` resets.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LockPartRecord {
    pub f8: i32,
    pub fc: u32,
    /// `+0x14` (0.5).
    pub f14: f32,
    pub f20: u32,
    pub f24: u32,
    pub f28: u32,
    pub f30: u32,
    pub f34: u32,
    /// `+0x38` (pi).
    pub f38: f32,
    pub f4c: u32,
    pub f50: u32,
    pub f54: u32,
    pub f58: i32,
}

impl LockPartRecord {
    /// Original: 0x00C15320 (lock-part record reset after the base `0x00A7C950`)
    pub fn reset(&mut self) {
        *self = LockPartRecord { f8: -1, f14: 0.5, f58: -1, f38: std::f32::consts::PI, ..Default::default() };
    }
}

/// `+4` = 1, base reset; with `attach` the `0x00A7C960(0x00A7C7F0())` call. Returns
/// whether that call is made.
/// Original: 0x00C157C0
pub fn reset_c157c0(f4: &mut u32, attach: bool) -> bool {
    *f4 = 1;
    attach
}

/// The 32 entity lists' forwarded calls.
pub trait EntityLists {
    fn c9e8b0(&mut self, _list: usize, _a: u32, _b: u32) -> u32 {
        0
    }
    fn ca12c0(&mut self, _list: usize, _a: u32, _b: u32, _c: u32) -> u32 {
        0
    }
    fn c9efc0(&mut self, _list: usize, _a: u32, _b: u32, _c: u32) -> u32 {
        0
    }
    fn c9f000(&mut self, _list: usize, _a: u32, _b: u32, _c: u32) {}
    fn c9eab0(&mut self, _list: usize, _a: i32, _b: i32, _c: u32) {}
}

/// Original: 0x00C19C00 (list `index` -> `0x00C9E8B0(a, b)`, 0 when out of range)
pub fn list_c19c00(e: &mut impl EntityLists, index: u32, a: u32, b: u32) -> u32 {
    entity_list_offset(index).map_or(0, |l| e.c9e8b0(l, a, b))
}

/// Original: 0x00C19CC0 (list `index` -> `0x00CA12C0(a, b, c)`)
pub fn list_c19cc0(e: &mut impl EntityLists, index: u32, a: u32, b: u32, c: u32) -> u32 {
    entity_list_offset(index).map_or(0, |l| e.ca12c0(l, a, b, c))
}

/// Original: 0x00C1A4B0 (list `index` -> `0x00C9EFC0(a, b, c)`)
pub fn list_c1a4b0(e: &mut impl EntityLists, index: u32, a: u32, b: u32, c: u32) -> u32 {
    entity_list_offset(index).map_or(0, |l| e.c9efc0(l, a, b, c))
}

/// Original: 0x00C1A530 (list `index` -> `0x00C9F000(a, b, c)`)
pub fn list_c1a530(e: &mut impl EntityLists, index: u32, a: u32, b: u32, c: u32) {
    if let Some(l) = entity_list_offset(index) {
        e.c9f000(l, a, b, c);
    }
}

/// Original: 0x00C1A300 (the record's list `+0xEC` -> `0x00C9EAB0(i16 +2, i16 +4, arg)`)
pub fn list_c1a300(e: &mut impl EntityLists, arg: u32, rec_ec: u32, rec_2: i16, rec_4: i16) {
    if let Some(l) = entity_list_offset(rec_ec) {
        e.c9eab0(l, rec_2 as i32, rec_4 as i32, arg);
    }
}

/// A `0x90`-byte lock target record as 36 words.
pub type TargetRec = [u32; 36];

/// Original: 0x00C1C780 (copy: base `0x00A7C940` copy, then words `+4`, `+8`,
/// `+0x10..+0x54`, `+0x60..+0x8C`; `+0xC`, `+0x58`, `+0x5C` are kept)
pub fn copy_c1c780(dst: &mut TargetRec, src: &TargetRec) {
    for off in (4..=8).step_by(4).chain((0x10..=0x54).step_by(4)).chain((0x60..=0x8C).step_by(4)) {
        dst[off / 4] = src[off / 4];
    }
}

/// Original: 0x00C1C890 (same target: equal handles (`0x00A81330` of each), equal kind
/// `+4`, equal `+8` unless the kind is 2 or 4, and equal floats `+0x10..+0x34`)
pub fn same_c1c890(a: &TargetRec, b: &TargetRec, handle_a: u32, handle_b: u32) -> bool {
    let kind = a[1];
    if handle_a != handle_b || kind != b[1] || !(kind == 2 || kind == 4 || a[2] == b[2]) {
        return false;
    }
    (4..=0xD).all(|i| f32::from_bits(a[i]) == f32::from_bits(b[i]))
}

/// Original: 0x00C414C0 (part selectable: `+0x64` set, `0x00C26190` true, flag bit 2 clear)
pub fn selectable_c414c0(f64_: u32, c26190: bool, flags_8: u8) -> bool {
    f64_ != 0 && c26190 && flags_8 & 4 == 0
}

/// Original: 0x00C15090 (on screen: `+0x34` set, `0x00C15010` gives the part position and
/// its `0x00D9FA80` projection has w > 1 and x, y inside the half extents). `w` is
/// `0x00F98A90()` (read three times) and `h` is `0x00F98AA0()`; the y window is
/// `h/2 ± w/2` as in the exe.
pub fn on_screen_c15090(f34: u32, proj: Option<[f32; 4]>, w: i32, h: i32) -> bool {
    if f34 == 0 {
        return false;
    }
    let (a, b, c, d) = (w as f32 * 0.5, w as f32 * 0.5, w as f32 * 0.5, h as f32 * 0.5);
    let Some([x, y, _, q]) = proj else { return false };
    1.0 < q && c - a < x && x < a + c && d - b < y && y < b + d
}

/// One lock part entry of the manager list (`0x70` bytes from `+0x3C`, count `+0x44`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PartEntry {
    /// `+8` flags (bit 0 registered, bit 2 special).
    pub flags: u32,
    /// `0x00C15010` position (`None` = no position).
    pub pos: Option<[f32; 3]>,
    /// `+0x64` and `0x00C26190`.
    pub f64_: u32,
    pub active: bool,
    /// Owner handle (`0x00A81330`).
    pub owner: u32,
    /// The owner object resolves (`0x00A7C8A0`), its `+0x4E4` and `vtable +0x1F4`.
    pub owner_obj: bool,
    pub owner_4e4: u32,
    pub preferred: bool,
    /// The "Xcombo" cast (layer 6) from Raiden + 0.8 m hit something other than the owner.
    pub blocked: bool,
}

/// Original: 0x00C4DF80 (nearest lock part within `radius` of `pos`, preferred owners
/// first). `player` is the caller's handle (its own parts are skipped). Returns the
/// entry index. The manager's critical section (`+0x18`, used when `+0x30` is set) is not
/// needed in this single-threaded port.
pub fn nearest_c4df80(parts: &[PartEntry], player: u32, mgr_30: u32, pos: [f32; 3], radius: f32) -> Option<usize> {
    if player == 0 || mgr_30 == 0 {
        return None;
    }
    let r2 = radius * radius;
    let (mut best_pref, mut d_pref) = (None, r2);
    let (mut best_any, mut d_any) = (None, r2);
    for (i, p) in parts.iter().enumerate() {
        let Some(pp) = p.pos else { continue };
        if p.flags & 1 == 0 || p.f64_ == 0 || !p.active || p.flags & 4 != 0 || p.owner == player {
            continue;
        }
        if !p.owner_obj || p.owner_4e4 != 0 || p.blocked {
            continue;
        }
        let d = (pp[0] - pos[0]).powi(2) + (pp[1] - pos[1]).powi(2) + (pp[2] - pos[2]).powi(2);
        if p.preferred && d < d_pref {
            best_pref = Some(i);
            d_pref = d;
        }
        if d < d_any {
            best_any = Some(i);
            d_any = d;
        }
    }
    best_pref.or(best_any)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct O(Vec<&'static str>);
    impl MeshOwner for O {
        fn reset_880(&mut self) {
            self.0.push("reset");
        }
        fn init_880(&mut self) {
            self.0.push("init");
        }
    }

    #[test]
    fn mesh_latch() {
        let mut parts = [MeshPart { in_set_1c: true, ..Default::default() }];
        let mut l = 0;
        let mut o = O::default();
        mesh_c11fd0(&mut l, &mut parts, &mut o);
        mesh_c11fd0(&mut l, &mut parts, &mut o);
        assert_eq!(o.0, ["init"]);
        assert_eq!(parts[0].flags, 1);
        mesh_c11be0(&mut l, &mut parts, &mut o);
        assert_eq!(o.0, ["init", "reset", "reset"]);
        assert_eq!((l, parts[0].flags), (0, 0));
        mesh_c11ac0(&mut l, &mut parts, &mut o);
        assert_eq!(o.0.len(), 3);
    }

    #[test]
    fn resets() {
        let mut r = PartRecord { index: 0, f6: 0x1234, f8: 3, ..Default::default() };
        r.reset();
        assert_eq!((r.index, r.f6, r.f8), (0xFFFF, 0x1234, 0));
        let mut l = LockPartRecord { fc: 5, ..Default::default() };
        l.reset();
        assert_eq!((l.f14, l.f58, l.fc), (0.5, -1, 0));
        let mut w = RadarWork::default();
        w.init(0x1000, &mut ());
        assert_eq!((w.f1704, w.f16f4, w.owner), (1.0, -1, 0x1000));
    }
    impl RadarInit for () {}

    #[test]
    fn copy_and_compare() {
        let mut src = [7u32; 36];
        src[1] = 2;
        let mut dst = [0u32; 36];
        copy_c1c780(&mut dst, &src);
        assert_eq!(dst[3], 0, "+0xC kept");
        assert_eq!(dst[0x16], 0, "+0x58 kept");
        assert_eq!(dst[0x18], 7);
        let mut b = dst;
        b[2] = 9;
        assert!(same_c1c890(&dst, &b, 1, 1), "kind 2 ignores +8");
        b[1] = 3;
        dst[1] = 3;
        assert!(!same_c1c890(&dst, &b, 1, 1));
        assert!(!same_c1c890(&dst, &dst, 1, 2));
    }

    #[test]
    fn screen_window() {
        assert!(on_screen_c15090(1, Some([100.0, 300.0, 0.0, 2.0]), 1280, 720));
        assert!(!on_screen_c15090(1, Some([100.0, 300.0, 0.0, 0.5]), 1280, 720));
        assert!(!on_screen_c15090(0, Some([100.0, 300.0, 0.0, 2.0]), 1280, 720));
        assert!(!on_screen_c15090(1, Some([1300.0, 300.0, 0.0, 2.0]), 1280, 720));
    }

    #[test]
    fn nearest_prefers() {
        let base = PartEntry { flags: 1, f64_: 1, active: true, owner: 5, owner_obj: true, ..Default::default() };
        let parts = [
            PartEntry { pos: Some([1.0, 0.0, 0.0]), ..base },
            PartEntry { pos: Some([1.5, 0.0, 0.0]), preferred: true, ..base },
            PartEntry { pos: Some([0.5, 0.0, 0.0]), owner: 9, ..base },
        ];
        assert_eq!(nearest_c4df80(&parts, 9, 1, [0.0; 3], 2.0), Some(1));
        let parts = [PartEntry { pos: Some([1.0, 0.0, 0.0]), ..base }];
        assert_eq!(nearest_c4df80(&parts, 9, 1, [0.0; 3], 2.0), Some(0));
        assert_eq!(nearest_c4df80(&parts, 9, 0, [0.0; 3], 2.0), None);
        assert_eq!(nearest_c4df80(&parts, 9, 1, [0.0; 3], 0.5), None);
    }

    #[test]
    fn list_gate() {
        struct L;
        impl EntityLists for L {
            fn c9e8b0(&mut self, l: usize, _a: u32, _b: u32) -> u32 {
                l as u32
            }
        }
        assert_eq!(list_c19c00(&mut L, 1, 0, 0), 0x20 + 0x7170);
        assert_eq!(list_c19c00(&mut L, 32, 0, 0), 0);
        assert!(selectable_c414c0(1, true, 0));
        assert!(!selectable_c414c0(1, true, 4));
    }
}
