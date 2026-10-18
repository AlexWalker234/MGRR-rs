//! Effect controllers (`cEspControler`) beyond the model's own: the
//! characters' member controllers, the controller's stops / kills by pack
//! and id, the effect request record and the manager's start gates
//! (`docs/fx.md` "Owner stops").
//!
//! An effect object links into the controller its request names (request
//! `+0x94`, `0x00DFFB20` / `0x00DFFB30`; `0x00F41B10` passes it to the
//! object's `+0x84` and `0x00EAA260` links it into the controller's list
//! `+0x98`). A character has its model's controller (`+0x79C`, owner key
//! `fx::owner_of`) and member controllers at fixed offsets (the soldier's
//! `+0x10C0` death spark, `+0x15D0` stun, `+0xFD0` gun; the Gekko's
//! `+0x1270`; …): owner key `controller_of(e, offset)`.

use super::*;

/// The id tag of a request nobody tagged (`0x00E00990`: request `+0x84`).
pub const NO_TAG: u32 = 0x8000_0000;
/// `.sst` n is requested as id 1000 + n (`0x00F4B6D0`: id / 1000 = 1).
pub const SST_ID_BASE: u32 = 1000;
/// Manager flag 2 (`0x00F42450` sets it, `0x00F42520` clears it): no
/// start at all.
pub const MANAGER_FROZEN: u32 = 2;
/// Manager flag 8 (`0x00F43B80`, the manager closing; `0x00F42590` clears
/// it with bit 1): a start still resolves and counts, then nothing.
pub const MANAGER_CLOSING: u32 = 8;
/// The pack id no start accepts (`0x00F41B10`: pack 0xFFE; 0xFFF is the
/// "none" of `0x00E01B50`). Several enemy scripts pass it.
pub const PACK_SKIP: PackId = 0xFFE;
/// Bits of an owner key holding the member controller's offset.
pub const CTL_SHIFT: u32 = 48;
const CHAR_MASK: u64 = (1 << CTL_SHIFT) - 1;

/// Owner key of character `e`'s member effect controller at `+ctl`
/// (0 = the model's own, `owner_of`).
pub fn controller_of(e: Entity, ctl: u32) -> u64 {
    owner_of(e) ^ (u64::from(ctl) << CTL_SHIFT)
}

/// Whether owner key `key` is one of `base`'s controllers (`owner_of`
/// with any member offset).
pub fn same_character(key: u64, base: u64) -> bool {
    (key ^ base) & CHAR_MASK == 0
}

/// The effect request record (`0x100` bytes; ctor `0x00E01CA0`, defaults
/// `0x00E00990`), the fields a start passes to `0x00F41B10` (`0x00E002F0`).
#[derive(Debug, Clone, PartialEq)]
pub struct EffectRequest {
    /// `+0x84` (`0x00DFFAD0`): the object's id tag (`+0x78`).
    pub id_tag: u32,
    /// `+0x88`: the object's pack tag (`+0x74`).
    pub pack_tag: u32,
    /// `+0x94` (`0x00DFFB20` / `0x00DFFB30`): the controller the object
    /// links into (object `+0x84`), as an owner key; `None` = unlinked.
    pub controller: Option<u64>,
    /// `+0x98`: the record group started (0xFF = the top-level records).
    pub group: u8,
    /// `+0x9C`: the seed (0 → a random 16-bit one).
    pub seed: u32,
    /// `+0xA4` (`0x00DFFBA0`): to the object's request copy `+0x88`.
    pub value: u32,
    /// `+0xA8`: the uniform scale (`0x00E00FB0`).
    pub scale: f32,
    /// `+0xE0` (`0x00DFFBD0`): offset after the bone.
    pub offset: Vec3,
    /// `+0xF0` (`0x00DFFBC0`): the bone (0xFFFF = none).
    pub bone: Option<i16>,
}

impl Default for EffectRequest {
    /// Original: 0x00E00990
    fn default() -> Self {
        EffectRequest { id_tag: NO_TAG, pack_tag: 0, controller: None, group: 0xFF, seed: 0, value: 0, scale: 1.0, offset: Vec3::ZERO, bone: None }
    }
}

impl EffectRequest {
    /// The model's start request (`0x004039A0`): the id tag is the EST id
    /// and the controller the model's (`0x00A8C890(0)`: `+0x79C`).
    ///
    /// Original: 0x004039A0
    pub fn for_model(id: u32, owner: Option<u64>) -> Self {
        EffectRequest { id_tag: id, controller: owner, ..Default::default() }
    }

