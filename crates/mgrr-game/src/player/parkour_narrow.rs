//! Raiden narrow-scaffold states (NarrowScaffold Idle / Run / Walk executes and the
//! Run / Walk enters) and the Overcome states (Bridge, Container, Enemy, Missile).
//!
//! The narrow executes cast four short downward rays ("narrow" collision group)
//! beside Raiden, one per stick direction, and snap him onto the scaffold they hit.
//! Engine calls (ray casts, yaw solves, unit starts, state changes, vtable pushes)
//! are closures or come back as values, as in [`super::parkour_enters`].

use super::parkour_enters::{
    collision_back, collision_off, save_turn, GroundIn, ParkourActor, StateChange,
};
use super::state_slots_b::restore_turn;

type V3 = [f32; 3];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// D3DX `Vec3TransformNormal` with a row-major 4×4 (rotation rows only).
fn transform_normal(v: V3, m: &[f32; 16]) -> V3 {
    [
        v[0] * m[0] + v[1] * m[4] + v[2] * m[8],
        v[0] * m[1] + v[1] * m[5] + v[2] * m[9],
        v[0] * m[2] + v[1] * m[6] + v[2] * m[10],
    ]
}

/// Original: 0x00B81BE0 / 0x00B81DF0 (two identical copies: yaw toward an
/// offset in a frame) -- `p + o` and `p` both go through `m` (rotation, then
/// the translation `+0x30..+0x38`), and the result is the rotation
/// `(0, atan2(dx, dz), 0)` of the step between them, i.e. the heading of `o`
/// in that frame. The narrow-scaffold states pass Raiden's position, the
/// side vector and his matrix.
pub fn yaw_toward_offset(p: V3, o: V3, m: &[f32; 16]) -> V3 {
    let a = transform_normal(add(p, o), m);
    let b = transform_normal(p, m);
    let (ax, az) = (a[0] + m[12], a[2] + m[14]);
    let (bx, bz) = (b[0] + m[12], b[2] + m[14]);
    [0.0, (ax - bx).atan2(az - bz), 0.0]
}

/// The camera-space stick direction the narrow executes test against: left alone
/// when all zero, normalised when its squared length is positive (or NaN), and
/// replaced by +Y when the length test fails (the exe logs an error there).
pub fn narrow_stick(raw: V3) -> V3 {
    if raw == [0.0; 3] {
        return raw;
    }
    let l = dot(raw, raw);
    if (l < 0.0) == (l == 0.0) {
        let n = l.sqrt();
        [raw[0] / n, raw[1] / n, raw[2] / n]
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// Inputs shared by the three narrow executes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NarrowIn {
    /// Actor `+0x40` position.
    pub pos: V3,
    /// `0x00A925A0` forward axis (unscaled; `0x00A8B8A0(s)` is this × s).
    pub fwd: V3,
    /// `0x00A92640` right axis (unscaled; `0x00A8B9B0(s)` is this × s).
    pub right: V3,
    /// Up axis (`0x00A8BAC0(s)` is this × s).
    pub up: V3,
    /// Raw camera-space stick (`0x00B8AE90`), normalised by [`narrow_stick`].
    pub stick: V3,
    /// Actor `+0xD28` (squared stick magnitude).
    pub stick_sq: f32,
    /// Record (`+0x40D4`) `+0x14C`, squared before the compare.
    pub speed_gate: f32,
    /// Pad buttons `DAT_01b7b910`.
    pub pad: u32,
    /// `0x009F8B60()` collision group, shifted into the ray mask.
    pub group: u32,
}

/// One downward probe (`0x0090B490(.., start, end, mask, "narrow")`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub start: V3,
    pub end: V3,
    pub mask: u32,
}

/// The actor fields the narrow executes write.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NarrowMover {
    /// Actor `+0x50` (motion position).
    pub f50: V3,
    /// Actor `+0x94` (yaw from `0x00B81BE0` / `0x00B81DF0`).
    pub yaw94: f32,
}

/// What a narrow execute asks the engine to do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NarrowExec {
    /// `0x008E0B70(0)` / `0x008E0BA0(0)`.
    pub zero_gravity: bool,
    /// `0x00AA9280(unit)` (AnimationMap unit start).
    pub anim_unit: Option<u32>,
    /// `0x00A95FB0(0)`.
    pub reset_motion_param: bool,
    /// `0x00D82510(state, priority)`.
    pub state: Option<StateChange>,
    /// Actor vtable `+0x70` pushes (Run), in call order.
    pub pushes: Vec<V3>,
}

fn ray_mask(group: u32) -> u32 {
    (group << 16) | 0x1A
}

/// The four (gate axis, side) pairs in exe order: +fwd, -fwd, +right, -right.
fn sides(i: &NarrowIn, s: f32) -> [(V3, V3); 4] {
    [
        (i.fwd, scale(i.fwd, s)),
        (scale(i.fwd, -1.0), scale(i.fwd, -s)),
        (i.right, scale(i.right, s)),
        (scale(i.right, -1.0), scale(i.right, -s)),
    ]
}

fn ray(i: &NarrowIn, side: V3, up_off: V3, down: V3) -> Ray {
    let start = add(add(i.pos, side), up_off);
    Ray { start, end: add(start, scale(down, 2.0)), mask: ray_mask(i.group) }
}

