//! The game work sound tables (`0x00C76330`..`0x00C771B0`).
//!
//! Two global tables, each picked by an index into `[ptr, count]` pairs:
//! the sound table (`DAT_01DBD180`, pairs at `0x01DBD1A0`, 7-word entries)
//! and the bone table (`DAT_01DBD184`, pairs at `0x01DBD188`, 6-word
//! entries). Lookups take the first entry whose word 0 matches.

/// A sound table entry (7 words).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundEntry {
    /// `[0]`.
    pub id: u32,
    /// `[1]`: the cue `0x00C770C0` plays.
    pub cue_a: u32,
    /// `[2]`: the cue `0x00C771B0` plays.
    pub cue_b: u32,
    /// `[3]` / `[4]`: `[5]` / `[6]` are set.
    pub has_a: u32,
    pub has_b: u32,
    pub value_a: u32,
    pub value_b: u32,
}

/// A bone table entry (6 words).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoneEntry {
    /// `[0]`.
    pub id: u32,
    /// `[1]` / `[3]`: the bone the A / B sound follows; `0xFFF` is none.
    pub bone_a: u32,
    pub words_2: u32,
    pub bone_b: u32,
    pub words_4: u32,
    /// `[5]` (`+0x14`).
    pub bone: u32,
}

/// No bone (`0x00C763F0`).
pub const NO_BONE: u32 = 0xFFFF;
/// A bone word that means none (`0x00C770C0` / `0x00C771B0`).
pub const BONE_NONE: u32 = 0xFFF;

/// The two tables the current indices pick.
#[derive(Clone, Debug, Default)]
pub struct SoundTables {
    pub sounds: Vec<SoundEntry>,
    pub bones: Vec<BoneEntry>,
}

impl SoundTables {
    fn sound(&self, id: u32) -> Option<&SoundEntry> {
        self.sounds.iter().find(|e| e.id == id)
    }

    /// The bone entry for `id`.
    pub fn bone_entry(&self, id: u32) -> Option<&BoneEntry> {
        self.bones.iter().find(|e| e.id == id)
    }

    /// `[5]` of the sound entry for `id` when its `[3]` is 1.
    ///
    /// Original: 0x00C76330
    pub fn value_a(&self, id: u32) -> Option<u32> {
        self.sound(id).filter(|e| e.has_a == 1).map(|e| e.value_a)
    }

    /// `[6]` of the sound entry for `id` when its `[4]` is 1.
    ///
    /// Original: 0x00C76390
    pub fn value_b(&self, id: u32) -> Option<u32> {
        self.sound(id).filter(|e| e.has_b == 1).map(|e| e.value_b)
    }

    /// The bone of entry `id`, [`NO_BONE`] when there is none.
    ///
    /// Original: 0x00C763F0
    pub fn bone(&self, id: u32) -> u32 {
        self.bone_entry(id).map_or(NO_BONE, |e| e.bone)
    }

    /// Posts `rec` keyed by its `+0x2C`: logs `0x016A8010` when the bone
    /// table has no entry. Always 1 in the exe.
    ///
    /// Original: 0x00C76DB0 (the post is the caller's)
    pub fn post_params(&self, rec: &SoundPostRecord) -> Option<SoundPostParams> {
        match self.bone_entry(rec.key) {
            Some(b) => Some(rec.params(b)),
            None => {
                bevy::log::debug!("sound table: no bone entry {:#x}", rec.key);
                None
            }
        }
    }

    /// The A sound of `rec` (`+0x20` key): the bone entry decides whether
    /// the emitter follows a bone (`0x00C76FC0`, unless `[1]` is
    /// [`BONE_NONE`]); the sound entry gives the cue `0x00E5E130` plays
    /// when `+0x24` is set. Logs `0x016A8010` / `0x016A8040` for missing
    /// entries; always 1 in the exe.
    ///
    /// Original: 0x00C770C0 (the emitter setup and play are the caller's)
    pub fn play_a(&self, rec: &SoundEmitter) -> SoundPlay {
        let follow = match self.bone_entry(rec.id) {
            Some(b) => (b.bone_a != BONE_NONE).then_some(*b),
            None => {
                bevy::log::debug!("sound table: no bone entry {:#x}", rec.id);
                None
            }
        };
        let cue = match self.sound(rec.id) {
            Some(e) => Some((rec.enabled != 0).then_some(e.cue_a)),
            None => {
                bevy::log::debug!("sound table: no sound entry {:#x}", rec.id);
                None
            }
        };
        SoundPlay { follow, cue }
    }

