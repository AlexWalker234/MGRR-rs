//! Raiden parkour post-execute slots (`0x00BC93E0`–`0x00BCCB70`): AnyDiveRoll,
//! AnyHighOverJump, AnySliding / AvoidSliding, DownwardCliffOverJump, OvercomeBridge
//! (enter + post), OvercomeContainer, OvercomeEnemy, OvercomeMissile, QuickDash
//! (execute + post) and TwoStageJump.
//!
//! Engine calls come back as values: `ended(id)` is `0x00A94DB0(id)` (motion of map
//! id finished), `end_check()` is `0x00BB90C0(owner, node)` returning nonzero, and
//! the requests (`0x00BB8D00` dash / idle, `0x00BB8AE0` parkour kind, `0x00D82510`
//! state, `0x008E0C00(actor+0x560)` velocity) are collected in [`PostOut`]. The
//! shared tail calls (`0x00D822A0` / `0x00D82260` / `0x00D82220`) are the caller's.

use super::parkour_enters::{collision_back, collision_off, save_turn, GroundIn, ParkourActor, StateChange};

const DEG: f32 = 0.017453292;

type V3 = [f32; 3];

/// The requests a post slot makes, in the exe's order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PostOut {
    /// Units started with `0x00AA3F60(id)`; `true` = root flag 0x80 set on it
    /// (`0x00A96070(h, 0x80, 1)`).
    pub units: Vec<(u32, bool)>,
    /// `0x00D82510(state, priority)`.
    pub states: Vec<StateChange>,
    /// `0x00BB8D00(owner, node, priority, 0, 1)` (dash / idle).
    pub dash: Option<u32>,
    /// `0x00BB8AE0(owner, node, priority)` (the parkour kind's state).
    pub parkour: Option<u32>,
    /// `0x008E0C00(actor+0x560)` (velocity set from `+0x560`).
    pub velocity: bool,
}

/// Original: 0x00BC93E0 (AnyDiveRoll post)
///
/// At the unit's end (`0x00A94CE0(0)`): dash / idle at 25, and FreeFall (0xE, 100)
/// when ungrounded with no ground within `kNeedHeightFreeFall`.
#[allow(dead_code)] // tested pure port; parkour post slots not wired (controller runs its own parkour states)
pub fn any_dive_roll_post(unit_ended: bool, g: &GroundIn) -> PostOut {
    let mut out = PostOut::default();
    if unit_ended {
        out.dash = Some(25);
        if g.falling() {
            out.states.push((0xE, 100));
        }
    }
    out
}

/// Original: 0x00BC94A0 (AnyHighOverJump post)
///
/// 0xB3 or 0xB4 ends → 0xB5 with root flag 0x80. With may-land (node `+0x40`) the
/// owner's `+0x30` is set and the Landing test (ground ≤ 0.36 or grounded) requests
/// Landing (0x13, 100). When 0xB5 ends and the end check returns nonzero, the
/// velocity comes from `+0x560`.
#[allow(dead_code)] // tested pure port; parkour post slots not wired (controller runs its own parkour states)
pub fn any_high_over_jump_post(
    may_land: bool,
    owner_30: &mut u32,
    g: &GroundIn,
    mut ended: impl FnMut(u32) -> bool,
    end_check: impl FnOnce() -> bool,
) -> PostOut {
    let mut out = PostOut::default();
    if ended(0xB3) || ended(0xB4) {
        out.units.push((0xB5, true));
    }
    if may_land {
        *owner_30 = 1;
        if g.landing() {
            out.states.push((0x13, 100));
        }
    }
    if ended(0xB5) && end_check() {
        out.velocity = true;
    }
    out
}

/// Original: 0x00BC95C0 (AnySliding post), 0x00BC9860 (AvoidSliding post)
///
/// The two are the same code. At the unit's end dash / idle (25); independently of
/// that, FreeFall (0xE, 100) when ungrounded, no ground within
/// `kNeedHeightFreeFall` and the ledge record `+0x4260` is valid.
#[allow(dead_code)] // tested pure port; parkour post slots not wired (controller runs its own parkour states)
pub fn sliding_post(unit_ended: bool, ledge_valid: bool, g: &GroundIn) -> PostOut {
    let mut out = PostOut::default();
    if unit_ended {
        out.dash = Some(25);
    }
    if g.falling() && ledge_valid {
        out.states.push((0xE, 100));
    }
    out
}

