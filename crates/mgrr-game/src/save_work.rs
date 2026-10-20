//! The exe's binary save work (`0x009C3E30..0x009C8C00`): the 0x8EE0-byte
//! save image, its section clears / copies, the summary, the option
//! defaults, and the save request / write path. The rewrite's own save file
//! (`save.rs`) is a text format (DEVIATION, see `docs/guide/09-deviations.md`);
//! these are the exe's operations on the image so callers can follow them.
//!
//! Image layout (byte offsets): story `0x0000..0x4880`, possession
//! `0x4880..0x69E0`, progress `0x69E0..0x7490`, checkpoint `0x7490..0x8E50`,
//! options `0x8E50..0x8EE0`. The live save is `DAT_01B6EFE0`.

use std::ops::Range;

pub const IMAGE_SIZE: usize = 0x8EE0;
pub const STORY: Range<usize> = 0x0000..0x4880;
pub const POSSESSION: Range<usize> = 0x4880..0x69E0;
pub const PROGRESS: Range<usize> = 0x69E0..0x7490;
pub const CHECKPOINT: Range<usize> = 0x7490..0x8E50;
pub const OPTIONS: Range<usize> = 0x8E50..0x8EE0;
/// Play-time / counter values cap at 9 999 999.
pub const COUNTER_CAP: i32 = 9_999_999;

/// One save image.
#[derive(Clone, Debug, PartialEq)]
pub struct SaveImage {
    pub bytes: Vec<u8>,
}

impl Default for SaveImage {
    fn default() -> Self {
        SaveImage { bytes: vec![0; IMAGE_SIZE] }
    }
}

