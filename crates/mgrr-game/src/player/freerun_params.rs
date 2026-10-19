//! The free-run constants and flags (`0x00D82FF0..0x00D850D0`).
//!
//! `FreeRunParam` is 0x14C bytes of floats (83 words) that `pl0010_constant.bxm`'s
//! `<freerun>` group overrides (`0x00D83770`). `FreeRunFlag` holds two booleans read from
//! a `freeRunFlag` group. The analyzer ([`super::freerun`]) reads the constants by name.
//! Also here: the jump-angle search (`0x00D83290`), two vector scalers on the activity
//! (`0x00D83540` / `0x00D83580`) and the analyzer's record helpers (`0x00D835F0`,
//! `0x00D83610`).

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;

use bevy::math::Vec4;

/// Number of float words in `FreeRunParam`.
pub const PARAM_WORDS: usize = 83;

/// The key kind the param reader passes for float keys (the `0xB` argument).
pub const KEY_KIND_FLOAT: u32 = 0xB;
/// The key kind for the flag keys (`7`).
pub const KEY_KIND_FLAG: u32 = 7;

/// The engine's parameter-tree reader, as the param loaders use it.
pub trait ParamReader {
    /// vt+0x10: opens group / key `name`. False when it is missing.
    fn open(&mut self, name: &str, kind: u32) -> bool;
    /// vt+0x14: closes it.
    fn close(&mut self, name: &str, kind: u32);
    /// vt+0x1C: reads a float into `out`.
    fn read_f32(&mut self, out: &mut f32) -> bool;
    /// vt+0x2C: reads a boolean (a dword) into `out`.
    fn read_bool(&mut self, out: &mut u32) -> bool;
}

/// Original: 0x00D82FF0 (FreeRunParam ctor): the default values, word by word.
pub const DEFAULTS: [f32; PARAM_WORDS] = [
    0.01, 0.098, 0.1, 10.0, 10.0, 10.0, 1.0, 2.0, //
    0.034906585, 0.1, 5.0, 0.034906585, 0.1, 2.0, 4.0, 1.0, //
    3.0, 6.0, 2.0, 4.0, 4.0, 0.2, 6.0, 0.99, //
    0.2, 1.0, 0.0, 3.0, 1.5, 1.5, 4.0, 1.0, //
    3.0, 0.15, 4.0, 1.5, 2.0, 1.0, 4.0, 1.0, //
    0.5, 2.0, 2.5, 2.0, 1.0, 0.9, 1.0, 1.0, //
    0.5, 1.0, 2.0, 1.5, 2.0, 1.0, 1.0, 2.0, //
    2.5, 3.0, 0.0, 3.0, 2.01, 3.0, 1.5, 3.0, //
    0.0, 3.0, 5.0, 3.01, 5.0, 6.0, 0.5, 0.5, //
    1.1, 1.0, 1.0, 1.0, 0.8, 1.0, 1.0, 1.0, //
    1.0, 1.0, 1.2,
];

