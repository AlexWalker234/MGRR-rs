//! Effects: the `mgrr-fx` simulation in the fixed step and our Bevy effects
//! pass (`render.rs`: gamma-space sprites, strips and screen-space flares
//! with the game's blend table, depth-tested and soft-faded against the
//! scene depth). See `docs/fx.md`.
//!
//! The simulation advances one 1/60 s step per game tick, scaled by the
//! world time scale (Blade Mode slow, hit-stop): the frame of tick `k` shows
//! the effects after `k` steps, and step `j` samples the sword blade where
//! it was at tick `j` (the trail). The stage's room effects (`.sst` tables
//! of the common room) play while the player is inside their effect areas
//! (`mgrr_fx::stage`).

pub mod call_ban;
pub mod controller;
pub mod esp_controller;
pub mod esp_render;
pub mod attr_request;
pub mod frame;
pub mod object_ops;
pub mod pack_entries;
pub mod pack_files;
#[allow(dead_code)]
pub mod pack_loader;
pub mod pack_manager;
pub mod render;
pub mod request;
pub mod resources;
pub mod tex_lod;

use crate::cli::{parse_fx_spec, Cli};
use crate::game::{AppState, GameClock, GameSet, GameVfs};
use crate::player::Sword;
use crate::render::texture::{clamp_sampler, dds_image, TextureCache};
use crate::stage::StageInfo;
use anyhow::Result;
use bevy::prelude::*;
use mgrr_formats::dds::Dds;
use mgrr_fx::stage::RoomEffects;
use mgrr_fx::trail::TrailStyle;
use mgrr_fx::sim::Attach;
use mgrr_fx::{EffectInstance, EffectLibrary, Light, MaskMode, PackId, Ribbon, SoundCue, Space, Sprite, TexKey, Trail, ViewInfo};
use mgrr_render::fx::FxKind;
use render::{GpuFxSprite, GpuRibbonVertex};
use std::collections::HashMap;
use std::sync::Arc;

/// Trail colour set: `PART+0x20` bit 0x02000000 (blue); 0x04000000 is red.
pub const TRAIL_VARIANT: u32 = 0x0200_0000;

/// Owner keys of the stage's `.sst` effects (`OWNER_SST | id`).
pub const OWNER_SST: u64 = 0x5353_5400_0000_0000;
/// Owner key of Raiden's attached effects.
pub const OWNER_PLAYER: u64 = 0x504C_5900_0000_0000;
/// Owner key of the effects Raiden's states start (`FUN_004039A0` +
/// `FUN_00A963E0` / `0x00A8C8B0` on his model's controller `+0x79C`; they
/// are stopped by id, `Effects::stop_id`). Kept apart from `OWNER_PLAYER`
/// so `update_attach` does not re-attach them.
pub const OWNER_PLAYER_STATE: u64 = OWNER_PLAYER | 1;
/// Owner key of `Et0006`'s effect controller (`+0x900`, `player::et0006`).
pub const OWNER_ET0006: u64 = OWNER_PLAYER | 6;

/// The owner of the effects one of Raiden's `cEspControler`s (at byte
/// `offset` of `Pl0000`, built by `0x00EAA060`: `+0xA00`, `+0xC40`,
/// `+0x3470`, `+0x3730`, `+0x3870`, `+0x3930`, `+0x39F0`, `+0x3AB0`, ...)
/// started: the slot-248 starts (`0x00BC3470`) and that controller's stops.
pub fn owner_player_ctl(offset: u16) -> u64 {
    // The member-controller key scheme of `fx::controller::controller_of`.
    OWNER_PLAYER ^ (u64::from(offset) << controller::CTL_SHIFT)
}

/// An effect that (re)starts at a time (`--fx`).
#[derive(Debug, Clone)]
pub struct Scheduled {
    pub pack: PackId,
    pub id: u32,
    pub transform: Mat4,
    /// Restart period in seconds (0 = once).
    pub every: f32,
    pub next: f32,
}

/// A streak drawn this frame (bullet tracers, `enemy::gun`): a camera-facing
/// quad from `a` to `b` with the sword trail's core texture (DEVIATION: the
/// game's bullet is core EST 26, drawn by the bullet object, not traced).
#[derive(Debug, Clone, Copy)]
pub struct Tracer {
    pub a: Vec3,
    pub b: Vec3,
    pub width: f32,
    pub color: Vec4,
}

/// A playing effect and its owner (for transform updates and stops).
#[derive(Debug, Clone)]
pub struct Live {
    pub fx: EffectInstance,
    pub owner: Option<u64>,
    /// Started by a motion's `EffectTrack`: (character, motion key).
    pub track: Option<(u64, u64)>,
    /// Runs on Raiden's clock (`TimeScale::player`) instead of the world's:
    /// his own motion effects keep pace with his motion through his slows
    /// (the Zandatsu's EST 155 under its 0.01 world slow would reach its
    /// crush flash / red eye at frame 180 minutes late).
    pub player_time: bool,
    /// The object's id tag (`+0x78`, the request's `+0x84`, `0x00DFFAD0`):
    /// what the stops by id match. The model's start (`0x004039A0`) sets
    /// the requested EST id (1000 + n for `.sst` n, `0x00F4B6D0`); a
    /// request nobody set keeps `controller::NO_TAG`.
    pub tag_id: u32,
    /// The pack tag (`+0x74`, the request's `+0x88`; 0 unless set): what
    /// the stops / kills by pack match, not the EST's pack.
    pub tag_pack: u32,
    /// The request's `+0xA4` (`0x00DFFBA0`), carried to the object's
    /// request copy (`+0x88`); no reader found.
    pub value: u32,
    /// Object `+0x38` flag 0x400000: kept by the controller's kill-all
    /// with 0 (`0x00EAA8C0`). Its setter was not found (always false).
    pub keep_on_kill: bool,
}

impl Live {
    /// A started effect with the model start's tags (`0x004039A0`: id tag
    /// = the EST id, pack tag 0).
    pub fn new(fx: EffectInstance, owner: Option<u64>) -> Live {
        let tag_id = fx.id;
        Live { fx, owner, track: None, player_time: false, tag_id, tag_pack: 0, value: 0, keep_on_kill: false }
    }
}

/// The stage's room effects: the common room's pack, areas and `.sst` map.
#[derive(Debug, Clone)]
pub struct RoomFx {
    pub pack: PackId,
    pub effects: RoomEffects,
    /// `.sst` ids playing now.
    pub playing: Vec<u32>,
}

/// Counters for logs and captures.
#[derive(Debug, Clone, Copy, Default)]
pub struct FxStats {
    pub spawned: usize,
    pub sst_started: usize,
    pub lights: usize,
    pub sounds: usize,
    /// Attribute calls (type 104) that started an effect.
    pub attr_calls: usize,
}