impl SaveImage {
    pub fn word(&self, off: usize) -> i32 {
        i32::from_le_bytes(self.bytes[off..off + 4].try_into().unwrap())
    }
    pub fn set_word(&mut self, off: usize, v: i32) {
        self.bytes[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn zero(&mut self, r: Range<usize>) {
        self.bytes[r].fill(0);
    }
    fn fill_words(&mut self, r: Range<usize>, v: i32) {
        let mut o = r.start;
        while o < r.end {
            self.set_word(o, v);
            o += 4;
        }
    }
    fn copy_from(&mut self, src: &SaveImage, r: Range<usize>) {
        self.bytes[r.clone()].copy_from_slice(&src.bytes[r]);
    }

    /// Original: 0x009C3E30 (clear a progress part: 0 the story / stats
    /// block, 1 / 2 the two extra blocks; then the common fields, with
    /// `+0x8F8` / `+0x870` = −1). Offsets are relative to the progress
    /// section.
    pub fn clear_progress(&mut self, part: i32) {
        let b = PROGRESS.start;
        match part {
            0 => {
                self.zero(b..b + 0x600);
                self.zero(b + 0x900..b + 0x9A0);
                self.zero(b + 0x878..b + 0x8F8);
            }
            1 => {
                self.zero(b + 0x600..b + 0x6C0);
                self.zero(b + 0x9A0..b + 0x9B4);
            }
            2 => {
                self.zero(b + 0x6C0..b + 0x780);
                self.zero(b + 0x9B4..b + 0x9C8);
            }
            _ => {}
        }
        self.zero(b + 0x780..b + 0x870);
        self.set_word(b + 0x874, 0);
        self.set_word(b + 0x9C8, 0);
        self.set_word(b + 0x8FC, 0);
        self.set_word(b + 0x8F8, -1);
        self.set_word(b + 0x870, -1);
    }

    /// Original: 0x009C4020 (clear the progress counters `+0x9CC..+0xA68`).
    pub fn clear_counters(&mut self) {
        let b = PROGRESS.start;
        self.zero(b + 0x9CC..b + 0xA6C);
    }

    /// Original: 0x009C4120 (clear the possession block by part: 0 all, 1 /
    /// 2 the two sub-ranges). `slot_start(n)` is 0x0094A8E0 (the first slot
    /// of group n); the slots of the part become −1, as do the 16 words at
    /// `+0x20CC`. Offsets are relative to the possession section.
    pub fn clear_possession(&mut self, part: i32, slot_start: impl Fn(i32) -> i32) {
        let b = POSSESSION.start;
        let (lo, hi) = match part {
            0 => {
                let r = (slot_start(0), slot_start(8));
                self.zero(b..b + 0x204C);
                self.zero(b + 0x210C..b + 0x211C);
                r
            }
            1 => {
                let r = (slot_start(8), slot_start(9));
                for o in [0x211C, 0x2120, 0x212C, 0x2130] {
                    self.set_word(b + o, 0);
                }
                self.set_word(b + 0x2134, 10);
                self.set_word(b + 0x2138, 0xF);
                self.set_word(b + 0x213C, -1);
                r
            }
            2 => {
                let r = (slot_start(9), 0x20);
                for o in [0x2124, 0x2128, 0x2140, 0x2144] {
                    self.set_word(b + o, 0);
                }
                self.set_word(b + 0x2148, 0xB);
                self.set_word(b + 0x214C, 0x10);
                self.set_word(b + 0x2150, -1);
                r
            }
            _ => (0, 0x20),
        };
        if lo < hi {
            self.fill_words(b + 0x204C + lo as usize * 4..b + 0x204C + hi as usize * 4, -1);
        }
        self.fill_words(b + 0x20CC..b + 0x210C, -1);
    }

    /// Original: 0x009C44E0 (copy a block of the live save out by kind):
    /// 0 the profile (the 0x30 bytes at `+0x7490` while the word at `+0x8E24`
    /// is 0, else that word and the name at `+0x8E28`, up to 0x20 bytes),
    /// 1 0x30 bytes at `+0x74C0`, 2 0x1800 bytes at `+0x74F0`, 3 the first
    /// 0x3D0 bytes. `None` for other kinds.
    pub fn copy_block(&self, kind: i32) -> Option<Vec<u8>> {
        let r = match kind {
            0 => {
                let w = self.word(0x8E24);
                if w != 0 {
                    let name = &self.bytes[0x8E28..0x8E48];
                    let n = name.iter().position(|&c| c == 0).unwrap_or(0x1F);
                    let mut out = w.to_le_bytes().to_vec();
                    out.extend_from_slice(&name[..n]);
                    out.push(0);
                    return Some(out);
                }
                0x7490..0x74C0
            }
            1 => 0x74C0..0x74F0,
            2 => 0x74F0..0x8CF0,
            3 => 0..0x3D0,
            _ => return None,
        };
        Some(self.bytes[r].to_vec())
    }

    /// Original: 0x009C4980 (copy sections from `src` by kind): 1 all but
    /// the checkpoint, 4 the story and options plus the stats word `+0x68AC`
    /// and the play-time sum `+0x68BC` (capped at 9 999 999), 5 story +
    /// possession, 6 options, 7 story; any other kind the whole image.
    pub fn copy_sections(&mut self, src: &SaveImage, kind: i32) {
        match kind {
            1 => {
                self.copy_from(src, STORY);
                self.copy_from(src, POSSESSION);
                self.copy_from(src, PROGRESS);
                self.copy_from(src, OPTIONS);
            }
            4 => {
                self.set_word(0x68AC, src.word(0x68AC));
                let mut t = self.word(0x68BC).wrapping_add(src.word(0x68BC));
                if t > COUNTER_CAP - 1 {
                    t = COUNTER_CAP;
                }
                self.set_word(0x68BC, t);
                self.copy_from(src, STORY);
                self.copy_from(src, OPTIONS);
            }
            5 => {
                self.copy_from(src, STORY);
                self.copy_from(src, POSSESSION);
            }
            6 => self.copy_from(src, OPTIONS),
            7 => self.copy_from(src, STORY),
            _ => self.bytes.copy_from_slice(&src.bytes),
        }
    }

    /// Original: 0x009C56D0 (save summary). `chapter` is 0x009C5530.
    pub fn summary(&self, chapter: u32) -> SaveSummary {
        let f = f32::from_le_bytes(self.bytes[0x47D0..0x47D4].try_into().unwrap());
        let secs = (f * 0.016_666_668).round_ties_even() as i64 as u32;
        let count = |offs: &[usize], base: usize| {
            let n = offs.iter().filter(|&&o| self.bytes[o] > 2).count() as u8;
            self.bytes[base].wrapping_add(n)
        };
        SaveSummary {
            chapter,
            play_seconds: secs,
            collected_a: count(&[0x4C00, 0x4C20, 0x4C40, 0x4C60], 0x68C0),
            collected_b: count(&[0x4C80, 0x4CA0, 0x4CC0, 0x4CE0, 0x4D00], 0x68C4),
            w7250: self.word(0x7250) as u32,
        }
    }

    /// Original: 0x009C66E0 (option defaults): the 0x90 bytes zeroed, word 1
    /// `DAT_01B6EFA0`, word 3 the display mode (`0x00DF7FD0`), word 4 from
    /// `0x00CACFB0` → `0x00CAD030`, volumes 10 / 10 / 10 (words 7..9), 5 / 5
    /// (words 10 / 11), then the key config (`0x009C42F0`).
    pub fn option_defaults(&mut self, d: &OptionDefaults, key_config: impl FnOnce(&mut [u8])) {
        let b = OPTIONS.start;
        self.zero(OPTIONS);
        let words = [0, d.w1, 0, d.display_mode, d.w4, 0, 0, 10, 10, 10, 5, 5];
        for (i, w) in words.iter().enumerate() {
            self.set_word(b + i * 4, *w);
        }
        key_config(&mut self.bytes[OPTIONS]);
    }

    /// The option words read by `0x009C6770`.
    pub fn options(&self) -> SaveOptions {
        let b = OPTIONS.start;
        SaveOptions {
            flag_800000: self.word(b + 4) != 0,
            flag_400000: self.word(b + 8) != 0,
            volumes: [self.word(b + 0x1C), self.word(b + 0x20), self.word(b + 0x24)],
        }
    }
}

/// The 0x10-byte save summary of `0x009C56D0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SaveSummary {
    pub chapter: u32,
    pub play_seconds: u32,
    pub collected_a: u8,
    pub collected_b: u8,
    pub w7250: u32,
}

/// Inputs of the option defaults.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OptionDefaults {
    pub w1: i32,
    pub display_mode: i32,
    pub w4: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SaveOptions {
    pub flag_800000: bool,
    pub flag_400000: bool,
    /// BGM / SE / voice, 0..10.
    pub volumes: [i32; 3],
}

/// Original: 0x009C6770 (apply options): the player's camera settings
/// (`0x00B79E20` on the player's behaviour, when there is one), bits
/// 0x800000 / 0x400000 of `DAT_01BEA094`, the three volumes × 0.1
/// (`0x009CB5A0`, `0x009CB610`, `0x009CB680`).
pub fn apply_options(o: &SaveOptions, flags_094: &mut u32, player_camera: impl FnOnce(), mut volume: impl FnMut(usize, f32)) {
    player_camera();
    for (on, bit) in [(o.flag_800000, 0x80_0000), (o.flag_400000, 0x40_0000)] {
        if on {
            *flags_094 |= bit;
        } else {
            *flags_094 &= !bit;
        }
    }
    for (i, v) in o.volumes.iter().enumerate() {
        volume(i, *v as f32 * 0.1);
    }
}

/// The costume / blade / wig choice of one mode.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CostumeChoice {
    pub costume: i32,
    pub blade: i32,
    pub wig: u32,
}

