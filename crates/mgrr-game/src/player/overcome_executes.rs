//! Raiden parkour execute / exit slots of the Overcome family (Container, TrainToTrain,
//! Enemy, Missile, Bridge exit) plus MiddleWallPop and TwoStageJump. As in
//! [`super::parkour_executes`], engine calls (unit queries, motion frame / length,
//! the stick-yaw update `0x00B8AF00`, actor vtable moves) come back as inputs and
//! request values; the shared foot / landing effect calls and the base execute are
//! listed in [`ExecTail`] for the caller.

use super::parkour_enters::ParkourActor;
use super::state_slots_b::TurnState;

const DEG: f32 = 0.017453292;
/// `[0x0163B728]`: the vertical speed scale of the Overcome arcs.
const ARC_SCALE: f32 = 0.1;
/// `[0x0163B5E4]`: the height added to the missile's position.
const MISSILE_LIFT: f32 = 0.5;
/// `[0x0163B958]`: frames per second.
const FPS: f32 = 60.0;

/// The engine calls an execute ends with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExecTail {
    /// Both velocities zeroed first (`0x008E0B70(0)` / `0x008E0BA0(0)`).
    pub zero_velocity: bool,
    /// Foot effects `0x00BD3730(.., 0xD, 0xC)` and `0x00BD37F0(.., 0xD)`.
    pub foot_effects: bool,
    /// Landing effects `0x00BD3910(.., 0xB, 10)` and `0x00BD39D0(.., 10)`.
    pub land_effects: bool,
    /// The base execute `0x00D82260`.
    pub base_execute: bool,
}

/// Velocities zeroed, every tail call, the base execute.
const FULL_TAIL: ExecTail = ExecTail { zero_velocity: true, foot_effects: true, land_effects: true, base_execute: true };

/// Original: 0x00BDF960 (MiddleWallPop execute)
///
/// Only the velocities are zeroed and the full tail runs (its Pl0010 type check has
/// no effect).
#[allow(dead_code)] // tested pure port; the parkour Overcome / MiddleWallPop / TwoStageJump states are not run by the controller yet
pub fn middle_wall_pop_execute() -> ExecTail {
    FULL_TAIL
}

/// Original: 0x00BE0D50 (TwoStageJump execute)
///
/// Velocities zeroed; the turn rate / angle from record `+0x170` / `+0x174`
/// (degrees), extra 0, then the stick-yaw update and the full tail.
#[allow(dead_code)] // tested pure port; the parkour Overcome / MiddleWallPop / TwoStageJump states are not run by the controller yet
pub fn two_stage_jump_execute(rec_rate: f32, rec_angle_deg: f32, t: &mut TurnState) -> ExecTail {
    t.rate = rec_rate;
    t.angle = rec_angle_deg * DEG;
    t.extra = 0.0;
    FULL_TAIL
}

/// The global flag words the Bridge exit clears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParkourGlobals {
    /// `DAT_01BEA060`.
    pub g060: u32,
    /// `DAT_01BEA070`.
    pub g070: u32,
    /// `DAT_01BEA090`.
    pub g090: u32,
}

/// What the Bridge exit asks the engine to do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BridgeExitOut {
    /// Actor vtable `+0xD0(1)`, `+0xD4(1)`, `+0xC8(1)`.
    pub restore_actor: bool,
    /// Node `+0x50` path: buffer released, `0x00A5DCC0(0)`, the object freed and
    /// the node pointer cleared.
    pub free_path: bool,
}

/// Original: 0x00BDFA10 (OvercomeBridge exit)
///
/// Nothing when the base exit (`0x00D82360`) refuses (returns `None`, the exe's 0).
/// Otherwise the proxy collision goes off, the saved turn parameters come back,
/// `+0x416C` = 0, the path is freed and three global bits clear; the exe returns 1.
#[allow(dead_code)] // tested pure port; the parkour Overcome / MiddleWallPop / TwoStageJump states are not run by the controller yet
pub fn overcome_bridge_exit(base_ok: bool, a: &mut ParkourActor, f416c: &mut u32, g: &mut ParkourGlobals) -> Option<BridgeExitOut> {
    if !base_ok {
        return None;
    }
    if a.turn.proxy_collision != 0 {
        a.turn.proxy_collision = 0;
    }
    a.turn.rate = a.turn.saved_rate;
    *f416c = 0;
    a.turn.angle = a.turn.saved_angle;
    a.turn.extra = a.turn.saved_extra;
    g.g070 &= 0xFFF7_FFFF;
    g.g090 &= 0xFFFD_FFFF;
    g.g060 &= 0xF7FF_FFFF;
    Some(BridgeExitOut { restore_actor: true, free_path: true })
}

