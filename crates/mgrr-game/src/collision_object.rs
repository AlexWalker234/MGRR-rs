//! The engine `Collision` object: its base fields (`0x00D7C050`), the
//! per-collision hit history (`Collision::History`, 0x160-byte records),
//! the within-one-frame list, activation / reference counting, the sound
//! handle and the debug-draw colours (`docs/combat.md`, batch 10).
//!
//! Engine work (serial / activation managers, the physics phantom, sound
//! handles, the player stamp) goes through [`CollisionEngine`]. Shape-specific
//! extents and draw sweeps live in `collision_shapes`.
#![allow(dead_code)]

use bevy::prelude::{Vec3, Vec4};

/// Capacity of `StaticArray<Collision::History,5>` and
/// `StaticArray<Collision::WithinOneFrame,5>`.
pub const HISTORY_CAPACITY: usize = 5;

/// The 0x100-byte attack payload carried at record dword `0x18`.
pub type AttackPayload = [u32; 0x40];

/// One `Collision::History` record (0x160 bytes, 0x58 dwords).
///
/// Copies (`0x00D790A0`, `0x00D7B650`) copy every field listed here, so the
/// port derives `Clone`.
///
/// Original: 0x00D790A0 (record copy), 0x00D7B650 (record copy)
#[derive(Clone, Debug, PartialEq)]
pub struct HitRecord {
    /// dword 0: the source's serial (`+0x354`).
    pub serial: u32,
    /// dword 1: the source's activation handle (`+0x358`).
    pub instance: u32,
    /// dword 2: the source's body (`+0x374`).
    pub body: u32,
    /// dword 3: 1 unless either side has `+0x384` bit 0 set.
    pub flag: u32,
    /// dword 4: non-zero once consumed; 0 = live.
    pub consumed: u32,
    /// dword 5: the source's current hit kind (`+0x3F0`).
    pub kind: u32,
    /// dwords 8..0xB: the source frame's translation (`frame +0x80`).
    pub pos: Vec4,
    /// dwords 0xC..0xF: segment start (only `0x00D79810` writes it).
    pub seg_a: Vec4,
    /// dwords 0x10..0x13: segment end (only `0x00D79810` writes it).
    pub seg_b: Vec4,
    /// dword 0x14: the source's extent (its vfunc `+0x1C`).
    pub depth: f32,
    /// dword 0x15 (`has_attack`) and the payload at dword 0x18.
    // DEVIATION: the exe default-constructs the payload (`0x004105D0`) when
    // there is no attack; the port stores `None`.
    pub attack: Option<AttackPayload>,
}

impl HitRecord {
    /// dword 0x15.
    pub fn has_attack(&self) -> bool {
        self.attack.is_some()
    }

    /// Original: 0x00D79790 (record ctor)
    #[allow(clippy::too_many_arguments)]
    pub fn new(serial: u32, instance: u32, body: u32, flag: u32, kind: u32, pos: Vec4, depth: f32, attack: Option<&AttackPayload>) -> Self {
        // DEVIATION: the exe leaves dwords 0xC..0x13 uninitialised here; the port zeroes them.
        Self { serial, instance, body, flag, consumed: 0, kind, pos, seg_a: Vec4::ZERO, seg_b: Vec4::ZERO, depth, attack: attack.copied() }
    }

    /// Original: 0x00D79810 (record ctor with a segment)
    #[allow(clippy::too_many_arguments)]
    pub fn with_segment(
        serial: u32,
        instance: u32,
        body: u32,
        flag: u32,
        kind: u32,
        pos: Vec4,
        depth: f32,
        attack: Option<&AttackPayload>,
        seg_a: Vec4,
        seg_b: Vec4,
    ) -> Self {
        Self { seg_a, seg_b, ..Self::new(serial, instance, body, flag, kind, pos, depth, attack) }
    }
}

/// What a push reads from the source collision.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitSource {
    /// `+0x354`.
    pub serial: u32,
    /// `+0x358`.
    pub instance: u32,
    /// `+0x374`.
    pub body: u32,
    /// `+0x384`.
    pub flags: u32,
    /// `+0x3F0`.
    pub kind: u32,
    /// Owner frame `+0x80`.
    pub pos: Vec4,
}