/// DownwardCliffOverJump node fields the post touches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CliffPostNode {
    /// `+0x40` may-land.
    pub may_land: u32,
    /// `+0x44` (0xD1 started once).
    pub f44: u32,
    /// `+0x50` current unit.
    pub unit: u32,
    /// `+0x54` (the 0x33 / 0x34 variant).
    pub f54: u32,
}

/// Original: 0x00BCA480 (DownwardCliffOverJump post)
///
/// Without `+0x54`: 0xCF ends → 0xD0 (`+0x50`, root flag 0x80); 0xD0 ends with
/// `+0x44` clear → `+0x44` = 1 and 0xD1 (root flag 0x80); with may-land the turn
/// rate / angle come from the record `+0x168` / `+0x16C` (degrees), extra 0, the
/// stick-yaw update (`0x00B8AF00`, reported as `true` in the second value) and the
/// Landing test → Landing (0x13, 75). With `+0x54`: 0x33 or 0x34 ends → end check;
/// a zero result sets the velocity from `+0x560`.
#[allow(dead_code)] // tested pure port; parkour post slots not wired (controller runs its own parkour states)
pub fn downward_cliff_post(
    n: &mut CliffPostNode,
    a: &mut ParkourActor,
    rec_168: f32,
    rec_16c: f32,
    g: &GroundIn,
    mut ended: impl FnMut(u32) -> bool,
    end_check: impl FnOnce() -> bool,
) -> (PostOut, bool) {
    let mut out = PostOut::default();
    let mut stick_yaw = false;
    if n.f54 == 0 {
        if ended(0xCF) {
            n.unit = 0xD0;
            out.units.push((0xD0, true));
        }
        if ended(0xD0) && n.f44 == 0 {
            n.f44 = 1;
            out.units.push((0xD1, true));
        }
        if n.may_land != 0 {
            a.turn.rate = rec_168;
            a.turn.angle = rec_16c * DEG;
            a.turn.extra = 0.0;
            stick_yaw = true;
            if g.landing() {
                out.states.push((0x13, 75));
            }
        }
    } else if (ended(0x33) || ended(0x34)) && !end_check() {
        out.velocity = true;
    }
    (out, stick_yaw)
}

/// What the OvercomeBridge enter asks for (first frame only).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BridgeEnter {
    /// Actor `+0x416C` = 1.
    pub f416c: u32,
    /// Node `+0x34`: unit 0xDA, started with `0x00AA4080(.., 0.2 blend, ..)`.
    pub unit: u32,
    pub blend: f32,
    /// `0x00A96030(0, 1.6)` then `0x00A95FB0(0)`.
    pub start_speed: f32,
    /// Node `+0x40..+0x4C`: the actor position `+0x40..+0x4C`.
    pub start: [f32; 4],
    /// The path points handed to `0x00A5E090` (node `+0x50`).
    pub path: [V3; 4],
    /// `DAT_01BEA070 |= mask`.
    pub global_070_or: u32,
    /// Object 0xF0035 `vtable +0x304(0, "front")`, object 0x40001 `vtable +4`,
    /// `0x00AC4F70()`.
    pub objects_told: bool,
    /// `0x00A96030(0, speed)`: (`0x00A95680(0)` − `0x00A958C0(0)`) over the same
    /// difference, both read after the path set-up.
    pub motion_speed: f32,
    /// Actor `+0xB74` = 1.
    pub fb74: u32,
    /// `0x00A94BC0(layer, 0)` in this order.
    pub layers_off: [u32; 3],
}