/// The effect world: library, live effects, the sword trail.
#[derive(Resource)]
pub struct Effects {
    /// AR Mode (`DAT_01BEA090` bit 0x40, `player::ar`): the objects'
    /// enable test `mgrr_fx::esp::ar_hides`.
    pub ar_mode: bool,
    /// Streaks of this tick (rebuilt by their owners each tick).
    pub tracers: Vec<Tracer>,
    /// Beams of this tick (RAY's laser; rebuilt by `boss` each tick).
    pub beams: Vec<Tracer>,
    pub lib: EffectLibrary,
    pub live: Vec<Live>,
    pub scheduled: Vec<Scheduled>,
    pub trail: Option<(Trail, TrailStyle)>,
    /// Absolute (start, end) times the trail is on (`--anim` scripts).
    pub attack_windows: Vec<(f32, f32)>,
    /// The player's sword hit window of this tick (controller-driven Raiden);
    /// overrides `attack_windows`.
    pub sword_trail: Option<bool>,
    /// Steps simulated.
    pub frame: u64,
    seed: u32,
    /// Blade (base, tip) at the previous tick.
    last_blade: Option<(Vec3, Vec3)>,
    /// The sword owner's position at the previous tick (the trail history
    /// moves with it, `0x00F13B20`).
    last_owner: Option<Vec3>,
    /// GPU images of texture frames, by `TexKey::as_u64`.
    images: HashMap<u64, Option<Handle<Image>>>,
    /// Spawn the `KNOWN_GAPS` effects anyway (`--fx-known-gaps`).
    pub show_known_gaps: bool,
    /// The stage's room effects.
    pub room: Option<RoomFx>,
    /// World time scale of this tick (frames per tick).
    pub time_scale: f32,
    /// Raiden's time scale of this tick.
    pub player_time_scale: f32,
    /// The game camera of the last frame (screen-space flares).
    pub view: Option<ViewInfo>,
    /// The player's position (effect areas).
    pub player: Option<Vec3>,
    /// Lights the effects carry this tick.
    pub lights: Vec<Light>,
    /// Effect models (`esp12`) of this tick: the interface for the model
    /// renderer (`mgrr_fx::ModelDraw`: model, world matrix, batch range,
    /// `Vfx*` shader from `shadersetting.bxm`, colour, constants, textures;
    /// `docs/fx.md` "Effect models"). Until the renderer draws them the fx
    /// pass draws a stand-in (`EffectInstance::ribbons`).
    pub models: Vec<mgrr_fx::ModelOut>,
    /// Shells (`esp60`) of this tick: an extra pass of the followed
    /// character's model (`mgrr_fx::esp_model::ShellDraw`): (the effect's
    /// character `Live::track`/`owner`, effect pack, draw). Not drawn yet
    /// (the model renderer's).
    pub shells: Vec<(Option<u64>, PackId, mgrr_fx::esp_model::ShellDraw)>,
    /// The global value type-114 objects request this tick (`0x01BE5568`,
    /// 0..2; its reader is not traced).
    pub global_value: Option<i32>,
    /// Sounds the effects started this tick (not posted: see `step`).
    pub sounds: Vec<SoundCue>,
    /// Camera-shake requests (`esp20`) and screen blurs (`esp09`) of this
    /// tick (`crate::screen`).
    pub shakes: Vec<mgrr_fx::sim::ShakeRequest>,
    pub blurs: Vec<mgrr_fx::sim::ScreenBlur>,
    pub stats: FxStats,
    /// `EffectAttr.bxm` (attribute calls of type-104 records), set by
    /// `player::fx`.
    pub attrs: Option<Arc<crate::player::fx::AttrTable>>,
    /// `FrameCallBan` timers of the attribute calls.
    pub call_ban: call_ban::CallBan,
    /// The manager's flags `+0x1E78` that gate starts (`0x00F41B10`):
    /// `controller::MANAGER_FROZEN` / `MANAGER_CLOSING`.
    pub manager_flags: u32,
    /// The manager's start counter `+0x1F20` (bumped once a start's EST
    /// resolved, even while closing).
    pub start_count: u32,
    /// The controllers' size scales (`+0x5C..+0x64` with flag `+0x68`
    /// 0x10), by owner key: `set_controller_size`.
    pub ctl_size: HashMap<u64, Vec3>,
    /// The controllers' hit points (`+0x14..+0x1C`, `+0x10` = 1), by owner
    /// key: `set_controller_hit` / `clear_controller_hit`.
    pub ctl_hit: HashMap<u64, Vec3>,
    /// The frame hooks' flag words (`DAT_01BEA084` / `DAT_01BEA09C`).
    pub frame_globals: frame::FrameGlobals,
    /// The manager's `EspListThread` words (`+0x1E70`).
    pub list_thread: frame::EspListThread,
    /// The attribute requests' latch and per-frame list (`0x009EC4B0` /
    /// `0x009F26B0`).
    pub attr_latch: attr_request::AttrLatch,
    /// `DAT_01BEA060` (bit 0x40: the attribute override of the requests;
    /// nothing in the port sets it yet).
    pub g060: u32,
}

/// KNOWN GAPS (effects our fx pass cannot draw yet; CLAUDE.md §7 / §9):
/// skipped unless `--fx-known-gaps`. Empty since the effects-accuracy pass:
/// `pl000f` 206 / 333 (RAY's parry / QTE landing) are screen-space flares
/// (`esp18` + bone -3 sprites), drawn now.
pub const KNOWN_GAPS: &[(&str, u32)] = &[];

impl Effects {
    pub fn new(lib: EffectLibrary) -> Self {
        Effects {
            ar_mode: false,
            tracers: Vec::new(),
            beams: Vec::new(),
            lib,
            live: Vec::new(),
            scheduled: Vec::new(),
            trail: None,
            attack_windows: Vec::new(),
            sword_trail: None,
            frame: 0,
            call_ban: Default::default(),
            seed: 1,
            last_blade: None,
            last_owner: None,
            images: HashMap::new(),
            show_known_gaps: false,
            room: None,
            time_scale: 1.0,
            player_time_scale: 1.0,
            view: None,
            player: None,
            lights: Vec::new(),
            models: Vec::new(),
            shells: Vec::new(),
            global_value: None,
            sounds: Vec::new(),
            shakes: Vec::new(),
            blurs: Vec::new(),
            stats: FxStats::default(),
            attrs: None,
            manager_flags: 0,
            start_count: 0,
            ctl_size: HashMap::new(),
            ctl_hit: HashMap::new(),
            frame_globals: Default::default(),
            list_thread: Default::default(),
            attr_latch: Default::default(),
            g060: 0,
        }
    }

    /// Clears everything but the core pack (stage unload).
    pub fn reset(&mut self) {
        self.lib.packs.truncate(1);
        self.live.clear();
        self.tracers.clear();
        self.beams.clear();
        self.scheduled.clear();
        self.trail = None;
        self.attack_windows.clear();
        self.sword_trail = None;
        self.frame = 0;
        self.seed = 1;
        self.last_blade = None;
        self.last_owner = None;
        self.images.clear();
        self.room = None;
        self.time_scale = 1.0;
        self.view = None;
        self.player = None;
        self.lights.clear();
        self.sounds.clear();
        self.shakes.clear();
        self.blurs.clear();
        self.stats = FxStats::default();
        self.manager_flags = 0;
        self.start_count = 0;
    }

    fn known_gap(&self, pack: PackId, id: u32) -> bool {
        !self.show_known_gaps && self.lib.packs.get(pack).is_some_and(|p| KNOWN_GAPS.iter().any(|&(name, n)| n == id && p.name == name))
    }

    /// One attribute call of a type-104 object (`mgrr_fx::esp_attr`): the
    /// surface below (`0x009F3F30`: a ray of the object's reach; its
    /// material picks the attribute) or here (`0x009F4BA0`, attribute 0),
    /// then `EffectAttr.bxm`'s effect for the call and attribute
    /// (`0x009F26B0` → `0x009E5FD0`) at the call's matrix. `owner_root` =
    /// the instance's character root (ray direction mode 2).
    ///
    /// DEVIATION (*inferred* / not traced): the collision mask 0x15 is
    /// taken as every surface but the invisible walls; the hit categories (`_Pl`, `_Em`, ...), the
    /// per-entry repeat limit (`+0x14` / `+0x18`), the stage's call remap
    /// (`0x01B7A938`) and the follow flag (`+0x4A4`) are not applied.
    fn run_attr_call(&mut self, c: &mgrr_fx::esp_attr::AttrCall, owner_root: Option<Mat4>, world: Option<&crate::collision::CollisionWorld>) -> bool {
        use mgrr_fx::esp_attr::{AttrDir, AttrPlace};
        let Some(attrs) = self.attrs.clone() else { return false };
        let (attr, m) = match &c.place {
            AttrPlace::Here => (0, c.matrix),
            AttrPlace::Surface { origin, dir, reach } => {
                let d = match dir {
                    AttrDir::World(v) => *v,
                    AttrDir::OwnerDown => owner_root.map_or(Vec3::NEG_Y, |r| r.transform_vector3(Vec3::NEG_Y).normalize_or(Vec3::NEG_Y)),
                };
                let Some(w) = world else { return false };
                let Some(h) = w.raycast_except(*origin, d, *reach, crate::collision::CollisionWorld::invisible_wall) else { return false };
                // The hit body's `MainAttrValue` (`+0x2C` of its collidable
                // info, `0x009F3F30`; the `.hkx` `hkAttr` group, `0x008F92A0`).
                // (It differs from the name's `M###` code, e.g. `M023` = 0x19.)
                let attr = w.body_of(h.tri).map_or(0, |b| b.main_attr);
                (attr, c.on_hit(h.point, h.normal, d))
            }
        };
        debug!("attr call {:#06x} attr {attr} at {:?}", c.call, m.w_axis.truncate());
        let Some((data, id)) = attrs.ground(c.call as u32, attr) else { return false };
        let Some(p) = (if data == "core" { Some(mgrr_fx::CORE_PACK) } else { self.lib.packs.iter().position(|p| p.name.contains(data)) }) else { return false };
        self.spawn(p, id, m)
    }

    /// Starts an effect now; false when it has nothing to simulate.
    pub fn spawn(&mut self, pack: PackId, id: u32, transform: Mat4) -> bool {
        self.spawn_owned(pack, id, transform, None)
    }

    /// Starts an effect owned by `owner` (`set_owner_transform`, `stop_owner`).
    pub fn spawn_owned(&mut self, pack: PackId, id: u32, transform: Mat4, owner: Option<u64>) -> bool {
        self.seed = self.seed.wrapping_add(0x9E37);
        if self.known_gap(pack, id) {
            debug!("fx {pack}:{id} skipped (KNOWN_GAPS)");
            return false;
        }
        if !self.start_open(pack) || self.lib.effect(pack, id).is_none() || !self.start_counted() {
            return false;
        }
        match EffectInstance::new(&self.lib, pack, id, transform, self.seed) {
            Some(fx) if !fx.is_empty() => {
                self.live.push(Live::new(fx, owner));
                self.stats.spawned += 1;
                true
            }
            _ => false,
        }
    }