/// The attack argument of the hit pushes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AttackArg<'a> {
    /// Null pointer.
    None,
    /// Casts to `CollisionAttackData` (`DAT_01dc526c`); the payload is its
    /// `[2]` pointer, which may be null.
    Attack(Option<&'a AttackPayload>),
    /// Some other user data: the RTTI cast fails.
    Other,
}

/// Result of a hit push.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Push {
    /// `+0x434` is null.
    NoHistory,
    /// A record with the same serial and instance is already there.
    Duplicate,
    /// The history is full (`0x00D79CD0` / `0x00D79F30` log a warning).
    Full,
    /// The attack data failed the RTTI cast.
    CastFailed,
    Pushed,
}

/// Engine services the object calls into.
pub trait CollisionEngine {
    /// `DAT_01dc52e8` vfunc 0: a new serial.
    fn new_serial(&mut self) -> u32;
    /// `DAT_01dc52e4` vfunc 0: a new activation handle (non-zero).
    fn acquire_activation(&mut self) -> u32;
    /// `DAT_01dc52e4` vfunc +4.
    fn release_activation(&mut self, handle: u32);
    /// `0x00900A90`: set the phantom's collision filter.
    fn set_phantom_filter(&mut self, filter: u32);
    /// `0x00D78120` + free: tear the phantom down.
    fn destroy_phantom(&mut self);
    /// `0x009FE710`.
    fn retain_sound(&mut self, a: i32, b: i32);
    /// `0x009FE7D0`.
    fn release_sound(&mut self, a: i32, b: i32);
    /// Player (`0x00A7C8A0`) `+0x4B4`.
    fn player_stamp(&mut self) -> u32;
}

/// Filter the exe gives an inactive phantom.
pub const INACTIVE_FILTER: u32 = 0x1F;

/// The 0x50-byte phantom (`0x00D7A3A0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Phantom {
    /// `[0x11]`: `(layer & 0x1F) | (group << 16)`.
    pub filter: u32,
    /// `[0x12]`.
    pub user: u32,
    /// `[0x10]`: set when the owner's `+0x364` is clear (no Havok phantom
    /// built yet); `0x00D7A140` builds it otherwise.
    pub deferred: bool,
    /// `[8..0xB]` and `[0xC..0xF]`, copied from the owner frame by `0x00D7A140`.
    pub pos: Vec4,
    pub last_pos: Vec4,
}

impl Phantom {
    /// Original: 0x00D7A3A0 (phantom ctor; the Havok half `0x00D7A140` is engine glue)
    pub fn new(owner_built: bool, layer: u32, group: u32, user: u32, frame_pos: Vec4) -> Self {
        let filter = (layer & 0x1F) | (group << 16);
        if owner_built {
            Self { filter, user, deferred: false, pos: frame_pos, last_pos: frame_pos }
        } else {
            Self { filter, user, deferred: true, pos: Vec4::ZERO, last_pos: Vec4::ZERO }
        }
    }
}

/// The owner frame fields the collision reads and writes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OwnerFrame {
    /// `+0x30`.
    pub pos: Vec4,
    /// `+0x80`.
    pub trans: Vec4,
}

impl OwnerFrame {
    /// Original: 0x00D77CC0
    pub fn set_pos(&mut self, p: Vec4) {
        self.pos = p;
    }

    /// Unit direction from the frame (`+0x80`) to `p`; w is the plain
    /// difference. A zero xyz difference is returned as is.
    ///
    /// Original: 0x00D77D20
    pub fn direction_to(&self, p: Vec4) -> Vec4 {
        direction_or_up(p - self.trans)
    }
}

