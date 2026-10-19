//! Raiden parkour state enters / exits / post slots (AnyDiveRoll, AnyHighOverJump,
//! AnySliding, AnywayHighJump, AvoidEnemy, AvoidSliding, DownwardCliffOverJump,
//! FreeFall, HighOverJump, Idle, MiddleWallPop, MostHighWallPop, NarrowScaffoldIdle)
//! and the two input slots. Engine calls (unit start, layer toggles, state changes,
//! launch solver) come back as values.

use super::state_slots_b::{restore_turn, TurnState};

/// The actor fields the parkour nodes touch.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParkourActor {
    pub turn: TurnState,
    /// Proxy `(+0xD0)+4`, zeroed when the collision flag is switched on.
    pub proxy_aux: u32,
    /// `+0x5088`.
    pub f5088: u32,
    /// `+0x508C`.
    pub f508c: u32,
}

/// What an enter slot asks the engine to do (`None` / `false` = not asked).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EnterRequests {
    /// `0x00AA3F60(unit)`.
    pub unit: Option<u32>,
    /// `0x00AA92C0(layer)` (layer switched off).
    pub layer_off: Option<u32>,
    /// `0x00A95FF0(&speed)` motion speed.
    pub motion_speed: Option<[f32; 3]>,
    /// `0x008E0B70(0)` / `0x008E0BA0(0)` (proxy gravity fields zeroed).
    pub zero_gravity: bool,
    /// `0x00D83250(&node+0x30, &node+0x34, a, b, |g|)`.
    pub launch: Option<(f32, f32, f32)>,
    /// `0x00A95FB0(0)`.
    pub reset_motion_param: bool,
}

/// A state-change request (`0x00D82510(state, priority)`).
pub type StateChange = (u32, u32);

pub(super) fn save_turn(t: &mut TurnState) {
    t.saved_rate = t.rate;
    t.saved_angle = t.angle;
    t.saved_extra = t.extra;
}

pub(super) fn collision_off(a: &mut ParkourActor) {
    if a.turn.proxy_collision != 1 {
        a.turn.proxy_collision = 1;
        a.proxy_aux = 0;
    }
}

pub(super) fn collision_back(a: &mut ParkourActor) {
    if a.turn.proxy_collision != 0 {
        a.turn.proxy_collision = 0;
    }
}

/// Original: 0x00BA8700 (AnyDiveRoll enter)
///
/// First frame: unit 0x30, collision off, layer 3 off, motion speed (1, 1.25, 1), turn
/// params saved.
pub fn dive_roll_enter(first: bool, a: &mut ParkourActor) -> EnterRequests {
    let mut r = EnterRequests::default();
    if first {
        r.unit = Some(0x30);
        collision_off(a);
        r.layer_off = Some(3);
        r.motion_speed = Some([1.0, 1.25, 1.0]);
        save_turn(&mut a.turn);
    }
    r
}

/// Original: 0x00BA8800 (AnyDiveRoll exit)
///
/// `false` = base exit refused. Collision back, turn params restored.
pub fn dive_roll_exit(base_ok: bool, a: &mut ParkourActor) -> bool {
    if !base_ok {
        return false;
    }
    collision_back(a);
    restore_turn(&mut a.turn);
    true
}

/// The node fields the high-jump enters write.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct JumpNode {
    pub f30: f32,
    pub f34: f32,
    pub f38: f32,
    pub f3c: f32,
    pub f44: f32,
    pub f4c: f32,
    /// Speed scale `+0x58`.
    pub scale: f32,
    /// `+0x5C` saved proxy `+0x1C0`.
    pub grav_a: u32,
    /// `+0x60` saved proxy `+0x1CC`.
    pub grav_b: u32,
}

/// The inputs of [`any_high_over_jump_enter`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HighOverEnterIn {
    /// Proxy `+0x1C0`.
    pub proxy_grav_a: u32,
    /// Proxy `+0x1CC`.
    pub proxy_grav_b: u32,
    /// Proxy `+0xFC` (radius).
    pub proxy_radius: f32,
    /// Proxy `+0xF4` (gravity).
    pub proxy_gravity: f32,
    /// Wall record `+0x548`.
    pub wall_height: f32,
    /// Actor `+0x44`.
    pub actor_y: f32,
}

