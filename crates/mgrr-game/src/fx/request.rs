//! Effect request owner entries, pack ids, matrix builders and the frame
//! ratio helper (engine "effect requests / speed channels" group).
//!
//! Everything here is pure: engine calls come back as values (start
//! commands, pack ids to pass on) instead of being performed.

/// Maximum owner entries in a request (`+4`, 12 bytes each).
pub const MAX_ENTRIES: usize = 10;
/// Part byte meaning "whole request / no part".
pub const PART_ALL: u8 = 0xFF;
/// Pack id meaning "none".
pub const PACK_NONE: u32 = 0xFFF;
/// Pack id of the core pack as stored in requests.
pub const PACK_CORE_RAW: u32 = 0x7C0000;

/// One owner entry of a request (12 bytes: part, owner, bone).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnerEntry {
    pub part: u8,
    pub owner: u32,
    pub bone: u32,
}

/// The owner-entry list of a request (count at `+0x7C`, entries at `+4`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerEntries {
    pub count: u32,
    pub entries: [OwnerEntry; MAX_ENTRIES],
}

impl Default for OwnerEntries {
    fn default() -> Self {
        Self {
            count: 0,
            entries: [OwnerEntry { part: 0, owner: 0, bone: 0 }; MAX_ENTRIES],
        }
    }
}

/// Outcome of [`OwnerEntries::add_part`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddPart {
    Added,
    /// More than 9 entries already (warning DAT_016CA698, max 10).
    Full,
}

impl OwnerEntries {
    /// Original: 0x00E00900 (clear the entry count)
    pub fn clear(&mut self) {
        self.count = 0;
    }

    /// Original: 0x00E03760 (remove every entry with this part byte)
    pub fn remove_part(&mut self, part: u8) {
        let n = self.count as usize;
        let mut w = 0;
        for r in 0..n.min(MAX_ENTRIES) {
            if self.entries[r].part != part {
                self.entries[w] = self.entries[r];
                w += 1;
            }
        }
        self.count = w as u32;
    }

    /// Original: 0x00E03850 (find the entry for a part, appending one if
    /// there is room). The appended entry's owner/bone are uninitialised in
    /// the original; here they are 0 / 0xFFFFFFFF and callers overwrite them.
    pub fn find_or_add(&mut self, part: u8) -> Option<usize> {
        let n = (self.count as usize).min(MAX_ENTRIES);
        if let Some(i) = self.entries[..n].iter().position(|e| e.part == part) {
            return Some(i);
        }
        if n < MAX_ENTRIES {
            self.entries[n] = OwnerEntry { part, owner: 0, bone: 0xFFFF_FFFF };
            self.count += 1;
            return Some(n);
        }
        None
    }

    /// Original: 0x00E020F0 (set_owner)
    pub fn set_owner(&mut self, owner: u32) {
        self.count = 0;
        if let Some(i) = self.find_or_add(PART_ALL) {
            self.entries[i].owner = owner;
            self.entries[i].bone = 0xFFFF_FFFF;
        }
    }

    /// Original: 0x00E021C0 (set owner from a model; `model_owner` is the
    /// model's `+0x4F0`, ignored when the model is null)
    pub fn set_owner_from_model(&mut self, model: u32, model_owner: u32) {
        if model != 0 {
            self.set_owner(model_owner);
        }
    }

    /// Original: 0x00E02140 (add_part)
    pub fn add_part(&mut self, owner: u32, bone: u32, part: u8) -> AddPart {
        if part == PART_ALL {
            self.count = 0;
        } else {
            self.remove_part(part);
            if self.count > 9 {
                return AddPart::Full;
            }
        }
        if let Some(i) = self.find_or_add(part) {
            self.entries[i].bone = bone;
            self.entries[i].owner = owner;
        }
        AddPart::Added
    }

    /// Original: 0x00E03080 (add_part with the "whole" bone convention)
    pub fn add_owner_part(&mut self, owner: u32, part: u8) -> AddPart {
        self.add_part(owner, 0xFFFF_FFFF, part)
    }

