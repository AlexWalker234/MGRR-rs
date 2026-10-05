//! Raiden's own effects: what his states start from his pack (`pl000f.dat` →
//! `pl0010.eff`, object `0x10010`), his motions' `EffectTrack`, and the ground
//! effects those reach through the attribute calls.
//!
//! From the exe (`docs/player.md` "Effects"):
//!
//! * the states start ESTs of the player's pack by number (`FUN_004039A0`
//!   then `FUN_00A963E0`): the ninja run's kick-off EST 9
//!   (`DashStatePl0010_enter`), the gear-up's 9 and 8, the foot contacts'
//!   sparks EST 10 / 11 (`FUN_00BD3910` / `FUN_00BD39D0`), the landings'
//!   15 / 7 (`LandingStatePl0010_enter`), the slide stops' `0x20` / `0x21`
//!   (`0x00BAB310`) — `controller::FxEvent`;
//! * a `PART` record of type 104 is an attribute call: `FWK[0]` is a
//!   `CallId` of `core/coreeff.dat` `EffectAttr.bxm` (read by `0x009DC650`:
//!   `EffectAttrCallWork CallId` → `AttrAll` (the default) / `AttrList` (per
//!   attribute) → `EffectAttrCallHitCategoryWork
//!   Attr` → `EffectAttrHit_All/Pl/Em/Scr/Wp/Car/Ba/ObjId` →
//!   `EffectAttrCallData DataName EstId BehaviorKind`), so the dust of a
//!   landing or a slide depends on the ground's attribute: `0x7100` (slide,
//!   turn) → core 110 on attribute 0, `0x7101` (the run's kick-off, the short
//!   stop) → core 118, `0x7103` → 111, `0x7109` (landings) → 115, water
//!   (attributes 8 / 17) → core 120 / 122. The record's `EMIF` (count,
//!   interval, duration) repeats the call, at its `PART` bone (4095 = the
//!   effect's origin).
//!
//! DEVIATION (*inferred*): our collision has no surface attributes, so every
//! call uses attribute 0 (R-00's concrete); the foot contacts are the motions'
//! footstep events (the exe sets `+0x594` / `+0x598` from a foot test not
//! traced) at the lower foot, on the ground under its bone.

use super::controller::{Controller, FxAt, FxEvent};
use super::{Player, PlayerEvents};
use crate::anim::Animator;
use crate::fx::Effects;
use crate::game::{AppState, GameSet, GameVfs};
use anyhow::{Context as ContextExt, Result};
use bevy::prelude::*;
use mgrr_formats::bxm::Bxm;
use mgrr_fx::PackId;
use std::collections::HashMap;

/// Raiden's effect pack.
pub const PLAYER_PACK: &str = "pl/pl000f.dat";
/// `PART` kind of an attribute call (`FWK[0]` = `CallId`).
pub const KIND_ATTR_CALL: i16 = 104;
/// Raiden's EST of a Blade Mode slash (`0x00BD5700`: `0x5F`).
pub const SLASH_EST: u32 = 0x5F;
/// The `PART` bone meaning "the effect's origin".
pub const ORIGIN_BONE: i16 = 4095;

/// `AttrEffect::attr` of the `AttrAll` block (every attribute without an
/// entry of its own in `AttrList`).
pub const ATTR_ALL: u32 = u32::MAX;

/// One `EffectAttrCallData`.
#[derive(Debug, Clone, PartialEq)]
pub struct AttrEffect {
    /// The ground attribute, or `ATTR_ALL`.
    pub attr: u32,
    /// `EffectAttrHit_All`, `_Pl`, `_Em`, ...
    pub category: String,
    /// Effect pack name (`core`, an object name) or empty for none.
    pub data: String,
    pub est: u32,
    /// 0 = an effect, 2 = nothing.
    pub kind: u32,
    /// `HitObjName` of `EffectAttrHit_ObjId` entries (object ids such as
    /// `EM0142`, any case).
    pub object: String,
}

