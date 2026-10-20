//! The Gekko's small vtable slots and placement bodies (`0x00B60B70..
//! 0x00B632F0`, `0x00B69290..0x00B6B790`) as pure functions: foot targets
//! moved with the body, the legless think, the hold release, the visibility
//! bit, the leg slots, the placement (`SetInfo` route kinds), the path
//! follow `0x10009`, the jump entrance `0xC0001` and the lost body `0x20001`.
//!
//! Engine glue in this range with no counterpart in the rewrite (rows
//! `replaced`): the base calls that only forward to the voice object `+0x7B0`
//! (`0x00B60B80`, `0x00B62870`, `0x00B628B0`), the base-then-vt+0x128 pair
//! (`0x00B62C40`, `0x00B62C50`), the RTTI casts (`0x00B62E20`) and the
//! thunks `0x00B60B70` / `0x00B62D20`.

use bevy::math::Vec3;

/// The two foot targets `+0xE20` / `+0xE30` (x, z used; y left alone).
pub type FeetTargets = [Vec3; 2];

/// Original: 0x00B61760 (Em0030 vt+0x6C, set position): after the base
/// `0x00A927A0`, both foot targets move by (the object's position `+0x50`
/// − the new position) on x and z. The object's `+0x50` is the position of
/// the last frame (the model is moved, not the object block).
pub fn feet_on_set_pos(feet: &mut FeetTargets, obj_pos: Vec3, new_pos: Vec3) {
    let dx = obj_pos.x - new_pos.x;
    let dz = obj_pos.z - new_pos.z;
    for f in feet.iter_mut() {
        f.x += dx;
        f.z += dz;
    }
}

/// Original: 0x00B617C0 (Em0030 vt+0x70, move by): after the base
/// `0x00A927C0`, both foot targets move by the same x / z step.
pub fn feet_on_move_by(feet: &mut FeetTargets, d: Vec3) {
    for f in feet.iter_mut() {
        f.x += d.x;
        f.z += d.z;
    }
}

/// Inputs of the legless think `0x00B61920`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LeglessThinkIn {
    pub has_target: bool,
    pub step: u32,
    /// `+0xA8C`: the target's squared distance.
    pub dist2: f32,
    /// `0x00AC82F0() != 0` (the cut control is clear).
    pub free: bool,
    /// `0x00AC4D60(1)`: bit 1 of the `+0xD94` set.
    pub d94_bit1: bool,
    /// `+0xE68` bit 0x4000.
    pub e68_4000: bool,
    /// `+0x928` and the frame time `+0x910`.
    pub timer: f32,
    pub dt: f32,
}

/// What `0x00B61920` changes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LeglessThinkOut {
    pub step: u32,
    /// `+0x93C` set to 90 (frames).
    pub set_93c: Option<f32>,
    pub timer: f32,
}

/// Original: 0x00B61920 (Em0030: legless think): with a target closer than
/// 2 m (squared 4) in step 1 and the cut control free, `+0x93C` = 90 and
/// step 2; the `+0xD94` bit 1 moves step 3 on to 4; with `+0xE68` 0x4000
/// the timer `+0x928` counts down and below 0 also moves step 3 to 4.
pub fn legless_think(i: LeglessThinkIn) -> LeglessThinkOut {
    let mut o = LeglessThinkOut { step: i.step, set_93c: None, timer: i.timer };
    if i.has_target && o.step == 1 && i.dist2 < 4.0 && i.free {
        o.set_93c = Some(90.0);
        o.step = 2;
    }
    if i.d94_bit1 && o.step == 3 {
        o.step = 4;
    }
    if i.e68_4000 {
        o.timer -= i.dt;
        if o.timer < 0.0 && o.step == 3 {
            o.step = 4;
        }
    }
    o
}

/// Original: 0x00B62140 (Em0030: hit body off after a hold): in any step
/// but 0 the timer `+0x920` counts down; below 0 the cut control `+0x370`
/// is released (`+0x364` |= 0x400000, its `[0]` = 0, `[1]` = `[2]` = 1).
/// Returns the new timer and whether the release happens this frame.
pub fn hold_release(step: u32, timer: f32, dt: f32) -> (f32, bool) {
    if step == 0 {
        return (timer, false);
    }
    let t = timer - dt;
    (t, t < 0.0)
}