/// The direction rule shared by `0x00D77D20` and the sweep draws: a zero xyz
/// vector is kept; a non-positive squared length (log `DAT_0163d0ac`) gives
/// (0,1,0); otherwise xyz is normalised (`0x00DDF460`). w is untouched.
pub fn direction_or_up(d: Vec4) -> Vec4 {
    if d.x == 0.0 && d.y == 0.0 && d.z == 0.0 {
        return d;
    }
    let l2 = d.y * d.y + d.x * d.x + d.z * d.z;
    if l2 <= 0.0 {
        return Vec4::new(0.0, 1.0, 0.0, d.w);
    }
    crate::engine_math::normalize_or_copy(d.truncate()).extend(d.w)
}

/// The engine `Collision` base.
#[derive(Clone, Debug, PartialEq)]
pub struct Collision {
    /// `+0x350`.
    pub refcount: i32,
    /// `+0x354`.
    pub serial: u32,
    /// `+0x358`; 0 = inactive.
    pub activation: u32,
    /// `+0x35C`.
    pub active: bool,
    /// `+0x360`: set when the last reference goes.
    pub released: bool,
    /// `+0x36C`.
    pub param3: u32,
    /// `+0x370`: the collision group.
    pub group: u32,
    /// `+0x374`.
    pub body: u32,
    /// `+0x378`.
    pub attack_data: u32,
    /// `+0x37C`.
    pub phantom: Option<Phantom>,
    /// `+0x384`.
    pub flags: u32,
    /// `+0x388`.
    pub word_388: u32,
    /// `+0x38C`: 1 draws the sweep.
    pub draw_mode: u32,
    /// `+0x390`.
    pub word_390: u32,
    /// `+0x394`: up to 31 characters.
    pub name: String,
    /// `+0x3D0`.
    pub centre: Vec4,
    /// `+0x3E0`.
    pub last_centre: Vec4,
    /// `+0x3F0`.
    pub hit_kind: u32,
    /// `+0x3F4`.
    pub hit_kind_a: u32,
    /// `+0x3F8`.
    pub hit_kind_b: u32,
    /// `+0x400`.
    pub offset: Vec4,
    /// `+0x410`.
    pub owner_id: i32,
    /// `+0x414`.
    pub owner_word: u32,
    /// `+0x418`.
    pub word_418: u32,
    /// `+0x41C`.
    pub hit: bool,
    /// `+0x420` (not set by the ctor; cleared on activation).
    pub word_420: u32,
    /// `+0x424` (not set by the ctor).
    pub stamp: u32,
    /// `+0x428` / `+0x42C`.
    pub sound: (i32, i32),
    /// `+0x430`.
    pub sound_held: bool,
    /// `+0x434`.
    pub history: Vec<HitRecord>,
    /// `+0x438`: (id, body) pairs.
    pub within_frame: Vec<(u32, u32)>,
}

impl Collision {
    /// Original: 0x00D7C050
    pub fn new<E: CollisionEngine>(engine: &mut E, param3: u32, group: u32, attack_data: u32) -> Self {
        // DEVIATION: the exe logs `DAT_016c13c0` and leaves both arrays null when an allocation fails; the port's Vecs cannot fail.
        Self {
            refcount: 1,
            serial: engine.new_serial(),
            activation: 0,
            active: false,
            released: false,
            param3,
            group,
            body: 0,
            attack_data,
            phantom: None,
            flags: 0,
            word_388: 0,
            draw_mode: 0,
            word_390: 1,
            name: String::new(),
            centre: Vec4::ZERO,
            last_centre: Vec4::ZERO,
            hit_kind: 0,
            hit_kind_a: 0,
            hit_kind_b: u32::MAX,
            offset: Vec4::ZERO,
            owner_id: -1,
            owner_word: 0,
            word_418: 0,
            hit: false,
            word_420: 0,
            stamp: 0,
            sound: (-1, -1),
            sound_held: false,
            history: Vec::with_capacity(HISTORY_CAPACITY),
            within_frame: Vec::with_capacity(HISTORY_CAPACITY),
        }
    }

    /// Original: 0x00D771D0
    pub fn set_word_390(&mut self, v: u32) {
        self.word_390 = v;
    }

    /// Original: 0x00D77210
    pub fn clear_sound<E: CollisionEngine>(&mut self, engine: &mut E) {
        if self.sound.0 != -1 {
            engine.release_sound(self.sound.0, self.sound.1);
        }
        self.sound = (-1, -1);
        self.sound_held = false;
    }