/// `EffectAttr.bxm`: call id → per-attribute effects.
#[derive(Debug, Clone, Default)]
pub struct AttrTable {
    pub calls: HashMap<u32, Vec<AttrEffect>>,
}

impl AttrTable {
    pub fn parse(bytes: &[u8]) -> Result<AttrTable> {
        let bxm = Bxm::parse(bytes)?;
        let mut calls = HashMap::new();
        for work in bxm.root.children_named("EffectAttrCallWork") {
            let Some(id) = work.attr("CallId").and_then(|v| v.trim().parse::<u32>().ok()) else { continue };
            let mut list = Vec::new();
            // `AttrAll`: the default for every attribute; `AttrList`: per
            // attribute.
            for (block, all) in [("AttrAll", true), ("AttrList", false)] {
                let Some(attrs) = work.find(block) else { continue };
                for cat_work in attrs.children_named("EffectAttrCallHitCategoryWork") {
                    let attr = if all { ATTR_ALL } else { cat_work.attr("Attr").and_then(|v| v.trim().parse().ok()).unwrap_or(0) };
                    for cat in &cat_work.children {
                        for d in cat.children_named("EffectAttrCallData") {
                            list.push(AttrEffect {
                                attr,
                                category: cat.name.clone(),
                                data: d.attr("DataName").unwrap_or_default().to_string(),
                                est: d.attr("EstId").and_then(|v| v.trim().parse().ok()).unwrap_or(0),
                                kind: d.attr("BehaviorKind").and_then(|v| v.trim().parse().ok()).unwrap_or(2),
                                object: d.attr("HitObjName").unwrap_or_default().to_ascii_lowercase(),
                            });
                        }
                    }
                }
            }
            calls.insert(id, list);
        }
        Ok(AttrTable { calls })
    }

    /// The effect a call makes on the ground of attribute `attr` (`_All`,
    /// an effect): the attribute's own entry, else `AttrAll`'s, else
    /// attribute 0's.
    pub fn ground(&self, call: u32, attr: u32) -> Option<(&str, u32)> {
        let list = self.calls.get(&call)?;
        let pick = |a: u32| list.iter().find(|e| e.attr == a && e.category == "EffectAttrHit_All");
        let e = pick(attr).or_else(|| pick(ATTR_ALL)).or_else(|| pick(0))?;
        (e.kind == 0 && !e.data.is_empty()).then_some((e.data.as_str(), e.est))
    }
}

impl AttrTable {
    /// The effect a call makes on object `object` (`em0142`): its
    /// `EffectAttrHit_ObjId` entry, else `_Em` for enemies (`em*`), else
    /// `_All` (`AttrAll` first, then attribute 0). E.g. call 0 (a blade hit,
    /// `FrameCallBan` 8) → core 15 (red blood spray) on the soldiers`n    /// `EM0142` / `EM0010`, core 19 on the Gekko `EM0030`.
    pub fn object(&self, call: u32, object: &str) -> Option<(&str, u32)> {
        let list = self.calls.get(&call)?;
        let object = object.to_ascii_lowercase();
        let in_attr = |a: u32| list.iter().filter(move |e| e.attr == a);
        let pick = |a: u32| {
            in_attr(a)
                .find(|e| e.category == "EffectAttrHit_ObjId" && e.object == object)
                .or_else(|| in_attr(a).find(|e| e.category == "EffectAttrHit_Em" && object.starts_with("em")))
                .or_else(|| in_attr(a).find(|e| e.category == "EffectAttrHit_All"))
        };
        let e = pick(ATTR_ALL).or_else(|| pick(0))?;
        (e.kind == 0 && !e.data.is_empty()).then_some((e.data.as_str(), e.est))
    }
}

/// An attribute call repeating per its record's `EMIF`.
#[derive(Debug, Clone)]
struct PendingCall {
    call: u32,
    /// The `PART` bone it follows (`ORIGIN_BONE`: `origin`).
    bone: i16,
    origin: Mat4,
    /// Ticks until the next emission.
    wait: f32,
    interval: f32,
    /// Ticks the record still emits.
    left: f32,
}