/// Original: 0x00BCB190 (OvercomeBridge enter)
///
/// When node `+0x20` is clear: collision off, `+0x416C` = 1, turn saved, node
/// `+0x30` = 0, unit 0xDA (blend 0.2, speed 1.6), the start position kept, the
/// four-point path (start; 30 % and 60 % of the way to the bridge point in x / z at
/// the bridge point's y + 9; the bridge point), `DAT_01BEA070 |= 0x80000`, the
/// objects told, the motion speed from the two motion-frame reads, drawn
/// (`+0xB74`), layers 4, 3, 2 off. `motion_frames` is (`0x00A95680(0)`,
/// `0x00A958C0(0)`); the exe reads both pairs back to back.
#[allow(dead_code)] // tested pure port; parkour post slots not wired (controller runs its own parkour states)
pub fn overcome_bridge_enter(
    node_20: u32,
    node_30: &mut u32,
    a: &mut ParkourActor,
    pos: [f32; 4],
    bridge: V3,
    motion_frames: (f32, f32),
) -> Option<BridgeEnter> {
    if node_20 != 0 {
        return None;
    }
    collision_off(a);
    save_turn(&mut a.turn);
    *node_30 = 0;
    let lerp = |t: f32| [(bridge[0] - pos[0]) * t + pos[0], 9.0 + bridge[1], (bridge[2] - pos[2]) * t + pos[2]];
    let d = motion_frames.0 - motion_frames.1;
    Some(BridgeEnter {
        f416c: 1,
        unit: 0xDA,
        blend: 0.2,
        start_speed: 1.6,
        start: pos,
        path: [[pos[0], pos[1], pos[2]], lerp(0.3), lerp(0.6), bridge],
        global_070_or: 0x80000,
        objects_told: true,
        motion_speed: d / d,
        fb74: 1,
        layers_off: [4, 3, 2],
    })
}

/// OvercomeBridge node fields the post touches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BridgePostNode {
    /// `+0x30` landed.
    pub landed: u32,
    /// `+0x34` current unit.
    pub unit: u32,
    /// `+0x38` the pad-bit counter.
    pub counter: f32,
}

/// OvercomeBridge post inputs that are not unit queries.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BridgePostIn {
    /// `0x00A54A60(node+8)` (the path's end).
    pub path_end: bool,
    pub ground: GroundIn,
    /// `0x00A95630(0xDB, 30)`.
    pub db_frame30: bool,
    /// `0x00A95200(0xDB, frames(0xDB) − 30)` (`0x00A95840`).
    pub db_near_end: bool,
    /// `0x00A95630(0xD8, 90)`.
    pub d8_frame90: bool,
    /// `0x00A95270(0xD8, 90)`.
    pub d8_past90: bool,
    /// `DAT_01B7B914 & 0x80`.
    pub pad_80: bool,
    /// `0x00A93060()`.
    pub dt: f32,
    /// Actor `vtable +0x3EC()` nonzero.
    pub free_run: bool,
    /// Actor `+0xD28` (stick squared).
    pub stick_sq: f32,
    /// Record `+0x14C` (`kLowerLimitOfWalk`).
    pub walk_limit: f32,
}

/// What the OvercomeBridge post asks for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BridgePost {
    /// 0xD8 ended: the three `0x20190` objects (`0x004FEDE0` 2 / 4 / 6), object
    /// 0xF0035's "_hide" meshes hidden and "_appear" shown, flags `0x11B` = 1 /
    /// `0x114` = 0 (`0x00C14BB0 → +0x58`).
    pub bridge_swap: bool,
    /// `DAT_01BEA090 &= !mask`.
    pub global_090_clear: u32,
    /// `DAT_01BEA090 |= mask`.
    pub global_090_set: u32,
    /// `0x00C420C0(80.0)` (the short-counter branch).
    pub c420c0: Option<f32>,
    /// `0x00AA3F60(id)` calls.
    pub units: Vec<u32>,
    /// `0x00DDA360(0, a, b, frames)` rumbles.
    pub rumbles: Vec<(f32, f32, u32)>,
    /// The "BridgeRun" set-up near 0xDB's end (blend sets, camera / object set-up
    /// −278..−262, effect `DAT_01641BDC`, flag 0x11C, `0x00DFFCD0(0, 10)`).
    pub run_setup: bool,
    /// Actor `+0x53E0` (float).
    pub f53e0: Option<f32>,
    /// Actor `+0xB74`.
    pub fb74: Option<u32>,
    pub state: Option<StateChange>,
    /// The landed set-up: path follow `0x00A581B0(0.3)` moved through `vtable +0x6C`,
    /// layers 9 / 8 off, `0x00E01D00(10)`, flags 0x100 / 0x11C, velocities zeroed
    /// (`vtable +0xD0 / +0xD4 / +200`), object 0xF0034, 0x40001 plays 0xA102, nearby
    /// 0xE0084..0xE0086 within 280 removed.
    pub landed_setup: bool,
    /// The rotation set through `vtable +0x88`.
    pub rotation: Option<V3>,
}