/// The choice `0x009C7C20` reads from the live save: `+0x69B8` / `+0x69B4`
/// / `+0x69BC` in the first DLC mode, `+0x69CC` / `+0x69C8` / `+0x69D0` in
/// the second, else `+0x68A0` / `+0x68A8` / `+0x68A4` (costume / blade /
/// wig).
pub fn costume_choice(live: &SaveImage, dlc1: bool, dlc2: bool) -> CostumeChoice {
    let (c, b, w) = if dlc1 {
        (0x69B8, 0x69B4, 0x69BC)
    } else if dlc2 {
        (0x69CC, 0x69C8, 0x69D0)
    } else {
        (0x68A0, 0x68A8, 0x68A4)
    };
    CostumeChoice { costume: live.word(c), blade: live.word(b), wig: live.word(w) as u32 }
}

/// What the game uses after `0x009C7C20`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CostumeGlobals {
    /// `DAT_01BE9FB4`
    pub costume: i32,
    /// `DAT_01BEA000`
    pub blade: i32,
    /// `DAT_01BE9FB0`
    pub wig: u32,
}

/// Original: 0x009C7C20 (apply the costume / blade / wig): the first DLC
/// mode (`0x00D46780`) uses live `+0x69B4..`, the second (`0x00D467A0`)
/// `+0x69C8..`, the story `+0x68A0..`. Blade 8 becomes 0; a wig above 3
/// warns (`DAT_01655734`) and keeps the old one. Then the player's vfunc
/// +0x84 and the item / wig refreshes (`0x00954980`, `0x00C81FB0`,
/// `0x00C826D0`, `0x00C82AD0`) through `refresh`.
pub fn apply_costume(choice: CostumeChoice, g: &mut CostumeGlobals, warn: impl FnOnce(u32), refresh: impl FnOnce()) {
    g.costume = choice.costume;
    g.blade = if choice.blade == 8 { 0 } else { choice.blade };
    if choice.wig > 3 {
        warn(choice.wig);
    } else {
        g.wig = choice.wig;
    }
    refresh();
}