/// The `<freerun>` keys and the byte offset each is read into, in the exe's order. Words
/// `0x18` and `0x108` have no key. The misspellings are the exe's.
pub const KEYS: [(&str, usize); 81] = [
    ("kThresholdBase", 0x0),
    ("kThicknessOfGround", 0x4),
    ("kThicknessOfWall", 0x8),
    ("kThresholdHeightOfSpecialLanding", 0xc),
    ("kFrontMaxLenght", 0x10),
    ("kUpMxLength", 0x14),
    ("kThresholdAtCenterOfThickness", 0x1c),
    ("kTurnMaxAngleForSliding", 0x20),
    ("kTurnRateForSliding", 0x24),
    ("kDistanceOfSliding", 0x28),
    ("kTurnMaxAngleForDiveRoll", 0x2c),
    ("kTurnRateForDiveRoll", 0x30),
    ("kDistanceOfDiveRoll", 0x34),
    ("kDistanceOfHorizotalBar", 0x38),
    ("kWidthOfHorizontalBar", 0x3c),
    ("kHeightOfHorizontalBar", 0x40),
    ("kBaseDistanceOfCliff", 0x44),
    ("kBaseDistanceOfShortCliff", 0x48),
    ("kBaseDistanceOfMiddleCliff", 0x4c),
    ("kBaseDistanceOfLongCliff", 0x50),
    ("kMinDistanceOfCliff", 0x54),
    ("kMaxDistanceOfCliff", 0x58),
    ("kThreasholdDistanceOfCliff", 0x5c),
    ("kThreasholdHeightOfCliff", 0x60),
    ("kBaseHeightOfCliff", 0x64),
    ("kMinHeightOfCliff", 0x68),
    ("kMaxHeightOfCliff", 0x6c),
    ("kMaxDistanceCliffAheadShortCliff", 0x70),
    ("kMaxDistanceOfBetweenToFootAhead", 0x74),
    ("kMaxDistanceOfShortCliff", 0x78),
    ("kMaxHeightOfShortCliff", 0x7c),
    ("kSwitchDistanceOfShortCliff", 0x80),
    ("kSwitchDistanceOfLongCliff", 0x88),
    ("kSwitchHeightOfShortCliff", 0x84),
    ("kMaxThicknessOfShortCliff", 0x8c),
    ("kBaseDistanceOfUnevenCliff", 0x90),
    ("kBaseHeightOfUnevenCliff", 0x9c),
    ("kMinDistanceOfUnevenCliff", 0x94),
    ("kMaxDistanceOfUnevenCliff", 0x98),
    ("kMinHeightOfUnevenCliff", 0xa0),
    ("kMaxHeightOfUnevenCliff", 0xa4),
    ("kHopThicknessOfUnevenCliff", 0xa8),
    ("kMinDistanceOfDownwardCliff", 0xac),
    ("kBaseDistanceOfLowObstacle", 0xb0),
    ("kMinDistanceOfLowObstacle", 0xb4),
    ("kMaxDistanceOfLowObstacle", 0xb8),
    ("kBaseHeightOfLowObstacle", 0xbc),
    ("kMinHeightOfLowObstacle", 0xc0),
    ("kMaxHeightOfLowObstacle", 0xc4),
    ("kBaseDistanceOfMiddleObstacle", 0xc8),
    ("kBaseHeightOfMiddleObstacle", 0xd4),
    ("kMinDistanceOfMiddleObstacle", 0xcc),
    ("kMaxDistanceOfMiddleObstacle", 0xd0),
    ("kMinHeightOfMiddleObstacle", 0xd8),
    ("kMaxHeightOfMiddleObstacle", 0xdc),
    ("kHopThicknessOfMiddleObstacle", 0xe0),
    ("kBaseDistanceOfHighObstacle", 0xe4),
    ("kMinDistanceOfHighObstacle", 0xe8),
    ("kMaxDistanceOfHighObstacle", 0xec),
    ("kMinHeightOfHighObstacle", 0xf0),
    ("kMaxHeightOfHighObstacle", 0xf4),
    ("kSpeedRateOfHighObstacle", 0xf8),
    ("kBaseDistanceOfMostHighObstacle", 0xfc),
    ("kMinDistanceOfMostHighObstacle", 0x100),
    ("kMaxDistanceOfMostHighObstacle", 0x104),
    ("kMinHeightOfMostHighObstacle", 0x10c),
    ("kMaxHeightOfMostHighOBstacle", 0x110),
    ("kMinHeightOfCatLeap", 0x118),
    ("kMaxDistanceOfCatLeap", 0x114),
    ("kThicknessOfWallHop", 0x11c),
    ("kThicknessOfWallOver", 0x120),
    ("kAbsorbDistanceOfWallEdgeGrabFromOver", 0x124),
    ("kAbosrbHeightOfWallEdgeGrabFromOver", 0x128),
    ("kDistanceOfWallEdgeGrabFromOver", 0x12c),
    ("kMinHeightOfWallEdgeGrabFromOver", 0x130),
    ("kMaxHeightOfWallEdgeGrabFromOver", 0x134),
    ("kAbsorbDistanceOfWallEdgeGrabFromBelow", 0x138),
    ("kAbosrbHeightOfWallEdgeGrabFromBelow", 0x13c),
    ("kDistanceOfWallEdgeGrabFromBelow", 0x140),
    ("kMinHeightOfWallEdgeGrabFromBelow", 0x144),
    ("kMaxHeightOfWallEdgeGrabFromBelow", 0x148),
];