    /// Original: 0x00E030A0 (add_part from a model; null model does nothing)
    pub fn add_model_part(&mut self, model: u32, model_owner: u32, part: u8) -> AddPart {
        if model == 0 {
            return AddPart::Added;
        }
        self.add_part(model_owner, 0xFFFF_FFFF, part)
    }
}

/// Where a started effect takes its owner matrix from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerSrc {
    /// The request's own `+0x80` source.
    Request(u32),
    /// Engine default (DAT_01BE9450).
    Default,
    /// Matrix of the entry's owner object (0x00A7C910).
    OwnerMatrix(u32),
}

/// One per-entry start the engine must perform (0x00E002F0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartCmd {
    pub src: OwnerSrc,
    pub owner: u32,
    pub bone: u32,
    pub part: u8,
}

/// Original: 0x00E00B80 / 0x00E01260 (start for every owner entry); returns
/// the starts to perform. `owner_src` is the request's `+0x80` (0 = null).
pub fn plan_starts(entries: &OwnerEntries, owner_src: u32) -> Vec<StartCmd> {
    let pick = |own: u32, part: u8| {
        if owner_src != 0 {
            OwnerSrc::Request(owner_src)
        } else if part == PART_ALL || own == 0 {
            OwnerSrc::Default
        } else {
            OwnerSrc::OwnerMatrix(own)
        }
    };
    if entries.count == 0 {
        return vec![StartCmd {
            src: pick(0, PART_ALL),
            owner: 0,
            bone: 0xFFFF_FFFF,
            part: PART_ALL,
        }];
    }
    entries.entries[..(entries.count as usize).min(MAX_ENTRIES)]
        .iter()
        .map(|e| StartCmd {
            src: pick(e.owner, e.part),
            owner: e.owner,
            bone: e.bone,
            part: e.part,
        })
        .collect()
}

/// Result of the pack-id check shared by the E00xxx pack helpers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackId {
    pub id: u32,
    /// Warning DAT_0163E20C is raised.
    pub warn: bool,
}

/// Original: 0x00E00B40 (normalise a pack id without the alias table)
pub fn normalise_pack(id: u32) -> PackId {
    if id == PACK_CORE_RAW {
        return PackId { id: 0, warn: false };
    }
    let warn = id < 0x10000 || id.wrapping_add(0xE000_0000) < 0x10_0000;
    PackId { id, warn }
}

/// Original: 0x00E00260 (normalise with the alias table of `(from, to)`
/// pairs, terminated by `u32::MAX`)
pub fn remap_pack(id: u32, aliases: &[(u32, u32)]) -> PackId {
    let mut id = id;
    for &(from, to) in aliases {
        if from == u32::MAX {
            break;
        }
        if from == id {
            id = to;
            break;
        }
    }
    normalise_pack(id)
}

/// Original: 0x00E001B0 (room pack id: id + 0x1000, warning when the id
/// has bits in `0xFFFFF000`)
pub fn room_pack(id: u32) -> (u32, bool) {
    (id.wrapping_add(0x1000), id & 0xFFFF_F000 != 0)
}

/// Original: 0x00E01B50 (pack of a model). `model_owner_present` is
/// `+0x4F0 != 0`; `object_pack` is the `+0x4B0` of the object found by
/// 0x00A7C800 (None when no object).
pub fn model_pack(model: u32, model_owner_present: bool, object_pack: Option<u32>) -> u32 {
    if model == 0 || !model_owner_present {
        return PACK_NONE;
    }
    match object_pack {
        None => PACK_NONE,
        Some(p) => normalise_pack(p).id,
    }
}

/// Original: 0x00E00D60 / 0x00E01AC0 (pack use): the id to pass on to the
/// engine (0x00F4BC40), or None when nothing is called.
pub fn pack_use_target(id: u32) -> Option<u32> {
    if id == PACK_CORE_RAW {
        return Some(0);
    }
    if id != PACK_NONE {
        Some(id)
    } else {
        None
    }
}

/// Original: 0x00E00DE0 / 0x00E01AD0 and 0x00E00E40 / 0x00E01AE0 (pack
/// acquire / release gate): true when the engine call is made.
pub fn pack_call_gate(id: u32) -> bool {
    id == PACK_CORE_RAW || id != PACK_NONE
}