/// Raiden's effect pack, the attribute table, the calls in progress.
#[derive(Resource, Default)]
pub struct PlayerFx {
    pub pack: Option<PackId>,
    pub core: Option<PackId>,
    pub attrs: AttrTable,
    pending: Vec<PendingCall>,
    /// Effects started (logs / tests).
    pub started: usize,
}

pub struct PlayerFxPlugin;

impl Plugin for PlayerFxPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), setup_player_fx)
            .add_systems(FixedUpdate, player_fx.in_set(GameSet::Objects).after(super::player_tick).before(crate::combat::resolve).run_if(in_state(AppState::InGame)))
            .add_systems(OnExit(AppState::InGame), |mut commands: Commands| commands.remove_resource::<PlayerFx>());
    }
}

/// Loads Raiden's pack (unless the enemies did) and `EffectAttr.bxm`.
fn setup_player_fx(mut commands: Commands, vfs: Res<GameVfs>, fx: Option<ResMut<Effects>>) {
    let Some(mut fx) = fx else { return };
    let pack = match fx.lib.packs.iter().position(|p| p.name == PLAYER_PACK) {
        Some(p) => Some(p),
        None => fx.lib.add_dat(&vfs, PLAYER_PACK).unwrap_or_else(|e| {
            warn!("player effects {PLAYER_PACK}: {e:#}");
            None
        }),
    };
    let core = fx.lib.packs.iter().position(|p| p.name.contains("core"));
    let attrs = load_attrs(&vfs).unwrap_or_else(|e| {
        warn!("EffectAttr.bxm: {e:#}");
        AttrTable::default()
    });
    info!("player effects: pack {pack:?}, {} attribute calls", attrs.calls.len());
    fx.attrs = Some(std::sync::Arc::new(attrs.clone()));
    commands.insert_resource(PlayerFx { pack, core, attrs, ..default() });
}

fn load_attrs(vfs: &GameVfs) -> Result<AttrTable> {
    let bytes = vfs.read("core/coreeff.dat")?;
    let dat = mgrr_formats::dat::Dat::parse(&bytes)?;
    AttrTable::parse(dat.get("EffectAttr.bxm").context("no EffectAttr.bxm in core/coreeff.dat")?)
}