/// Original: 0x00BAD100 (NarrowScaffoldIdle execute)
///
/// Below the speed gate the idle unit 0xD6 restarts. Otherwise rays are cast at
/// 0.15 (0.25 with pad 0x4000) beside Raiden; each hit turns him toward that side,
/// steps `+0x50` by side × s and puts its height on the hit. A hit on the fourth ray
/// finishes at once. With no hit a second, 0.05 pass runs; a miss there restarts
/// 0xD6. The finish starts 0xD4 (0xD5 with pad 0x4000) when the first pass's body
/// out-parameter was set, and always resets the motion parameter.
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn narrow_idle_execute(
    i: &NarrowIn,
    m: &mut NarrowMover,
    mut cast: impl FnMut(&Ray, Option<&mut u32>) -> Option<f32>,
    mut yaw: impl FnMut(V3) -> f32,
) -> NarrowExec {
    let mut out = NarrowExec { zero_gravity: true, ..Default::default() };
    let p = i.speed_gate;
    if i.stick_sq <= p * p {
        out.anim_unit = Some(0xD6);
        return out;
    }
    let stick = narrow_stick(i.stick);
    let up_off = scale(i.up, 0.2);
    let down = scale(i.up, -0.2);
    let mut body = 0u32;
    let mut hit = false;
    let mut finish = false;
    let step = |m: &mut NarrowMover, side: V3, s: f32, y: f32, yaw: &mut dyn FnMut(V3) -> f32| {
        m.yaw94 = yaw(side);
        m.f50 = add(m.f50, scale(side, s));
        m.f50[1] = y;
    };
    let s = if i.pad & 0x4000 != 0 { 0.25 } else { 0.15 };
    for (k, (axis, side)) in sides(i, s).into_iter().enumerate() {
        if 0.5 < dot(axis, stick) {
            if let Some(y) = cast(&ray(i, side, up_off, down), Some(&mut body)) {
                step(m, side, s, y, &mut yaw);
                if k == 3 {
                    finish = true;
                    break;
                }
                hit = true;
            }
        }
    }
    if !finish && !hit {
        let mut scratch = 0u32;
        for (k, (axis, side)) in sides(i, 0.05).into_iter().enumerate() {
            if 0.5 < dot(axis, stick) {
                if let Some(y) = cast(&ray(i, side, up_off, down), Some(&mut scratch)) {
                    step(m, side, 0.05, y, &mut yaw);
                    if k == 3 {
                        finish = true;
                        break;
                    }
                    hit = true;
                }
            }
        }
        if !finish && !hit {
            out.anim_unit = Some(0xD6);
            return out;
        }
    }
    if body != 0 {
        out.anim_unit = Some(if i.pad & 0x4000 != 0 { 0xD5 } else { 0xD4 });
    }
    out.reset_motion_param = true;
    out
}

/// Original: 0x00BAE2B0 (NarrowScaffoldIdle exit)
///
/// False when the base exit fails; otherwise the proxy collision flag goes back.
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn narrow_idle_exit(a: &mut ParkourActor, base_ok: bool) -> bool {
    if !base_ok {
        return false;
    }
    collision_back(a);
    true
}

/// What the narrow/overcome enters ask for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NarrowEnter {
    /// `0x00AA3F60(unit)`.
    pub unit: Option<u32>,
    /// `0x00A95FB0(0)`.
    pub reset_motion_param: bool,
}

/// Original: 0x00BAE330 (NarrowScaffoldRun enter)
///
/// First frame: unit 0xD4, collision flag on, `+0x4170` = 1.
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn narrow_run_enter(a: &mut ParkourActor, first_frame: bool) -> NarrowEnter {
    let mut r = NarrowEnter::default();
    if first_frame {
        r.unit = Some(0xD4);
        collision_off(a);
        a.turn.flag_4170 = 1;
    }
    r
}

/// Original: 0x00BAE3E0 (NarrowScaffoldRun execute)
///
/// Below the speed gate: NarrowScaffoldIdle (0x1A, 100). Otherwise rays at 0.15
/// beside Raiden (0.15 up, 0.3 down); every hit pushes the unscaled axis × ±0.05
/// through vtable `+0x70`, and all four rays run.
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn narrow_run_execute(
    i: &NarrowIn,
    mut cast: impl FnMut(&Ray, Option<&mut u32>) -> Option<f32>,
) -> NarrowExec {
    let mut out = NarrowExec { zero_gravity: true, ..Default::default() };
    let p = i.speed_gate;
    if i.stick_sq <= p * p {
        out.state = Some((0x1A, 100));
        return out;
    }
    let stick = narrow_stick(i.stick);
    let up_off = scale(i.up, 0.15);
    let down = scale(i.up, -0.15);
    for (axis, side) in sides(i, 0.15) {
        if 0.5 < dot(axis, stick) && cast(&ray(i, side, up_off, down), None).is_some() {
            out.pushes.push(scale(axis, 0.05));
        }
    }
    out
}