/// Original: 0x00B62900 (Em0030 vt+0x110, set visible): the base, its three
/// attachments told the same (vt+0x110), and `+0xE6C` bit 0x20000 set or
/// cleared.
pub fn set_visible_e6c(e6c: u32, visible: bool) -> u32 {
    if visible {
        e6c | 0x2_0000
    } else {
        e6c & !0x2_0000
    }
}

/// Original: 0x00B62B20 (Em0030: voice): only with a voice object `+0xA50`,
/// vt+0x344 with channel 3 and the two arguments.
pub fn voice_channel(has_voice: bool) -> Option<u32> {
    has_voice.then_some(3)
}

/// Original: 0x00B62AD0 (Em0030: angle of the target's facing to it):
/// without a target `None`; else the yaw from the target to the Gekko
/// (`0x00A8EC30` on the Gekko's `+0x40`, *inferred*: called on the target)
/// minus the target's yaw `+0x94`, wrapped to ±π (`0x00DDBA30`).
pub fn facing_angle(target: Option<(Vec3, f32)>, own: Vec3) -> Option<f32> {
    let (tp, tyaw) = target?;
    let d = own - tp;
    Some(crate::event_camera::wrap_angle(d.x.atan2(d.z) - tyaw))
}

/// Original: 0x00B62B50 (Em0030: not hidden): `+0xE68` bits 0x10000 and
/// 0x4000000 both clear.
pub fn not_hidden(e68: u32) -> bool {
    e68 & 0x1_0000 == 0 && e68 & 0x400_0000 == 0
}

/// Original: 0x00B62E10 (Em0030 vt+0x2D4): out of hit points (the model
/// work word `0x00AC8A50` is 0).
pub fn out_of_hp(work: u32) -> bool {
    work == 0
}

/// Original: 0x00B632F0 (Em0030: end when the held item lets go): the body
/// returns to the wait unless the attacker `+0x4F0` link exists, is of the
/// item holder class `0x01BE9DB8` and its vt+0x158(0, `+0x4F0`) refuses.
pub fn holder_lets_go(holder: Option<bool>) -> bool {
    match holder {
        Some(accepts) => accepts,
        None => true,
    }
}

/// The leg slots `+0xE54` / `+0xE58` (object ids) and each leg's `+0xBAC`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LegSlots {
    pub obj: [Option<u32>; 2],
    pub bac: [bool; 2],
}

impl LegSlots {
    /// Original: 0x00B69290 (Em0030 vt+0x258, attach a leg): with a link
    /// the linked object, if it is a leg (class `0x01BE9D70`), goes into
    /// the slot with its `+0xBAC` = 1; a non-leg clears the slot. `is_leg`
    /// is `None` without a linked object.
    pub fn attach(&mut self, slot: usize, linked: bool, obj: u32, is_leg: Option<bool>) {
        if !linked || slot > 1 {
            return;
        }
        if is_leg == Some(true) {
            self.obj[slot] = Some(obj);
            self.bac[slot] = true;
        } else {
            self.obj[slot] = None;
        }
    }

    /// Original: 0x00B69340 (Em0030 vt+0x260, detach a leg): with a link a
    /// leg object's `+0xBAC` is cleared, and the slot always emptied.
    pub fn detach(&mut self, slot: usize, linked: bool, is_leg: bool) {
        if !linked || slot > 1 {
            return;
        }
        if is_leg {
            self.bac[slot] = false;
        }
        self.obj[slot] = None;
    }

    /// Original: 0x00B69B40 (pre-draw, tail): both legs' `+0xBAC` and
    /// `+0xBB0` cleared (`+0xBB0` is `legs::Legs::attack`).
    pub fn pre_draw(&mut self) {
        self.bac = [false; 2];
    }
}