    /// The B sound of `rec` (`+0x50` key, `+0x54` enabled, bone word `[3]`,
    /// `0x00C77040` / `0x00E5E170` with cue `[2]`).
    ///
    /// Original: 0x00C771B0 (the emitter setup and play are the caller's)
    pub fn play_b(&self, rec: &SoundEmitter) -> SoundPlay {
        let follow = match self.bone_entry(rec.id) {
            Some(b) => (b.bone_b != BONE_NONE).then_some(*b),
            None => {
                bevy::log::debug!("sound table: no bone entry {:#x}", rec.id);
                None
            }
        };
        let cue = match self.sound(rec.id) {
            Some(e) => Some((rec.enabled != 0).then_some(e.cue_b)),
            None => {
                bevy::log::debug!("sound table: no sound entry {:#x}", rec.id);
                None
            }
        };
        SoundPlay { follow, cue }
    }
}

/// What [`SoundTables::play_a`] / [`SoundTables::play_b`] decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundPlay {
    /// Set up the emitter on this bone entry (`0x00C76FC0` / `0x00C77040`).
    pub follow: Option<BoneEntry>,
    /// `None`: no sound entry (out unchanged). `Some(None)`: out = 0.
    /// `Some(Some(cue))`: out = the handle playing `cue`.
    pub cue: Option<Option<u32>>,
}

/// The emitter fields the A / B lookups read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundEmitter {
    /// `+0x20` (A) / `+0x50` (B).
    pub id: u32,
    /// `+0x24` (A) / `+0x54` (B).
    pub enabled: u32,
}

/// The record `0x00C76DB0` posts (13 words, cleared by `0x00C76E60`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundPostRecord {
    /// `[0..8]`.
    pub words: [u32; 9],
    /// `[9]`: the owner (its `+0x10` and the `u16` at `+0xA0` go in the
    /// params; resolved by the caller).
    pub owner: Option<(u32, u16)>,
    /// `[10]`.
    pub word_10: u32,
    /// `+0x2C`: the bone table key (`0xFFFF` once cleared).
    pub key: u32,
    /// `[0xC]`.
    pub word_12: u32,
}

impl SoundPostRecord {
    /// Clears the record.
    ///
    /// Original: 0x00C76E60
    pub fn cleared() -> Self {
        Self { words: [0; 9], owner: None, word_10: 0, key: 0xFFFF, word_12: 0 }
    }

    /// The params `0x009EC4B0` takes.
    ///
    /// Original: 0x00C76440 (the post `0x009EC4B0` is the caller's)
    pub fn params(&self, bone: &BoneEntry) -> SoundPostParams {
        SoundPostParams {
            words: self.words,
            owner: self.owner,
            word_10: self.word_10,
            bone: bone.bone,
        }
    }
}

/// The params `0x00C76440` builds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundPostParams {
    pub words: [u32; 9],
    pub owner: Option<(u32, u16)>,
    pub word_10: u32,
    pub bone: u32,
}

/// A 25-word sound record: an identity matrix in words 0..15, the rest
/// zero, `u16` at word `0x17` = `0xFFFF`.
///
/// Original: 0x00C76EA0
pub fn identity_record() -> [u32; 25] {
    let mut w = [0u32; 25];
    for i in [0, 5, 10, 15] {
        w[i] = 1.0f32.to_bits();
    }
    w[0x17] = 0xFFFF;
    w
}

/// A 12-word sound record, all zero.
///
/// Original: 0x00C76F00
pub fn zero_record() -> [u32; 12] {
    [0; 12]
}