/// Original: 0x00BAEC70 (NarrowScaffoldWalk enter)
///
/// As the Run enter, plus the motion parameter reset.
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn narrow_walk_enter(a: &mut ParkourActor, first_frame: bool) -> NarrowEnter {
    let mut r = NarrowEnter::default();
    if first_frame {
        r.unit = Some(0xD4);
        collision_off(a);
        a.turn.flag_4170 = 1;
        r.reset_motion_param = true;
    }
    r
}

/// Original: 0x00BAED20 (NarrowScaffoldWalk execute)
///
/// Above the speed gate: rays at 0.05 beside Raiden (0.2 up, 0.4 down; the right
/// gates use `>=`); each hit turns him toward that side, steps `+0x50` by
/// side × 0.15 and puts its height on the hit. A fourth-ray hit ends the frame;
/// no hit on rays 1-3 falls back to NarrowScaffoldIdle (0x1A, 100), as does being
/// below the gate.
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn narrow_walk_execute(
    i: &NarrowIn,
    m: &mut NarrowMover,
    mut cast: impl FnMut(&Ray, Option<&mut u32>) -> Option<f32>,
    mut yaw: impl FnMut(V3) -> f32,
) -> NarrowExec {
    let mut out = NarrowExec { zero_gravity: true, ..Default::default() };
    let p = i.speed_gate;
    if p * p >= i.stick_sq {
        out.state = Some((0x1A, 100));
        return out;
    }
    let stick = narrow_stick(i.stick);
    let up_off = scale(i.up, 0.2);
    let down = scale(i.up, -0.2);
    let mut scratch = 0u32;
    let mut hit = false;
    for (k, (axis, side)) in sides(i, 0.05).into_iter().enumerate() {
        let d = dot(axis, stick);
        let open = if k < 2 { 0.5 < d } else { 0.5 <= d };
        if open {
            if let Some(y) = cast(&ray(i, side, up_off, down), Some(&mut scratch)) {
                m.yaw94 = yaw(side);
                m.f50 = add(m.f50, scale(side, 0.15));
                m.f50[1] = y;
                if k == 3 {
                    return out;
                }
                hit = true;
            }
        }
    }
    if !hit {
        out.state = Some((0x1A, 100));
    }
    out
}

/// OvercomeBridge execute inputs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BridgeIn {
    /// Node `+0x30`.
    pub node_30: u32,
    /// `0x00A54A60(node+8)`.
    pub a54a60: bool,
    /// The point `0x00A581B0(&out, 0.3, node +8)` writes: 0.3 m on along the bridge's
    /// path (`enemy::bezier_path::BezierPath::point_at`). It overwrites the record's
    /// `+0xC4` / `+0xC8` the buffer held before; `None` for an empty path (the exe
    /// then pushes a stale word: no push here).
    pub path_point: Option<V3>,
}

/// What the OvercomeBridge execute asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BridgeExec {
    pub zero_gravity: bool,
    /// Actor `+0x8F4` (`0x00A8E960(yaw)`).
    pub yaw8f4: f32,
    /// `0x00A7F600(0xF0033)` followed by the object's vtable `+200(0)`.
    pub notify: Option<u32>,
    /// Actor vtable `+0x6C` push.
    pub push: Option<V3>,
}

/// Original: 0x00BAF730 (OvercomeBridge execute)
///
/// Turns toward the bridge (record `+0xCC` object, `+0x50`) into `+0x8F4`. While
/// node `+0x30` is clear: sends 0xF0033, drops the proxy collision flag when
/// `0x00A54A60` agrees, and pushes through vtable
/// `+0x6C`: the point 0.3 m on along the bridge's path (`0x00A581B0`, given in).
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn overcome_bridge_execute(
    a: &mut ParkourActor,
    i: &BridgeIn,
    yaw_to_target: f32,
) -> BridgeExec {
    let mut out = BridgeExec { zero_gravity: true, yaw8f4: yaw_to_target, ..Default::default() };
    if i.node_30 == 0 {
        out.notify = Some(0xF0033);
        if i.a54a60 && a.turn.proxy_collision != 0 {
            a.turn.proxy_collision = 0;
        }
        out.push = i.path_point;
    }
    out
}

/// The jump setup shared by the container and missile overcomes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OvercomeJump {
    /// `0x00AA3F60(unit)`.
    pub unit: u32,
    /// `0x00A96030(0, x)` blend.
    pub blend: Option<f32>,
    /// `0x00A95FB0(0)`.
    pub reset_motion_param: bool,
    /// Node `+0x30` (jump height).
    pub height: f32,
    /// Node `+0x34`.
    pub f34: f32,
    /// `0x00D83250` launch (missile only).
    pub launch: Option<(f32, f32, f32)>,
}

fn side_unit(right: V3, from: V3, to: V3) -> u32 {
    if dot(right, [to[0] - from[0], to[1] - from[1], to[2] - from[2]]) <= 0.0 {
        0xB7
    } else {
        0xB8
    }
}

/// Original: 0x00BAF9C0 (OvercomeContainer jump setup)
///
/// Unit 0xB7 when the target (record `+0xC4` object `+0x50`) is left of Raiden,
/// else 0xB8; blend 0.5; the height (node `+0x30`, already holding its default) is
/// twice the rise when the target is higher, never below 4.0.
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn overcome_container_jump(pos: V3, right: V3, target: V3, height: f32) -> OvercomeJump {
    let mut h = height;
    if pos[1] < target[1] {
        h = (target[1] - pos[1]) * 2.0;
    }
    if h <= 4.0 {
        h = 4.0;
    }
    OvercomeJump {
        unit: side_unit(right, pos, target),
        blend: Some(0.5),
        reset_motion_param: true,
        height: h,
        f34: 0.0,
        launch: None,
    }
}