/// Original: 0x00BCB5B0 (OvercomeBridge post)
///
/// The state flow: 0xDA ends → collision back; on the path's end collision back
/// while not landed and the Landing test sets landed; 0xD8 ends → the bridge swap,
/// `DAT_01BEA090 &= ~0x20000`, counter > 3 → 0xDB, else 0xDC (collision back,
/// `0x00C420C0(80)`); 0xDB frame 30 rumble (2, 2, 15); 0xDB ended or within its last
/// 30 frames → the run set-up, `+0x53E0` = 1.0, `+0xB74` = 1 and Idle (0x11) or,
/// in free run with the stick past `kLowerLimitOfWalk`, Dash (10), at 100. Once
/// landed outside 0xD8 / 0xDB / 0xDC: the landed set-up, 0xD8 with collision off
/// and rotation (0, π/2, 0); in 0xD8 frame 90 rumble (0.6, 0.6, 90), and past it
/// the counter += 60 × dt while pad bit 0x80 is held and `DAT_01BEA090 |= 0x20000`.
/// PARTIAL: the engine blocks (`bridge_swap`, `run_setup`, `landed_setup`) are
/// reported, not ported.
#[allow(dead_code)] // tested pure port; parkour post slots not wired (controller runs its own parkour states)
pub fn overcome_bridge_post(
    n: &mut BridgePostNode,
    a: &mut ParkourActor,
    i: &BridgePostIn,
    mut ended: impl FnMut(u32) -> bool,
) -> BridgePost {
    let mut out = BridgePost::default();
    if n.unit == 0xDA && ended(0xDA) {
        collision_back(a);
    }
    if i.path_end {
        if n.landed == 0 {
            collision_back(a);
        }
        if i.ground.landing() {
            n.landed = 1;
        }
    }
    if ended(0xD8) {
        out.bridge_swap = true;
        out.global_090_clear = 0x20000;
        if 3.0 < n.counter {
            n.unit = 0xDB;
        } else {
            n.unit = 0xDC;
            collision_back(a);
            out.c420c0 = Some(80.0);
        }
        out.units.push(n.unit);
    }
    if i.db_frame30 {
        out.rumbles.push((2.0, 2.0, 0xF));
    }
    if ended(0xDB) || i.db_near_end {
        out.run_setup = true;
        out.f53e0 = Some(1.0);
        out.fb74 = Some(1);
        let dash = i.free_run && i.walk_limit * i.walk_limit < i.stick_sq;
        out.state = Some((if dash { 10 } else { 0x11 }, 100));
    }
    if n.landed != 0 {
        if !matches!(n.unit, 0xD8 | 0xDB | 0xDC) {
            out.landed_setup = true;
            n.unit = 0xD8;
            out.units.push(0xD8);
            collision_off(a);
            out.rotation = Some([0.0, 1.5707964, 0.0]);
        }
        if n.unit == 0xD8 {
            if i.d8_frame90 {
                out.rumbles.push((0.6, 0.6, 0x5A));
            }
            if i.d8_past90 {
                if i.pad_80 {
                    n.counter += i.dt * 60.0;
                }
                out.global_090_set = 0x20000;
            }
        }
    }
    out
}

/// What the OvercomeContainer post does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContainerNext {
    /// Nothing this frame.
    Wait,
    /// The next container was found → `0x00BAF9C0` again.
    Jump,
    /// None → `0x00BB91F0` (the early end).
    EarlyEnd,
}

/// Original: 0x00BCC000 (OvercomeContainer post)
///
/// 0xB7, 0xB8 or 0xB5 ends → node `+0x34` = 1. While set, the container query
/// (`0x00C1BD10 → vtable +4(.., actor, 0, 30.0, 0)`) is stored in the owner
/// `+0xC4..+0xCC`; its middle word with either outer word set is a hit (jump
/// again), anything else ends early.
#[allow(dead_code)] // tested pure port; parkour post slots not wired (controller runs its own parkour states)
pub fn overcome_container_post(
    node_34: &mut u32,
    owner_c4: &mut [u32; 3],
    mut ended: impl FnMut(u32) -> bool,
    query_30m: impl FnOnce() -> [u32; 3],
) -> ContainerNext {
    if ended(0xB7) || ended(0xB8) || ended(0xB5) {
        *node_34 = 1;
    }
    if *node_34 == 0 {
        return ContainerNext::Wait;
    }
    *owner_c4 = query_30m();
    if owner_c4[1] != 0 && (owner_c4[0] != 0 || owner_c4[2] != 0) {
        ContainerNext::Jump
    } else {
        ContainerNext::EarlyEnd
    }
}