/// Inputs of the Overcome arc step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArcIn {
    /// Actor position `+0x40..+0x4C`.
    pub pos: [f32; 4],
    /// The point to reach.
    pub target: [f32; 4],
    /// Motion frame `0x00A958C0(0)`.
    pub frame: f32,
    /// Motion length `0x00A95680(0)`.
    pub length: f32,
    /// The node's height field.
    pub height: f32,
}

/// What the arc step hands the actor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArcOut {
    /// Point to face (yaw `0x00A8ED10` → `0x00A8E960`).
    pub face: [f32; 4],
    /// Vertical speed for actor vtable `+0x74`.
    pub vertical: f32,
    /// Step for actor vtable `+0x70`.
    pub step: [f32; 4],
}

/// The shared arc of the Overcome executes: face the point; with `t` = frame /
/// length the vertical speed is cos(t) × height × 0.1 and the step is the raw
/// offset to the point × `t` (the normalised offset the exe also computes is unused).
fn arc_step(i: &ArcIn) -> ArcOut {
    let t = i.frame / i.length;
    let mut step = [0.0; 4];
    for (k, s) in step.iter_mut().enumerate() {
        *s = (i.target[k] - i.pos[k]) * t;
    }
    ArcOut { face: i.target, vertical: t.cos() * i.height * ARC_SCALE, step }
}

/// Original: 0x00BDFB70 (OvercomeContainer execute)
///
/// Velocities zeroed, the arc toward the container point (actor `+0xC4` object
/// `+0x50..+0x5C`, height node `+0x30`), then the full tail.
#[allow(dead_code)] // tested pure port; the parkour Overcome / MiddleWallPop / TwoStageJump states are not run by the controller yet
pub fn overcome_container_execute(i: &ArcIn) -> (ArcOut, ExecTail) {
    (arc_step(i), FULL_TAIL)
}

/// Original: 0x00BE0670 (OvercomeTrainToTrain execute)
///
/// The same arc as the container one toward the other car's point (actor `+0xC4`
/// object `+0x50..+0x5C`, height node `+0x30`), full tail.
#[allow(dead_code)] // tested pure port; the parkour Overcome / MiddleWallPop / TwoStageJump states are not run by the controller yet
pub fn overcome_train_execute(i: &ArcIn) -> (ArcOut, ExecTail) {
    (arc_step(i), FULL_TAIL)
}

/// Original: 0x00BE0090 (OvercomeEnemy execute, enemy kind `0x20030`)
///
/// The arc toward the enemy's bone 7 (`0x00A12210`, `+0x40..+0x4C`) with height node
/// `+0x58`; only the effect calls follow (the dispatcher runs the base execute).
#[allow(dead_code)] // tested pure port; the parkour Overcome / MiddleWallPop / TwoStageJump states are not run by the controller yet
pub fn overcome_enemy_arc_execute(i: &ArcIn) -> (ArcOut, ExecTail) {
    (arc_step(i), ExecTail { zero_velocity: false, foot_effects: true, land_effects: true, base_execute: false })
}

/// The Overcome node fields the kind `0x20010` execute uses.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VaultNode {
    /// `+0x24` (bit 31 = post check).
    pub f24: u32,
    /// `+0x30` unit to play after 0xAA.
    pub unit: u32,
    /// `+0x34`.
    pub f34: u32,
    /// `+0x3C` restart frame of unit 0x4C (seconds).
    pub f3c: f32,
    /// `+0x44` motion speed of unit 0xAA.
    pub f44: f32,
    /// `+0x48`.
    pub f48: u32,
    /// `+0x54` input latched.
    pub f54: u32,
}