/// Original: 0x00BAFC00 (OvercomeContainer enter)
///
/// First frame: collision flag on, turn saved, proxy off (`0x008E6C60(0)`) and the
/// jump setup. Returns `None` on later frames.
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn overcome_container_enter(
    a: &mut ParkourActor,
    first_frame: bool,
    pos: V3,
    right: V3,
    target: V3,
    height: f32,
) -> Option<(bool, OvercomeJump)> {
    if !first_frame {
        return None;
    }
    collision_off(a);
    save_turn(&mut a.turn);
    Some((false, overcome_container_jump(pos, right, target, height)))
}

/// What the overcome exits ask for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OvercomeExit {
    /// `0x008E6C60(1)`.
    pub proxy_on: bool,
    /// `0x00A93820()`.
    pub a93820: bool,
}

/// Original: 0x00BAFCD0 (OvercomeContainer exit)
///
/// Collision flag back, turn restored, proxy on, and `0x00A93820` unless node
/// `+0x24` is 0x1E. False (nothing done) when the base exit fails.
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn overcome_container_exit(
    a: &mut ParkourActor,
    base_ok: bool,
    node_24: u32,
) -> Option<OvercomeExit> {
    if !base_ok {
        return None;
    }
    collision_back(a);
    restore_turn(&mut a.turn);
    Some(OvercomeExit { proxy_on: true, a93820: node_24 != 0x1E })
}

/// The OvercomeEnemy (kind 0x20010) node fields.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EnemyHop {
    pub f40: f32,
    pub f44: f32,
    pub unit: u32,
    pub f30: u32,
    pub f54: u32,
}

/// Original: 0x00BAFDA0 (OvercomeEnemy hop setup)
///
/// Node `+0x40` = 1.0, `+0x44` = 1.6 / record `+0xD4`; unit 0xA8; `+0x30` = 0xAB;
/// `+0x54` = 0; collision flag on.
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn overcome_enemy_hop(a: &mut ParkourActor, rec_d4: f32) -> EnemyHop {
    let r = EnemyHop { f40: 1.0, f44: 1.6 / rec_d4, unit: 0xA8, f30: 0xAB, f54: 0 };
    collision_off(a);
    r
}

/// Original: 0x00BAFE60 (OvercomeEnemy hop post)
///
/// Landing (0x13, 100) once node `+0x4C` is set, node `+0x24` is negative and the
/// landing test passes.
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn overcome_enemy_hop_post(node_4c: u32, node_24: u32, g: &GroundIn) -> Option<StateChange> {
    (node_4c != 0 && node_24 > 0x7FFF_FFFF && g.landing()).then_some((0x13, 100))
}

/// The OvercomeEnemy (kind 0x20030) setup.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EnemyClimb {
    /// `0x00AA3F60(unit)`.
    pub unit: u32,
    /// `0x00A96030(0, x)`.
    pub blend: f32,
    pub reset_motion_param: bool,
    /// `0x008E6C60(0)`.
    pub proxy_off: bool,
    /// Node `+0x58` (`None` = left alone).
    pub f58: Option<f32>,
    /// Node `+0x5C`.
    pub f5c: u32,
}

/// Original: 0x00BAFF00 (OvercomeEnemy climb setup)
///
/// Collision flag on, proxy off, turn saved, node `+0x5C` = 0; unit 0xB5 with blend
/// 0.25 and the motion reset; node `+0x58` = the rise to the enemy's bone 7 when
/// it is above Raiden.
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn overcome_enemy_climb(a: &mut ParkourActor, actor_y: f32, bone7_y: f32) -> EnemyClimb {
    collision_off(a);
    save_turn(&mut a.turn);
    EnemyClimb {
        unit: 0xB5,
        blend: 0.25,
        reset_motion_param: true,
        proxy_off: true,
        f58: (actor_y < bone7_y).then_some(bone7_y - actor_y),
        f5c: 0,
    }
}

/// OvercomeEnemy update inputs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EnemyUpdateIn {
    /// Enemy bone 7 position.
    pub bone_pos: V3,
    /// Enemy bone `+0x90`.
    pub bone_90: f32,
    /// Enemy present.
    pub has_enemy: bool,
    /// Enemy vtable `+0x14C(0x24, actor+0x4F0)`.
    pub enemy_accepts: bool,
    /// Pad `DAT_01b7b914`.
    pub pad: u32,
}

/// What the OvercomeEnemy update asks for, in call order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EnemyUpdate {
    pub yaw8f4: f32,
    /// Vtable `+0x6C(bone pos)` and `+0x88(bone +0x90)`.
    pub follow: Option<(V3, f32)>,
    /// `0x008E6C60(1)`.
    pub proxy_on: bool,
    /// Units started (`0x00AA3F60`), in order.
    pub units: Vec<u32>,
    /// Enemy vtable `+0x150(0x24, ..)` and `0x00B7B380(enemy, pos, 1)`.
    pub enemy_notify: bool,
    pub state: Option<StateChange>,
}