    /// Original: 0x00D77E40 (a held handle logs `DAT_016c1078` and is released first)
    pub fn take_sound<E: CollisionEngine>(&mut self, engine: &mut E, a: i32, b: i32) {
        if self.sound.0 != -1 {
            self.clear_sound(engine);
        }
        engine.retain_sound(a, b);
        self.sound = (a, b);
        self.sound_held = true;
    }

    /// Original: 0x00D77250
    pub fn set_owner(&mut self, id: i32, word: u32) {
        self.owner_id = id;
        self.owner_word = word;
    }

    /// Owned by someone other than `id`.
    ///
    /// Original: 0x00D77270
    pub fn foreign_owner(&self, id: i32) -> bool {
        self.owner_id != -1 && self.owner_id != id
    }

    /// Original: 0x00D77BF0
    pub fn within_frame_has(&self, id: u32, body: u32) -> bool {
        self.within_frame.iter().any(|&(i, b)| (b != 0 && body != 0 && b == body) || i == id)
    }

    /// Original: 0x00D77C50
    pub fn set_hit_kind<E: CollisionEngine>(&mut self, engine: &mut E, a: u32, b: u32) {
        self.hit_kind_a = a;
        self.hit_kind_b = b;
        self.hit_kind = a;
        self.stamp = engine.player_stamp();
    }

    /// Original: 0x00D77C90
    pub fn set_offset(&mut self, v: Vec4) {
        self.offset = v;
    }

    /// Record `n` while it is live.
    ///
    /// Original: 0x00D77EC0
    // DEVIATION: the exe indexes without a bound check; the port returns None past the count.
    pub fn live_record(&self, n: usize) -> Option<&HitRecord> {
        self.history.get(n).filter(|r| r.consumed == 0)
    }

    /// Original: 0x00D77EF0
    pub fn has_live_body(&self, body: u32) -> bool {
        body != 0 && self.history.iter().any(|r| r.body == body && r.consumed == 0)
    }

    /// A live record from `src`: same serial, and the same instance or body.
    ///
    /// Original: 0x00D77F50
    pub fn has_live_from(&self, src: &HitSource) -> bool {
        self.history.iter().any(|r| {
            r.serial == src.serial
                && ((r.instance == src.instance && r.consumed == 0) || (src.body != 0 && r.body == src.body && r.consumed == 0))
        })
    }

    /// Original: 0x00D77FD0
    pub fn live_count(&self) -> usize {
        self.history.iter().filter(|r| r.consumed == 0).count()
    }

    /// Record dword 3.
    fn record_flag(&self, src: &HitSource) -> u32 {
        if src.flags & 1 != 0 || self.flags & 1 != 0 {
            0
        } else {
            1
        }
    }

    fn duplicate(&self, src: &HitSource) -> bool {
        self.history.iter().any(|r| r.serial == src.serial && r.instance == src.instance)
    }

    fn full(&self) -> bool {
        self.history.len() >= HISTORY_CAPACITY
    }

    /// Push a contact without touching the hit flag. `depth` is the source's
    /// vfunc `+0x1C`.
    ///
    /// Original: 0x00D79B40
    // DEVIATION: the exe calls the source's vfunc +0x1C itself (here and in the two hit pushes); the port takes the depth as an argument.
    pub fn push_contact(&mut self, src: &HitSource, depth: f32) -> Push {
        if self.duplicate(src) {
            return Push::Duplicate;
        }
        if self.full() {
            return Push::Full;
        }
        let r = HitRecord::new(src.serial, src.instance, src.body, self.record_flag(src), src.kind, src.pos, depth, None);
        self.history.push(r);
        Push::Pushed
    }

    /// Mark hit and push a record with the attack payload.
    ///
    /// Original: 0x00D79CD0 (full logs `DAT_016c1270`)
    pub fn push_hit(&mut self, src: &HitSource, attack: AttackArg, depth: f32) -> Push {
        self.hit = true;
        if self.duplicate(src) {
            return Push::Duplicate;
        }
        if self.full() {
            return Push::Full;
        }
        let payload = match attack {
            AttackArg::None => None,
            AttackArg::Attack(p) => p,
            AttackArg::Other => return Push::CastFailed,
        };
        let r = HitRecord::new(src.serial, src.instance, src.body, self.record_flag(src), src.kind, src.pos, depth, payload);
        self.history.push(r);
        Push::Pushed
    }