/// The save manager (summaries at `+0x18`, the write image at `+0x50`,
/// indicator timer at `+0x8F30`).
#[derive(Clone, Debug, PartialEq)]
pub struct SaveSystem {
    /// `+0x00`: 3 while a write runs.
    pub state: i32,
    /// `+0x04`
    pub dirty: i32,
    /// `+0x08`: the current slot (−1 none).
    pub slot: i32,
    pub w0c: i32,
    /// `+0x10`: slot being written.
    pub write_slot: i32,
    /// `+0x14`: a write is queued.
    pub queued: i32,
    /// `+0x18`: three slot summaries (chapter −1 when empty).
    pub summaries: [SaveSummary; 3],
    /// `+0x50`
    pub write_image: SaveImage,
    /// `+0x8F30`: save indicator frames.
    pub indicator: i32,
}

impl Default for SaveSystem {
    fn default() -> Self {
        let mut s = SaveSystem {
            state: 0,
            dirty: 0,
            slot: 0,
            w0c: 0,
            write_slot: 0,
            queued: 0,
            summaries: [SaveSummary::default(); 3],
            write_image: SaveImage::default(),
            indicator: 0,
        };
        s.reset();
        s
    }
}

/// Indicator frames of a started write.
pub const WRITE_INDICATOR: i32 = 0x78;

/// The two images of the save work (`DAT_01B660C0`: current, then backup).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SaveWork {
    pub current: SaveImage,
    pub backup: SaveImage,
}

/// Engine calls of the save path.
pub trait SaveHost {
    /// `0x0094A8E0`
    fn slot_start(&self, group: i32) -> i32;
    /// Bit 29 of `DAT_01BEA098`.
    fn profile_flag(&self) -> bool;
    fn option_defaults(&self) -> OptionDefaults;
    fn key_config(&mut self, options: &mut [u8]);
    /// `0x009C7C20` + `0x009C6770` on the live save.
    fn apply_costume_and_options(&mut self, live: &SaveImage);
    /// Kinds 0 / 1 / 4: the player's vfunc +0x7C, `0x00953D30`.
    fn player_refresh(&mut self);
    /// `0x00A4AE60` (DLC / VR phase) and `DAT_018B9174`.
    fn dlc_phase(&self) -> bool;
    fn phase(&self) -> u32;
    /// `0x009C5530`
    fn chapter(&self, image: &SaveImage) -> u32;
    /// `0x009C8B00`: start the "DataSave" thread (stack 0x4000) with slot,
    /// image and summary; false (with the `DAT_01658800` warning) on failure.
    fn start_write(&mut self, slot: i32, image: &SaveImage, summary: &SaveSummary) -> bool;
    fn warn(&mut self, what: u32);
}