/// The emitter fields `0x00C76F30` fills from an entity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmitterSource {
    /// `+0x20`: the entity info's `+0x4F0` (`0x008F7780`).
    pub info_4f0: Option<u32>,
    /// `+0x28`: `+0x2C` of the entity's `+0xC` (0 without one).
    pub owner_2c: Option<u32>,
    /// `+0x24`: the bone matrix `0x00A12210` gives (with info only).
    pub bone_matrix: u32,
}

/// Fills an emitter from an entity; the lookups are the caller's.
///
/// Original: 0x00C76F30 (the entity lookups are the caller's)
pub fn fill_emitter(dst: &mut [u32; 12], src: &EmitterSource) {
    if let Some(v) = src.info_4f0 {
        dst[8] = v;
    }
    dst[10] = src.owner_2c.unwrap_or(0);
    if src.info_4f0.is_some() {
        dst[9] = src.bone_matrix;
    }
}

/// A list item `0x00C76E20` walks (stride 0x30, item at `+0x28`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ListItem {
    /// The item's address (0 for none).
    pub addr: u32,
    /// Byte `+0x10`: a signed offset to the result.
    pub offset: i8,
    /// Byte `+0x18`.
    pub kind: u8,
}

/// The first item with kind 1 whose `addr + offset` is nonzero, else 0.
///
/// Original: 0x00C76E20
pub fn first_active(items: &[ListItem]) -> u32 {
    items
        .iter()
        .filter(|i| i.kind == 1)
        .map(|i| i.addr.wrapping_add(i.offset as i32 as u32))
        .find(|&a| a != 0)
        .unwrap_or(0)
}

/// [`first_active`] on the list `0x009165D0` gives, 0 when there is no list
/// or it is empty.
///
/// Original: 0x00C76FA0 (the list lookup is the caller's)
pub fn first_active_of(list: Option<&[ListItem]>) -> u32 {
    match list {
        Some(items) if !items.is_empty() => first_active(items),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> SoundTables {
        SoundTables {
            sounds: vec![
                SoundEntry { id: 5, cue_a: 50, cue_b: 51, has_a: 1, has_b: 0, value_a: 7, value_b: 8 },
                SoundEntry { id: 5, has_a: 1, has_b: 1, value_a: 99, ..Default::default() },
            ],
            bones: vec![BoneEntry { id: 5, bone_a: 0xFFF, bone_b: 3, bone: 12, ..Default::default() }],
        }
    }

    #[test]
    fn lookups_take_first_match() {
        let t = tables();
        assert_eq!(t.value_a(5), Some(7));
        assert_eq!(t.value_b(5), None);
        assert_eq!(t.bone(5), 12);
        assert_eq!(t.bone(6), NO_BONE);
    }

    #[test]
    fn play_decisions() {
        let t = tables();
        let a = t.play_a(&SoundEmitter { id: 5, enabled: 1 });
        assert_eq!(a.follow, None);
        assert_eq!(a.cue, Some(Some(50)));
        let b = t.play_b(&SoundEmitter { id: 5, enabled: 0 });
        assert_eq!(b.follow.map(|e| e.bone_b), Some(3));
        assert_eq!(b.cue, Some(None));
        assert_eq!(t.play_a(&SoundEmitter { id: 9, enabled: 1 }).cue, None);
    }

    #[test]
    fn records() {
        let r = identity_record();
        assert_eq!(f32::from_bits(r[10]), 1.0);
        assert_eq!(r[1], 0);
        assert_eq!(SoundPostRecord::cleared().key, 0xFFFF);
        let mut rec = SoundPostRecord::cleared();
        rec.key = 5;
        assert_eq!(tables().post_params(&rec).map(|p| p.bone), Some(12));
        let items = [
            ListItem { addr: 0x100, offset: 0, kind: 0 },
            ListItem { addr: 0x10, offset: -0x10, kind: 1 },
            ListItem { addr: 0x200, offset: 4, kind: 1 },
        ];
        assert_eq!(first_active(&items), 0x204);
        assert_eq!(first_active_of(Some(&[])), 0);
    }
}