    /// Starts `.sst` `id` of `pack` (world-space records).
    fn spawn_sst(&mut self, pack: PackId, id: u32) -> bool {
        if std::env::var("MGRR_FX_SKIP_SST").is_ok_and(|v| v.split(',').any(|s| s.trim().parse() == Ok(id))) {
            return false;
        }
        self.seed = self.seed.wrapping_add(0x9E37);
        if !self.start_open(pack) {
            return false;
        }
        if !self.lib.packs.get(pack).is_some_and(|p| p.effects.iter().any(|e| e.id == id && e.sst)) || !self.start_counted() {
            return false;
        }
        let Some(def) = self.lib.packs.get(pack).and_then(|p| p.effects.iter().find(|e| e.id == id && e.sst)) else { return false };
        let Some(mut fx) = EffectInstance::from_def(def, pack, Mat4::IDENTITY, self.seed) else { return false };
        if fx.is_empty() {
            return false;
        }
        // Played until its area turns off (`update_areas` stops it).
        fx.persistent = true;
        let mut l = Live::new(fx, Some(OWNER_SST | id as u64));
        l.tag_id = controller::SST_ID_BASE + id;
        self.live.push(l);
        self.stats.sst_started += 1;
        true
    }

    /// Starts an effect on a character (`EffectTrack`, class effects): its
    /// records follow the character's bones (`attach`; `bone` = the
    /// caller's `PartsNo` for the top-level records), `local` = offset ×
    /// scale after the bone, `transform` = where free (-2) records start.
    /// With `owner` the attachment is refreshed by `update_attach` every
    /// tick (`ControlType` 1 / 9); without it the effect keeps the bones of
    /// the moment it started (`ControlType` 0).
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_attached(&mut self, pack: PackId, id: u32, transform: Mat4, attach: Arc<Attach>, bone: Option<i16>, local: Mat4, owner: Option<u64>) -> bool {
        self.seed = self.seed.wrapping_add(0x9E37);
        if self.known_gap(pack, id) {
            return false;
        }
        if !self.start_open(pack) || self.lib.effect(pack, id).is_none() || !self.start_counted() {
            return false;
        }
        match EffectInstance::new(&self.lib, pack, id, transform, self.seed) {
            Some(mut fx) if !fx.is_empty() => {
                fx.attach = Some(attach);
                fx.bone = bone;
                fx.local = local;
                self.live.push(Live::new(fx, owner));
                self.stats.spawned += 1;
                true
            }
            _ => false,
        }
    }

    /// Marks the last started effect as started by character's motion motion.
    /// The same track firing again under the same motion key (the motion was
    /// restarted rather than looped) releases its previous instance.
    pub fn tag_track(&mut self, character: u64, motion: u64) {
        let Some((last, rest)) = self.live.split_last_mut() else { return };
        last.track = Some((character, motion));
        for l in rest {
            if l.track == Some((character, motion)) && l.fx.pack == last.fx.pack && l.fx.id == last.fx.id {
                l.fx.release();
                l.track = None;
            }
        }
    }

    /// Releases the `EffectTrack` effects of `character` started by a motion
    /// other than `motion` (the motion changed or looped: `EffectInstance::release`).
    pub fn release_motion(&mut self, character: u64, motion: u64) {
        for l in self.live.iter_mut() {
            if let Some((c, m)) = l.track {
                if c == character && m != motion {
                    l.fx.release();
                    l.track = None;
                }
            }
        }
    }

    /// The colour set (`PART+0x20` variant bits) of the last started effect
    /// (and the children it starts).
    pub fn set_last_variant(&mut self, variant: u32) {
        if let Some(l) = self.live.last_mut() {
            l.fx.set_variant(variant);
        }
    }

    /// The last started effect runs on Raiden's clock (`Live::player_time`).
    pub fn tag_player_time(&mut self) {
        if let Some(l) = self.live.last_mut() {
            l.player_time = true;
        }
    }

    /// The beam (`esp28`) start / end of `owner`'s EST `id` (the laser
    /// bullet's effect controller, `0x00EA9EC0` / `0x00EA9F00`).
    pub fn beam_of(&self, owner: u64, id: u32) -> Option<(Vec3, Vec3)> {
        self.live.iter().rev().filter(|l| l.owner == Some(owner) && l.fx.id == id).find_map(|l| l.fx.beam())
    }

    /// Whether `owner` has effects playing.
    pub fn owns(&self, owner: u64) -> bool {
        self.live.iter().any(|l| l.owner == Some(owner))
    }

    /// Refreshes the bones the effects of `owner` follow.
    pub fn update_attach(&mut self, owner: u64, attach: Arc<Attach>) {
        for l in self.live.iter_mut().filter(|l| l.owner == Some(owner)) {
            l.fx.attach = Some(attach.clone());
        }
    }

    /// Original: 0x005CA330
    ///
    /// Controller `owner`'s size scale (`+0x5C..+0x64` = `s`, flag `+0x68`
    /// 0x10): every object linked to it is drawn that much larger
    /// (`0x00EFBD40`, `Esp::draw_size`).
    pub fn set_controller_size(&mut self, owner: u64, s: f32) {
        self.ctl_size.insert(owner, Vec3::splat(s));
    }

    /// Original: 0x00EA9E60
    ///
    /// Controller `owner`'s hit point (`+0x10` = 1, `+0x14..+0x1C` = `p`):
    /// the laser bullet stores its ray hit here every frame, and the `esp28`
    /// beams with FWK byte 0x11 end on it (`0x00EA9E80`).
    pub fn set_controller_hit(&mut self, owner: u64, p: Vec3) {
        self.ctl_hit.insert(owner, p);
    }

    /// Original: 0x00EA9FC0
    ///
    /// Clears controller `owner`'s hit point (`+0x10` = 0; the start / end
    /// at `+0xB0` / `+0xC0` and flag `+0x68` 0x80 are cleared with it).
    pub fn clear_controller_hit(&mut self, owner: u64) {
        self.ctl_hit.remove(&owner);
    }

    /// Moves the effects of `owner` (attached effects).
    pub fn set_owner_transform(&mut self, owner: u64, transform: Mat4) {
        for l in self.live.iter_mut().filter(|l| l.owner == Some(owner)) {
            l.fx.transform = transform;
        }
    }

    /// Removes the effects of `owner` at once (the owner is gone): the
    /// effect controller's kill-all (`0x00EAA8C0`: every live object gets
    /// its kill slot; with 0, objects with `+0x38` flag 0x400000 stay
    /// unless the controller kind is 6 — not modelled) as its destructor
    /// does (`0x00EAA9B0`: kill all, then detach).
    /// Original: 0x00EAA8C0
    pub fn kill_owner(&mut self, owner: u64) {
        self.live.retain(|l| l.owner != Some(owner));
    }

    /// Stops the effects of `owner` and drops their endless objects (screen
    /// overlays that live until their owner ends them).
    pub fn release_owner(&mut self, owner: u64) {
        for l in self.live.iter_mut().filter(|l| l.owner == Some(owner)) {
            l.fx.stop();
            l.fx.release();
            l.owner = None;
        }
    }

    /// The effect controller's detach (`0x00EAA840`): every object's links
    /// to the controller are cleared and the list emptied; the objects
    /// play on unowned.
    /// Original: 0x00EAA840
    pub fn detach_owner(&mut self, owner: u64) {
        for l in self.live.iter_mut().filter(|l| l.owner == Some(owner)) {
            l.owner = None;
        }
    }

    /// Stops the effects of `owner` (they end once their objects fade).
    pub fn stop_owner(&mut self, owner: u64) {
        for l in self.live.iter_mut().filter(|l| l.owner == Some(owner)) {
            l.fx.stop();
            l.owner = None;
        }
    }

    /// The effect manager's stop (`0x00F430B0`): every live object of the
    /// whole manager — not of one owner — whose id tag (object `+0x78`,
    /// `Live::tag_id`) is `id` (`None` = 0x80000000, every id) and whose
    /// pack tag (`+0x74`, `Live::tag_pack`) is `pack` (`None` = 0, any) is
    /// stopped by `0x00EDBE30`: after `delay`
    /// frames it fades out over `fade` frames (0 becomes 0.01); objects
    /// whose movement block has 0x8000 stay unless `all`. Callers: the
    /// script wrappers `script_stop` / `script_stop_fade` and the model's
    /// `0x00A8C9F0` for a record with pack −1.
    ///
    /// Original: 0x00F430B0
    pub fn stop_global(&mut self, delay: f32, fade: f32, id: Option<u32>, pack: Option<u32>, all: bool) {
        for l in self.live.iter_mut().filter(|l| id.is_none_or(|i| l.tag_id == i) && pack.is_none_or(|p| l.tag_pack == p)) {
            l.fx.fade_out(delay, fade, all);
        }
    }

    /// Script stop of EST `id` everywhere after `delay` frames, gone at
    /// once (fade 0 → 0.01; any pack, movement flag 0x8000 kept). The
    /// manager pointer comes from `0x009CF0E0` (a getter).
    ///
    /// Original: 0x00DFFCD0
    pub fn script_stop(&mut self, delay: f32, id: u32) {
        self.stop_global(delay, 0.0, Some(id), None, false);
    }