pub type Mat = [f32; 16];

pub const IDENTITY: Mat = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

fn mul(a: &Mat, b: &Mat) -> Mat {
    let mut o = [0.0; 16];
    for i in 0..4 {
        for j in 0..4 {
            o[i * 4 + j] = (0..4).map(|k| a[i * 4 + k] * b[k * 4 + j]).sum();
        }
    }
    o
}

fn rot_x(a: f32) -> Mat {
    let (s, c) = a.sin_cos();
    let mut m = IDENTITY;
    m[5] = c;
    m[6] = s;
    m[9] = -s;
    m[10] = c;
    m
}
fn rot_y(a: f32) -> Mat {
    let (s, c) = a.sin_cos();
    let mut m = IDENTITY;
    m[0] = c;
    m[2] = -s;
    m[8] = s;
    m[10] = c;
    m
}
fn rot_z(a: f32) -> Mat {
    let (s, c) = a.sin_cos();
    let mut m = IDENTITY;
    m[0] = c;
    m[1] = s;
    m[4] = -s;
    m[5] = c;
    m
}

/// Original: 0x00E00FB0 (uniform scale matrix from the request's `+0xA8`)
pub fn scale_matrix(scale: f32) -> Mat {
    let mut m = IDENTITY;
    m[0] = scale;
    m[5] = scale;
    m[10] = scale;
    m
}

/// Original: 0x00E01020 (scale matrix plus translation in row 3)
pub fn scale_pos_matrix(scale: f32, pos: [f32; 3]) -> Mat {
    let mut m = scale_matrix(scale);
    m[12] = pos[0];
    m[13] = pos[1];
    m[14] = pos[2];
    m
}

/// Original: 0x00E010C0 (Euler rotation, optional scale, translation)
pub fn euler_pos_matrix(scale: f32, rot: [f32; 3], pos: [f32; 3]) -> Mat {
    let mut acc = IDENTITY;
    if rot[2] != 0.0 {
        acc = mul(&rot_z(rot[2]), &acc);
    }
    if rot[1] != 0.0 {
        acc = mul(&rot_y(rot[1]), &acc);
    }
    if rot[0] != 0.0 {
        acc = mul(&rot_x(rot[0]), &acc);
    }
    if scale != 1.0 {
        acc = mul(&scale_matrix(scale), &acc);
    }
    acc[12] = pos[0];
    acc[13] = pos[1];
    acc[14] = pos[2];
    acc
}

/// Original: 0x00E01CA0 / 0x00E01D00 / 0x00E01EB0 (request constructors,
/// field layout only: `+0xF0` = 0xFFFF, `+0xF2` = 0, `+0xF4..+0xFC` = 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestTail {
    pub f84: u32,
    pub f94: u32,
    pub f8c: u32,
    pub f_f0: u16,
    pub f_f2: u16,
    pub f_f4: [u32; 3],
}

impl RequestTail {
    /// Original: 0x00E01CA0
    pub fn new() -> Self {
        Self { f84: 0x8000_0000, f94: 0, f8c: 0, f_f0: 0xFFFF, f_f2: 0, f_f4: [0; 3] }
    }
    /// Original: 0x00E01D00 (arg stored at `+0x84`)
    pub fn with_84(arg: u32) -> Self {
        Self { f84: arg, ..Self::new() }
    }
    /// Original: 0x00E01EB0 (arg stored at `+0x94`)
    pub fn with_94(arg: u32) -> Self {
        Self { f94: arg, ..Self::new() }
    }
}

impl Default for RequestTail {
    fn default() -> Self {
        Self::new()
    }
}

/// Original: 0x00E03960 (speed manager pointer address)
pub const SPEED_MANAGER_PTR: usize = 0x01DD_9160;

/// Original: 0x00E03D00 (always true)
pub fn always_true() -> bool {
    true
}

/// Original: 0x00E03D20 (lower-case copy; None when the pointer is null or
/// the length is 128 or more)
pub fn lower_copy(s: Option<&str>) -> Option<String> {
    let s = s?;
    if s.len() >= 128 {
        return None;
    }
    Some(s.to_ascii_lowercase())
}