    /// The id tag `+0x84`.
    ///
    /// Original: 0x00DFFAD0
    #[allow(dead_code)] // tested pure port; callers build the request literally
    pub fn with_id_tag(mut self, id: u32) -> Self {
        self.id_tag = id;
        self
    }

    /// The controller `+0x94` (two identical copies in the exe).
    ///
    /// Original: 0x00DFFB20
    /// Original: 0x00DFFB30
    pub fn with_controller(mut self, controller: Option<u64>) -> Self {
        self.controller = controller;
        self
    }

    /// The value `+0xA4`.
    ///
    /// Original: 0x00DFFBA0
    pub fn with_value(mut self, value: u32) -> Self {
        self.value = value;
        self
    }

    /// The u16 bone `+0xF0` (0xFFFF = none).
    ///
    /// Original: 0x00DFFBC0
    #[allow(dead_code)] // tested pure port; callers build the request literally
    pub fn with_bone(mut self, bone: u16) -> Self {
        self.bone = if bone == 0xFFFF { None } else { Some(bone as i16) };
        self
    }

    /// The offset `+0xE0..+0xE8`.
    ///
    /// Original: 0x00DFFBD0
    #[allow(dead_code)] // tested pure port; callers build the request literally
    pub fn with_offset(mut self, offset: Vec3) -> Self {
        self.offset = offset;
        self
    }
}

impl Effects {
    /// `0x00F41B10`'s first gate: nothing while the manager is frozen
    /// (flag 2) or for pack 0xFFE.
    pub(super) fn start_open(&self, pack: PackId) -> bool {
        self.manager_flags & MANAGER_FROZEN == 0 && pack != PACK_SKIP
    }

    /// `0x00F41B10` once the EST resolved: the start counter `+0x1F20`
    /// goes up, then nothing while the manager closes (flag 8).
    pub(super) fn start_counted(&mut self) -> bool {
        self.start_count = self.start_count.wrapping_add(1);
        self.manager_flags & MANAGER_CLOSING == 0
    }

    /// Starts EST `id` of `pack` with request `req` (`0x00E002F0` →
    /// `0x00F41B10`): the start gates, then the object with the request's
    /// tags, controller, value, group and scale; `attach` / the bone /
    /// offset as `spawn_attached`.
    ///
    /// Original: 0x00F41B10
    pub fn start_request(&mut self, pack: PackId, id: u32, transform: Mat4, req: &EffectRequest, attach: Option<Arc<Attach>>) -> bool {
        self.seed = self.seed.wrapping_add(0x9E37);
        if !self.start_open(pack) || self.lib.effect(pack, id).is_none() || !self.start_counted() {
            return false;
        }
        let seed = if req.seed == 0 { self.seed & 0xFFFF } else { req.seed };
        let Some(mut fx) = EffectInstance::with_group(&self.lib, pack, id, transform, seed, req.group, mgrr_fx::sim::VARIANT_DEFAULT) else { return false };
        if fx.is_empty() {
            return false;
        }
        fx.scale = req.scale;
        if let Some(a) = attach {
            fx.attach = Some(a);
            fx.bone = req.bone;
            fx.local = Mat4::from_translation(req.offset);
        }
        let mut l = Live::new(fx, req.controller);
        l.tag_id = req.id_tag;
        l.tag_pack = req.pack_tag;
        l.value = req.value;
        self.live.push(l);
        self.stats.spawned += 1;
        true
    }

    /// The manager's freeze (`0x00F42450`): flag 2, no start until
    /// `thaw`. It also sets flag 0x10000000 on every live object (its
    /// reader was not found; not modelled).
    ///
    /// Original: 0x00F42450
    pub fn freeze(&mut self) {
        self.manager_flags |= MANAGER_FROZEN;
    }

    /// Original: 0x00F42520
    pub fn thaw(&mut self) {
        self.manager_flags &= !MANAGER_FROZEN;
    }

    /// Whether any of `base`'s controllers has effects playing.
    pub fn owns_character(&self, base: u64) -> bool {
        self.live.iter().any(|l| l.owner.is_some_and(|o| same_character(o, base)))
    }

    /// Refreshes the bones followed by the effects of all of `base`'s
    /// controllers (those started attached; the weapon's keep its matrix).
    pub fn update_attach_character(&mut self, base: u64, attach: Arc<Attach>) {
        for l in self.live.iter_mut().filter(|l| l.fx.attach.is_some() && l.owner.is_some_and(|o| same_character(o, base))) {
            l.fx.attach = Some(attach.clone());
        }
    }