    /// Script stop of EST `id` everywhere with a fade (`fade`, `delay`
    /// frames; any pack, movement flag 0x8000 kept).
    ///
    /// Original: 0x00DFFD60
    pub fn script_stop_fade(&mut self, fade: f32, delay: f32, id: u32) {
        self.stop_global(delay, fade, Some(id), None, false);
    }

    /// The model's stop by record (`0x00A8C9F0`, also the motion-bound
    /// list's end `0x00AA36F0`): a record whose pack is −1 stops its EST id
    /// in the whole manager (`script_stop_fade`), else on the model's own
    /// controller (`stop_id`). `rec_pack_none` = the record's word 0 is −1.
    ///
    /// Original: 0x00A8C9F0
    pub fn stop_record(&mut self, owner: u64, rec_pack_none: bool, id: u32, fade: f32, delay: f32) {
        if rec_pack_none {
            self.script_stop_fade(fade, delay, id);
        } else {
            self.stop_id(owner, id, fade, delay);
        }
    }

    /// The effect controller's stop by id (`0x00EAA5B0`, reached through
    /// the model's `0x00A8C9B0` / `0x00A8CA50`): every live object of
    /// `owner`'s effects whose id tag (object `+0x78` = request `+0x84`,
    /// the EST id for the model's starts) is `id` is stopped by
    /// `0x00EDBE30` — after `delay` frames it fades
    /// out over `fade` frames (no 0 → 0.01 substitution, no 0x8000
    /// exception).
    ///
    /// Original: 0x00EAA5B0
    pub fn stop_id(&mut self, owner: u64, id: u32, fade: f32, delay: f32) {
        for l in self.live.iter_mut().filter(|l| l.owner == Some(owner) && l.tag_id == id) {
            l.fx.stop_objects(delay, fade, true);
        }
    }

    /// The effect controller's stop of everything it started
    /// (`0x00EAA6E0`, the model's `0x00A8CA80`; the enemies' own
    /// controllers call it directly): objects whose movement block has
    /// 0x8000 are left.
    ///
    /// Original: 0x00EAA6E0
    pub fn stop_all(&mut self, owner: u64, fade: f32, delay: f32) {
        for l in self.live.iter_mut().filter(|l| l.owner == Some(owner)) {
            l.fx.stop_objects(delay, fade, false);
        }
    }

    /// The controller's stop of every object it started, movement flag
    /// 0x8000 included.
    ///
    /// Original: 0x00EAA750
    pub fn stop_every(&mut self, owner: u64, fade: f32, delay: f32) {
        for l in self.live.iter_mut().filter(|l| l.owner == Some(owner)) {
            l.fx.stop_objects(delay, fade, true);
        }
    }

    /// `cEspControler` virtual `+8`: `every` → `stop_every`, else
    /// `stop_all` (same `fade`, `delay`).
    ///
    /// Original: 0x009D4750
    pub fn controller_stop(&mut self, owner: u64, fade: f32, delay: f32, every: bool) {
        if every {
            self.stop_every(owner, fade, delay);
        } else {
            self.stop_all(owner, fade, delay);
        }
    }

    /// A bullet controller's end of its effects: every live object of
    /// `owner` except PART type 0x65 and movement flag 0x8000 fades over
    /// `fade` frames with no delay (`0x00EDBE30(0, fade)`; no 0 → 0.01).
    ///
    /// Original: 0x009E85D0
    pub fn end_owner(&mut self, owner: u64, fade: f32) {
        for l in self.live.iter_mut().filter(|l| l.owner == Some(owner)) {
            l.fx.stop_objects_except(0.0, fade, false, Some(0x65));
        }
    }

    pub fn time(&self) -> f32 {
        self.frame as f32 / mgrr_fx::STEP_HZ
    }

    /// Starts / stops the room `.sst` effects of the areas the player is in.
    fn update_areas(&mut self) {
        let (Some(room), Some(p)) = (self.room.as_ref(), self.player) else { return };
        let cam = self.view.map_or(p, |v| v.eye);
        let want = room.effects.active_ssts(cam, p);
        let pack = room.pack;
        let playing = room.playing.clone();
        for id in &playing {
            if !want.contains(id) {
                // The area turned off: stop spawning, drop the endless objects
                // (haze, glows); the rest fades out.
                for l in self.live.iter_mut().filter(|l| l.owner == Some(OWNER_SST | *id as u64)) {
                    l.fx.stop();
                    l.fx.release();
                    l.owner = None;
                }
            }
        }
        for id in &want {
            if !playing.contains(id) && self.spawn_sst(pack, *id) {
                info!("room effect {:03}.sst started", id);
            }
        }
        if let Some(r) = self.room.as_mut() {
            r.playing = want;
        }
    }

    /// One 1/60 s step (viewer `FxRuntime::step`).
    fn step(&mut self, trail_points: Option<(Vec3, Vec3, bool)>, world: Option<&crate::collision::CollisionWorld>) {
        let t = self.time();
        let mut due = Vec::new();
        for s in &mut self.scheduled {
            if s.next <= t {
                due.push((s.pack, s.id, s.transform));
                s.next = if s.every > 0.0 { s.next + s.every } else { f32::INFINITY };
            }
        }
        for (p, id, m) in due {
            self.spawn(p, id, m);
        }
        self.update_areas();
        // `0x009D5EA0`: the pools' step (nothing the port keeps).
        frame::pools_step(&mut frame::SystemHooks { list: &mut self.list_thread, counted: 0 });
        let dt = self.time_scale;
        let view = self.view;
        self.lights.clear();
        // Sound cues accumulate until `step_effects` hands them to the sound
        // queue (`esp25`: Wwise event ids, `mgrr_fx::SoundCue`).
        self.shakes.clear();
        self.blurs.clear();
        // The global effect flags (`0x01B78874`) of the live type-105 objects.
        let flags = self.live.iter().fold(0, |a, l| a | l.fx.own_flags());
        let pdt = self.player_time_scale;
        let mut calls = Vec::new();
        let mut owner_calls = Vec::new();
        // The effects' ray test (`0x009D60A0`, debris bounces): the stage
        // collision (every hit is the stage, `0x009D6110`).
        let ray = |a: Vec3, b: Vec3| -> Option<(Vec3, Vec3, bool)> {
            let w = world?;
            let d = b - a;
            let len = d.length();
            if len <= 1e-6 {
                return None;
            }
            w.raycast_except(a, d / len, len, crate::collision::CollisionWorld::invisible_wall).map(|h| (h.point, h.normal, true))
        };
        let mut counted = 0u32;
        for l in &mut self.live {
            l.fx.flags = flags;
            l.fx.size_scale = l.owner.and_then(|o| self.ctl_size.get(&o).copied());
            l.fx.ctl_hit = l.owner.and_then(|o| self.ctl_hit.get(&o).copied());
            l.fx.ar = self.ar_mode;
            l.fx.step_with(&self.lib, if l.player_time { pdt } else { dt }, view.as_ref(), Some(&ray));
            counted += l.fx.enable_counted;
            l.fx.lights(&mut self.lights);
            l.fx.take_sounds(&mut self.sounds);
            l.fx.take_attr_calls(&mut calls);
            l.fx.shakes(&mut self.shakes);
            l.fx.screen_blurs(&mut self.blurs);
            let root = l.fx.attach.as_ref().map(|a| a.root);
            owner_calls.extend(calls.drain(..).map(|c| (c, root)));
        }
        // The type-104 objects' attribute calls (their effects start now).
        for (c, root) in owner_calls {
            if self.run_attr_call(&c, root, world) {
                self.stats.attr_calls += 1;
            }
        }
        self.stats.lights = self.lights.len();
        self.live.retain(|l| !l.fx.finished());
        self.models.clear();
        self.shells.clear();
        self.global_value = self.live.iter().filter_map(|l| l.fx.global_value()).fold(None::<(i32, i32)>, |b, v| if b.is_none_or(|b| b.1 <= v.1) { Some(v) } else { b }).map(|v| v.0);
        let mut shells = Vec::new();
        for l in &self.live {
            l.fx.models(&self.lib, &mut self.models);
            l.fx.shells(&mut shells);
            let who = l.track.map(|t| t.0).or(l.owner);
            self.shells.extend(shells.drain(..).map(|(p, d)| (who, p, d)));
        }
        // `MGRR_FX_LOG=1`: the live effects once a second.
        if self.frame.is_multiple_of(60) && std::env::var_os("MGRR_FX_LOG").is_some() {
            let list: Vec<String> = self
                .live
                .iter()
                .map(|l| format!("{}:{:03}{}({})", self.lib.packs.get(l.fx.pack).map_or("?", |p| p.name.as_str()), l.fx.id, if l.owner.is_some_and(|o| o & OWNER_SST == OWNER_SST) { "s" } else { "" }, l.fx.particle_count()))
                .collect();
            info!("fx t {:.1}: {} live: {}", self.time(), list.len(), list.join(" "));
        }
        if let (Some((trail, _)), Some((b, tip, active))) = (self.trail.as_mut(), trail_points) {
            trail.step(b, tip, active);
        }
        // `0x009D5F00` / `0x009D5F80`: the frame hooks. DEVIATION: the exe
        // runs the object update inside `0x009D5F00` (`0x00F416F0` → vtable
        // `+0x14`); here it ran above, so the hooks come after it with its
        // count (the same `+0xC8` / `+0xCC` / `DAT_01BEA084` results).
        let mut hooks = frame::SystemHooks { list: &mut self.list_thread, counted };
        frame::frame_start(&mut self.frame_globals, 0, &mut hooks);
        frame::frame_end(&self.frame_globals, &mut hooks);
        self.frame += 1;
        // `0x009F2540`: the latch countdown and the frame's list, then
        // `0x009D1CA0`: the call timers run on real frames.
        self.attr_latch.tick();
        self.call_ban.advance(1.0);
    }