/// Original: 0x00BB0030 (OvercomeEnemy update)
///
/// Turns toward bone 7; once node `+0x5C` is set follows the bone. When 0xB5 ends:
/// `+0x5C` = 1, proxy on, unit 0x56 and the enemy is told. Pad 0x40 advances the
/// playing unit 0x56 → 0x57 → 0x58 → 0x59; when 0x59 ends, Idle (0x11, 100).
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn overcome_enemy_update(
    f5c: &mut u32,
    i: &EnemyUpdateIn,
    yaw_to_bone: f32,
    mut unit_done: impl FnMut(u32) -> bool,
    mut playing: impl FnMut() -> u32,
) -> EnemyUpdate {
    let mut out = EnemyUpdate { yaw8f4: yaw_to_bone, ..Default::default() };
    if *f5c != 0 {
        out.follow = Some((i.bone_pos, i.bone_90));
    }
    if unit_done(0xB5) {
        *f5c = 1;
        out.proxy_on = true;
        out.units.push(0x56);
        if i.has_enemy && i.enemy_accepts {
            out.enemy_notify = true;
        }
    }
    if i.pad & 0x40 != 0 {
        let next = match playing() {
            0x56 => Some(0x57),
            0x57 => Some(0x58),
            0x58 => Some(0x59),
            _ => None,
        };
        out.units.extend(next);
    }
    if unit_done(0x59) {
        out.state = Some((0x11, 100));
    }
    out
}

/// The two OvercomeEnemy kinds (enemy `+0xC30` at record `+0xC0`, `+4`).
pub const ENEMY_HOP: u32 = 0x20010;
pub const ENEMY_CLIMB: u32 = 0x20030;

/// Which setup the OvercomeEnemy enter ran.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EnemySetup {
    Hop(EnemyHop),
    Climb(EnemyClimb),
}

/// Original: 0x00BB0220 (OvercomeEnemy enter)
///
/// First frame: turn saved, `+0x5088` = 1, `+0x4170` = 1, `+0x508C` = 0, node
/// `+0x4B4` = the enemy kind, then the hop (0x20010) or climb (0x20030) setup.
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn overcome_enemy_enter(
    a: &mut ParkourActor,
    first_frame: bool,
    kind: u32,
    rec_d4: f32,
    actor_y: f32,
    bone7_y: f32,
) -> Option<EnemySetup> {
    if !first_frame {
        return None;
    }
    save_turn(&mut a.turn);
    a.f5088 = 1;
    a.turn.flag_4170 = 1;
    a.f508c = 0;
    match kind {
        ENEMY_HOP => Some(EnemySetup::Hop(overcome_enemy_hop(a, rec_d4))),
        ENEMY_CLIMB => Some(EnemySetup::Climb(overcome_enemy_climb(a, actor_y, bone7_y))),
        _ => None,
    }
}

/// Original: 0x00BB0340 (OvercomeEnemy post)
///
/// Only the hop kind has a post (the hop landing test); the base slot 6 runs after.
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn overcome_enemy_post(kind: u32, node_4c: u32, node_24: u32, g: &GroundIn) -> Option<StateChange> {
    if kind == ENEMY_HOP {
        overcome_enemy_hop_post(node_4c, node_24, g)
    } else {
        None
    }
}

/// Original: 0x00BB03A0 (OvercomeEnemy exit)
///
/// Collision flag back, turn restored, `+0x5088` / `+0x508C` / `+0x4170` cleared,
/// proxy on. False when the base exit fails.
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn overcome_enemy_exit(a: &mut ParkourActor, base_ok: bool) -> bool {
    if !base_ok {
        return false;
    }
    collision_back(a);
    restore_turn(&mut a.turn);
    a.f5088 = 0;
    a.f508c = 0;
    a.turn.flag_4170 = 0;
    true
}

/// OvercomeMissile enter inputs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MissileIn {
    pub pos: V3,
    pub right: V3,
    /// Missile position.
    pub missile: V3,
    /// Proxy `+0xFC` / `+0xF4`.
    pub proxy_fc: f32,
    pub proxy_f4: f32,
}

/// The node fields the missile enter writes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MissileNode {
    /// Node `+0x60` (aim point: the missile, 0.5 higher).
    pub aim: V3,
    pub f38: f32,
    pub f3c: f32,
    /// Node `+0x44` (Raiden's start height).
    pub f44: f32,
    pub f4c: u32,
}