/// Frame-time ratio tracker (fields `+0x7C..+0x90` of the speed helper).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameRatio {
    pub ratio: f32,
    pub last: f32,
    pub acc: f32,
    pub scale: f32,
    pub dt: f32,
    pub count: u32,
}

impl FrameRatio {
    /// Original: 0x00E03970 (frame-time ratio update)
    pub fn update(&mut self, now: f32, measuring: bool, default: f32) {
        if self.last > 0.0 {
            self.dt = now - self.last;
            if measuring {
                self.acc += self.dt;
                self.count += 1;
                let n = self.count;
                self.count = 0;
                self.ratio = self.acc / n as f32 * self.scale;
                self.acc = 0.0;
                if self.ratio >= 1.0 {
                    if self.ratio > 2.0 {
                        self.ratio = 2.0;
                    }
                    self.last = now;
                    return;
                }
            }
            self.ratio = default;
            self.last = now;
        } else {
            self.last = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_add_remove() {
        let mut e = OwnerEntries::default();
        assert_eq!(e.add_part(5, 2, 1), AddPart::Added);
        e.add_part(6, 3, 2);
        assert_eq!(e.count, 2);
        e.remove_part(1);
        assert_eq!(e.count, 1);
        assert_eq!(e.entries[0].part, 2);
        e.set_owner(9);
        assert_eq!(e.count, 1);
        assert_eq!(e.entries[0].owner, 9);
        assert_eq!(e.entries[0].bone, u32::MAX);
    }

    #[test]
    fn entries_full() {
        let mut e = OwnerEntries::default();
        for p in 0..10u8 {
            e.add_part(1, 0, p);
        }
        assert_eq!(e.add_part(1, 0, 20), AddPart::Full);
        assert_eq!(e.count, 10);
    }

    #[test]
    fn starts() {
        let mut e = OwnerEntries::default();
        assert_eq!(plan_starts(&e, 0)[0].src, OwnerSrc::Default);
        e.add_part(7, 1, 3);
        assert_eq!(plan_starts(&e, 0)[0].src, OwnerSrc::OwnerMatrix(7));
        assert_eq!(plan_starts(&e, 4)[0].src, OwnerSrc::Request(4));
    }

    #[test]
    fn packs() {
        assert_eq!(normalise_pack(0x7C0000).id, 0);
        assert!(normalise_pack(0x100).warn);
        assert!(!normalise_pack(0x20000).warn);
        assert!(normalise_pack(0x2000_0005).warn);
        assert_eq!(remap_pack(3, &[(3, 0x20000), (u32::MAX, 0)]).id, 0x20000);
        assert_eq!(room_pack(0x20), (0x1020, false));
        assert!(room_pack(0x2000).1);
        assert_eq!(model_pack(0, true, Some(1)), PACK_NONE);
        assert_eq!(pack_use_target(PACK_NONE), None);
        assert_eq!(pack_use_target(PACK_CORE_RAW), Some(0));
    }

    #[test]
    fn matrices() {
        let m = scale_pos_matrix(2.0, [1.0, 2.0, 3.0]);
        assert_eq!((m[0], m[12], m[14]), (2.0, 1.0, 3.0));
        let r = euler_pos_matrix(1.0, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        assert_eq!(r[12], 1.0);
        let z = euler_pos_matrix(1.0, [0.0, 0.0, std::f32::consts::FRAC_PI_2], [0.0; 3]);
        assert!((z[1] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn lower_and_ratio() {
        assert_eq!(lower_copy(Some("AbC.EST")).as_deref(), Some("abc.est"));
        assert_eq!(lower_copy(None), None);
        let mut f = FrameRatio { ratio: 1.0, last: 0.0, acc: 0.0, scale: 1.0, dt: 0.0, count: 0 };
        f.update(1.0, true, 1.0);
        assert_eq!(f.last, 1.0);
        f.update(3.0, true, 1.0);
        assert_eq!(f.ratio, 2.0);
    }
}