/// OvercomeEnemy hop node fields the post touches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EnemyPostNode {
    /// `+0x30` the hop unit.
    pub unit: u32,
    /// `+0x48`.
    pub f48: u32,
    /// `+0x4C`.
    pub f4c: u32,
}

/// Original: 0x00BCC150 (OvercomeEnemy hop post)
///
/// With `+0x48`, when the unit `+0x30` ends: `+0x4C` = 1 and the end check; a zero
/// result sets the velocity from `+0x560`. No tail call.
#[allow(dead_code)] // tested pure port; parkour post slots not wired (controller runs its own parkour states)
pub fn overcome_enemy_hop_post(
    n: &mut EnemyPostNode,
    mut ended: impl FnMut(u32) -> bool,
    end_check: impl FnOnce() -> bool,
) -> PostOut {
    let mut out = PostOut::default();
    if n.f48 != 0 && ended(n.unit) {
        n.f4c = 1;
        if !end_check() {
            out.velocity = true;
        }
    }
    out
}

/// Which OvercomeEnemy post body runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyPost {
    /// Kind 0x20010 → `0x00BCC150` ([`overcome_enemy_hop_post`]).
    Hop,
    /// Kind 0x20030 → `0x00BB0030` (`parkour_narrow::overcome_enemy_update`).
    Update,
    /// Neither; only the tail.
    None,
}

/// Original: 0x00BCC1F0 (OvercomeEnemy post)
///
/// Dispatches on the enemy's kind (handle object `+0x4B4`); the tail
/// `0x00D822A0` runs in every case.
#[allow(dead_code)] // tested pure port; parkour post slots not wired (controller runs its own parkour states)
pub fn overcome_enemy_post(kind: u32) -> EnemyPost {
    match kind {
        0x20010 => EnemyPost::Hop,
        0x20030 => EnemyPost::Update,
        _ => EnemyPost::None,
    }
}

/// Original: 0x00BCC260 (OvercomeMissile post)
///
/// 0xB7 or 0xB8 ends → node `+0x74` = 1. With may-land (node `+0x40`): owner
/// `+0x30` = 1 and the Landing test → Landing (0x13, 100), plus the missile state
/// (0x20, 150) when the parkour kind (`0x00B8B610`) is 0x16. With `+0x74`: a
/// nonzero end check sets the velocity from `+0x560`, plus the same missile state.
#[allow(dead_code)] // tested pure port; parkour post slots not wired (controller runs its own parkour states)
pub fn overcome_missile_post(
    may_land: bool,
    node_74: &mut u32,
    owner_30: &mut u32,
    g: &GroundIn,
    parkour_kind: u32,
    mut ended: impl FnMut(u32) -> bool,
    end_check: impl FnOnce() -> bool,
) -> PostOut {
    let mut out = PostOut::default();
    if ended(0xB7) || ended(0xB8) {
        *node_74 = 1;
    }
    if may_land {
        *owner_30 = 1;
        if g.landing() {
            out.states.push((0x13, 100));
            if parkour_kind == 0x16 {
                out.states.push((0x20, 150));
            }
        }
    }
    if *node_74 != 0 && end_check() {
        out.velocity = true;
        if parkour_kind == 0x16 {
            out.states.push((0x20, 150));
        }
    }
    out
}

/// Original: 0x00BCC3A0 (QuickDash execute)
///
/// Velocities zeroed (`0x008E0B70(0)` / `0x008E0BA0(0)`, the caller's), turn rate
/// 0.3, angle 30° (0.5235988), extra 0, the stick-yaw update (the caller's),
/// FreeFall (0xE, 100) when ungrounded with no ground within
/// `kNeedHeightFreeFall`, then the parkour kind's state at 100. Tail `0x00D82260`.
#[allow(dead_code)] // tested pure port; parkour post slots not wired (controller runs its own parkour states)
pub fn quick_dash_execute(a: &mut ParkourActor, g: &GroundIn) -> PostOut {
    a.turn.rate = 0.3;
    a.turn.angle = 0.5235988;
    a.turn.extra = 0.0;
    let mut out = PostOut { parkour: Some(100), ..Default::default() };
    if g.falling() {
        out.states.push((0xE, 100));
    }
    out
}