/// Fixed step: the effects Raiden's states started this tick, his motion's
/// `EffectTrack` events, and the attribute calls in progress.
#[allow(clippy::too_many_arguments)]
pub fn player_fx(
    pfx: Option<ResMut<PlayerFx>>,
    fx: Option<ResMut<Effects>>,
    events: Res<PlayerEvents>,
    mut players: Query<(&Animator, &Transform, &mut Controller), With<Player>>,
    world: Option<Res<crate::collision::CollisionWorld>>,
) {
    let (Some(mut pfx), Some(mut fx)) = (pfx, fx) else { return };
    let Ok((anim, tf, mut ctl)) = players.single_mut() else { return };
    let root = tf.to_matrix();
    let Some(pack) = pfx.pack else { return };
    let bone_at = |id: i16| -> Option<Mat4> { anim.bone_world(id).map(|b| root * b) };
    // The motion's `EffectTrack` (`EffDataId` 0x10010: Raiden's pack, e.g. the
    // Zandatsu's 155, the parry flare 206, the QTE landing 333), attached to his
    // bones like the enemies' (`enemy_tick`) and released when the motion changes.
    let fired = std::mem::take(&mut ctl.player.effects_fired);
    let owner = crate::fx::OWNER_PLAYER;
    let mkey = crate::fx::motion_key(&ctl.player);
    fx.release_motion(owner, mkey);
    let mine: Vec<_> = fired.iter().filter(|e| e.data_id == 0x10010).collect();
    if !mine.is_empty() || fx.owns(owner) {
        let attach = crate::fx::attach_of(root, anim);
        if fx.owns(owner) {
            fx.update_attach(owner, attach.clone());
        }
        for es in mine {
            let bone = (es.parts >= 0).then_some(es.parts as i16);
            let frame = bone.and_then(|b| attach.bone(b)).unwrap_or(root);
            let local = Mat4::from_translation(es.offset) * Mat4::from_scale(Vec3::splat(es.scale.max(0.01)));
            let (_, rot, p) = frame.to_scale_rotation_translation();
            let m = Mat4::from_rotation_translation(rot, p) * local;
            let calls = attr_calls(&fx, pack, es.eff_no, m);
            pfx.pending.extend(calls);
            // Raiden's track effects follow his bones whatever their
            // `ControlType`: the Zandatsu's EST 155 (`ControlType` 0, started
            // at frame 0) has records on his right hand (bone 9), head (5)
            // and sword (`0x700`) that start 85..190 frames later at those
            // bones — frozen at frame 0 they flashed where the hand had been.
            // DEVIATION (*inferred*): the exe's meaning of `ControlType` is not
            // traced.
            if fx.spawn_attached(pack, es.eff_no, m, attach.clone(), bone, local, Some(owner)) {
                fx.tag_track(owner, mkey);
                fx.tag_player_time();
                pfx.started += 1;
            }
        }
    }
    let mut starts: Vec<(u32, Mat4)> = Vec::new();
    for ev in &events.fx {
        starts.push((ev.est, event_frame(ev, root, &bone_at, world.as_deref())));
    }
    for (est, m) in starts {
        start(&mut pfx, &mut fx, pack, est, m);
    }
    // The Blade Mode slash (`0x00BD5700`, from the Zangeki cut states): EST
    // `0x5F` = 95 (its `esp02` starts core 339, the slash arcs; a ground call,
    // sparks core 55 on bone 18) at Raiden's position + 1.35 m up + 3 m ahead,
    // turned by `RotZ(line angle + π) · RotY(π)` in his frame; the line angle
    // is `acos` of the screen line's direction, negative when it goes down.
    // DEVIATION (*inferred*): the orange colour set (`PART+0x20`
    // `0x04000000`) is taken for Blade Mode — the owner's footage shows the
    // marks orange; the exe's variant choice is not traced.
    if let Some((p0, p1)) = events.blade_slash {
        let mid = (p0 + p1) * 0.5;
        let d = p1 - mid;
        let mut ang = (d.x / d.length().max(1e-6)).clamp(-1.0, 1.0).acos();
        if p1.y < p0.y {
            ang = -ang;
        }
        let (_, rot, pos) = root.to_scale_rotation_translation();
        let at = pos + rot * Vec3::new(0.0, 1.35, 3.0);
        let r = rot * Quat::from_rotation_y(std::f32::consts::PI) * Quat::from_rotation_z(ang + std::f32::consts::PI);
        let m = Mat4::from_rotation_translation(r, at);
        let calls = attr_calls(&fx, pack, SLASH_EST, m);
        pfx.pending.extend(calls);
        if fx.spawn(pack, SLASH_EST, m) {
            fx.set_last_variant(mgrr_fx::sim::VARIANT_RED);
            fx.tag_player_time();
            pfx.started += 1;
        }
    }
    // Attribute calls: ground effects of the core pack.
    let mut due = Vec::new();
    for c in &mut pfx.pending {
        c.wait -= 1.0;
        c.left -= 1.0;
        if c.wait <= 0.0 {
            let at = if c.bone == ORIGIN_BONE { c.origin } else { bone_at(c.bone).unwrap_or(c.origin) };
            due.push((c.call, at));
            c.wait = if c.interval > 0.0 { c.interval } else { f32::INFINITY };
        }
    }
    pfx.pending.retain(|c| c.left > 0.0 && c.wait.is_finite());
    for (call, at) in due {
        call_ground(&mut pfx, &mut fx, call, at, world.as_deref());
    }
}