    /// As [`Self::push_hit`] with the contact segment; `depth` is the
    /// source's vfunc `+0x1C(seg_a, seg_b)`.
    ///
    /// Original: 0x00D79F30 (full logs `DAT_016c128c`)
    pub fn push_hit_segment(&mut self, src: &HitSource, attack: AttackArg, seg_a: Vec4, seg_b: Vec4, depth: f32) -> Push {
        self.hit = true;
        if self.duplicate(src) {
            return Push::Duplicate;
        }
        if self.full() {
            return Push::Full;
        }
        let payload = match attack {
            AttackArg::None => None,
            AttackArg::Attack(p) => p,
            AttackArg::Other => return Push::CastFailed,
        };
        let flag = self.record_flag(src);
        let r = HitRecord::with_segment(src.serial, src.instance, src.body, flag, src.kind, src.pos, depth, payload, seg_a, seg_b);
        self.history.push(r);
        Push::Pushed
    }

    /// Original: 0x00D7ACC0
    pub fn deactivate<E: CollisionEngine>(&mut self, engine: &mut E) {
        if self.activation != 0 {
            engine.release_activation(self.activation);
            self.active = false;
            self.hit = false;
            if self.phantom.is_some() {
                engine.set_phantom_filter(INACTIVE_FILTER);
            }
            self.activation = 0;
        }
    }

    /// Original: 0x00D7B890
    pub fn activate<E: CollisionEngine>(&mut self, engine: &mut E) {
        self.deactivate(engine);
        self.activation = engine.acquire_activation();
        self.word_420 = 0;
        self.active = true;
        if let Some(p) = self.phantom {
            engine.set_phantom_filter(p.filter);
        }
    }

    /// Drop one reference; the last one destroys the phantom.
    ///
    /// Original: 0x00D7B0F0
    pub fn release_ref<E: CollisionEngine>(&mut self, engine: &mut E) -> i32 {
        self.refcount -= 1;
        self.deactivate(engine);
        if self.refcount == 0 {
            if self.phantom.take().is_some() {
                engine.destroy_phantom();
            }
            self.released = true;
        }
        self.refcount
    }

    /// Build the phantom once.
    ///
    /// Original: 0x00D7AD10
    pub fn ensure_phantom(&mut self, owner_built: bool, layer: u32, group: u32, user: u32, frame_pos: Vec4) {
        if self.phantom.is_none() {
            self.phantom = Some(Phantom::new(owner_built, layer, group, user, frame_pos));
        }
    }

    /// Name from a rigid body (after `0x00A6AE60` attaches it), cut to 31 chars.
    ///
    /// Original: 0x00D78E50
    pub fn set_name_from_body(&mut self, body_name: &str) {
        self.name = body_name.chars().take(31).collect();
    }

    /// After `0x00A6AE80` detaches the body.
    ///
    /// Original: 0x00D78E90
    pub fn set_left_body(&mut self) {
        self.name = "leaveRigidBody".to_string();
    }

    /// Base debug colour passed to the draw (`+0x440` vfunc `+0x18`).
    ///
    /// Original: 0x00D77500, 0x00D775B0, 0x00D776E0 (base colour only)
    pub fn base_colour(&self) -> u32 {
        if self.hit {
            0xFFFF_0000
        } else if self.active {
            0xFFFF_FFFF
        } else {
            0x8020_2020
        }
    }

    /// Sweep colour when `draw_mode == 1`.
    pub fn sweep_colour(&self) -> u32 {
        if self.hit {
            0xFF00_00FF
        } else if self.active {
            0xFFFF_FF00
        } else {
            0x8000_0000
        }
    }
}