    /// A hit's attribute request (`0x009EC4B0`) of `call` on `object`
    /// (`attr` None = not traced: `AttrAll`): the attribute override, the
    /// `FrameCallBan`, the entry (`0x009E5FD0`), the kind / radius test and
    /// the latch (`attr_request::hit_request`), spawned at `transform` from
    /// the pack the entry names. `value` is the request's `+0x40` (None: not
    /// traced, no radius test). False when nothing started.
    pub fn attr_effect(&mut self, call: u32, attr: Option<u32>, object: &str, transform: Mat4) -> bool {
        self.attr_request(call, attr, object, None, transform, false)
    }

    /// A cut face's attribute request (`0x009F26B0`, `attr_effect`'s
    /// sibling): call 0 requests also keep the frame's object list and the
    /// latch (`attr_request::cut_face_request`).
    pub fn cut_face_effect(&mut self, call: u32, attr: Option<u32>, object: &str, value: Option<f32>, transform: Mat4) -> bool {
        self.attr_request(call, attr, object, value, transform, true)
    }

    fn attr_request(&mut self, call: u32, attr: Option<u32>, object: &str, value: Option<f32>, transform: Mat4, cut_face: bool) -> bool {
        let Some(attrs) = self.attrs.clone() else { return false };
        let target = crate::obj_id::name_to_id(object);
        let attr = match attr {
            Some(a) => Some(attr_request::override_attr(a, target, self.g060)),
            None => (attr_request::override_attr(u32::MAX, target, self.g060) == attr_request::ATTR_OVERRIDE).then_some(attr_request::ATTR_OVERRIDE),
        };
        // `0x009E5FD0` finds the call, runs its `FrameCallBan` (an accepted
        // request resets the timer) and only then looks for the entry.
        if !attrs.calls.contains_key(&call) || !self.attr_call_allowed(call) {
            return false;
        }
        let e = attrs.lookup(call, attr, target);
        let found = e.map(|e| attr_request::Found { kind: e.kind, radius: e.radius });
        let out = if cut_face { attr_request::cut_face_request(&mut self.attr_latch, call, target, found, value) } else { attr_request::hit_request(&self.attr_latch, call, found, value) };
        let Some(e) = e.filter(|_| out == attr_request::Outcome::Spawn) else { return false };
        if e.data.is_empty() {
            return false;
        }
        let Some(p) = (if e.data == "core" { Some(mgrr_fx::CORE_PACK) } else { self.lib.packs.iter().position(|p| p.name.contains(&e.data)) }) else { return false };
        self.spawn(p, e.est, transform)
    }

    /// An attribute-call request of `call` (`0x009E5FD0`): false when its
    /// `FrameCallBan` refuses it.
    pub fn attr_call_allowed(&mut self, call: u32) -> bool {
        let ban = self.attrs.as_ref().and_then(|a| a.bans.get(&call).copied()).unwrap_or(0.0);
        self.call_ban.request(call, ban)
    }

    pub fn particle_count(&self) -> usize {
        self.live.iter().map(|l| l.fx.particle_count()).sum()
    }

    /// Uploads every texture frame of every loaded pack (and the trail's):
    /// a new `Image` reaches the render world one frame after it is added,
    /// so a texture first uploaded when a sprite needs it would miss that
    /// frame. Returns the count.
    pub fn preload_textures(&mut self, images: &mut Assets<Image>, bc: bool) -> usize {
        let mut keys = Vec::new();
        for (p, pack) in self.lib.packs.iter().enumerate() {
            for (file, f) in &pack.textures {
                keys.extend((0..f.frames.max(1)).map(|frame| TexKey { pack: p as u16, file: *file as u16, frame: frame as u16 }));
            }
        }
        if let Some((_, style)) = &self.trail {
            keys.extend(style.layers.iter().map(|l| l.texture));
        }
        keys.sort_by_key(|k| k.as_u64());
        keys.dedup();
        for k in &keys {
            self.image(*k, images, bc);
        }
        keys.len()
    }

    /// GPU image of a texture frame (raw UNORM: the effects pass works on
    /// gamma values, as the game; clamp), uploaded on first use.
    pub(crate) fn image(&mut self, key: TexKey, images: &mut Assets<Image>, bc: bool) -> Option<Handle<Image>> {
        let k = key.as_u64();
        if let Some(h) = self.images.get(&k) {
            return h.clone();
        }
        let h = self
            .lib
            .packs
            .get(key.pack as usize)
            .and_then(|p| p.textures.iter().find(|(id, _)| *id == key.file as u32))
            .and_then(|(_, f)| f.frame(key.frame as usize))
            .and_then(|bytes| Dds::parse(bytes).ok())
            .and_then(|dds| dds_image(&dds, false, bc, clamp_sampler()))
            .map(|img| images.add(img));
        if h.is_none() {
            let file = self.lib.packs.get(key.pack as usize).and_then(|p| p.textures.iter().find(|(id, _)| *id == key.file as u32)).map(|(_, f)| f);
            let why = match file {
                None => "no such file".to_string(),
                Some(f) => match f.frame(key.frame as usize) {
                    None => format!("no frame {} of {}", key.frame, f.frames),
                    Some(b) => match Dds::parse(b) {
                        Err(e) => format!("DDS: {e}"),
                        Ok(d) => format!("DDS {:?} {}x{}{} not decoded", d.format, d.width, d.height, if d.cubemap { " cube map" } else { "" }),
                    },
                },
            };
            // The effect models' reflection cubes are loaded as cubes
            // (`render::fx_models`), not as sprite frames.
            if why.contains("cube map") {
                debug!("fx texture {k:#x} is a cube map");
            } else {
                warn!("fx texture {k:#x} could not be loaded ({why})");
            }
        }
        self.images.insert(k, h.clone());
        h
    }
}

/// The world frames of a character's root and bones (by bone id), for
/// attached effects.
pub fn attach_of(root: Mat4, anim: &crate::anim::Animator) -> Arc<Attach> {
    let mut bones: Vec<(i16, Mat4)> = anim.skeleton.bones.iter().zip(&anim.world).map(|(b, w)| (b.id, root * *w)).collect();
    bones.sort_by_key(|b| b.0);
    bones.dedup_by_key(|b| b.0);
    Arc::new(Attach { root, bones })
}

/// The key of a character's current motion (name + loop count).
pub fn motion_key(m: &crate::player::motion::MotionPlayer) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in m.name().bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    h ^ (m.cur.as_ref().map_or(0, |t| t.loops) as u64).wrapping_mul(0x9E37_79B9)
}

/// Owner key of a character's effects.
pub fn owner_of(e: Entity) -> u64 {
    e.to_bits()
}

/// Loads the stage's effect packs, the room effects (areas + `.sst`), the
/// rooms' looping ambient `.est` effects, the `--fx` schedule and the trail.
/// Effect areas the phase scripts switch (`0x00D81E90(room, area, on)`).
/// R-00 (`ra00` = room 0xA00) has two areas with the same volume over the
/// plaza: 10 (`.sst` 24, light dust) and 20 (`.sst` 21, thick dust + sun
/// flares). `pa15.cpp`'s sub-phase entry (`0x00D66830`) sets 20 on while the
/// running sub-phase lies from `start` to `waterway_start` inclusive in the phase's
/// order (`phase_order`) — off for RAY's battle, which follows the waterway —
/// and turns 8 on when `btl_ray02_2_start` is entered; `0x00D514F0` turns 10 and 8 off at
/// the phase's start. Other phases keep 20 off. Not modelled: the keyboard switch of
/// area 10 (`0x00A70E20`, Enter on / Tab off, not a story flag).
fn forced_areas(common: &str, phase: Option<&str>, subs: &crate::phase_order::SubPhaseTable) -> Vec<(u32, bool)> {
    match (common, phase) {
        ("ra00", Some("pa15")) => {
            let mut v = vec![(10, false), (8, false)];
            v.extend(pa15_entry_areas(subs));
            v
        }
        ("ra00", _) => vec![(20, false)],
        _ => Vec::new(),
    }
}