/// `FreeRunParam`.
#[derive(Clone, Debug, PartialEq)]
pub struct FreeRunParam {
    /// The 83 words.
    pub words: [f32; PARAM_WORDS],
}

impl Default for FreeRunParam {
    /// Original: 0x00D82FF0 (FreeRunParam ctor)
    fn default() -> Self {
        Self { words: DEFAULTS }
    }
}

impl FreeRunParam {
    /// The value of `key` (`None` for names not in [`KEYS`]).
    pub fn get(&self, key: &str) -> Option<f32> {
        KEYS.iter().find(|(k, _)| *k == key).map(|&(_, off)| self.words[off / 4])
    }

    /// Original: 0x00D83770 (FreeRunParam read). Each key is opened (kind `0xB`), read
    /// as a float into its word and closed; a missing key keeps its value. Returns true
    /// when every key was found. The decompile's flag bookkeeping is register-mangled, so
    /// this reads it as "every key present", with the first key's read result included.
    pub fn read(&mut self, r: &mut dyn ParamReader) -> bool {
        let mut ok = true;
        for (i, &(key, off)) in KEYS.iter().enumerate() {
            if r.open(key, KEY_KIND_FLOAT) {
                let got = r.read_f32(&mut self.words[off / 4]);
                if i == 0 {
                    ok &= got;
                }
                r.close(key, KEY_KIND_FLOAT);
            } else {
                ok = false;
            }
        }
        ok
    }
}

/// `FreeRunFlag` (12 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreeRunFlag {
    /// `+0`: `dashGearSingle`.
    pub dash_gear_single: u32,
    /// `+4`: `wallRunFromJumpOnly`.
    pub wall_run_from_jump_only: u32,
    /// `+8`: the ctor's second argument.
    pub owner: u32,
}

/// The engine-wide type-id counter (`DAT_01884314`).
// DEVIATION: the exe shares one counter with every reflected type. This one only serves
// this module, so the id values differ; they are only passed back to the reader.
static NEXT_TYPE_ID: AtomicU32 = AtomicU32::new(0);
static FLAG_TYPE_ID: OnceLock<u32> = OnceLock::new();

/// The group the flag ctor opens first (the string at `0x0164A448`).
pub const ROOT_GROUP: &str = "root";
/// The flag group's key.
pub const FLAG_GROUP: &str = "freeRunFlag";

impl FreeRunFlag {
    /// Original: 0x00D836D0 (FreeRunFlag read). `dashGearSingle`, then
    /// `wallRunFromJumpOnly` (kind 7), each read as a boolean. Returns false when
    /// `wallRunFromJumpOnly` is missing, else its read result. The decompile ANDs that
    /// result with a constant 7, so `dashGearSingle` does not affect it.
    pub fn read(&mut self, r: &mut dyn ParamReader) -> bool {
        if r.open("dashGearSingle", KEY_KIND_FLAG) {
            r.read_bool(&mut self.dash_gear_single);
            r.close("dashGearSingle", KEY_KIND_FLAG);
        }
        if !r.open("wallRunFromJumpOnly", KEY_KIND_FLAG) {
            return false;
        }
        let ok = r.read_bool(&mut self.wall_run_from_jump_only);
        r.close("wallRunFromJumpOnly", KEY_KIND_FLAG);
        ok
    }

    /// Original: 0x00D85060. Opens group `key` with the type's id (assigned once from the
    /// counter), reads the flags and closes the group. False when the group is missing.
    pub fn read_group(&mut self, r: &mut dyn ParamReader, key: &str) -> bool {
        let id = *FLAG_TYPE_ID.get_or_init(|| NEXT_TYPE_ID.fetch_add(1, Ordering::Relaxed));
        if !r.open(key, id) {
            return false;
        }
        let ok = self.read(r);
        r.close(key, id);
        ok
    }