    fn of(&mut self, owner: u64) -> impl Iterator<Item = &mut Live> {
        self.live.iter_mut().filter(move |l| l.owner == Some(owner))
    }

    /// The controller's stop by pack tag (`0x00EAA610`): every live
    /// object of `owner` whose pack tag (`+0x74`) is `pack`, after `delay`
    /// frames over `fade` frames (`0x00EDBE30`, no 0x8000 exception).
    ///
    /// Original: 0x00EAA610
    pub fn stop_pack(&mut self, owner: u64, pack: u32, fade: f32, delay: f32) {
        for l in self.of(owner).filter(|l| l.tag_pack == pack) {
            l.fx.stop_objects(delay, fade, true);
        }
    }

    /// The controller's stop by pack and id tag (`0x00EAA670`).
    ///
    /// Original: 0x00EAA670
    pub fn stop_pack_id(&mut self, owner: u64, pack: u32, id: u32, fade: f32, delay: f32) {
        for l in self.of(owner).filter(|l| l.tag_pack == pack && l.tag_id == id) {
            l.fx.stop_objects(delay, fade, true);
        }
    }

    fn kill_where(&mut self, owner: u64, f: impl Fn(&Live) -> bool) {
        self.live.retain(|l| l.owner != Some(owner) || !f(l));
    }

    /// The controller's kill by id tag (`0x00EAA4B0`): every object of
    /// `owner` tagged `id` is flagged dead (`0x80000000`), killed (vtable
    /// `+0xC`) and marked `0x8000000`: gone at once, whatever its state.
    ///
    /// Original: 0x00EAA4B0
    pub fn kill_id(&mut self, owner: u64, id: u32) {
        self.kill_where(owner, |l| l.tag_id == id);
    }

    /// The controller's kill by pack tag.
    ///
    /// Original: 0x00EAA500
    pub fn kill_pack(&mut self, owner: u64, pack: u32) {
        self.kill_where(owner, |l| l.tag_pack == pack);
    }

    /// The controller's kill by pack and id tag.
    ///
    /// Original: 0x00EAA550
    pub fn kill_pack_id(&mut self, owner: u64, pack: u32, id: u32) {
        self.kill_where(owner, |l| l.tag_pack == pack && l.tag_id == id);
    }

    /// The controller's kill-all (`0x00EAA8C0`): with `all` every object;
    /// without, objects flagged `+0x38` 0x400000 (`Live::keep_on_kill`)
    /// stay unless the controller's kind (`+0x24`) is 6 (`kind6`). The
    /// member controllers' destructor (`0x009D4730`) kills with 0, the
    /// model controller's (`0x00EAA9B0`) with 1; both then detach.
    ///
    /// Original: 0x00EAA8C0
    pub fn kill_all(&mut self, owner: u64, all: bool, kind6: bool) {
        self.kill_where(owner, |l| all || kind6 || !l.keep_on_kill);
    }

    /// A member controller's destruction (`0x009D4730`): kill-all with
    /// 0, then the detach (`0x00EAA840`).
    ///
    /// Original: 0x009D4730
    pub fn controller_destroy(&mut self, owner: u64, kind6: bool) {
        self.kill_all(owner, false, kind6);
        self.detach_owner(owner);
    }