/// What `0x00B69B40` (vt+0x104, pre-draw) does besides the legs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreDraw {
    /// `+0xE68` |= 0x20000000.
    pub e68_or: u32,
    /// In event 0x46 the Gekko is placed on Raiden's bone `0xF00`.
    pub bone: u32,
    /// The four sound slots reset (`0x00A84720`, then `0x00A84780` at
    /// (0, 0, 0) with volume 1).
    pub sound_slots: u32,
}

/// Original: 0x00B69B40.
pub const PRE_DRAW: PreDraw = PreDraw { e68_or: 0x2000_0000, bone: 0xF00, sound_slots: 4 };

/// Original: 0x00B69B40: the angles of a placement matrix (rows x, y, z):
/// pitch = asin(−x.z / |z|), yaw = atan2(z.x / |z|, z.z / |z|), roll =
/// atan2(x.y / |y|, x.x / |x|) — written to `+0x94`, `+0x90`, `+0x98`.
/// (`0x00DDBAA0` is the clamped asin.)
pub fn matrix_angles(x: Vec3, y: Vec3, z: Vec3) -> (f32, f32, f32) {
    let (lx, ly, lz) = (x.length(), y.length(), z.length());
    let pitch = (-(x.z) / lz).clamp(-1.0, 1.0).asin();
    let yaw = (z.x / lz).atan2(z.z / lz);
    let roll = (x.y / ly).atan2(x.x / lx);
    (pitch, yaw, roll)
}

/// The `SetInfo` fields placement reads, by their offsets (the enemy keeps
/// the `0x00CA1790` record at `+0xAB0`, see `enemy::set`).
#[derive(Debug, Clone, Copy, Default)]
pub struct PlaceIn {
    /// `+0xAFC` = `SetRtn` (kept in `+0x19E8`) and `+0xB84` = `InitialRtn`
    /// (kept in `+0x19EC`).
    pub afc: i32,
    pub b84: i32,
    /// `+0xB08` = `PathNo`: the route (-1 none).
    pub route: i32,
    /// `+0xB24` = `BezierNo`: the path (-1 none).
    pub path: i32,
    /// `+0xB8C` = `InitialPos`.
    pub point: Vec3,
    /// `SetFlag` (`+0x4A8`).
    pub set_flag: u32,
    /// `+0x764`: a group member (`0x008E59C0(2)` at a jump entrance).
    pub grouped: bool,
}

impl PlaceIn {
    /// The placement fields of a `SetInfo`. `grouped` (`+0x764`) is not a
    /// `SetInfo` field (its writer is not traced) and stays false.
    pub fn from_set_info(i: &crate::enemy::set::SetInfo) -> PlaceIn {
        PlaceIn {
            afc: i.set_rtn,
            b84: i.initial_rtn,
            route: i.path_no,
            path: i.bezier_no,
            point: i.initial_pos,
            set_flag: i.set_flag,
            grouped: false,
        }
    }
}

/// What placement decides.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaceOut {
    /// The requests in order (`0x00B66B20`, the last one stands).
    pub requests: Vec<u32>,
    /// `+0x18B0` (= `+0x1870` for a route walk, `+0x1960` for a jump
    /// entrance).
    pub home: Option<Vec3>,
    /// `+0xDF8`: the queued action.
    pub queued: Option<u32>,
    pub group_call: bool,
}

/// Original: 0x00B69F50 (Em0030 vt+0x264, placement): a route with kind
/// `+0xAFC` 1 walks it (`0x10005`); a path follows it (`0x10009`); kinds
/// `+0xB84` 1 / 2 enter with a jump (`0xC0000`, `0xC0001` when there is a
/// path); `SetFlag` 0x20 queues the startle `0x40006`. The caution cones
/// are [`sight_cones`].
pub fn placement(i: PlaceIn) -> PlaceOut {
    let mut o = PlaceOut::default();
    if i.route != -1 && i.afc == 1 {
        o.home = Some(i.point);
        o.requests.push(0x10005);
    }
    if i.path != -1 {
        o.requests.push(0x10009);
    }
    if i.b84 == 1 || i.b84 == 2 {
        o.home = Some(i.point);
        o.requests.push(if i.path == -1 { 0xC0000 } else { 0xC0001 });
        o.group_call = i.grouped;
    }
    if i.set_flag & 0x20 != 0 {
        o.queued = Some(0x40006);
    }
    o
}