/// Inputs of [`overcome_vault_execute`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VaultIn {
    /// Unit 0xA8 ended (`0x00A94DB0`).
    pub a8_ended: bool,
    /// Unit 0xAA ended.
    pub aa_ended: bool,
    /// An enemy is held (`0x00A81330`).
    pub enemy: bool,
    /// Enemy vtable `+0x14C(0x24, actor +0x4F0)` accepts.
    pub enemy_accepts: bool,
    /// Unit 0xAB active (`0x00A9F760`).
    pub ab_active: bool,
    /// Unit 0xAB at frame 0x14 / 0xF (`0x00A95270`).
    pub ab_at_14: bool,
    pub ab_at_f: bool,
    /// `DAT_01B7B914 & 0x80`.
    pub input_80: bool,
    /// Record `+0x170` / `+0x174` (degrees).
    pub rec_rate: f32,
    pub rec_angle_deg: f32,
    /// Actor `+0x3454`.
    pub f3454: f32,
}

/// The actor floats the vault writes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VaultActor {
    /// `+0xBB4`.
    pub bb4: f32,
    /// `+0x343C`.
    pub f343c: f32,
    /// `+0x3440`.
    pub f3440: f32,
}

/// What [`overcome_vault_execute`] asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VaultOut {
    /// `0x00AA3F60(unit)` plays, in call order (0xAA first, then node `+0x30`).
    pub play: [Option<u32>; 2],
    /// Motion speed `0x00A95FF0` (1, node `+0x44`, 1).
    pub speed: Option<[f32; 3]>,
    /// Enemy vtable `+0x150(0x24, +0x4F0)` and attach `0x00B7B380(enemy, enemy +0x40, 1)`.
    pub attach: bool,
    /// Stick-yaw update.
    pub stick_yaw: bool,
    /// Restart `0x00AA42D0(unit, frame)`.
    pub restart: Option<(u32, f32)>,
    /// Post checks `0x00BD3620(.., 100)` (frame 0x14, then bit 31).
    pub post_checks: u8,
    /// Tail: only the landing effects run.
    pub tail: ExecTail,
}

/// Original: 0x00BDFDF0 (OvercomeEnemy execute, enemy kind `0x20010`)
///
/// 0xA8 → 0xAA (speed node `+0x44`); when 0xAA ends `+0x48` = 1, the unit becomes
/// 0x4C with `+0x34`, a willing enemy is attached, the node unit plays and the
/// actor's `+0xBB4` = 25 (also `+0x343C` = 25 / `+0x3440` = 0.2 while `+0x3454` ≤ 0).
/// While 0xAB runs the record drives the turn; with `+0x34` unit 0x4C restarts at
/// `+0x3C` and 25 − `+0x3C` × 60 replaces the 25s. Frame 0xF of 0xAB with a latched
/// input sets actor `+0x508C`; the 0x80 input during 0xAB latches it.
#[allow(dead_code)] // tested pure port; the parkour Overcome / MiddleWallPop / TwoStageJump states are not run by the controller yet
pub fn overcome_vault_execute(n: &mut VaultNode, a: &mut ParkourActor, v: &mut VaultActor, t: &mut TurnState, i: &VaultIn) -> VaultOut {
    let mut o = VaultOut { tail: ExecTail { land_effects: true, ..Default::default() }, ..Default::default() };
    if i.a8_ended {
        o.play[0] = Some(0xAA);
        o.speed = Some([1.0, n.f44, 1.0]);
    }
    if i.aa_ended {
        n.f48 = 1;
        if n.f34 != 0 {
            n.unit = 0x4C;
        }
        o.attach = i.enemy && i.enemy_accepts;
        o.play[1] = Some(n.unit);
        v.bb4 = 25.0;
        if i.f3454 <= 0.0 {
            v.f343c = 25.0;
            v.f3440 = 0.2;
        }
    }
    if i.ab_active {
        t.rate = i.rec_rate;
        t.angle = i.rec_angle_deg * DEG;
        t.extra = 0.0;
        o.stick_yaw = true;
        if n.f34 != 0 {
            n.unit = 0x4C;
            o.restart = Some((0x4C, n.f3c));
            v.bb4 = 25.0 - n.f3c * 60.0;
            if i.f3454 <= 0.0 {
                v.f343c = 25.0 - 60.0 * n.f3c;
                v.f3440 = 0.2;
            }
        }
    }
    if i.ab_at_14 {
        o.post_checks += 1;
    }
    if n.f54 != 0 && i.ab_at_f {
        a.f508c = 1;
    }
    if i.ab_active && i.input_80 {
        n.f54 = 1;
    }
    if n.f24 & 0x8000_0000 != 0 {
        o.post_checks += 1;
    }
    o
}