    /// A character object is destroyed: its class destructor runs the
    /// `cEspControler` destructor `0x00EAA9B0` on each member controller
    /// (soldier `0x00AABCC0`: `+0xDE0`..`+0x1830`; RAY `0x00AAE1E0` /
    /// `0x00AAE660`: `+0x1590`..`+0x3010`; Gekko `0x00AB5900` /
    /// `0x00ABA4A0`: `+0xDD0`, `+0x11C0`, `+0x1270`) and the model's array
    /// destructor `0x00A8C7B0` on its own: a live controller (`+0x9C` =
    /// 0xABCDABCD) with `+0x90` set kills with 0 (`0x00EAA8C0`) and
    /// detaches (`0x00EAA840`), as `controller_destroy`. Here every
    /// controller key of `base` (`same_character`).
    ///
    /// Original: 0x00EAA9B0
    pub fn destroy_character(&mut self, base: u64) {
        let mut keys: Vec<u64> = self.live.iter().filter_map(|l| l.owner).filter(|&o| same_character(o, base)).collect();
        keys.sort_unstable();
        keys.dedup();
        for k in keys {
            self.controller_destroy(k, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx_with(tags: &[(u64, u32, u32, bool)]) -> Effects {
        let mut fx = Effects::new(EffectLibrary::default());
        for &(owner, id, pack, keep) in tags {
            let def = mgrr_fx::EffectDef { id, sst: false, records: Arc::new(Vec::new()) };
            let mut l = Live::new(EffectInstance::from_def(&def, 0, Mat4::IDENTITY, 1).unwrap(), Some(owner));
            l.tag_pack = pack;
            l.keep_on_kill = keep;
            fx.live.push(l);
        }
        fx
    }

    fn left(fx: &Effects) -> Vec<(u64, u32)> {
        fx.live.iter().map(|l| (l.owner.unwrap_or(0), l.tag_id)).collect()
    }

    #[test]
    fn kills_by_tags_stay_on_their_controller() {
        let mut fx = fx_with(&[(1, 5, 0, false), (1, 6, 7, false), (2, 5, 0, false), (1, 5, 7, false)]);
        fx.kill_id(1, 5);
        assert_eq!(left(&fx), [(1, 6), (2, 5)]);
        let mut fx = fx_with(&[(1, 5, 0, false), (1, 6, 7, false), (1, 5, 7, false)]);
        fx.kill_pack(1, 7);
        assert_eq!(left(&fx), [(1, 5)]);
        let mut fx = fx_with(&[(1, 5, 0, false), (1, 6, 7, false), (1, 5, 7, false)]);
        fx.kill_pack_id(1, 7, 5);
        assert_eq!(left(&fx), [(1, 5), (1, 6)]);
    }

    /// `0x00EAA8C0(0)` keeps the 0x400000 objects unless the kind is 6.
    #[test]
    fn kill_all_zero_keeps_flagged_objects() {
        let mut fx = fx_with(&[(1, 5, 0, true), (1, 6, 0, false), (2, 7, 0, false)]);
        fx.kill_all(1, false, false);
        assert_eq!(left(&fx), [(1, 5), (2, 7)]);
        fx.kill_all(1, false, true);
        assert_eq!(left(&fx), [(2, 7)]);
        let mut fx = fx_with(&[(1, 5, 0, true)]);
        fx.kill_all(1, true, false);
        assert!(fx.live.is_empty());
    }

    #[test]
    fn member_controller_keys() {
        let e = Entity::from_bits(1 << 32 | 42);
        let base = owner_of(e);
        let ctl = controller_of(e, 0x10C0);
        assert_ne!(ctl, base);
        assert_eq!(controller_of(e, 0), base);
        assert!(same_character(ctl, base) && same_character(base, base));
        assert!(!same_character(controller_of(Entity::from_bits(1 << 32 | 43), 0x10C0), base));
        let fx = fx_with(&[(ctl, 2, 0, false)]);
        assert!(fx.owns_character(base) && !fx.owns(base));
    }

    /// `0x00EAA9B0` on every controller of the character: kill-all 0
    /// (flagged objects stay, detached), other characters untouched.
    #[test]
    fn destroy_character_kills_all_its_controllers() {
        let e = Entity::from_bits(1 << 32 | 42);
        let other = owner_of(Entity::from_bits(1 << 32 | 43));
        let base = owner_of(e);
        let mut fx = fx_with(&[(base, 1, 0, false), (controller_of(e, 0x10C0), 2, 0, false), (controller_of(e, 0x3010), 3, 0, true), (other, 4, 0, false)]);
        fx.destroy_character(base);
        assert_eq!(left(&fx), [(0, 3), (other, 4)]);
    }

    /// `0x00F41B10`: frozen / pack 0xFFE start nothing and count nothing;
    /// closing counts the resolved start but starts nothing.
    #[test]
    fn start_gates() {
        let mut fx = Effects::new(EffectLibrary::default());
        assert!(fx.start_open(0) && !fx.start_open(PACK_SKIP));
        fx.freeze();
        assert!(!fx.start_open(0));
        assert!(!fx.spawn_owned(0, 1, Mat4::IDENTITY, None));
        assert_eq!(fx.start_count, 0);
        fx.thaw();
        fx.manager_flags |= MANAGER_CLOSING;
        assert!(fx.start_open(0) && !fx.start_counted());
        assert_eq!(fx.start_count, 1);
    }

    /// The request defaults (`0x00E00990`) and the model start's tags
    /// (`0x004039A0`).
    #[test]
    fn request_defaults() {
        let r = EffectRequest::default();
        assert_eq!((r.id_tag, r.pack_tag, r.group, r.scale, r.bone), (NO_TAG, 0, 0xFF, 1.0, None));
        let m = EffectRequest::for_model(8, Some(3)).with_value(9);
        assert_eq!((m.id_tag, m.controller, m.value), (8, Some(3), 9));
    }
}