/// Original: 0x00BA88B0 (AnyHighOverJump enter)
///
/// First frame: unit 0xB3, collision off, turn params saved, the proxy gravity fields
/// kept in the node and zeroed, scale 0.5 with the wall under 1, launch (3, radius + 3,
/// |gravity|); node `+0x38/+0x3C/+0x4C` = 0, `+0x44` = actor Y.
pub fn any_high_over_jump_enter(
    first: bool,
    a: &mut ParkourActor,
    n: &mut JumpNode,
    i: &HighOverEnterIn,
) -> EnterRequests {
    let mut r = EnterRequests::default();
    if first {
        r.unit = Some(0xB3);
        collision_off(a);
        save_turn(&mut a.turn);
        n.grav_a = i.proxy_grav_a;
        n.grav_b = i.proxy_grav_b;
        r.zero_gravity = true;
        if i.wall_height < 1.0 {
            n.scale = 0.5;
        }
        r.launch = Some((3.0, i.proxy_radius + 3.0, i.proxy_gravity.abs()));
        n.f38 = 0.0;
        n.f3c = 0.0;
        n.f44 = i.actor_y;
        n.f4c = 0.0;
    }
    r
}

/// Original: 0x00BA8A30 (AnyHighOverJump exit), 0x00BA8E20 (AnywayHighJump exit)
///
/// `None` = base exit refused. Otherwise collision back, turn params restored; the
/// returned pair is the saved gravity fields for `0x008E0B70` / `0x008E0BA0`.
pub fn high_jump_exit(base_ok: bool, a: &mut ParkourActor, n: &JumpNode) -> Option<(u32, u32)> {
    if !base_ok {
        return None;
    }
    collision_back(a);
    restore_turn(&mut a.turn);
    Some((n.grav_a, n.grav_b))
}

/// Original: 0x00BAB230 (HighOverJump exit)
///
/// As [`high_jump_exit`] with `+0x4170` cleared between the collision and the turn restore.
pub fn high_over_jump_exit(
    base_ok: bool,
    a: &mut ParkourActor,
    n: &JumpNode,
) -> Option<(u32, u32)> {
    if !base_ok {
        return None;
    }
    collision_back(a);
    a.turn.flag_4170 = 0;
    restore_turn(&mut a.turn);
    Some((n.grav_a, n.grav_b))
}

/// Original: 0x00BA8B00 (AnySliding enter)
///
/// First frame: unit 0x2C, turn params saved, layer 4 off.
pub fn any_sliding_enter(first: bool, a: &mut ParkourActor) -> EnterRequests {
    let mut r = EnterRequests::default();
    if first {
        r.unit = Some(0x2C);
        save_turn(&mut a.turn);
        r.layer_off = Some(4);
    }
    r
}

/// Original: 0x00BA9400 (AvoidSliding enter)
///
/// As [`any_sliding_enter`] plus `+0x4170` = 1.
pub fn avoid_sliding_enter(first: bool, a: &mut ParkourActor) -> EnterRequests {
    let mut r = EnterRequests::default();
    if first {
        r.unit = Some(0x2C);
        save_turn(&mut a.turn);
        r.layer_off = Some(4);
        a.turn.flag_4170 = 1;
    }
    r
}

/// The node fields AvoidEnemy writes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AvoidNode {
    /// `+0x30` unit id.
    pub unit: u32,
    pub f3c: u32,
    pub f40: u32,
}

/// Original: 0x00BA8EF0 (AvoidEnemy enter)
///
/// First frame: turn params saved, `+0x5088` = 1, `+0x508C` = 0, `+0x4170` = 1, node
/// unit 0x52 started, node `+0x3C/+0x40` = 0, collision off.
pub fn avoid_enemy_enter(first: bool, a: &mut ParkourActor, n: &mut AvoidNode) -> EnterRequests {
    let mut r = EnterRequests::default();
    if first {
        save_turn(&mut a.turn);
        a.f5088 = 1;
        a.f508c = 0;
        a.turn.flag_4170 = 1;
        n.unit = 0x52;
        r.unit = Some(0x52);
        n.f3c = 0;
        n.f40 = 0;
        collision_off(a);
    }
    r
}

/// The ground-state inputs shared by the post slots.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroundIn {
    /// `0x008E2740()` (grounded).
    pub grounded: bool,
    /// Actor `+0x41E0`.
    pub ground_found: bool,
    /// Actor `+0x41E4` (ground distance).
    pub ground_dist: f32,
    /// Record (`+0x40D4`) `+0x160` (`kNeedHeightFreeFall`).
    pub need_height: f32,
}

impl GroundIn {
    /// "Not grounded and no ground within `kNeedHeightFreeFall`" (the FreeFall test).
    pub(super) fn falling(&self) -> bool {
        !self.grounded && (!self.ground_found || self.need_height <= self.ground_dist)
    }

    /// The Landing test: grounded, or ground found within 0.36.
    pub(super) fn landing(&self) -> bool {
        if !self.ground_found || 0.36 < self.ground_dist {
            self.grounded
        } else {
            true
        }
    }
}