/// QuickDash post inputs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct QuickDashIn {
    /// Actor `+0xD28` (stick squared).
    pub stick_sq: f32,
    /// Record `+0x14C` (`kLowerLimitOfWalk`).
    pub walk_limit: f32,
    /// Actor `+0xCF8` (pad held).
    pub pad: u32,
    /// Actor `+0xE48` (the free-run button mask).
    pub free_run_mask: u32,
    /// `0x00A95630(0x39, 20)`.
    pub frame20: bool,
}

/// Original: 0x00BCC490 (QuickDash post)
///
/// Stick past `kLowerLimitOfWalk` with the free-run button held: 0x39 at frame 20
/// or ended → dash (100). Otherwise 0x39 ended → actor `+0x5080` = 1.
#[allow(dead_code)] // tested pure port; parkour post slots not wired (controller runs its own parkour states)
pub fn quick_dash_post(i: &QuickDashIn, f5080: &mut u32, mut ended: impl FnMut(u32) -> bool) -> PostOut {
    let mut out = PostOut::default();
    if i.walk_limit * i.walk_limit < i.stick_sq && i.pad & i.free_run_mask != 0 {
        if i.frame20 || ended(0x39) {
            out.dash = Some(100);
        }
    } else if ended(0x39) {
        *f5080 = 1;
    }
    out
}