/// Which execute the OvercomeEnemy dispatcher runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OvercomeEnemyKind {
    /// Enemy `+0x4B4` = `0x20010`: [`overcome_vault_execute`].
    Vault,
    /// `0x20030`: [`overcome_enemy_arc_execute`].
    Arc,
    /// Any other kind: nothing but the base execute.
    None,
}

/// Original: 0x00BE02E0 (OvercomeEnemy execute dispatcher)
///
/// Velocities zeroed, the kind's execute by enemy `+0x4B4`, then the base execute.
#[allow(dead_code)] // tested pure port; the parkour Overcome / MiddleWallPop / TwoStageJump states are not run by the controller yet
pub fn overcome_enemy_execute(enemy_kind: u32) -> (OvercomeEnemyKind, ExecTail) {
    let k = match enemy_kind {
        0x20010 => OvercomeEnemyKind::Vault,
        0x20030 => OvercomeEnemyKind::Arc,
        _ => OvercomeEnemyKind::None,
    };
    (k, ExecTail { zero_velocity: true, base_execute: true, ..Default::default() })
}

/// The OvercomeMissile node fields.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MissileNode {
    /// `+0x40` done.
    pub f40: u32,
    /// `+0x74` lost the missile.
    pub f74: u32,
}

/// Inputs of [`overcome_missile_execute`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MissileIn {
    /// Actor position.
    pub pos: [f32; 4],
    /// The missile's position, `None` without one.
    pub missile: Option<[f32; 4]>,
    /// Missile action `0x00A8CAB0`.
    pub missile_action: i32,
    pub frame: f32,
    pub length: f32,
}