/// Start of a swept-shape debug draw: `centre - dir(b - a) * length`, all
/// four lanes.
///
/// Original: 0x00D78490 (capsule: a `+0x540`, b `+0x550`, length `+0x594`, drawn by `0x00F96230` with radius `+0x590`)
/// Original: 0x00D78B10 (cylinder: a `+0x530`, b `+0x540`, length `+0x574`, drawn by `0x00F961D0` with radius `+0x570`)
pub fn sweep_start(centre: Vec4, a: Vec4, b: Vec4, length: f32) -> Vec4 {
    let d = direction_or_up(b - a);
    centre + d * -1.0 * length
}

/// Helper for callers that hold a `Vec3` position.
pub fn pos4(v: Vec3) -> Vec4 {
    v.extend(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Eng {
        serial: u32,
        act: u32,
        released: Vec<u32>,
        filters: Vec<u32>,
        destroyed: u32,
        sounds: Vec<(&'static str, i32, i32)>,
    }

    impl CollisionEngine for Eng {
        fn new_serial(&mut self) -> u32 {
            self.serial += 1;
            self.serial
        }
        fn acquire_activation(&mut self) -> u32 {
            self.act += 1;
            self.act
        }
        fn release_activation(&mut self, h: u32) {
            self.released.push(h);
        }
        fn set_phantom_filter(&mut self, f: u32) {
            self.filters.push(f);
        }
        fn destroy_phantom(&mut self) {
            self.destroyed += 1;
        }
        fn retain_sound(&mut self, a: i32, b: i32) {
            self.sounds.push(("retain", a, b));
        }
        fn release_sound(&mut self, a: i32, b: i32) {
            self.sounds.push(("release", a, b));
        }
        fn player_stamp(&mut self) -> u32 {
            77
        }
    }

    fn src(serial: u32, instance: u32) -> HitSource {
        HitSource { serial, instance, body: 0, flags: 0, kind: 3, pos: Vec4::new(1.0, 2.0, 3.0, 1.0) }
    }

    #[test]
    fn ctor_defaults() {
        let mut e = Eng::default();
        let c = Collision::new(&mut e, 1, 0xE, 9);
        assert_eq!((c.refcount, c.serial, c.group, c.attack_data), (1, 1, 0xE, 9));
        assert_eq!((c.hit_kind_b, c.owner_id, c.sound, c.word_390), (u32::MAX, -1, (-1, -1), 1));
        assert!(c.history.is_empty() && !c.active);
    }

    #[test]
    fn pushes_dedupe_fill_and_flag() {
        let mut e = Eng::default();
        let mut c = Collision::new(&mut e, 0, 0, 0);
        assert_eq!(c.push_contact(&src(5, 1), 2.0), Push::Pushed);
        assert!(!c.hit);
        assert_eq!(c.push_contact(&src(5, 1), 2.0), Push::Duplicate);
        assert_eq!(c.history[0].flag, 1);
        assert_eq!(c.history[0].kind, 3);
        let mut s = src(6, 1);
        s.flags = 1;
        let p = [7u32; 0x40];
        assert_eq!(c.push_hit(&s, AttackArg::Attack(Some(&p)), 1.5), Push::Pushed);
        assert!(c.hit);
        assert_eq!(c.history[1].flag, 0);
        assert!(c.history[1].has_attack());
        assert_eq!(c.push_hit(&src(7, 1), AttackArg::Other, 0.0), Push::CastFailed);
        let a = Vec4::ONE;
        assert_eq!(c.push_hit_segment(&src(8, 1), AttackArg::None, a, -a, 0.5), Push::Pushed);
        assert_eq!(c.history[2].seg_b, -a);
        assert!(!c.history[2].has_attack());
        c.push_contact(&src(9, 1), 0.0);
        c.push_contact(&src(10, 1), 0.0);
        assert_eq!(c.push_hit(&src(11, 1), AttackArg::None, 0.0), Push::Full);
    }

    #[test]
    fn record_queries() {
        let mut e = Eng::default();
        let mut c = Collision::new(&mut e, 0, 0, 0);
        let mut s = src(5, 1);
        s.body = 40;
        c.push_contact(&s, 0.0);
        c.push_contact(&src(6, 2), 0.0);
        c.history[1].consumed = 1;
        assert_eq!(c.live_count(), 1);
        assert!(c.live_record(0).is_some() && c.live_record(1).is_none());
        assert!(c.has_live_body(40) && !c.has_live_body(0));
        assert!(c.has_live_from(&src(5, 1)));
        let mut other = src(5, 9);
        assert!(!c.has_live_from(&other));
        other.body = 40;
        assert!(c.has_live_from(&other));
        assert!(!c.has_live_from(&src(6, 2)));
        c.within_frame.push((3, 0));
        c.within_frame.push((4, 12));
        assert!(c.within_frame_has(3, 0) && c.within_frame_has(99, 12) && !c.within_frame_has(99, 0));
    }

    #[test]
    fn activation_and_refcount() {
        let mut e = Eng::default();
        let mut c = Collision::new(&mut e, 0, 0, 0);
        c.ensure_phantom(false, 0x25, 2, 0, Vec4::ZERO);
        assert_eq!(c.phantom.unwrap().filter, 0x5 | (2 << 16));
        assert!(c.phantom.unwrap().deferred);
        c.hit = true;
        c.activate(&mut e);
        assert!(c.active && c.activation == 1);
        assert_eq!(e.filters, vec![0x20005]);
        c.activate(&mut e);
        assert_eq!(e.released, vec![1]);
        assert_eq!(e.filters, vec![0x20005, 0x1F, 0x20005]);
        c.refcount = 2;
        assert_eq!(c.release_ref(&mut e), 1);
        assert!(!c.active && c.activation == 0 && c.phantom.is_some());
        assert_eq!(c.release_ref(&mut e), 0);
        assert!(c.released && c.phantom.is_none() && e.destroyed == 1);
    }

    #[test]
    fn sound_and_owner() {
        let mut e = Eng::default();
        let mut c = Collision::new(&mut e, 0, 0, 0);
        c.take_sound(&mut e, 1, 2);
        c.take_sound(&mut e, 3, 4);
        assert_eq!(e.sounds, vec![("retain", 1, 2), ("release", 1, 2), ("retain", 3, 4)]);
        c.clear_sound(&mut e);
        assert_eq!((c.sound, c.sound_held), ((-1, -1), false));
        assert!(!c.foreign_owner(5));
        c.set_owner(4, 0);
        assert!(c.foreign_owner(5) && !c.foreign_owner(4));
        c.set_hit_kind(&mut e, 8, 9);
        assert_eq!((c.hit_kind, c.hit_kind_a, c.hit_kind_b, c.stamp), (8, 8, 9, 77));
        c.set_name_from_body(&"x".repeat(40));
        assert_eq!(c.name.len(), 31);
    }

    #[test]
    fn colours_and_sweep() {
        let mut e = Eng::default();
        let mut c = Collision::new(&mut e, 0, 0, 0);
        assert_eq!((c.base_colour(), c.sweep_colour()), (0x8020_2020, 0x8000_0000));
        c.active = true;
        assert_eq!((c.base_colour(), c.sweep_colour()), (0xFFFF_FFFF, 0xFFFF_FF00));
        c.hit = true;
        assert_eq!((c.base_colour(), c.sweep_colour()), (0xFFFF_0000, 0xFF00_00FF));
        let s = sweep_start(Vec4::new(0.0, 0.0, 0.0, 1.0), Vec4::ZERO, Vec4::new(0.0, 0.0, 4.0, 0.0), 2.0);
        assert_eq!(s, Vec4::new(0.0, 0.0, -2.0, 1.0));
        // zero direction is kept, so the start is the centre
        assert_eq!(sweep_start(Vec4::ONE, Vec4::ZERO, Vec4::ZERO, 3.0), Vec4::ONE);
        let f = OwnerFrame { pos: Vec4::ZERO, trans: Vec4::new(1.0, 0.0, 0.0, 0.0) };
        assert_eq!(f.direction_to(Vec4::new(1.0, 5.0, 0.0, 2.0)), Vec4::new(0.0, 1.0, 0.0, 2.0));
    }
}