impl SaveWork {
    /// Original: 0x009C8280 (new save): the backup image cleared section by
    /// section (possession parts 0 / 1 / 2, progress parts 0 / 1 / 2, the
    /// counters, the checkpoint; checkpoint word `+0x8CF0` = −1, the profile
    /// byte `+0x8E3D` from the flag), option defaults, copied into the
    /// current image and the live save; then costume and options applied.
    pub fn new_save(&mut self, live: &mut SaveImage, host: &mut dyn SaveHost) {
        let b = &mut self.backup;
        b.zero(STORY);
        b.clear_possession(0, |g| host.slot_start(g));
        b.clear_progress(0);
        b.clear_possession(1, |g| host.slot_start(g));
        b.clear_progress(1);
        b.clear_possession(2, |g| host.slot_start(g));
        b.clear_progress(2);
        b.clear_counters();
        b.zero(CHECKPOINT);
        let flag = host.profile_flag();
        if flag {
            b.bytes[0x8E3D] = 1;
        }
        b.set_word(0x8CF0, -1);
        let d = host.option_defaults();
        b.option_defaults(&d, |o| host.key_config(o));
        self.current = self.backup.clone();
        *live = self.backup.clone();
        if flag {
            self.current.bytes[0x8E3D] = 1;
            live.bytes[0x8E3D] = 1;
        }
        host.apply_costume_and_options(live);
    }

    /// Original: 0x009C8520 (commit by kind): 0 / 1 / 4 refresh the player,
    /// 2 a new save, 3 keeps the current checkpoint and possession in the
    /// live save and counts it (live `+0x7190`, capped); then the sections of
    /// the kind are copied from the live save, and into the backup when
    /// `also_backup`.
    pub fn commit(&mut self, kind: i32, also_backup: bool, live: &mut SaveImage, host: &mut dyn SaveHost) {
        match kind {
            0 | 1 | 4 => host.player_refresh(),
            2 => self.new_save(live, host),
            3 => {
                live.copy_from(&self.current, CHECKPOINT);
                live.copy_from(&self.current, POSSESSION);
                let mut n = live.word(0x7190).wrapping_add(1);
                if n > COUNTER_CAP {
                    n = COUNTER_CAP;
                }
                live.set_word(0x7190, n);
            }
            _ => {}
        }
        self.current.copy_sections(live, kind);
        if also_backup {
            let cur = self.current.clone();
            self.backup.copy_sections(&cur, kind);
        }
    }
}

impl SaveSystem {
    /// Original: 0x009C7170 (state reset; also points `DAT_01B39590` at
    /// `DAT_01B542A8`).
    pub fn reset(&mut self) {
        self.state = 0;
        self.dirty = 0;
        self.slot = -1;
        self.w0c = -1;
        self.write_slot = -1;
        self.queued = 0;
        for s in &mut self.summaries {
            *s = SaveSummary { chapter: u32::MAX, ..Default::default() };
        }
    }

    /// Original: 0x009C8BA0 (write the current slot): snapshot the work's
    /// current image, its summary into the slot, start the write thread.
    pub fn write_current(&mut self, work: &SaveWork, host: &mut dyn SaveHost) -> bool {
        self.write_slot = self.slot;
        self.write_image = work.current.clone();
        let sum = self.write_image.summary(host.chapter(&self.write_image));
        let i = (self.slot.max(0) as usize).min(2);
        self.summaries[i] = sum;
        host.start_write(self.write_slot, &self.write_image, &sum)
    }

    /// Original: 0x009C8C00 (save request). DLC / VR phases skip the write
    /// for kinds outside 4..7 (phase 0xD20 kind 0 still writes); the commit
    /// runs either way. Kinds other than 4 / 6 clear the dirty flag; with no
    /// slot it warns (`DAT_016586AC`); during a write the request queues;
    /// else the write starts with a 120-frame indicator.
    pub fn request(&mut self, kind: i32, work: &mut SaveWork, live: &mut SaveImage, host: &mut dyn SaveHost) -> bool {
        let mut write = true;
        if host.dlc_phase() && !(4..=7).contains(&kind) {
            write = host.phase() == 0xD20 && kind == 0;
        }
        work.commit(kind, write, live, host);
        if !write {
            return true;
        }
        if kind != 4 && kind != 6 {
            self.dirty = 0;
        }
        if self.slot == -1 {
            host.warn(0x0165_86AC);
            return false;
        }
        if self.state == 3 {
            self.queued = 1;
            return true;
        }
        if self.write_current(work, host) {
            self.indicator = WRITE_INDICATOR;
            self.state = 3;
            return true;
        }
        false
    }
}