/// Original: 0x00BB0460 (OvercomeMissile enter)
///
/// First frame: collision flag on, turn saved; aims 0.5 above the missile; unit
/// 0xB7 (target left) or 0xB8 with the motion reset; launch (6.0, proxy `+0xFC` +
/// 3.0, |proxy `+0xF4`|). The exe also adds an uninitialised stack lane to the aim
/// point's w, which nothing reads; it is dropped here.
#[allow(dead_code)] // tested pure port; narrow/overcome state classes not wired yet
pub fn overcome_missile_enter(
    a: &mut ParkourActor,
    first_frame: bool,
    i: &MissileIn,
) -> Option<(MissileNode, OvercomeJump)> {
    if !first_frame {
        return None;
    }
    collision_off(a);
    save_turn(&mut a.turn);
    let r = i.proxy_fc + 3.0;
    let aim = [i.missile[0], i.missile[1] + 0.5, i.missile[2]];
    let jump = OvercomeJump {
        unit: side_unit(i.right, i.pos, aim),
        blend: None,
        reset_motion_param: true,
        height: 0.0,
        f34: 0.0,
        launch: Some((6.0, r, i.proxy_f4.abs())),
    };
    Some((MissileNode { aim, f38: 0.0, f3c: 0.0, f44: i.pos[1], f4c: 0 }, jump))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaw_toward_offset_reads_the_frame() {
        let mut m = [0.0f32; 16];
        // A frame turned 90° about y (x → -z, z → x) and moved.
        m[2] = -1.0;
        m[5] = 1.0;
        m[8] = 1.0;
        m[15] = 1.0;
        m[12] = 5.0;
        m[14] = -3.0;
        let r = yaw_toward_offset([1.0, 0.0, 2.0], [0.0, 0.0, 1.0], &m);
        assert_eq!(r[0], 0.0);
        assert_eq!(r[2], 0.0);
        assert!((r[1] - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        let r = yaw_toward_offset([0.0; 3], [1.0, 0.0, 0.0], &m);
        assert!((r[1] - std::f32::consts::PI).abs() < 1e-6);
    }

    fn base() -> NarrowIn {
        NarrowIn {
            pos: [1.0, 2.0, 3.0],
            fwd: [0.0, 0.0, 1.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            stick: [0.0, 0.0, 2.0],
            stick_sq: 1.0,
            speed_gate: 0.5,
            pad: 0,
            group: 3,
        }
    }

    fn close(a: V3, b: V3) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6)
    }

    #[test]
    fn stick_normalise_rules() {
        assert_eq!(narrow_stick([0.0; 3]), [0.0; 3]);
        assert!(close(narrow_stick([0.0, 0.0, 2.0]), [0.0, 0.0, 1.0]));
        assert_eq!(narrow_stick([1e-30, 0.0, 0.0]), [0.0, 1.0, 0.0]);
    }

    #[test]
    fn idle_below_gate_restarts_d6() {
        let mut i = base();
        i.stick_sq = 0.25;
        let mut m = NarrowMover::default();
        let r = narrow_idle_execute(&i, &mut m, |_, _| panic!(), |_| 0.0);
        assert_eq!(r.anim_unit, Some(0xD6));
        assert!(!r.reset_motion_param && r.zero_gravity);
    }

    #[test]
    fn idle_forward_hit_steps_s_squared() {
        let i = base();
        let mut m = NarrowMover::default();
        let mut rays = vec![];
        let r = narrow_idle_execute(
            &i,
            &mut m,
            |ray, body| {
                rays.push(*ray);
                *body.unwrap() = 7;
                Some(9.0)
            },
            |side| side[2],
        );
        assert_eq!(rays.len(), 1);
        assert!(close(rays[0].start, [1.0, 2.2, 3.15]));
        assert!(close(rays[0].end, [1.0, 1.8, 3.15]));
        assert_eq!(rays[0].mask, (3 << 16) | 0x1A);
        assert!(close(m.f50, [0.0, 9.0, 0.15 * 0.15]));
        assert!((m.yaw94 - 0.15).abs() < 1e-6);
        assert_eq!(r.anim_unit, Some(0xD4));
        assert!(r.reset_motion_param);
    }

    #[test]
    fn idle_dash_pad_uses_quarter_and_d5() {
        let mut i = base();
        i.pad = 0x4000;
        let mut m = NarrowMover::default();
        let r = narrow_idle_execute(&i, &mut m, |_, b| { *b.unwrap() = 1; Some(0.0) }, |_| 0.0);
        assert!((m.f50[2] - 0.0625).abs() < 1e-6);
        assert_eq!(r.anim_unit, Some(0xD5));
    }

    #[test]
    fn idle_second_pass_and_full_miss() {
        let i = base();
        let mut m = NarrowMover::default();
        let mut n = 0;
        let r = narrow_idle_execute(&i, &mut m, |_, _| { n += 1; (n == 2).then_some(4.0) }, |_| 0.0);
        assert!((m.f50[2] - 0.0025).abs() < 1e-7);
        assert_eq!(r.anim_unit, None); // first-pass body stayed 0
        assert!(r.reset_motion_param);
        let r = narrow_idle_execute(&i, &mut m, |_, _| None, |_| 0.0);
        assert_eq!(r.anim_unit, Some(0xD6));
        assert!(!r.reset_motion_param);
    }

    #[test]
    fn idle_fourth_ray_finishes() {
        let mut i = base();
        i.stick = [-1.0, 0.0, 0.0];
        let mut m = NarrowMover::default();
        let r = narrow_idle_execute(&i, &mut m, |_, _| Some(1.0), |_| 0.0);
        assert!(close(m.f50, [-0.0225, 1.0, 0.0]));
        assert!(r.reset_motion_param);
    }

    #[test]
    fn run_pushes_and_gate() {
        let mut i = base();
        let mut rays = vec![];
        let r = narrow_run_execute(&i, |ray, b| { assert!(b.is_none()); rays.push(*ray); Some(0.0) });
        assert_eq!(r.pushes, vec![[0.0, 0.0, 0.05]]);
        assert!(close(rays[0].start, [1.0, 2.15, 3.15]));
        assert!(close(rays[0].end, [1.0, 1.85, 3.15]));
        assert_eq!(r.state, None);
        i.stick = [0.0, 0.0, -1.0];
        assert_eq!(narrow_run_execute(&i, |_, _| Some(0.0)).pushes, vec![[0.0, 0.0, -0.05]]);
        i.stick_sq = 0.25;
        assert_eq!(narrow_run_execute(&i, |_, _| panic!()).state, Some((0x1A, 100)));
    }

    #[test]
    fn walk_steps_and_fallbacks() {
        let i = base();
        let mut m = NarrowMover::default();
        let r = narrow_walk_execute(&i, &mut m, |_, _| Some(5.0), |_| 1.0);
        assert!(close(m.f50, [0.0, 5.0, 0.05 * 0.15]));
        assert_eq!(r.state, None);
        let r = narrow_walk_execute(&i, &mut m, |_, _| None, |_| 1.0);
        assert_eq!(r.state, Some((0x1A, 100)));
        let mut j = base();
        j.stick_sq = 0.25;
        assert_eq!(narrow_walk_execute(&j, &mut m, |_, _| panic!(), |_| 0.0).state, Some((0x1A, 100)));
    }

    #[test]
    fn walk_right_gate_is_inclusive_and_ray4_ends() {
        let mut i = base();
        // dot(-right, stick) = 0.5 exactly: only the inclusive gate opens.
        i.stick = [-1.0, 0.0, 0.0];
        i.right = [0.5, 0.0, 0.0];
        let mut m = NarrowMover::default();
        let mut n = 0;
        let r = narrow_walk_execute(&i, &mut m, |_, _| { n += 1; Some(0.0) }, |_| 0.0);
        assert_eq!(n, 1);
        assert_eq!(r.state, None);
        assert!((m.f50[0] + 0.025 * 0.15).abs() < 1e-7);
    }

    #[test]
    fn run_and_walk_enters() {
        let mut a = ParkourActor::default();
        let r = narrow_run_enter(&mut a, true);
        assert_eq!(r.unit, Some(0xD4));
        assert_eq!((a.turn.proxy_collision, a.turn.flag_4170), (1, 1));
        assert!(!r.reset_motion_param);
        let mut b = ParkourActor::default();
        assert!(narrow_walk_enter(&mut b, true).reset_motion_param);
        assert_eq!(narrow_walk_enter(&mut b, false), NarrowEnter::default());
        assert!(!narrow_idle_exit(&mut a, false));
        assert!(narrow_idle_exit(&mut a, true));
        assert_eq!(a.turn.proxy_collision, 0);
    }

    #[test]
    fn bridge_execute() {
        let mut a = ParkourActor::default();
        a.turn.proxy_collision = 1;
        let i = BridgeIn { node_30: 0, a54a60: true, path_point: Some([1.0, 2.0, 3.0]) };
        let r = overcome_bridge_execute(&mut a, &i, 0.7);
        assert_eq!(r.notify, Some(0xF0033));
        assert_eq!(r.push, Some([1.0, 2.0, 3.0]));
        assert_eq!(a.turn.proxy_collision, 0);
        assert_eq!(r.yaw8f4, 0.7);
        let r = overcome_bridge_execute(&mut a, &BridgeIn { node_30: 1, ..i }, 0.0);
        assert_eq!((r.notify, r.push), (None, None));
    }

    #[test]
    fn container_jump_height_and_side() {
        let j = overcome_container_jump([0.0; 3], [1.0, 0.0, 0.0], [1.0, 3.0, 0.0], 1.0);
        assert_eq!((j.unit, j.height, j.blend), (0xB8, 6.0, Some(0.5)));
        let j = overcome_container_jump([0.0; 3], [1.0, 0.0, 0.0], [-1.0, 1.0, 0.0], 9.0);
        assert_eq!((j.unit, j.height), (0xB7, 4.0));
        let j = overcome_container_jump([0.0, 5.0, 0.0], [1.0, 0.0, 0.0], [0.0; 3], 9.0);
        assert_eq!(j.height, 9.0);
    }

    #[test]
    fn container_enter_exit() {
        let mut a = ParkourActor::default();
        a.turn.angle = 2.0;
        assert!(overcome_container_enter(&mut a, false, [0.0; 3], [1.0, 0.0, 0.0], [0.0; 3], 0.0).is_none());
        let (proxy, _) = overcome_container_enter(&mut a, true, [0.0; 3], [1.0, 0.0, 0.0], [0.0; 3], 0.0).unwrap();
        assert!(!proxy);
        assert_eq!((a.turn.saved_angle, a.turn.proxy_collision), (2.0, 1));
        assert_eq!(overcome_container_exit(&mut a, false, 0), None);
        assert_eq!(overcome_container_exit(&mut a, true, 0x1E), Some(OvercomeExit { proxy_on: true, a93820: false }));
        assert_eq!(a.turn.proxy_collision, 0);
        assert!(overcome_container_exit(&mut a, true, 0).unwrap().a93820);
    }

    #[test]
    fn enemy_hop_and_post() {
        let mut a = ParkourActor::default();
        let h = overcome_enemy_hop(&mut a, 2.0);
        assert_eq!(h, EnemyHop { f40: 1.0, f44: 0.8, unit: 0xA8, f30: 0xAB, f54: 0 });
        assert_eq!(a.turn.proxy_collision, 1);
        let g = GroundIn { grounded: false, ground_found: true, ground_dist: 0.36, need_height: 0.0 };
        assert_eq!(overcome_enemy_hop_post(1, 0x8000_0000, &g), Some((0x13, 100)));
        assert_eq!(overcome_enemy_hop_post(1, 0x7FFF_FFFF, &g), None);
        assert_eq!(overcome_enemy_hop_post(0, 0x8000_0000, &g), None);
        let far = GroundIn { ground_dist: 0.37, ..g };
        assert_eq!(overcome_enemy_hop_post(1, 0x8000_0000, &far), None);
        assert_eq!(overcome_enemy_post(ENEMY_HOP, 1, 0x8000_0000, &g), Some((0x13, 100)));
        assert_eq!(overcome_enemy_post(ENEMY_CLIMB, 1, 0x8000_0000, &g), None);
    }

    #[test]
    fn enemy_climb_setup() {
        let mut a = ParkourActor::default();
        let c = overcome_enemy_climb(&mut a, 1.0, 3.5);
        assert_eq!((c.unit, c.blend, c.f58, c.f5c), (0xB5, 0.25, Some(2.5), 0));
        assert!(c.proxy_off && c.reset_motion_param);
        assert_eq!(overcome_enemy_climb(&mut a, 4.0, 3.5).f58, None);
    }

    #[test]
    fn enemy_update_sequence() {
        let i = EnemyUpdateIn { bone_pos: [1.0, 2.0, 3.0], bone_90: 0.5, has_enemy: true, enemy_accepts: true, pad: 0x40 };
        let mut f5c = 0;
        let r = overcome_enemy_update(&mut f5c, &i, 0.3, |u| u == 0xB5, || 0x56);
        assert_eq!(f5c, 1);
        assert_eq!(r.follow, None);
        assert_eq!(r.units, vec![0x56, 0x57]);
        assert!(r.proxy_on && r.enemy_notify);
        let r = overcome_enemy_update(&mut f5c, &i, 0.3, |u| u == 0x59, || 0x58);
        assert_eq!(r.follow, Some(([1.0, 2.0, 3.0], 0.5)));
        assert_eq!(r.units, vec![0x59]);
        assert_eq!(r.state, Some((0x11, 100)));
        let r = overcome_enemy_update(&mut f5c, &EnemyUpdateIn { pad: 0, ..i }, 0.0, |_| false, || 0x56);
        assert!(r.units.is_empty());
        let r = overcome_enemy_update(&mut f5c, &i, 0.0, |_| false, || 0x59);
        assert!(r.units.is_empty());
    }

    #[test]
    fn enemy_enter_exit() {
        let mut a = ParkourActor::default();
        assert!(overcome_enemy_enter(&mut a, false, ENEMY_HOP, 1.0, 0.0, 0.0).is_none());
        assert!(matches!(overcome_enemy_enter(&mut a, true, ENEMY_HOP, 1.6, 0.0, 0.0), Some(EnemySetup::Hop(h)) if h.f44 == 1.0));
        assert_eq!((a.f5088, a.turn.flag_4170, a.f508c), (1, 1, 0));
        assert!(matches!(overcome_enemy_enter(&mut a, true, ENEMY_CLIMB, 1.0, 0.0, 1.0), Some(EnemySetup::Climb(_))));
        assert!(overcome_enemy_enter(&mut a, true, 0x20020, 1.0, 0.0, 0.0).is_none());
        assert!(!overcome_enemy_exit(&mut a, false));
        assert!(overcome_enemy_exit(&mut a, true));
        assert_eq!((a.f5088, a.f508c, a.turn.flag_4170, a.turn.proxy_collision), (0, 0, 0, 0));
    }

    #[test]
    fn missile_enter() {
        let mut a = ParkourActor::default();
        let i = MissileIn { pos: [0.0, 1.0, 0.0], right: [1.0, 0.0, 0.0], missile: [2.0, 4.0, 5.0], proxy_fc: 1.5, proxy_f4: -9.8 };
        assert!(overcome_missile_enter(&mut a, false, &i).is_none());
        let (n, j) = overcome_missile_enter(&mut a, true, &i).unwrap();
        assert_eq!(n.aim, [2.0, 4.5, 5.0]);
        assert_eq!((n.f38, n.f3c, n.f44, n.f4c), (0.0, 0.0, 1.0, 0));
        assert_eq!(j.unit, 0xB8);
        assert_eq!(j.launch, Some((6.0, 4.5, 9.8)));
        assert!(j.reset_motion_param);
        assert_eq!(a.turn.proxy_collision, 1);
        let (_, j) = overcome_missile_enter(&mut a, true, &MissileIn { missile: [-2.0, 0.0, 0.0], ..i }).unwrap();
        assert_eq!(j.unit, 0xB7);
    }
}