    /// Original: 0x00D850D0 (FreeRunFlag ctor). Sets both flags to 1 and stores `owner`.
    /// With a source, the exe builds a reader over it (passed in here as `reader`), opens
    /// group `root` (id 0), reads the `freeRunFlag` group whether or not `root` opened,
    /// and closes `root` if it opened.
    pub fn new(owner: u32, reader: Option<&mut dyn ParamReader>) -> Self {
        let mut f = Self { dash_gear_single: 1, wall_run_from_jump_only: 1, owner };
        if let Some(r) = reader {
            let opened = r.open(ROOT_GROUP, 0);
            f.read_group(r, FLAG_GROUP);
            if opened {
                r.close(ROOT_GROUP, 0);
            }
        }
        f
    }
}

/// Original: 0x00D83290. Finds the launch angle for a jump: horizontal distance `dist`,
/// drop height `h`, gravity magnitude `g` and launch speed `speed`. It tries angles from
/// 60 degrees down to 0 inclusive, one degree at a time, and returns the first whose
/// range lands strictly inside `(dist, dist + 1)`. With no such angle it returns
/// `(false, pi/4)`.
pub fn jump_angle(dist: f32, h: f32, g: f32, speed: f32) -> (bool, f32) {
    let mut deg = 60.0f32;
    loop {
        let rad = deg * 0.017453292;
        let vy = rad.sin() * speed;
        let range = rad.cos() * speed * -((-(vy * vy - g * -2.0 * h).sqrt() - vy) / g);
        if dist < range && range < dist + 1.0 {
            return (true, 0.017453292 * deg);
        }
        deg -= 1.0;
        if deg < 0.0 {
            return (false, 0.7853982);
        }
    }
}

/// The two direction vectors on the free-run activity (`+0xD70`, `+0xD80`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ActivityAxes {
    /// `+0xD70`.
    pub d70: Vec4,
    /// `+0xD80`.
    pub d80: Vec4,
}

impl ActivityAxes {
    /// Original: 0x00D83540: `+0xD70` scaled by `s`.
    pub fn scaled_d70(&self, s: f32) -> Vec4 {
        self.d70 * s
    }
    /// Original: 0x00D83580: `+0xD80` scaled by `s`.
    pub fn scaled_d80(&self, s: f32) -> Vec4 {
        self.d80 * s
    }
}

/// One 0x70-byte analysis record (the array at activity `+0x18`), as raw words.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawRecord {
    /// The 28 words.
    pub words: [u32; 28],
}

impl Default for RawRecord {
    fn default() -> Self {
        Self { words: [0; 28] }
    }
}

/// Releases the two handles at record `+0x60` / `+0x64` (`0x00A7C950`).
pub trait RecordHost {
    /// `0x00A7C950` on the handle at word `word` of record `rec`.
    fn release_handle(&mut self, rec: usize, word: usize);
}

/// Original: 0x00D835F0: sets word 0 of record `i` to `v`.
pub fn set_record_head(records: &mut [RawRecord], i: usize, v: u32) {
    records[i].words[0] = v;
}