/// `0x00D66830`'s effect-area switches on entering `subs.current`: area 20 by the sub-phase
/// order (`start` <= running <= `waterway_start`; a table without `waterway_start` leaves it
/// on, as the exe, which logs the missing name) and area 8 on at `btl_ray02_2_start`.
fn pa15_entry_areas(subs: &crate::phase_order::SubPhaseTable) -> Vec<(u32, bool)> {
    let after_start = subs.index_of_name("start") <= subs.index_of_name(&subs.current);
    let area20 = if subs.index_of_name("waterway_start") < 0 { true } else { after_start && !subs.target_before_current("waterway_start", false) };
    let mut v = vec![(20, area20)];
    if subs.current_is("btl_ray02_2_start") {
        v.push((8, true));
    }
    v
}

/// Re-runs `pa15`'s effect-area switches when the running sub-phase changes.
fn pa15_room_areas(radio: Option<Res<crate::radio::Radio>>, mut fx: ResMut<Effects>, mut last: Local<String>) {
    let Some(t) = radio.as_ref().and_then(|r| r.triggers.as_ref()).filter(|t| t.phase == "pa15") else { return };
    let Some(room) = fx.room.as_mut() else { return };
    if *last == t.subphase() {
        return;
    }
    *last = t.subphase().to_string();
    for (area, on) in pa15_entry_areas(&crate::phase_order::SubPhaseTable::new(&t.subphases, t.subphase())) {
        room.effects.forced.retain(|(a, _)| *a != area);
        room.effects.forced.push((area, on));
    }
}

pub fn load_stage_effects(fx: &mut Effects, vfs: &GameVfs, stage: &mgrr_stage::StageDesc, cli: &Cli, start: &mgrr_stage::PlayerStart) -> Result<Vec<PackId>> {
    fx.reset();
    fx.show_known_gaps = cli.fx_known_gaps;
    let mut room_packs = Vec::new();
    for room in stage.common_room.iter().chain(&stage.rooms) {
        let path = format!("{}/{room}.dat", stage.stage_dir);
        if let Some(p) = fx.lib.add_dat(vfs, &path)? {
            room_packs.push(p);
        }
    }
    // The common room's effect areas + `.sst` map (`r<room>_EffectArea.bxm`,
    // `r<room>Sst.bxm`, read by `0x00D818E0` / `0x00D814C0`).
    if let Some(common) = &stage.common_room {
        let path = format!("{}/{common}.dat", stage.stage_dir);
        if let (Ok(bytes), Some(&pack)) = (vfs.read(&path), room_packs.first()) {
            if let Ok(dat) = mgrr_formats::dat::Dat::parse(&bytes) {
                let mut effects = RoomEffects::parse(dat.get(&format!("{common}_EffectArea.bxm")), dat.get(&format!("{common}Sst.bxm")));
                effects.forced = forced_areas(common, stage.phase.as_deref(), &crate::phase_order::SubPhaseTable::new(&stage.subphases, stage.subphase.as_deref().unwrap_or("start")));
                info!("room effects {common}: {} areas, {} area → sst entries, forced {:?}", effects.areas.len(), effects.sst.len(), effects.forced);
                if !cli.no_stage_fx {
                    fx.room = Some(RoomFx { pack, effects, playing: Vec::new() });
                }
            }
        }
    }
    fx.player = Some(start.position);
    if !cli.no_stage_fx {
        // Looping room `.est` effects (EMMV holds their world position).
        let mut started = Vec::new();
        for &p in &room_packs {
            let ids: Vec<u32> = fx.lib.packs[p]
                .effects
                .iter()
                .filter(|e| !e.sst)
                .filter(|e| e.records.iter().any(|r| r.part.group == mgrr_formats::est::Part::TOP_GROUP && r.emitter.duration == 0 && mgrr_fx::sim::is_simulated(r)))
                .map(|e| e.id)
                .collect();
            for id in ids {
                if fx.spawn(p, id, Mat4::IDENTITY) {
                    started.push(format!("{}:{id:03}", fx.lib.packs[p].name));
                }
            }
        }
        info!("stage effects playing: {started:?}");
    }
    for spec in &cli.fx {
        let (name, pos, at, every, scale) = parse_fx_spec(spec)?;
        let (p, id) = fx.lib.resolve(vfs, &name)?;
        let world = start.transform() * Mat4::from_translation(pos) * Mat4::from_scale(Vec3::splat(scale));
        fx.scheduled.push(Scheduled { pack: p, id, transform: world, every, next: at });
    }
    if !cli.no_sword && !cli.no_player {
        match fx.lib.resolve(vfs, &cli.trail) {
            Ok((p, id)) => match TrailStyle::from_effect(&fx.lib, p, id, TRAIL_VARIANT) {
                Some(style) => {
                    info!("sword trail {}: {} layers", cli.trail, style.layers.len());
                    fx.trail = Some((Trail::new(), style));
                }
                None => warn!("{} has no strip records", cli.trail),
            },
            Err(e) => warn!("no sword trail: {e}"),
        }
    }
    Ok(room_packs)
}

/// This frame's effect draws (extracted to the render world).
#[derive(Resource, Clone, Default)]
pub struct FxFrame {
    pub sprites: Vec<GpuFxSprite>,
    pub ribbons: Vec<GpuRibbonVertex>,
    pub batches: Vec<FxBatch>,
    /// The effect objects drawn with the game's shaders (`esp_render`):
    /// their vertices and draws (batches with `esp` set index `esp_draws`).
    pub esp_vertices: Vec<esp_render::EspVertex>,
    pub esp_draws: Vec<esp_render::EspDraw>,
    /// Frame uniform (`fx.wgsl` `FxFrame`).
    pub uniform: render::FxUniform,
    /// The effect colour table (`0x018D7130`, two entries): see [`ColorTable`].
    pub color_table: ColorTable,
}

/// The effect manager's colour table: every draw-type function multiplies
/// the draw work's colour (`+0x80`) by entry `(flags >> 5) & 1`
/// (`0x018D7130 + 0x10 * ((flags & 0x20) != 0)`, e.g. `0x00F73900`). Each
/// frame `0x00F45840` (from `0x00A4B080`) copies the pending pair
/// `0x018D7150` into it and writes the filter manager's `hdr_range`
/// (`0x018D5DF0`) into the pending entry 0's rgb; nothing else writes it,
/// so entry 0 = (hdr_range of the previous frame, ×3, 1) and entry 1 =
/// (1, 1, 1, 1). The effects are lit in the same `hdr_range`-compressed
/// range as the scene and `filter00` divides it out.
#[derive(Clone, Copy, Debug)]
pub struct ColorTable {
    pub current: [Vec4; 2],
    pending: f32,
}

impl Default for ColorTable {
    fn default() -> Self {
        ColorTable { current: [Vec4::ONE; 2], pending: 1.0 }
    }
}

impl ColorTable {
    /// `0x00F45840`: the pending entry becomes current, then the pending one
    /// takes this frame's `hdr_range`.
    /// Original: 0x00F45840
    pub fn step(&mut self, hdr_range: f32) {
        self.current[0] = Vec4::new(self.pending, self.pending, self.pending, 1.0);
        self.pending = hdr_range;
    }

    /// The colour a draw-type function uploads for draw-work `flags`.
    pub fn apply(&self, flags: u32, color: Vec4) -> Vec4 {
        color * self.current[((flags >> 5) & 1) as usize]
    }
}

#[derive(Clone, Debug)]
pub struct FxBatch {
    pub kind: FxKind,
    /// The game's blend index.
    pub blend: u8,
    pub texture: AssetId<Image>,
    /// Mask texture (white without one).
    pub mask: AssetId<Image>,
    /// Instance range (sprites) or vertex range (ribbons); with `esp`, the
    /// range of `FxFrame::esp_draws`.
    pub range: std::ops::Range<u32>,
    pub esp: bool,
}

pub struct FxPlugin;

impl Plugin for FxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FxFrame>()
            .add_plugins(render::FxRenderPlugin)
            .add_systems(FixedUpdate, (pa15_room_areas, step_effects).chain().in_set(GameSet::Effects).run_if(in_state(AppState::InGame)))
            .add_systems(
                PostUpdate,
                build_frame
                    .after(bevy::camera::CameraUpdateSystems)
                    .after(bevy::transform::TransformSystems::Propagate)
                    // Images added on first use reach the render world this frame.
                    .before(bevy::asset::AssetEventSystems),
            )
            .add_systems(OnExit(AppState::InGame), |mut fx: ResMut<Effects>| fx.reset());
    }
}