/// Original: 0x00BE03C0 (OvercomeMissile execute)
///
/// Faces node `+0x60` (the caller's), velocities zeroed. No missile or its action ≥ 3
/// → `+0x40` = 1; no missile → `+0x74` = 1. With one, the step toward it (0.5 above)
/// is offset / ((length − frame) × 60) while frames remain (returned for vtable
/// `+0x70`). The caller sets `+0x40` = 1 when the transformed velocity's y
/// (`0x008E0CE0`) is below 0. Full tail.
#[allow(dead_code)] // tested pure port; the parkour Overcome / MiddleWallPop / TwoStageJump states are not run by the controller yet
pub fn overcome_missile_execute(n: &mut MissileNode, i: &MissileIn) -> (Option<[f32; 4]>, ExecTail) {
    if i.missile.is_none() || i.missile_action >= 3 {
        n.f40 = 1;
    }
    let Some(m) = i.missile else {
        n.f74 = 1;
        return (None, FULL_TAIL);
    };
    let d = [m[0] - i.pos[0], m[1] + MISSILE_LIFT - i.pos[1], m[2] - i.pos[2], m[3] - i.pos[3]];
    let left = i.length - i.frame;
    if left <= 0.0 {
        return (None, FULL_TAIL);
    }
    let div = left * FPS;
    (Some(d.map(|c| c / div)), FULL_TAIL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn middle_wall_pop_full_tail() {
        assert_eq!(middle_wall_pop_execute(), FULL_TAIL);
    }

    #[test]
    fn two_stage_jump_record_to_radians() {
        let mut t = TurnState { extra: 3.0, ..Default::default() };
        two_stage_jump_execute(2.0, 180.0, &mut t);
        assert_eq!(t.rate, 2.0);
        assert!((t.angle - std::f32::consts::PI).abs() < 1e-5);
        assert_eq!(t.extra, 0.0);
    }

    #[test]
    fn bridge_exit_restores_and_clears_bits() {
        let mut a = ParkourActor::default();
        a.turn.proxy_collision = 1;
        a.turn.saved_rate = 4.0;
        a.turn.saved_angle = 5.0;
        a.turn.saved_extra = 6.0;
        let mut f = 9;
        let mut g = ParkourGlobals { g060: u32::MAX, g070: u32::MAX, g090: u32::MAX };
        assert_eq!(overcome_bridge_exit(false, &mut a, &mut f, &mut g), None);
        assert_eq!(f, 9);
        assert!(overcome_bridge_exit(true, &mut a, &mut f, &mut g).is_some());
        assert_eq!((a.turn.rate, a.turn.angle, a.turn.extra, a.turn.proxy_collision, f), (4.0, 5.0, 6.0, 0, 0));
        assert_eq!((g.g060, g.g070, g.g090), (!0x0800_0000, !0x0008_0000, !0x0002_0000));
    }

    #[test]
    fn container_arc_scales_by_progress() {
        let i = ArcIn { pos: [1.0, 0.0, 0.0, 1.0], target: [3.0, 4.0, 0.0, 1.0], frame: 5.0, length: 10.0, height: 2.0 };
        let (o, tail) = overcome_container_execute(&i);
        assert_eq!(o.step, [1.0, 2.0, 0.0, 0.0]);
        assert!((o.vertical - 0.5f32.cos() * 0.2).abs() < 1e-6);
        assert_eq!(o.face, i.target);
        assert_eq!(tail, FULL_TAIL);
    }

    #[test]
    fn train_arc_matches_container() {
        let i = ArcIn { pos: [0.0; 4], target: [2.0, 0.0, 2.0, 0.0], frame: 1.0, length: 4.0, height: 1.0 };
        assert_eq!(overcome_train_execute(&i).0.step, [0.5, 0.0, 0.5, 0.0]);
    }

    #[test]
    fn enemy_arc_has_no_base_execute() {
        let i = ArcIn { length: 1.0, height: 10.0, ..Default::default() };
        let (o, tail) = overcome_enemy_arc_execute(&i);
        assert!((o.vertical - 1.0).abs() < 1e-6);
        assert!(!tail.base_execute && !tail.zero_velocity && tail.foot_effects && tail.land_effects);
    }

    #[test]
    fn vault_attach_and_restart() {
        let mut n = VaultNode { f34: 1, f3c: 0.25, f44: 1.5, unit: 0x10, ..Default::default() };
        let mut a = ParkourActor::default();
        let mut v = VaultActor::default();
        let mut t = TurnState::default();
        let i = VaultIn { a8_ended: true, aa_ended: true, enemy: true, enemy_accepts: true, ..Default::default() };
        let o = overcome_vault_execute(&mut n, &mut a, &mut v, &mut t, &i);
        assert_eq!(o.play, [Some(0xAA), Some(0x4C)]);
        assert_eq!(o.speed, Some([1.0, 1.5, 1.0]));
        assert!(o.attach);
        assert_eq!((v.bb4, v.f343c, v.f3440, n.f48), (25.0, 25.0, 0.2, 1));
        let i = VaultIn { ab_active: true, input_80: true, f3454: 1.0, rec_angle_deg: 90.0, ..Default::default() };
        v = VaultActor::default();
        let o = overcome_vault_execute(&mut n, &mut a, &mut v, &mut t, &i);
        assert_eq!(o.restart, Some((0x4C, 0.25)));
        assert_eq!((v.bb4, v.f343c), (10.0, 0.0));
        assert_eq!(n.f54, 1);
        assert!(o.stick_yaw);
        n.f24 = 0x8000_0000;
        let i = VaultIn { ab_at_14: true, ab_at_f: true, ..Default::default() };
        let o = overcome_vault_execute(&mut n, &mut a, &mut v, &mut t, &i);
        assert_eq!((o.post_checks, a.f508c), (2, 1));
    }

    #[test]
    fn enemy_dispatch_by_kind() {
        assert_eq!(overcome_enemy_execute(0x20010).0, OvercomeEnemyKind::Vault);
        assert_eq!(overcome_enemy_execute(0x20030).0, OvercomeEnemyKind::Arc);
        assert_eq!(overcome_enemy_execute(0x20020).0, OvercomeEnemyKind::None);
        assert!(overcome_enemy_execute(0).1.base_execute);
    }

    #[test]
    fn missile_step_per_frame() {
        let mut n = MissileNode::default();
        let i = MissileIn { missile: Some([6.0, 0.5, 0.0, 0.0]), missile_action: 1, frame: 9.0, length: 10.0, ..Default::default() };
        let (s, _) = overcome_missile_execute(&mut n, &i);
        assert_eq!(s, Some([0.1, 1.0 / 60.0, 0.0, 0.0]));
        assert_eq!(n, MissileNode::default());
        let (s, _) = overcome_missile_execute(&mut n, &MissileIn { missile_action: 3, ..i });
        assert!(s.is_some());
        assert_eq!(n.f40, 1);
        let mut n = MissileNode::default();
        assert_eq!(overcome_missile_execute(&mut n, &MissileIn::default()).0, None);
        assert_eq!((n.f40, n.f74), (1, 1));
    }
}