/// Original: 0x00D83610. For each record, zeroes words `1..=0xC` (`+0x04..+0x30`) and
/// `0x10..=0x17` (`+0x40..+0x5C`), then releases the handles at `+0x60` and `+0x64`.
/// Word 0, `+0x34..+0x3C` and `+0x68..` are left as they are.
pub fn clear_records(records: &mut [RawRecord], host: &mut dyn RecordHost) {
    for (i, r) in records.iter_mut().enumerate() {
        r.words[1..=0xC].fill(0);
        r.words[0x10..=0x17].fill(0);
        host.release_handle(i, 0x18);
        host.release_handle(i, 0x19);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct MapReader {
        vals: HashMap<&'static str, f32>,
        cur: Option<&'static str>,
        log: Vec<String>,
    }
    impl ParamReader for MapReader {
        fn open(&mut self, name: &str, _: u32) -> bool {
            self.log.push(format!("open {name}"));
            let k = self.vals.keys().find(|k| **k == name).copied();
            self.cur = k;
            k.is_some()
        }
        fn close(&mut self, name: &str, _: u32) {
            self.log.push(format!("close {name}"));
        }
        fn read_f32(&mut self, out: &mut f32) -> bool {
            *out = self.vals[self.cur.unwrap()];
            true
        }
        fn read_bool(&mut self, out: &mut u32) -> bool {
            *out = self.vals[self.cur.unwrap()] as u32;
            true
        }
    }

    #[test]
    fn defaults_and_key_layout() {
        let p = FreeRunParam::default();
        assert_eq!(p.get("kThresholdBase"), Some(0.01));
        assert_eq!(p.get("kFrontMaxLenght"), Some(10.0));
        assert_eq!(p.get("kThicknessOfWall"), Some(0.1));
        assert_eq!(p.words[0x52], 1.2);
        let mut offs: Vec<usize> = KEYS.iter().map(|k| k.1).collect();
        offs.sort();
        let want: Vec<usize> =
            (0..PARAM_WORDS).map(|i| i * 4).filter(|o| *o != 0x18 && *o != 0x108).collect();
        assert_eq!(offs, want);
    }

    #[test]
    fn read_overrides_and_reports_missing() {
        let mut r = MapReader { vals: HashMap::new(), cur: None, log: vec![] };
        for (k, _) in KEYS {
            r.vals.insert(k, 5.0);
        }
        let mut p = FreeRunParam::default();
        assert!(p.read(&mut r));
        assert_eq!(p.words[0x18 / 4], DEFAULTS[6]);
        assert_eq!(p.get("kMaxHeightOfWallEdgeGrabFromBelow"), Some(5.0));
        r.vals.remove("kDistanceOfSliding");
        let mut p = FreeRunParam::default();
        assert!(!p.read(&mut r));
        assert_eq!(p.get("kDistanceOfSliding"), Some(DEFAULTS[0x28 / 4]));
    }

    #[test]
    fn flag_ctor_reads_group() {
        let mut r = MapReader { vals: HashMap::new(), cur: None, log: vec![] };
        r.vals.insert("root", 0.0);
        r.vals.insert("freeRunFlag", 0.0);
        r.vals.insert("wallRunFromJumpOnly", 0.0);
        let f = FreeRunFlag::new(9, Some(&mut r));
        assert_eq!(f, FreeRunFlag { dash_gear_single: 1, wall_run_from_jump_only: 0, owner: 9 });
        assert_eq!(r.log.first().unwrap(), "open root");
        assert_eq!(r.log.last().unwrap(), "close root");
        assert_eq!(FreeRunFlag::new(3, None).wall_run_from_jump_only, 1);
    }

    #[test]
    fn jump_angle_search() {
        // Flat ground (h = 0): range = speed^2 sin(2a) / g; 54 degrees is the first in range.
        let (found, a) = jump_angle(9.5, 0.0, 10.0, 10.0);
        assert!(found);
        assert!((a - 54f32.to_radians()).abs() < 1e-5);
        assert_eq!(jump_angle(100.0, 0.0, 10.0, 1.0), (false, 0.7853982));
    }

    #[test]
    fn clear_keeps_head_and_releases_handles() {
        struct H(Vec<(usize, usize)>);
        impl RecordHost for H {
            fn release_handle(&mut self, rec: usize, word: usize) {
                self.0.push((rec, word));
            }
        }
        let mut recs = [RawRecord { words: [7; 28] }; 2];
        set_record_head(&mut recs, 1, 3);
        let mut h = H(vec![]);
        clear_records(&mut recs, &mut h);
        assert_eq!(recs[1].words[0], 3);
        assert_eq!(recs[0].words[0xD], 7);
        assert_eq!(recs[0].words[0xC], 0);
        assert_eq!(recs[0].words[0x17], 0);
        assert_eq!(recs[0].words[0x1A], 7);
        assert_eq!(h.0, [(0, 0x18), (0, 0x19), (1, 0x18), (1, 0x19)]);
        let ax = ActivityAxes { d70: Vec4::ONE, d80: Vec4::splat(2.0) };
        assert_eq!(ax.scaled_d70(3.0), Vec4::splat(3.0));
        assert_eq!(ax.scaled_d80(0.5), Vec4::ONE);
    }
}