/// Fixed step: simulate up to this tick (one step per tick, scaled by the
/// world time scale).
#[allow(clippy::too_many_arguments)]
fn step_effects(
    clock: Res<GameClock>,
    mut fx: ResMut<Effects>,
    swords: Query<&Sword>,
    time: Option<Res<crate::blade::TimeScale>>,
    status: Option<Res<crate::player::PlayerStatus>>,
    cams: Query<(&GlobalTransform, &Camera), With<crate::camera::GameCamera>>,
    stage: Option<Res<StageInfo>>,
    world: Option<Res<crate::collision::CollisionWorld>>,
    mut queue: ResMut<crate::audio::SoundQueue>,
    mut positions: ResMut<crate::audio::SoundPositions>,
) {
    let target = clock.tick;
    let blade = swords.iter().next().map(|s| (s.base, s.tip));
    fx.time_scale = time.as_ref().map_or(1.0, |t| t.world.max(0.0));
    fx.player_time_scale = time.as_ref().map_or(1.0, |t| t.player.max(0.0));
    let mut owner_shift = Vec3::ZERO;
    if let Some(s) = status.filter(|s| s.active) {
        fx.player = Some(s.position);
        if let Some(prev) = fx.last_owner {
            let d = s.position - prev;
            // Teleports (events, respawns) do not drag the trail along.
            if d.length() < 2.0 {
                owner_shift = d;
            }
        }
        fx.last_owner = Some(s.position);
    }
    if let Some((trail, _)) = fx.trail.as_mut() {
        trail.shift(owner_shift);
    }
    if let Ok((t, cam)) = cams.single() {
        let view_proj = cam.clip_from_view() * t.to_matrix().inverse();
        let sun = stage.as_ref().map(|s| s.lighting.key_dir.normalize_or_zero()).filter(|d| *d != Vec3::ZERO);
        fx.view = Some(ViewInfo { view_proj, eye: t.translation(), forward: t.forward().as_vec3(), right: t.right().as_vec3(), up: t.up().as_vec3(), sun });
    }
    while fx.frame < target {
        let tt = fx.time();
        let active = match fx.sword_trail {
            Some(on) => on,
            None => fx.attack_windows.iter().any(|&(b, e)| tt >= b - 0.1 && tt <= e + 0.12),
        };
        let points = if fx.trail.is_some() { fx.last_blade.map(|(b, t)| (b, t, active)) } else { None };
        fx.step(points, world.as_deref());
    }
    // `esp25`: post the effects' sounds on their own sound objects and move
    // the following ones (`0x00E5E130` / `0x00E58E40`).
    let now = clock.seconds();
    let cues = std::mem::take(&mut fx.sounds);
    fx.stats.sounds += cues.iter().filter(|c| c.post).count();
    for c in cues {
        positions.0.push((c.object, c.position));
        if c.post {
            queue.post(c.event.to_string(), c.object, now);
        }
    }
    fx.last_blade = blade;
}

/// `tile`: the texture's size in texels for a repeating sprite (the mask
/// keeps the quad's 0..1 coordinates; `fx.wgsl` mask mode + 10).
fn gpu_sprite(s: &Sprite, tile: Option<Vec2>) -> GpuFxSprite {
    let mut mask_mode = s.mask_mode.shader_value();
    let (screen, source) = match s.space {
        Space::World => (0.0, [0.0; 4]),
        Space::Screen { source } => (1.0, source.map_or([0.0; 4], |p| [p.x, p.y, p.z, 1.0])),
    };
    let mut uv = s.uv;
    if let Some(t) = tile.filter(|t| t.x > 0.0 && t.y > 0.0) {
        uv = [0.0, 0.0, s.size.x / t.x, s.size.y / t.y];
        mask_mode += 10.0;
    }
    GpuFxSprite {
        position: s.position.to_array(),
        rotation: s.rotation,
        size: s.size.to_array(),
        pivot: s.pivot.to_array(),
        color: s.color.to_array(),
        uv,
        params: [s.soft, mask_mode, screen, s.rate],
        source,
        axis_x: s.axes.map_or([0.0; 4], |(x, _)| [x.x, x.y, x.z, 1.0]),
        axis_y: s.axes.map_or([0.0; 4], |(_, y)| [y.x, y.y, y.z, 1.0]),
    }
}