/// Original: 0x00B69F50: the caution object's cones from `ReflexView*` /
/// `ScoutView*` (degrees → radians, distance as is), each only when its
/// distance is positive; the cone is written to both halves (`+0xC` and
/// `+0x30`, `+0x18` and `+0x3C`).
pub fn sight_cones(reflex: (f32, f32, f32), scout: (f32, f32, f32)) -> [Option<(f32, f32, f32)>; 2] {
    let deg = 0.017453292_f32;
    let c = |v: (f32, f32, f32)| (v.2 > 0.0).then(|| (v.0 * deg, v.1 * deg, v.2));
    [c(reflex), c(scout)]
}

/// One frame of a path-following body: the motion to play, the path speed
/// factor and whether the body ends.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PathStep {
    pub step: u32,
    /// (unit, blend, flags).
    pub play: Option<(u32, f32, u32)>,
    /// The path is followed this frame at this factor of the frame time
    /// (`0x00A581B0`, position x / z, yaw toward the tangent 0.25 ahead).
    pub follow: Option<f32>,
    /// The path's distance reset to 0.
    pub reset: bool,
    /// The cut control's flag vt+0x1D4.
    pub vt1d4: Option<bool>,
    pub turn: bool,
    pub done: bool,
}

/// Original: 0x00B63170 (Em0030 exec 0x10009, follow a path): step 0 plays
/// unit 9 (blend 0, the path missing is reported and ends the body), the
/// distance `[0x249]` = 0 and the speed `[0x24A]` = 0.05; step 1 follows
/// the path at 0.05 × dt and ends (`SetWait`) at its end.
pub fn follow_path(step: u32, path_present: bool, at_end: bool) -> PathStep {
    let mut o = PathStep { step, ..Default::default() };
    if step == 0 {
        if !path_present {
            o.done = true;
        }
        o.play = Some((9, 0.0, 0));
        o.step = 1;
        o.reset = true;
    } else if step != 1 {
        return o;
    }
    o.follow = Some(0.05);
    if at_end {
        o.done = true;
    }
    o
}

/// Original: 0x00B6A9A0 (Em0030 exec 0xC0001, jump in on a path; route
/// kind 2 uses the second unit set). Step 0 unit `0xE` / `0x8C`; step 1
/// waits for motion flag 10 (the path missing is reported and ends), then
/// the distance 0; steps 2 and 4 follow the path at 0.7 × dt (step 2 until
/// the motion ends, step 4 until the path ends); step 3 unit `0xF` / `0x8D`
/// with the cut flag on; step 5 unit `0x10` / `0x8E` with it off; step 6
/// ends with the motion. Steps 1 turn (0.1, 0.01°, 2°).
pub fn jump_in(step: u32, kind2: bool, flag10: bool, motion_end: bool, path_end: bool) -> PathStep {
    let mut o = PathStep { step, ..Default::default() };
    let u = |a: u32, b: u32| if kind2 { b } else { a };
    match step {
        0 | 1 => {
            if step == 0 {
                o.play = Some((u(0xE, 0x8C), 0.0, 0x800_0000));
                o.step = 1;
            }
            if flag10 {
                o.step = 2;
                o.reset = true;
            }
            o.turn = true;
        }
        2 => {
            o.follow = Some(0.7);
            if motion_end {
                o.step = 3;
            }
        }
        3 | 4 => {
            if step == 3 {
                o.vt1d4 = Some(true);
                o.play = Some((u(0xF, 0x8D), 1.0 / 12.0, if kind2 { 0x800_0000 } else { 0 }));
                o.step = 4;
            }
            o.follow = Some(0.7);
            if path_end {
                o.step = 5;
            }
        }
        5 | 6 => {
            if step == 5 {
                o.vt1d4 = Some(false);
                o.play = Some((u(0x10, 0x8E), 1.0 / 12.0, 0x800_0000));
                o.step = 6;
            }
            if motion_end {
                o.done = true;
            }
        }
        _ => {}
    }
    o
}