/// Original: 0x009C7B50 (save system init): the "Variable" heap
/// (`0x00DFD500`), the handle tables (`0x00DFE7C0`), the thread callback
/// (`0x00DFE890`), the state reset and the cleared globals. False when a
/// step fails.
pub fn system_init(sys: &mut SaveSystem, heap: impl FnOnce() -> bool, tables: impl FnOnce() -> bool, callback: impl FnOnce()) -> bool {
    if !heap() || !tables() {
        return false;
    }
    callback();
    sys.reset();
    true
}

/// Original: 0x009C7C00 (save system shutdown: `0x00DFE820`, `0x00DFD540`).
pub fn system_shutdown(tables: impl FnOnce(), heap: impl FnOnce()) {
    tables();
    heap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_clear_common_fields() {
        let mut i = SaveImage { bytes: vec![0xAA; IMAGE_SIZE] };
        i.clear_progress(1);
        let b = PROGRESS.start;
        assert_eq!(i.word(b + 0x870), -1);
        assert_eq!(i.word(b + 0x8F8), -1);
        assert_eq!(i.word(b + 0x600), 0);
        assert_eq!(i.bytes[b], 0xAA);
    }

    #[test]
    fn possession_part_slots() {
        let mut i = SaveImage::default();
        i.clear_possession(1, |g| if g == 8 { 4 } else { 6 });
        let b = POSSESSION.start;
        assert_eq!(i.word(b + 0x204C + 3 * 4), 0);
        assert_eq!(i.word(b + 0x204C + 4 * 4), -1);
        assert_eq!(i.word(b + 0x204C + 6 * 4), 0);
        assert_eq!(i.word(b + 0x2134), 10);
        assert_eq!(i.word(b + 0x2108), -1);
    }

    #[test]
    fn stats_copy_caps_play_time() {
        let mut d = SaveImage::default();
        let mut s = SaveImage::default();
        d.set_word(0x68BC, 9_000_000);
        s.set_word(0x68BC, 1_000_000);
        d.copy_sections(&s, 4);
        assert_eq!(d.word(0x68BC), COUNTER_CAP);
    }

    #[test]
    fn summary_counts() {
        let mut i = SaveImage::default();
        i.bytes[0x4C00] = 3;
        i.bytes[0x4C20] = 2;
        i.bytes[0x68C0] = 1;
        i.bytes[0x47D0..0x47D4].copy_from_slice(&120.0f32.to_le_bytes());
        let s = i.summary(5);
        assert_eq!((s.chapter, s.play_seconds, s.collected_a), (5, 2, 2));
    }

    #[test]
    fn costume_blade_8_and_bad_wig() {
        let mut g = CostumeGlobals { wig: 1, ..Default::default() };
        let mut warned = false;
        apply_costume(CostumeChoice { costume: 2, blade: 8, wig: 9 }, &mut g, |_| warned = true, || {});
        assert_eq!((g.costume, g.blade, g.wig, warned), (2, 0, 1, true));
    }

    #[test]
    fn options_defaults_and_apply() {
        let mut i = SaveImage::default();
        i.option_defaults(&OptionDefaults { w1: 1, display_mode: 2, w4: 3 }, |_| {});
        let o = i.options();
        assert_eq!(o.volumes, [10, 10, 10]);
        let mut f = 0x80_0000;
        let mut v = vec![];
        apply_options(&o, &mut f, || {}, |_, x| v.push(x));
        assert_eq!(f, 0x80_0000);
        assert_eq!(v, vec![1.0, 1.0, 1.0]);
    }
}