/// Builds the draw list for the game camera: world sprites back to front,
/// then strips, then screen-space sprites; runs sharing texture, mask and
/// blend are batched.
#[allow(clippy::too_many_arguments)]
fn build_frame(
    state: Res<State<AppState>>,
    mut fx: Option<ResMut<Effects>>,
    stage: Option<Res<StageInfo>>,
    mut frame: ResMut<FxFrame>,
    mut images: ResMut<Assets<Image>>,
    textures: Option<Res<TextureCache>>,
    cams: Query<(&GlobalTransform, &Camera), With<crate::camera::GameCamera>>,
    mut sprites: Local<Vec<Sprite>>,
    mut ribbons: Local<Vec<Ribbon>>,
    mut multis: Local<Vec<mgrr_fx::MultiOut>>,
    programs: Option<Res<esp_render::EspPrograms>>,
    lights: Option<Res<crate::render::lights::StageLights>>,
) {
    let hdr = lights.as_ref().map_or(1.0, |l| l.hdr_range());
    frame.color_table.step(hdr);
    frame.sprites.clear();
    frame.esp_vertices.clear();
    frame.esp_draws.clear();
    frame.ribbons.clear();
    frame.batches.clear();
    let (Some(fx), Some(_stage), Ok((cam_t, cam))) = (fx.as_deref_mut(), stage, cams.single()) else { return };
    if *state.get() != AppState::InGame {
        return;
    }
    let Some(textures) = textures else { return };
    let (bc, white) = (textures.bc, textures.white_linear.id());
    sprites.clear();
    ribbons.clear();
    let eye = cam_t.translation();
    multis.clear();
    for l in &fx.live {
        l.fx.multi_draws(&fx.lib, &mut multis);
        l.fx.sprites(&fx.lib, &mut sprites);
        l.fx.ribbons(&fx.lib, eye, &mut ribbons);
    }
    if let Some((trail, style)) = &fx.trail {
        trail.ribbons(style, &mut ribbons);
    }
    let fwd = cam_t.forward().as_vec3();
    frame.uniform = render::FxUniform::new(cam_t, cam.clip_from_view());
    let depth = |s: &Sprite| (s.position - eye).dot(fwd);
    let mut order: Vec<usize> = (0..sprites.len()).collect();
    // World sprites far to near (the painter's order the alpha blends
    // need), screen-space ones last in creation order.
    order.sort_by(|&a, &b| {
        let (sa, sb) = (&sprites[a], &sprites[b]);
        match (sa.space == Space::World, sb.space == Space::World) {
            (true, true) => depth(sb).total_cmp(&depth(sa)),
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            (false, false) => a.cmp(&b),
        }
    });
    let world_end = order.iter().position(|&i| sprites[i].space != Space::World).unwrap_or(order.len());
    let view_proj = Mat4::from_cols_array_2d(&frame.uniform.view_proj);
    let programs = programs.map(|p| p.0.clone());
    if std::env::var_os("MGRR_FX_SCREEN_LOG").is_some() && fx.frame.is_multiple_of(30) {
        for &i in &order[world_end..] {
            let s = &sprites[i];
            info!("screen sprite at {:?} size {:?} colour {:?} tex {:?} mask {:?} {:?} blend {:?}", s.position, s.size, s.color, s.texture, s.mask, s.mask_mode, s.blend);
        }
    }
    let push_sprite = |frame: &mut FxFrame, fx: &mut Effects, images: &mut Assets<Image>, s: &Sprite| {
        // The colour table (`0x00F45840`); stand-in draws (no draw work)
        // take entry 0 as the game's draw types without flag 0x20 do.
        let mut s = s.clone();
        s.color = frame.color_table.apply(s.draw.as_ref().map_or(0, |d| d.flags), s.color);
        let s = &s;
        let tex = fx.image(s.texture, images, bc).map(|h| h.id());
        // The game's own shader for the draw type when it is translated
        // (draws that sample only the frame, e.g. the screen blur, run
        // without a texture of their own).
        // DEVIATION: screen quads occluded at a world source (flares with
        // an occlusion query) stay on the stand-in shader, which tests the
        // scene depth at the source.
        let occluded = matches!(s.space, Space::Screen { source: Some(_) });
        if let (Some(dw), Some(progs), false) = (s.draw.as_ref(), programs.as_ref(), occluded) {
            let tex = tex.unwrap_or(white);
            if let Some(p) = progs.get(&dw.draw_type) {
                // Screen quads: the pixel ortho of `0x00A28070` (our screen
                // space: pixels of 1280×720 from the centre, y up).
                let screen = s.space != Space::World;
                let vp = if screen { Mat4::from_scale(Vec3::new(1.0 / 640.0, 1.0 / 360.0, 0.0)) } else { view_proj };
                let mask = s.mask.and_then(|m| fx.image(m, images, bc)).map(|h| h.id());
                let blend_tex = s.blend_texture.and_then(|k| fx.image(k, images, bc)).map(|h| h.id());
                let i = frame.esp_draws.len() as u32;
                esp_render::push_draw(&mut frame.esp_vertices, &mut frame.esp_draws, p, s, dw, vp, screen, tex, mask, blend_tex);
                if frame.esp_draws.len() as u32 > i {
                    match frame.batches.last_mut() {
                        Some(b) if b.esp && b.range.end == i => b.range.end += 1,
                        _ => frame.batches.push(FxBatch { kind: FxKind::Sprites, blend: s.blend.index(), texture: tex, mask: white, range: i..i + 1, esp: true }),
                    }
                }
                return;
            }
        }
        let Some(tex) = tex else { return };
        let mask = s.mask.and_then(|m| fx.image(m, images, bc)).map_or(white, |h| h.id());
        let idx = frame.sprites.len() as u32;
        let tile = s.tile.then(|| images.get(tex).map(|i| Vec2::new(i.width() as f32, i.height() as f32))).flatten();
        frame.sprites.push(gpu_sprite(s, tile));
        let blend = s.blend.index();
        let texture = tex;
        match frame.batches.last_mut() {
            Some(b) if !b.esp && b.kind == FxKind::Sprites && b.texture == texture && b.mask == mask && b.blend == blend && b.range.end == idx => b.range.end += 1,
            _ => frame.batches.push(FxBatch { kind: FxKind::Sprites, blend, texture, mask, range: idx..idx + 1, esp: false }),
        }
    };
    // DEVIATION (*inferred*): the screen blurs (`esp09`, draw types 0x66 /
    // 0x6B) blur our copy of the scene before the effects, so they draw
    // first (the game copies the frame when it draws them, `0x00F45870`;
    // its sort `0x00EDC9E0` is not traced).
    let blur = |s: &Sprite| s.draw.as_ref().is_some_and(|d| matches!(d.draw_type, 0x66 | 0x6B | 0x6C));
    for &i in order.iter().filter(|&&i| blur(&sprites[i])) {
        push_sprite(&mut frame, fx, &mut images, &sprites[i]);
    }
    for &i in order[..world_end].iter().filter(|&&i| !blur(&sprites[i])) {
        push_sprite(&mut frame, fx, &mut images, &sprites[i]);
    }
    // GPU multi-particle objects (types 41 / 45) with the game's shaders,
    // far to near.
    if let Some(progs) = programs.as_ref() {
        let view = cam_t.to_matrix().inverse();
        multis.sort_by(|a, b| (b.draw.world.w_axis.truncate() - eye).dot(fwd).total_cmp(&(a.draw.world.w_axis.truncate() - eye).dot(fwd)));
        for mo in multis.iter() {
            let Some(p) = progs.get(&mo.draw.draw_type) else { continue };
            let Some(tex) = fx.image(mo.texture, &mut images, bc) else { continue };
            let mask = mo.mask.and_then(|k| fx.image(k, &mut images, bc)).map(|h| h.id());
            let i = frame.esp_draws.len() as u32;
            // The colour table as for the sprites (*inferred* for the
            // multi-particle draw types: same draw work, `+0x08` / `+0x80`).
            let mut mo = mo.clone();
            mo.draw.color = frame.color_table.apply(mo.work.flags, mo.draw.color);
            let mo = &mo;
            esp_render::push_multi(&mut frame.esp_draws, p, mo, view, view_proj, fwd, tex.id(), mask);
            if frame.esp_draws.len() as u32 > i {
                match frame.batches.last_mut() {
                    Some(b) if b.esp && b.range.end == i => b.range.end += 1,
                    _ => frame.batches.push(FxBatch { kind: FxKind::Sprites, blend: mo.blend.index(), texture: tex.id(), mask: white, range: i..i + 1, esp: true }),
                }
            }
        }
    }
    // Tracers and beams: one camera-facing quad each with the trail's glow
    // texture (core 006 frame 7: bright on its centre line, U across): bullets
    // fade from the head to the tail, beams (RAY's laser) keep the bright end.
    let glow = TexKey { pack: mgrr_fx::CORE_PACK as u16, file: 6, frame: 7 };
    let streaks: Vec<(Tracer, bool)> = fx.tracers.iter().map(|t| (*t, true)).chain(fx.beams.iter().map(|t| (*t, false))).collect();
    for (tr, along) in streaks {
        let d = tr.b - tr.a;
        if d.length_squared() < 1e-6 {
            continue;
        }
        let side = d.cross((tr.a + tr.b) * 0.5 - eye).normalize_or_zero() * tr.width;
        let (va, vb) = if along { (0.95, 0.02) } else { (0.06, 0.06) };
        let v = |p: Vec3, u: f32, w: f32| mgrr_fx::RibbonVertex { position: p, uv: Vec2::new(u, w), color: tr.color };
        let quad = vec![v(tr.a - side, 0.0, va), v(tr.a + side, 1.0, va), v(tr.b + side, 1.0, vb), v(tr.a - side, 0.0, va), v(tr.b + side, 1.0, vb), v(tr.b - side, 0.0, vb)];
        ribbons.push(Ribbon { vertices: quad, texture: glow, blend: mgrr_fx::Blend::Additive, shimmer: None, draw: None });
    }
    for rb in ribbons.iter() {
        let Some(tex) = fx.image(rb.texture, &mut images, bc) else { continue };
        // Strips, trails and beams with the game's draw work run their draw
        // type's translated shaders (`esp_render::push_ribbon`).
        if let (Some(rd), Some(progs)) = (rb.draw.as_ref(), programs.as_ref()) {
            if let Some(p) = progs.get(&rd.work.draw_type) {
                let mask = rd.mask.and_then(|m| fx.image(m, &mut images, bc)).map(|h| h.id());
                let blend_tex = rd.blend_texture.and_then(|k| fx.image(k, &mut images, bc)).map(|h| h.id());
                let i = frame.esp_draws.len() as u32;
                let f = &mut *frame;
                esp_render::push_ribbon(&mut f.esp_vertices, &mut f.esp_draws, p, rb, view_proj, tex.id(), mask, blend_tex);
                if frame.esp_draws.len() as u32 > i {
                    match frame.batches.last_mut() {
                        Some(b) if b.esp && b.range.end == i => b.range.end += 1,
                        _ => frame.batches.push(FxBatch { kind: FxKind::Sprites, blend: rb.blend.index(), texture: tex.id(), mask: white, range: i..i + 1, esp: true }),
                    }
                }
                continue;
            }
        }
        let start = frame.ribbons.len() as u32;
        let params = match rb.shimmer {
            Some(rate) => [0.0, MaskMode::Shimmer.shader_value(), 0.0, rate],
            None => [0.0; 4],
        };
        frame.ribbons.extend(rb.vertices.iter().map(|v| GpuRibbonVertex { position: v.position.to_array(), uv: v.uv.to_array(), color: v.color.to_array(), params }));
        let end = frame.ribbons.len() as u32;
        if end > start {
            frame.batches.push(FxBatch { kind: FxKind::Ribbon, blend: rb.blend.index(), texture: tex.id(), mask: white, range: start..end, esp: false });
        }
    }
    for &i in order[world_end..].iter().filter(|&&i| !blur(&sprites[i])) {
        push_sprite(&mut frame, fx, &mut images, &sprites[i]);
    }
    if std::env::var_os("MGRR_FX_LOG").is_some() && !frame.batches.is_empty() {
        let mut types: Vec<u16> = frame.esp_draws.iter().map(|d| d.program.draw_type).collect();
        types.sort_unstable();
        types.dedup();
        debug!("fx draws: {} with the game's shaders (types {types:x?}), {} stand-in sprites, {} strip vertices", frame.esp_draws.len(), frame.sprites.len(), frame.ribbons.len());
    }
}


#[cfg(test)]
mod area_tests {
    use super::*;
    use crate::phase_order::SubPhaseTable;

    /// pa15's sub-phase order (`pa15_sub.bxm`, the entries up to the third RAY part).
    const PA15: [&str; 16] = [
        "start", "btl_ray01_movie", "btl_ray01", "btl_ray_ev", "btl_ray01_end", "city_start", "city", "city_2", "city_end", "waterway_start", "waterway_start_readpark", "waterway", "waterway_end", "btl_ray02_1_start",
        "btl_ray02_2_start", "end",
    ];

    fn area20(cur: &str) -> bool {
        let names: Vec<String> = PA15.iter().map(|s| s.to_string()).collect();
        pa15_entry_areas(&SubPhaseTable::new(&names, cur)).iter().find(|a| a.0 == 20).unwrap().1
    }

    /// Area 20 is on from `start` through `waterway_start` inclusive (`0x00D66830`).
    #[test]
    fn pa15_area_20_by_order() {
        for on in ["start", "btl_ray01", "city_2", "city_end", "waterway_start"] {
            assert!(area20(on), "{on}");
        }
        for off in ["waterway_start_readpark", "waterway", "btl_ray02_1_start", "end"] {
            assert!(!area20(off), "{off}");
        }
        let names: Vec<String> = PA15.iter().map(|s| s.to_string()).collect();
        let a = pa15_entry_areas(&SubPhaseTable::new(&names, "btl_ray02_2_start"));
        assert!(a.contains(&(8, true)) && a.contains(&(20, false)));
    }
}