/// Original: 0x00BCCB70 (TwoStageJump post)
///
/// 0xBA ends → 0xBB (and nothing else). 0xBB ends → the parkour kind's state at
/// 100; with no request pending (node `+0x24` negative) a nonzero end check sets
/// the velocity from `+0x560`.
#[allow(dead_code)] // tested pure port; parkour post slots not wired (controller runs its own parkour states)
pub fn two_stage_jump_post(
    node_24: impl FnOnce() -> u32,
    mut ended: impl FnMut(u32) -> bool,
    end_check: impl FnOnce() -> bool,
) -> PostOut {
    let mut out = PostOut::default();
    if ended(0xBA) {
        out.units.push((0xBB, false));
        return out;
    }
    if ended(0xBB) {
        out.parkour = Some(100);
        if 0x7FFF_FFFF < node_24() && end_check() {
            out.velocity = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const AIR: GroundIn = GroundIn { grounded: false, ground_found: false, ground_dist: 0.0, need_height: 1.0 };
    const NEAR: GroundIn = GroundIn { grounded: false, ground_found: true, ground_dist: 0.3, need_height: 1.0 };

    #[test]
    fn dive_roll_post() {
        assert_eq!(any_dive_roll_post(false, &AIR), PostOut::default());
        let r = any_dive_roll_post(true, &AIR);
        assert_eq!((r.dash, r.states), (Some(25), vec![(0xE, 100)]));
        assert!(any_dive_roll_post(true, &NEAR).states.is_empty());
    }

    #[test]
    fn high_over_post() {
        let mut o30 = 0;
        let r = any_high_over_jump_post(true, &mut o30, &NEAR, |u| u == 0xB4 || u == 0xB5, || true);
        assert_eq!(r.units, vec![(0xB5, true)]);
        assert_eq!(r.states, vec![(0x13, 100)]);
        assert!(r.velocity);
        assert_eq!(o30, 1);
        let mut o30 = 0;
        let r = any_high_over_jump_post(false, &mut o30, &NEAR, |u| u == 0xB5, || false);
        assert!(!r.velocity && r.states.is_empty() && o30 == 0);
    }

    #[test]
    fn sliding_posts() {
        let r = sliding_post(false, true, &AIR);
        assert_eq!((r.dash, r.states), (None, vec![(0xE, 100)]));
        let r = sliding_post(true, false, &AIR);
        assert_eq!((r.dash, r.states), (Some(25), vec![]));
    }

    #[test]
    fn cliff_post() {
        let mut a = ParkourActor::default();
        let mut n = CliffPostNode { may_land: 1, ..Default::default() };
        let (r, yaw) = downward_cliff_post(&mut n, &mut a, 0.5, 30.0, &NEAR, |u| u == 0xCF || u == 0xD0, || true);
        assert_eq!(r.units, vec![(0xD0, true), (0xD1, true)]);
        assert_eq!(r.states, vec![(0x13, 75)]);
        assert!(yaw);
        assert_eq!((n.unit, n.f44), (0xD0, 1));
        assert_eq!(a.turn.rate, 0.5);
        assert!((a.turn.angle - 0.5235988).abs() < 1e-6);
        let mut n = CliffPostNode { f54: 1, ..Default::default() };
        let (r, _) = downward_cliff_post(&mut n, &mut a, 0.0, 0.0, &AIR, |u| u == 0x34, || false);
        assert!(r.velocity);
        let (r, _) = downward_cliff_post(&mut n, &mut a, 0.0, 0.0, &AIR, |u| u == 0x34, || true);
        assert!(!r.velocity);
    }

    #[test]
    fn bridge_enter() {
        let mut a = ParkourActor::default();
        a.turn.rate = 2.0;
        let mut n30 = 5;
        let e = overcome_bridge_enter(0, &mut n30, &mut a, [0.0, 1.0, 0.0, 1.0], [10.0, 2.0, 20.0], (40.0, 10.0)).unwrap();
        assert_eq!(e.path[0], [0.0, 1.0, 0.0]);
        assert_eq!(e.path[1], [3.0, 11.0, 6.0]);
        assert_eq!(e.path[2], [6.0, 11.0, 12.0]);
        assert_eq!(e.path[3], [10.0, 2.0, 20.0]);
        assert_eq!((e.unit, e.blend, e.start_speed, e.motion_speed), (0xDA, 0.2, 1.6, 1.0));
        assert_eq!((e.global_070_or, e.layers_off, e.f416c, e.fb74), (0x80000, [4, 3, 2], 1, 1));
        assert_eq!((n30, a.turn.proxy_collision, a.turn.saved_rate), (0, 1, 2.0));
        assert!(overcome_bridge_enter(1, &mut n30, &mut a, [0.0; 4], [0.0; 3], (1.0, 0.0)).is_none());
    }

    #[test]
    fn bridge_post() {
        let mut a = ParkourActor::default();
        a.turn.proxy_collision = 1;
        // Path end with ground near: collision back, landed -> the landed set-up.
        let mut n = BridgePostNode { unit: 0xDA, ..Default::default() };
        let i = BridgePostIn { path_end: true, ground: NEAR, ..Default::default() };
        let r = overcome_bridge_post(&mut n, &mut a, &i, |_| false);
        assert_eq!((n.landed, n.unit), (1, 0xD8));
        assert!(r.landed_setup);
        assert_eq!(r.units, vec![0xD8]);
        assert_eq!(r.rotation, Some([0.0, 1.5707964, 0.0]));
        assert_eq!(a.turn.proxy_collision, 1);
        // In 0xD8 past frame 90 with pad 0x80.
        let i = BridgePostIn { d8_frame90: true, d8_past90: true, pad_80: true, dt: 0.1, ..Default::default() };
        let r = overcome_bridge_post(&mut n, &mut a, &i, |_| false);
        assert_eq!(r.rumbles, vec![(0.6, 0.6, 90)]);
        assert_eq!(r.global_090_set, 0x20000);
        assert!((n.counter - 6.0).abs() < 1e-5);
        // 0xD8 ends with counter > 3 -> 0xDB.
        let r = overcome_bridge_post(&mut n, &mut a, &BridgePostIn::default(), |u| u == 0xD8);
        assert_eq!((n.unit, r.units.clone(), r.global_090_clear), (0xDB, vec![0xDB], 0x20000));
        assert!(r.bridge_swap && !r.landed_setup && r.c420c0.is_none());
        // Short counter -> 0xDC with 80 and collision back.
        let mut m = BridgePostNode { unit: 0xD8, counter: 3.0, ..Default::default() };
        let r = overcome_bridge_post(&mut m, &mut a, &BridgePostIn::default(), |u| u == 0xD8);
        assert_eq!((m.unit, r.c420c0, a.turn.proxy_collision), (0xDC, Some(80.0), 0));
        // 0xDB near its end: Dash in free run past the walk limit, else Idle.
        let i = BridgePostIn { db_near_end: true, free_run: true, stick_sq: 0.5, walk_limit: 0.5, ..Default::default() };
        let r = overcome_bridge_post(&mut n, &mut a, &i, |_| false);
        assert_eq!((r.state, r.f53e0, r.fb74), (Some((10, 100)), Some(1.0), Some(1)));
        let i = BridgePostIn { free_run: false, ..i };
        assert_eq!(overcome_bridge_post(&mut n, &mut a, &i, |_| false).state, Some((0x11, 100)));
        let i = BridgePostIn { db_frame30: true, ..Default::default() };
        assert_eq!(overcome_bridge_post(&mut n, &mut a, &i, |_| false).rumbles, vec![(2.0, 2.0, 15)]);
    }

    #[test]
    fn container_post() {
        let mut n34 = 0;
        let mut c = [0; 3];
        assert_eq!(overcome_container_post(&mut n34, &mut c, |_| false, || [1, 1, 1]), ContainerNext::Wait);
        assert_eq!(overcome_container_post(&mut n34, &mut c, |u| u == 0xB5, || [0, 7, 3]), ContainerNext::Jump);
        assert_eq!((n34, c), (1, [0, 7, 3]));
        assert_eq!(overcome_container_post(&mut n34, &mut c, |_| false, || [5, 0, 5]), ContainerNext::EarlyEnd);
        assert_eq!(overcome_container_post(&mut n34, &mut c, |_| false, || [0, 7, 0]), ContainerNext::EarlyEnd);
    }

    #[test]
    fn enemy_posts() {
        let mut n = EnemyPostNode { unit: 0x55, f48: 1, f4c: 0 };
        assert!(overcome_enemy_hop_post(&mut n, |u| u == 0x55, || false).velocity);
        assert_eq!(n.f4c, 1);
        assert!(!overcome_enemy_hop_post(&mut n, |u| u == 0x55, || true).velocity);
        let mut m = EnemyPostNode { unit: 0x55, f48: 0, f4c: 0 };
        assert!(!overcome_enemy_hop_post(&mut m, |_| true, || false).velocity);
        assert_eq!(m.f4c, 0);
        assert_eq!(overcome_enemy_post(0x20010), EnemyPost::Hop);
        assert_eq!(overcome_enemy_post(0x20030), EnemyPost::Update);
        assert_eq!(overcome_enemy_post(0x20020), EnemyPost::None);
    }

    #[test]
    fn missile_post() {
        let (mut n74, mut o30) = (0, 0);
        let r = overcome_missile_post(true, &mut n74, &mut o30, &NEAR, 0x16, |u| u == 0xB8, || true);
        assert_eq!(r.states, vec![(0x13, 100), (0x20, 150), (0x20, 150)]);
        assert!(r.velocity);
        assert_eq!((n74, o30), (1, 1));
        let (mut n74, mut o30) = (0, 0);
        let r = overcome_missile_post(true, &mut n74, &mut o30, &AIR, 3, |_| false, || true);
        assert!(r.states.is_empty() && !r.velocity);
        assert_eq!(o30, 1);
    }

    #[test]
    fn quick_dash() {
        let mut a = ParkourActor::default();
        let r = quick_dash_execute(&mut a, &AIR);
        assert_eq!((a.turn.rate, a.turn.angle, a.turn.extra), (0.3, 0.5235988, 0.0));
        assert_eq!((r.parkour, r.states), (Some(100), vec![(0xE, 100)]));
        assert!(quick_dash_execute(&mut a, &NEAR).states.is_empty());

        let mut f = 0;
        let i = QuickDashIn { stick_sq: 0.5, walk_limit: 0.5, pad: 4, free_run_mask: 4, frame20: true };
        assert_eq!(quick_dash_post(&i, &mut f, |_| false).dash, Some(100));
        let i = QuickDashIn { frame20: false, ..i };
        assert_eq!(quick_dash_post(&i, &mut f, |_| false).dash, None);
        assert_eq!(f, 0);
        let i = QuickDashIn { pad: 0, ..i };
        assert_eq!(quick_dash_post(&i, &mut f, |u| u == 0x39).dash, None);
        assert_eq!(f, 1);
    }

    #[test]
    fn two_stage() {
        let r = two_stage_jump_post(|| 0x8000_0000, |u| u == 0xBA || u == 0xBB, || true);
        assert_eq!((r.units, r.parkour), (vec![(0xBB, false)], None));
        let r = two_stage_jump_post(|| 0x8000_0000, |u| u == 0xBB, || true);
        assert_eq!((r.parkour, r.velocity), (Some(100), true));
        let r = two_stage_jump_post(|| 3, |u| u == 0xBB, || true);
        assert_eq!((r.parkour, r.velocity), (Some(100), false));
    }
}