/// Original: 0x00BA8FF0 (AvoidEnemy post)
///
/// When the unit has ended: Idle (0x11) if grounded or the ground is within
/// `kNeedHeightFreeFall`, else FreeFall (0xE), priority 100.
pub fn avoid_enemy_post(unit_ended: bool, g: &GroundIn) -> Option<StateChange> {
    if !unit_ended {
        return None;
    }
    let near = g.grounded || (g.ground_found && g.ground_dist < g.need_height);
    Some((if near { 0x11 } else { 0xE }, 100))
}

/// Original: 0x00BA90B0 (AvoidEnemy exit)
///
/// `false` = base exit refused. Collision back, turn params restored, `+0x5088` /
/// `+0x508C` / `+0x4170` cleared; the caller drops the handle (`0x00A7C930` / `0x00A7C960`).
pub fn avoid_enemy_exit(base_ok: bool, a: &mut ParkourActor) -> bool {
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

/// Original: 0x00BAA570 (DownwardCliffOverJump slot 6)
///
/// With node `+0x40` set: grounded, or ground found within 0.36 -> Landing (0x13) 75.
pub fn downward_cliff_slot6(node_f40: u32, g: &GroundIn) -> Option<StateChange> {
    if node_f40 != 0 && g.landing() {
        Some((0x13, 75))
    } else {
        None
    }
}

/// The node fields FreeFall's exit clears.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FreeFallNode {
    pub f14: u32,
    pub f20: u32,
    pub f24: u32,
    pub f28: u32,
    pub f2c: u32,
}

/// Original: 0x00BAAA40 (FreeFall exit)
///
/// `false` = base exit refused. Clears the node's request fields and `+0x4170`.
pub fn free_fall_exit(base_ok: bool, n: &mut FreeFallNode, a: &mut ParkourActor) -> bool {
    if !base_ok {
        return false;
    }
    *n = FreeFallNode::default();
    a.turn.flag_4170 = 0;
    true
}

/// Original: 0x00BAB720 (Idle slot 6)
///
/// Not grounded and no ground within `kNeedHeightFreeFall` -> FreeFall (0xE) 100.
pub fn idle_slot6(g: &GroundIn) -> Option<StateChange> {
    if g.falling() {
        Some((0xE, 100))
    } else {
        None
    }
}

/// The wall record values MiddleWallPop reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WallPopIn {
    /// Record `+0x31C` (height).
    pub height: f32,
    /// Record `+0x318`.
    pub f318: f32,
    /// Actor record (`+0x40D4`) `+0xD4` (base height).
    pub base_height: f32,
}

/// Original: 0x00BACBB0 (MiddleWallPop enter)
///
/// First frame: node `+0x30` = height / base height, unit 0xA9, motion speed
/// (1, that, 1 - 2 * `+0x318`), collision off, `+0x4170` = 1.
pub fn middle_wall_pop_enter(
    first: bool,
    a: &mut ParkourActor,
    node_f30: &mut f32,
    i: &WallPopIn,
) -> EnterRequests {
    let mut r = EnterRequests::default();
    if first {
        let s = i.height / i.base_height;
        *node_f30 = s;
        r.unit = Some(0xA9);
        r.motion_speed = Some([1.0, s, 1.0 - (i.f318 + i.f318)]);
        collision_off(a);
        a.turn.flag_4170 = 1;
    }
    r
}

/// What MiddleWallPop's post slot asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WallPopPost {
    /// Up to two state changes, in call order (FreeFall 50, then Landing 50).
    pub changes: [Option<StateChange>; 2],
    /// Shadow scale (from frame 5 with a shadow object).
    pub shadow_scale: Option<[f32; 3]>,
}

/// Original: 0x00BACCC0 (MiddleWallPop post)
///
/// At the unit's end: collision back, FreeFall (50) when falling, Landing (50) when
/// grounded / near ground. From frame 5 the shadow scale becomes (1, node `+0x30`, 1).
pub fn middle_wall_pop_post(
    unit_ended: bool,
    frame_ge5: bool,
    has_shadow: bool,
    a: &mut ParkourActor,
    node_f30: f32,
    g: &GroundIn,
) -> WallPopPost {
    let mut p = WallPopPost::default();
    if unit_ended {
        collision_back(a);
        if g.falling() {
            p.changes[0] = Some((0xE, 50));
        }
        if g.landing() {
            p.changes[1] = Some((0x13, 50));
        }
    }
    if frame_ge5 && has_shadow {
        p.shadow_scale = Some([1.0, node_f30, 1.0]);
    }
    p
}