/// Where an event's effect starts.
fn event_frame(ev: &FxEvent, root: Mat4, bone_at: &dyn Fn(i16) -> Option<Mat4>, world: Option<&crate::collision::CollisionWorld>) -> Mat4 {
    match ev.at {
        FxAt::Root => root,
        FxAt::Contact(foot) => {
            // The foot on the ground: the lower one (the retail `6001`
            // loop flags both of its footsteps as foot 1).
            let named = if foot == 0 { 0x016 } else { 0x012 };
            let other = if foot == 0 { 0x012 } else { 0x016 };
            let y = |id: i16| bone_at(id).map_or(f32::MAX, |m| m.w_axis.y);
            let id = if y(other) + 0.03 < y(named) { other } else { named };
            let (_, rot, _) = root.to_scale_rotation_translation();
            let p = bone_at(id).map_or(root.w_axis.truncate(), |m| m.w_axis.truncate());
            // On the ground under the foot (the contact point).
            let ground = world.and_then(|w| w.raycast(p + Vec3::Y * 0.3, Vec3::NEG_Y, 1.5)).map_or(p, |h| h.point);
            Mat4::from_rotation_translation(rot, ground)
        }
    }
}

/// Starts EST `est` of Raiden's pack at `m`: its particle records play, its
/// attribute-call records (type 104) queue their ground effects.
fn start(pfx: &mut PlayerFx, fx: &mut Effects, pack: PackId, est: u32, m: Mat4) {
    let calls = attr_calls(fx, pack, est, m);
    if fx.spawn(pack, est, m) {
        pfx.started += 1;
    }
    debug!("player fx EST {est}: {} attribute call(s)", calls.len());
    pfx.pending.extend(calls);
}

/// The attribute-call records (type 104) of EST `est`, started at `m`.
fn attr_calls(fx: &Effects, pack: PackId, est: u32, m: Mat4) -> Vec<PendingCall> {
    fx.lib
        .effect(pack, est)
        .map(|def| {
            def.records
                .iter()
                .filter(|r| r.part.kind == KIND_ATTR_CALL)
                .filter_map(|r| {
                    let call = r.free_work.map(|f| f.shorts[0] as u16 as u32)?;
                    let e = &r.emitter;
                    Some(PendingCall {
                        call,
                        bone: r.part.bone,
                        origin: m,
                        wait: 1.0,
                        interval: e.interval as f32,
                        left: (e.duration.max(1)) as f32,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// One attribute call on the ground at `at` (attribute 0, see the module).
fn call_ground(pfx: &mut PlayerFx, fx: &mut Effects, call: u32, at: Mat4, world: Option<&crate::collision::CollisionWorld>) {
    let Some((data, est)) = pfx.attrs.ground(call, 0).map(|(d, e)| (d.to_string(), e)) else { return };
    let pack = if data == "core" { pfx.core } else { fx.lib.packs.iter().position(|p| p.name.contains(&data)) };
    let Some(pack) = pack else { return };
    let (_, rot, p) = at.to_scale_rotation_translation();
    let ground = world.and_then(|w| w.raycast(p + Vec3::Y * 0.3, Vec3::NEG_Y, 2.0)).map_or(p, |h| h.point);
    if fx.spawn(pack, est, Mat4::from_rotation_translation(rot, ground)) {
        pfx.started += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The retail table: the ground calls of Raiden's dust effects.
    #[test]
    #[ignore]
    fn effect_attr_ground_calls() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("install");
        let bytes = vfs.read("core/coreeff.dat").unwrap();
        let dat = mgrr_formats::dat::Dat::parse(&bytes).unwrap();
        let t = AttrTable::parse(dat.get("EffectAttr.bxm").unwrap()).unwrap();
        assert!(t.calls.len() > 200, "{}", t.calls.len());
        assert_eq!(t.ground(0x7100, 0), Some(("core", 110)));
        assert_eq!(t.ground(0x7101, 0), Some(("core", 118)));
        assert_eq!(t.ground(0x7109, 0), Some(("core", 115)));
        assert_eq!(t.ground(0x7109, 8), Some(("core", 122)));
        // Attribute 1 of 0x7100 is "nothing" (BehaviorKind 2).
        assert_eq!(t.ground(0x7100, 1), None);
    }
}