/// Original: 0x00B6A9A0 (end): `+0xE68` bit 0x8000000 (stuck-ready) is set
/// only after a route-kind-2 entrance; then the queued action `+0xDF8` or
/// `SetWait`, then vt+0x314 and, in a group, `0x008E5AC0(2)`.
pub fn jump_in_end(e68: u32, kind2: bool, queued: Option<u32>) -> (u32, Option<u32>) {
    let mut v = e68 & !0x800_0000;
    if kind2 {
        v |= 0x800_0000;
    }
    (v, queued)
}

/// Original: 0x00B6AE90 (Em0030 exec 0x20001, lost): unit `0x4D` (blend
/// 1/6, flags 0x8000000), `+0x920` = 90; when it ends the walk goal is
/// the home point `+0x18B0` (no route; the walk point reached flag
/// cleared) or the route's point (`0x00A8D790`), then `0x10008` and
/// `+0xE68` bit 0x8000000 cleared.
pub const LOST_UNIT: (u32, f32, f32) = (0x4D, 1.0 / 6.0, 90.0);

/// Original: 0x00B6B790 (Em0030 vt+0x19C, hit relay): a hit without a part
/// (`+0x84` = −1) goes to vt+0x1AC with the attacker `+0x144`, the record,
/// its `+0x12C` and a copy of its matrix (`+0x40`, translation from
/// `+0x100`); a hit on a part goes to vt+0x1A8. Returns the slot.
pub fn hit_relay_slot(part: i16) -> u32 {
    if part == -1 {
        0x1AC
    } else {
        0x1A8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feet_follow_the_body() {
        let mut f = [Vec3::new(1.0, 5.0, 1.0), Vec3::ZERO];
        feet_on_set_pos(&mut f, Vec3::new(3.0, 0.0, 4.0), Vec3::new(1.0, 9.0, 1.0));
        assert_eq!(f[0], Vec3::new(3.0, 5.0, 4.0));
        feet_on_move_by(&mut f, Vec3::new(-1.0, 7.0, 1.0));
        assert_eq!(f[1], Vec3::new(1.0, 0.0, 4.0));
    }

    #[test]
    fn legless_think_steps() {
        let i = LeglessThinkIn { has_target: true, step: 1, dist2: 3.9, free: true, ..Default::default() };
        let o = legless_think(i);
        assert_eq!((o.step, o.set_93c), (2, Some(90.0)));
        assert_eq!(legless_think(LeglessThinkIn { dist2: 4.0, ..i }).step, 1);
        let o = legless_think(LeglessThinkIn { step: 3, e68_4000: true, timer: 0.5, dt: 1.0, ..Default::default() });
        assert_eq!((o.step, o.timer), (4, -0.5));
        assert_eq!(legless_think(LeglessThinkIn { step: 3, d94_bit1: true, ..Default::default() }).step, 4);
    }

    #[test]
    fn small_slots() {
        assert_eq!(hold_release(0, 1.0, 2.0), (1.0, false));
        assert_eq!(hold_release(1, 1.0, 2.0), (-1.0, true));
        assert_eq!(set_visible_e6c(1, true), 0x20001);
        assert_eq!(set_visible_e6c(0x20001, false), 1);
        assert!(not_hidden(0x8000));
        assert!(!not_hidden(0x400_0000));
        assert!(!not_hidden(0x1_0000));
        assert_eq!(voice_channel(true), Some(3));
        assert!(holder_lets_go(None) && holder_lets_go(Some(true)) && !holder_lets_go(Some(false)));
        let a = facing_angle(Some((Vec3::ZERO, 0.0)), Vec3::new(1.0, 0.0, 0.0)).unwrap();
        assert!((a - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(facing_angle(None, Vec3::ZERO), None);
    }

    #[test]
    fn leg_slots() {
        let mut s = LegSlots::default();
        s.attach(1, true, 7, Some(true));
        assert_eq!((s.obj[1], s.bac[1]), (Some(7), true));
        s.detach(1, true, true);
        assert_eq!((s.obj[1], s.bac[1]), (None, false));
        s.attach(0, true, 9, Some(false));
        assert_eq!(s.obj[0], None);
    }

    #[test]
    fn placement_kinds() {
        let p = PlaceIn { afc: 1, b84: 2, route: 3, path: 4, point: Vec3::X, set_flag: 0x20, grouped: true };
        let o = placement(p);
        assert_eq!(o.requests, vec![0x10005, 0x10009, 0xC0001]);
        assert_eq!((o.home, o.queued, o.group_call), (Some(Vec3::X), Some(0x40006), true));
        let o = placement(PlaceIn { route: -1, path: -1, b84: 1, ..Default::default() });
        assert_eq!(o.requests, vec![0xC0000]);
        let c = sight_cones((90.0, 45.0, 10.0), (0.0, 0.0, 0.0));
        assert!((c[0].unwrap().0 - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(c[1], None);
    }

    #[test]
    fn path_bodies() {
        let o = follow_path(0, true, false);
        assert_eq!((o.step, o.play, o.follow), (1, Some((9, 0.0, 0)), Some(0.05)));
        assert!(follow_path(1, true, true).done);
        assert!(follow_path(0, false, false).done);
        let o = jump_in(0, true, false, false, false);
        assert_eq!(o.play, Some((0x8C, 0.0, 0x800_0000)));
        assert_eq!(jump_in(1, false, true, false, false).step, 2);
        let o = jump_in(3, false, false, false, true);
        assert_eq!((o.play, o.step, o.vt1d4), (Some((0xF, 1.0 / 12.0, 0)), 5, Some(true)));
        assert!(jump_in(6, false, false, true, false).done);
        assert_eq!(jump_in_end(0x800_0001, false, None).0, 1);
        assert_eq!(jump_in_end(0, true, Some(5)), (0x800_0000, Some(5)));
    }

    #[test]
    fn relay_slots() {
        assert_eq!(hit_relay_slot(-1), 0x1AC);
        assert_eq!(hit_relay_slot(3), 0x1A8);
    }

    #[test]
    fn matrix_angles_identity() {
        let (p, y, r) = matrix_angles(Vec3::X, Vec3::Y, Vec3::Z);
        assert!(p.abs() < 1e-6 && y.abs() < 1e-6 && r.abs() < 1e-6);
    }

    #[test]
    fn place_in_from_set_info() {
        let info = crate::enemy::set::SetInfo {
            corps: 0, group: 0, set_no: 0, id: 0x20030, trans: Vec3::ZERO, rotation: 0.0, set_type: 0, kind: 0, set_flag: 0x20, set_rtn: 1, hp: -1,
            path_no: 4, bezier_no: -1, initial_rtn: 2, initial_pos: Vec3::new(1.0, 2.0, 3.0), reflex_view: (60.0, 15.0, 15.0), scout_view: (60.0, 20.0, 25.0), item_alias: 0, free0: -1,
            drop_item_normal: 0, drop_item_stealth: 0, viscera_table_no: 0,
        };
        let p = PlaceIn::from_set_info(&info);
        assert_eq!((p.afc, p.b84, p.route, p.path, p.set_flag, p.grouped), (1, 2, 4, -1, 0x20, false));
        let o = placement(p);
        assert_eq!(o.requests, vec![0x10005, 0xC0000]);
        assert_eq!((o.home, o.queued), (Some(Vec3::new(1.0, 2.0, 3.0)), Some(0x40006)));
        let ts = crate::blade::TimeScale { world: 0.4, player: 0.8 };
        assert_eq!((ts.channel(0), ts.channel(1), ts.channel(crate::blade::ENEMY_CHANNEL), ts.channel(3)), (0.4, 0.8, 0.4, 0.4));
    }
}