/// Original: 0x00BACE20 (MiddleWallPop exit)
///
/// `None` = base exit refused; otherwise collision back, `+0x4170` = 0, and the shadow
/// scale (1, 1, 1) when a shadow object exists.
pub fn middle_wall_pop_exit(
    base_ok: bool,
    has_shadow: bool,
    a: &mut ParkourActor,
) -> Option<Option<[f32; 3]>> {
    if !base_ok {
        return None;
    }
    collision_back(a);
    a.turn.flag_4170 = 0;
    Some(if has_shadow { Some([1.0; 3]) } else { None })
}

/// Original: 0x00BACEE0 (MostHighWallPop enter)
pub fn most_high_wall_pop_enter(first: bool, a: &mut ParkourActor) {
    if first {
        a.turn.flag_4170 = 1;
    }
}

/// Original: 0x00BACF50 (MostHighWallPop execute)
///
/// Zeroes the two proxy gravity fields (`0x008E0B70(0)` / `0x008E0BA0(0)`) before the
/// base execute; returns the two arguments.
pub fn most_high_wall_pop_execute() -> (u32, u32) {
    (0, 0)
}

/// Original: 0x00BACFD0 (MostHighWallPop exit)
///
/// `false` = base exit refused. `+0x4170` is cleared when the owner cast succeeds.
pub fn most_high_wall_pop_exit(base_ok: bool, owner_cast_ok: bool, a: &mut ParkourActor) -> bool {
    if !base_ok {
        return false;
    }
    if owner_cast_ok {
        a.turn.flag_4170 = 0;
    }
    true
}

/// Original: 0x00BAD050 (NarrowScaffoldIdle enter)
///
/// First frame: unit 0xD6, `0x00A95FB0(0)`, collision off.
pub fn narrow_scaffold_idle_enter(first: bool, a: &mut ParkourActor) -> EnterRequests {
    let mut r = EnterRequests::default();
    if first {
        r.unit = Some(0xD6);
        r.reset_motion_param = true;
        collision_off(a);
    }
    r
}

/// Result of the two input slots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum JumpOrParry {
    /// The jump input `0x00B94500(1, 1, 1)` took the press.
    Jump,
    /// Fell through to the parry (`0x00B8CD60`).
    Parry,
}

/// Time step passed to the virtual call (`vtable +0x320`) before the input test.
pub const INPUT_SLOT_DT: f32 = 1.0 / 60.0;

/// Original: 0x00BA83B0 (input slot), 0x00BA83F0 (input slot)
///
/// After `vtable +0x320(INPUT_SLOT_DT)`: button 0 pressed and the jump input accepts ->
/// jump; else parry.
pub fn jump_or_parry(button0: bool, jump_input: impl FnOnce() -> bool) -> JumpOrParry {
    if button0 && jump_input() {
        JumpOrParry::Jump
    } else {
        JumpOrParry::Parry
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dive_roll_round_trip() {
        let mut a = ParkourActor::default();
        a.turn.angle = 1.0;
        a.turn.rate = 2.0;
        let r = dive_roll_enter(true, &mut a);
        assert_eq!(r.unit, Some(0x30));
        assert_eq!(a.turn.proxy_collision, 1);
        a.turn.angle = 9.0;
        assert!(dive_roll_exit(true, &mut a));
        assert_eq!(a.turn.angle, 1.0);
        assert_eq!(a.turn.proxy_collision, 0);
        assert!(!dive_roll_exit(false, &mut a));
    }

    #[test]
    fn high_over_launch() {
        let mut a = ParkourActor::default();
        let mut n = JumpNode::default();
        let i = HighOverEnterIn {
            proxy_radius: 0.5,
            proxy_gravity: -20.0,
            wall_height: 0.5,
            ..Default::default()
        };
        let r = any_high_over_jump_enter(true, &mut a, &mut n, &i);
        assert_eq!(r.launch, Some((3.0, 3.5, 20.0)));
        assert_eq!(n.scale, 0.5);
    }

    #[test]
    fn ground_tests() {
        let g = GroundIn { grounded: false, ground_found: true, ground_dist: 0.2, need_height: 1.0 };
        assert_eq!(idle_slot6(&g), None);
        assert_eq!(downward_cliff_slot6(1, &g), Some((0x13, 75)));
        assert_eq!(avoid_enemy_post(true, &g), Some((0x11, 100)));
        let h = GroundIn { ground_found: false, ..g };
        assert_eq!(idle_slot6(&h), Some((0xE, 100)));
        assert_eq!(avoid_enemy_post(true, &h), Some((0xE, 100)));
    }

    #[test]
    fn input_slot() {
        assert_eq!(jump_or_parry(true, || true), JumpOrParry::Jump);
        assert_eq!(jump_or_parry(true, || false), JumpOrParry::Parry);
        assert_eq!(jump_or_parry(false, || true), JumpOrParry::Parry);
    }
}
