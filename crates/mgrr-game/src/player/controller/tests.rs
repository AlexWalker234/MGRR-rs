use super::*;

/// The ninja run's paired units: the gear loops are mirror pairs, the
/// gear-up and the stops a motion per leading foot (what `by_foot_phase`
/// picks by), the lean side units the same stride leaning both ways.
/// Ninja-running at a 2.5 m gap to a long slab: the long cliff, landing
/// on the far slab.
#[test]
#[ignore]
fn ninja_run_jumps_a_gap() {
    gap_run((12.5, 40.0), Some(true));
}

/// A 2 m gap to a 1 m beam: the short cliff.
#[test]
#[ignore]
fn ninja_run_hops_to_a_beam() {
    gap_run((12.0, 13.0), Some(false));
}

/// Boxes as convex bodies (faces out), one body each.
pub(super) fn box_world(boxes: &[(Vec3, Vec3)]) -> CollisionWorld {
    use crate::collision::Tri;
    let mut w = CollisionWorld::default();
    for (body, &(lo, hi)) in boxes.iter().enumerate() {
        let c = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let v = [c(lo.x, lo.y, lo.z), c(hi.x, lo.y, lo.z), c(hi.x, hi.y, lo.z), c(lo.x, hi.y, lo.z), c(lo.x, lo.y, hi.z), c(hi.x, lo.y, hi.z), c(hi.x, hi.y, hi.z), c(lo.x, hi.y, hi.z)];
        for f in [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [3, 2, 6, 7], [0, 3, 7, 4], [1, 2, 6, 5]] {
            for (a, b, cc) in [(f[0], f[1], f[2]), (f[0], f[2], f[3])] {
                let mut n = (v[b] - v[a]).cross(v[cc] - v[a]).normalize();
                if n.dot((v[a] + v[b] + v[cc]) / 3.0 - (lo + hi) * 0.5) < 0.0 {
                    n = -n;
                }
                w.tris.push(Tri { a: v[a], b: v[b], c: v[cc], n, body: body as u32, solid: true });
            }
        }
        w.bodies.push(crate::collision::BodyInfo { name: format!("b{body}"), material: None, flags: None, main_attr: 0, attr_flags: 0, source: String::new(), instance: None });
    }
    w.build();
    w
}

/// Ninja-running at a wall `h` high and 1 m thick: the high / anyway-high
/// jump, ending on its top or past it, above the floor.
fn wall_run(h: f32, want_anyway: bool) {
    let vfs = mgrr_vfs::Vfs::open_default().unwrap();
    let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
    let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
    let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 40.0)), (Vec3::new(-10.0, 0.0, 5.0), Vec3::new(10.0, h, 6.0))]);
    let mut c = Controller::new(lib, Vec3::new(0.0, 0.0, -10.0), 0.0);
    let pad = PadState { held: action::NINJA_RUN, left: Vec2::new(0.0, -1000.0), ..Default::default() };
    let mut jumped = false;
    let mut top = f32::MIN;
    for _ in 0..240 {
        c.tick(&pad, 0.0, &w);
        jumped |= c.act == (Act::HighJump { anyway: want_anyway });
        top = top.max(c.body.pos.y);
    }
    assert!(jumped, "no high jump: {:?} at {:?}", c.act, c.body.pos);
    assert!(top > h - 0.5 && c.body.pos.y > -0.1, "top {top} end {:?} {:?}", c.act, c.body.pos);
}

/// Ninja-running at a 0.5 m thick slab at z 5 between heights `y`
/// flagged `bit`: the dive roll / the slide, after which Raiden is on
/// the floor in another state (`past`: beyond the slab), never inside it.
fn surface_run(bit: u32, y: (f32, f32), want: Act, past: bool) {
    let vfs = mgrr_vfs::Vfs::open_default().unwrap();
    let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
    let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
    let mut w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 200.0)), (Vec3::new(-10.0, y.0, 5.0), Vec3::new(10.0, y.1, 5.5))]);
    w.bodies[1].attr_flags = bit;
    let mut c = Controller::new(lib, Vec3::new(0.0, 0.0, -5.0), 0.0);
    let pad = PadState { held: action::NINJA_RUN, left: Vec2::new(0.0, -1000.0), ..Default::default() };
    let (mut entered, mut after) = (false, false);
    for _ in 0..300 {
        c.tick(&pad, 0.0, &w);
        entered |= c.act == want;
        after |= entered && c.act != want && (!past || c.body.pos.z > 6.0) && c.body.pos.y > -0.1;
        let p = c.body.pos;
        let inside = p.z > 5.0 - 0.3 && p.z < 5.5 + 0.3 && p.y < y.1 - 0.1 && p.y + 1.8 > y.0 + 0.1;
        assert!(!inside, "inside the slab: {:?} at {p:?}", c.act);
    }
    assert!(entered, "no {want:?}: {:?} at {:?}", c.act, c.body.pos);
    assert!(after, "{:?} at {:?}", c.act, c.body.pos);
}

/// Ninja-running from `start` (z) through `boxes`: `want` happens and
/// Raiden ends past `z` at least `y` up in another state.
fn leap_run(boxes: &[(Vec3, Vec3)], start: f32, want: Act, (z, y): (f32, f32)) {
    let vfs = mgrr_vfs::Vfs::open_default().unwrap();
    let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
    let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
    let w = box_world(boxes);
    let mut c = Controller::new(lib, Vec3::new(0.0, 0.0, start), 0.0);
    let pad = PadState { held: action::NINJA_RUN, left: Vec2::new(0.0, -1000.0), ..Default::default() };
    let (mut entered, mut after, mut seen) = (false, false, Vec::new());
    for _ in 0..300 {
        c.tick(&pad, 0.0, &w);
        if seen.last() != Some(&c.act.name()) {
            seen.push(c.act.name());
        }
        entered |= c.act == want;
        after |= entered && c.act != want && c.body.pos.z > z && c.body.pos.y > y;
    }
    assert!(entered && after, "{want:?}: {seen:?} end {:?}", c.body.pos);
}

/// A 1.5 m block 1.2 m ahead: the middle cat leap onto it.
#[test]
#[ignore]
fn ninja_run_middle_cat_leap() {
    let floor = (Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 40.0));
    leap_run(&[floor, (Vec3::new(-10.0, 0.0, 1.2), Vec3::new(10.0, 1.5, 6.0))], 0.0, Act::MiddleCatLeap, (1.3, 1.3));
}

/// A 2 m gap to a slab 1 m higher: the uneven cliff.
#[test]
#[ignore]
fn ninja_run_uneven_cliff() {
    leap_run(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 10.0)), (Vec3::new(-10.0, -5.0, 12.0), Vec3::new(10.0, 1.0, 40.0))], -10.0, Act::UnevenCliff, (12.0, 0.9));
}

/// A 4 m gap to a ledge 2.5 m higher: the cat leap.
#[test]
#[ignore]
fn ninja_run_cat_leap() {
    leap_run(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 10.0)), (Vec3::new(-10.0, -5.0, 14.0), Vec3::new(10.0, 2.5, 40.0))], -10.0, Act::CatLeap, (14.0, -10.0));
}

/// The tower run on a face leaning 15° (normal n): Raiden stays on the
/// face (within 2 cm), keeps n as his up vector and covers ground at
/// about 0.1575 m a frame with the stick forward.
#[test]
#[ignore]
fn tower_run_on_a_leaning_face() {
    use crate::collision::Tri;
    let vfs = mgrr_vfs::Vfs::open_default().unwrap();
    let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
    let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
    let n = Vec3::new(0.0, 15f32.to_radians().sin(), -15f32.to_radians().cos());
    let (a, b) = (Vec3::X, n.cross(Vec3::X).normalize());
    let corner = |i: f32, j: f32| a * i * 100.0 + b * j * 300.0;
    let mut w = CollisionWorld::default();
    for (p, q, r) in [(corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0)), (corner(-1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0))] {
        w.tris.push(Tri { a: p, b: q, c: r, n, body: 0, solid: false });
    }
    w.bodies.push(crate::collision::BodyInfo { name: "face".into(), material: None, flags: None, main_attr: 0, attr_flags: 0, source: String::new(), instance: None });
    w.build();
    let start = b * 50.0;
    let mut c = Controller::new(lib, start, 0.0);
    let up = Controller::tower_face_up(&w, start + n * 0.5).unwrap_or(n);
    c.start_tower_run(start, 0.0, up);
    let pad = PadState { left: Vec2::new(0.0, -1000.0), ..Default::default() };
    for _ in 0..120 {
        c.tick(&pad, 0.0, &w);
        assert_eq!(c.act, Act::TowerRun);
        assert!(c.body.pos.dot(n).abs() < 0.02, "off the face: {:?}", c.body.pos);
        // The integrator's fall (0.3, `0x00BA5250` step 0) lands on the face every frame.
        assert!(c.tower.vy.abs() < 1e-6 && c.tower.gravity == 0.3, "vy {}", c.tower.vy);
    }
    assert!(c.up.abs_diff_eq(n, 1e-3), "{:?}", c.up);
    let moved = (c.body.pos - start).length();
    assert!(moved > 15.0 && moved < 40.0, "moved {moved}");
}

/// Sam's duel: X is `0x7B` (`a0e4` in the prologue) and the stick
/// walks, never runs.
#[test]
#[ignore]
fn duel_attack() {
    let vfs = mgrr_vfs::Vfs::open_default().unwrap();
    let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
    let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
    let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 40.0))]);
    let mut c = Controller::new(lib, Vec3::ZERO, 0.0);
    c.duel = true;
    c.prologue = true;
    // `0x00C064C0`: the duel arm's effect `0x1BD` in the controller `+0xC40`.
    let first = c.tick(&PadState::default(), 0.0, &w);
    assert!(c.duel_arm() && first.fx.iter().any(|e| e.est == 0x1BD && e.ctl == Some(0xC40)));
    let x = PadState { held: action::LIGHT_ATTACK, pressed: action::LIGHT_ATTACK, ..Default::default() };
    c.tick(&x, 0.0, &w);
    assert_eq!(c.act, Act::Attack { chain: Chain::Duel, step: 0x467 });
    assert!(c.player.is("pl0010_a0e4"));
    for _ in 0..200 {
        c.tick(&PadState::default(), 0.0, &w);
    }
    let run = PadState { left: Vec2::new(0.0, -1000.0), ..Default::default() };
    for _ in 0..30 {
        c.tick(&run, 0.0, &w);
        assert_ne!(c.act, Act::Run);
    }
    assert_eq!(c.act, Act::Walk);
}

/// A jump hit by the Gekko's attack 8 (`+0x90` bit 24): `0xD3` drives
/// Raiden down, the landing goes on to `0xD4`, the get-up and Idle.
#[test]
#[ignore]
fn knocked_down_from_the_air() {
    let vfs = mgrr_vfs::Vfs::open_default().unwrap();
    let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
    let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
    let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 40.0))]);
    let mut c = Controller::new(lib, Vec3::ZERO, 0.0);
    let jump = PadState { held: action::JUMP, pressed: action::JUMP, ..Default::default() };
    c.tick(&jump, 0.0, &w);
    for _ in 0..20 {
        c.tick(&PadState::default(), 0.0, &w);
    }
    assert!(c.act.airborne() && c.body.pos.y > 0.3, "{:?} {:?}", c.act, c.body.pos);
    let spec = super::super::damage::HitSpec { level: 7, f8c: 0, f90: 0x100_0000 };
    c.on_enemy_hit(Vec3::new(0.0, 0.0, 3.0), 10, spec);
    assert_eq!((c.act, c.damage_action), (Act::Damage, 0xD3));
    let mut seen = Vec::new();
    for _ in 0..400 {
        c.tick(&PadState::default(), 0.0, &w);
        if seen.last() != Some(&c.damage_action) {
            seen.push(c.damage_action);
        }
        if c.act == Act::Idle {
            break;
        }
    }
    assert_eq!(c.act, Act::Idle, "{seen:x?}");
    assert!(seen.contains(&0xD4) && seen.contains(&0xCD), "{seen:x?}");
}

#[test]
#[ignore]
fn ninja_run_dive_roll() {
    // The proxy keeps colliding in the roll (only its gravity is off,
    // `0x008E9360`): Raiden rolls up to the slab, not through it.
    surface_run(freerun::attr::DIVE_ROLL, (1.0, 3.0), Act::DiveRoll, false);
}

#[test]
#[ignore]
fn ninja_run_slide() {
    surface_run(freerun::attr::SLIDING, (0.05, 0.25), Act::Sliding, true);
}

/// Falling with the stick and button by a wall whose top is 0.95 m above
/// the feet and 0.8 m ahead: the grab from over (`0x00B8B920`), pulled to
/// the absorb point, `0xC4` → `0xC7`, then the end check lands Raiden
/// on the wall's top.
#[test]
#[ignore]
fn wall_grab_from_over() {
    let vfs = mgrr_vfs::Vfs::open_default().unwrap();
    let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
    let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
    let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 40.0)), (Vec3::new(-10.0, 0.0, 5.0), Vec3::new(10.0, 3.95, 8.0))]);
    let mut c = Controller::new(lib, Vec3::new(0.0, 3.0, 4.2), 0.0);
    let pad = PadState { held: action::NINJA_RUN, left: Vec2::new(0.0, -1000.0), ..Default::default() };
    c.body.vel_y = -1.0;
    c.body.grounded = false;
    c.analysis = freerun::Query { world: &w, k: &c.lib.constants, pos: c.body.pos, fwd: Vec3::Z }.analyze();
    assert_eq!(c.wall_candidate(&pad, &w), Some(WallKind::Over), "{:?}", c.analysis.wall);
    assert!(c.wall_request(&pad, &w));
    assert_eq!(c.act, Act::WallGrab { over: true });
    let mut seen_c7 = false;
    for _ in 0..240 {
        c.tick(&pad, 0.0, &w);
        seen_c7 |= c.wall.unit == WALL_GRAB_UNITS[3];
        if !matches!(c.act, Act::WallGrab { .. }) {
            break;
        }
    }
    assert!(seen_c7 && !matches!(c.act, Act::WallGrab { .. }), "{:?} at {:?}", c.act, c.body.pos);
    assert!(c.body.pos.y > 3.5 && c.body.pos.z > 5.0, "{:?} at {:?}", c.act, c.body.pos);
}

#[test]
#[ignore]
fn ninja_run_high_jump() {
    wall_run(3.0, false);
}

/// A 5 m wall is more than the anyway-high jump can climb: the exe launches
/// it for 3 m (+ the radius) at 3 m ahead (`0x00BA8CD0`; the wall's own
/// height only enters for the `_hvk_4m` bodies of phase 0x710), and its wall
/// request at `0xB5` frame 8 (`0x00BDCC40`) finds Raiden rising several
/// metres from the top (the grabs need the top 0.9..1.1 m above the feet,
/// within 1 m). So Raiden hops at the face again and again, never above
/// 3 m + the radius, never onto the top and never into the wall (the old
/// expectation, that he ends on a 5 m top, contradicted the exe).
#[test]
#[ignore]
fn ninja_run_anyway_high_jump() {
    let vfs = mgrr_vfs::Vfs::open_default().unwrap();
    let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
    let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
    let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 40.0)), (Vec3::new(-10.0, 0.0, 5.0), Vec3::new(10.0, 5.0, 6.0))]);
    let mut c = Controller::new(lib, Vec3::new(0.0, 0.0, -10.0), 0.0);
    let pad = PadState { held: action::NINJA_RUN, left: Vec2::new(0.0, -1000.0), ..Default::default() };
    let (mut entries, mut top, mut front) = (0, f32::MIN, f32::MIN);
    let mut was = false;
    for _ in 0..400 {
        c.tick(&pad, 0.0, &w);
        let now = c.act == (Act::HighJump { anyway: true });
        entries += (now && !was) as u32;
        was = now;
        top = top.max(c.body.pos.y);
        front = front.max(c.body.pos.z);
    }
    assert!(entries >= 2, "{entries} anyway jumps, now {:?} at {:?}", c.act, c.body.pos);
    assert!(top > 2.5 && top < 3.0 + freerun::RADIUS + 0.1, "top {top}");
    assert!(front < 5.0, "into the wall: z {front}");
}

fn gap_run(far: (f32, f32), want_long: Option<bool>) {
    use crate::collision::Tri;
    let vfs = mgrr_vfs::Vfs::open_default().unwrap();
    let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
    let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
    let mut w = CollisionWorld::default();
    let mut slab = |lo: Vec3, hi: Vec3, body: u32| {
        let c = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let v = [c(lo.x, lo.y, lo.z), c(hi.x, lo.y, lo.z), c(hi.x, hi.y, lo.z), c(lo.x, hi.y, lo.z), c(lo.x, lo.y, hi.z), c(hi.x, lo.y, hi.z), c(hi.x, hi.y, hi.z), c(lo.x, hi.y, hi.z)];
        for f in [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [3, 2, 6, 7], [0, 3, 7, 4], [1, 2, 6, 5]] {
            for (a, b, cc) in [(f[0], f[1], f[2]), (f[0], f[2], f[3])] {
                let mut n = (v[b] - v[a]).cross(v[cc] - v[a]).normalize();
                if n.dot((v[a] + v[b] + v[cc]) / 3.0 - (lo + hi) * 0.5) < 0.0 {
                    n = -n;
                }
                w.tris.push(Tri { a: v[a], b: v[b], c: v[cc], n, body, solid: true });
            }
        }
    };
    slab(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 10.0), 0);
    slab(Vec3::new(-10.0, -5.0, far.0), Vec3::new(10.0, 0.0, far.1), 1);
    w.bodies.push(crate::collision::BodyInfo { name: "a".into(), material: None, flags: None, main_attr: 0, attr_flags: 0, source: String::new(), instance: None });
    w.bodies.push(crate::collision::BodyInfo { name: "b".into(), material: None, flags: None, main_attr: 0, attr_flags: 0, source: String::new(), instance: None });
    w.build();
    let mut c = Controller::new(lib, Vec3::new(0.0, 0.0, -10.0), 0.0);
    let pad = PadState { held: action::NINJA_RUN, left: Vec2::new(0.0, -1000.0), ..Default::default() };
    let mut cliff = false;
    let mut landed = false;
    for _ in 0..200 {
        c.tick(&pad, 0.0, &w);
        cliff |= matches!(c.act, Act::Cliff { long } if want_long.is_none_or(|w| w == long));
        landed |= !matches!(c.act, Act::Cliff { .. } | Act::Fall { .. } | Act::Jump) && c.body.pos.z > far.0 && c.body.pos.y > -0.05;
    }
    assert!(cliff, "no gap jump: {:?} at {:?}", c.act, c.body.pos);
    assert!(landed, "fell: {:?} at {:?}", c.act, c.body.pos);
}

#[test]
#[ignore]
fn ninja_run_unit_pairs() {
    let vfs = mgrr_vfs::Vfs::open_default().unwrap();
    let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
    let mut lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
    let mut probe = |id: u32| -> (bool, f32, f32) {
        let u = lib.map.get(id).cloned().unwrap();
        let m = lib.motion(&u.motion).unwrap();
        let seq = lib.seq(&u.motion);
        let mut p = MotionPlayer::default();
        p.play(Track { name: u.motion.clone(), motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: u.looping, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror }, 0.0);
        let lead = foot_lead(&lib.skeleton, &mut p);
        let mut pose = mgrr_anim::Pose::default();
        p.pose(&lib.skeleton, &mut pose);
        let mut w = Vec::new();
        lib.skeleton.world_matrices(&pose, &mut w);
        (u.mirror, lead, w[lib.skeleton.index_of(0x005).unwrap()].w_axis.x)
    };
    for pair in [anim::NINJA_GEAR_MIN, anim::NINJA_GEAR_MAX] {
        let (a, b) = (probe(pair[0]), probe(pair[1]));
        assert_ne!(a.0, b.0, "{pair:?}: one of the pair is mirrored");
        assert!((a.1 + b.1).abs() < 0.02 && a.1.abs() > 0.02, "{pair:?}: foot leads {} / {}", a.1, b.1);
    }
    for pair in [anim::NINJA_GEAR_UP, anim::NINJA_STOP_MAX, anim::NINJA_STOP_MIN] {
        let (a, b) = (probe(pair[0]), probe(pair[1]));
        assert!(a.1 * b.1 < 0.0, "{pair:?}: foot leads {} / {}", a.1, b.1);
    }
    for pair in [anim::NINJA_LEAN_MIN, anim::NINJA_LEAN_MAX] {
        let (l, r) = (probe(pair[0]), probe(pair[1]));
        assert!((l.1 - r.1).abs() < 0.01 && l.2 * r.2 < 0.0, "{pair:?}: {l:?} / {r:?}");
    }
}

#[test]
fn turning() {
    // 0.3 of the remaining angle, at most 30° a tick.
    let y = turn_toward(0.0, 1.0, 0.3, TURN_MAX, 0.0);
    assert!((y - 0.3).abs() < 1e-6);
    let y = turn_toward(0.0, 3.0, 0.3, TURN_MAX, 0.0);
    assert!((y - TURN_MAX).abs() < 1e-6);
    // Within the threshold nothing happens; wrap-around takes the short way.
    assert_eq!(turn_toward(0.0, 0.1, 0.5, 1.0, 0.12), 0.0);
    // Past the threshold the rate ramps in: 0.08 rad past → 0.306 of it.
    let y = turn_toward(0.0, 0.2, 0.5, 1.0, 0.12);
    assert!((y - 0.2 * 0.5 * 0.08 * TURN_RAMP).abs() < 1e-5, "{y}");
    // Rate 1 with max π snaps.
    assert!((turn_toward(0.0, 2.5, 1.0, std::f32::consts::PI, 0.0) - 2.5).abs() < 1e-6);
    // 3.0 → -3.0 is 0.28 rad through ±π, reached in one step.
    let y = turn_toward(3.0, -3.0, 1.0, 1.0, 0.0);
    assert!((y + 3.0).abs() < 1e-5, "{y}");
    let y = turn_toward(3.0, -3.0, 0.5, 1.0, 0.0);
    assert!(y > 3.0, "{y}");
}

fn jump_lib() -> MotionLib {
    let vfs = mgrr_vfs::Vfs::open_default().unwrap();
    let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
    MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap()
}

/// The jump out of the ninja run is the action jump 5 (`0x00C07A90` →
/// `0x00B94500` → 4, then 5): take-off `0xCF` (`6025`), air `0x7D`
/// (`6021`), the steering goal 0.24 m a frame while the run button is
/// held, the run landing `0x64` (`6023`) -- not `JumpStatePl0010`.
#[test]
#[ignore]
fn ninja_run_jump_is_action_5() {
    let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 60.0))]);
    let mut c = Controller::new(jump_lib(), Vec3::new(0.0, 0.0, -20.0), 0.0);
    let run = PadState { held: action::NINJA_RUN, left: Vec2::new(0.0, -1000.0), ..Default::default() };
    for _ in 0..120 {
        c.tick(&run, 0.0, &w);
    }
    assert_eq!(c.act, Act::NinjaRun);
    let jump = PadState { held: action::NINJA_RUN | action::JUMP, pressed: action::JUMP, ..run };
    c.tick(&jump, 0.0, &w);
    assert_eq!(c.act, Act::Jump);
    assert!(c.air.run && c.player.is("pl0010_6025"), "{:?}", c.player.name());
    let (mut air_unit, mut top, mut fast, mut fell, mut landed_unit) = (false, 0.0f32, 0.0f32, false, String::new());
    for _ in 0..90 {
        let before = c.body.pos;
        c.tick(&run, 0.0, &w);
        air_unit |= c.player.is("pl0010_6021");
        top = top.max(c.body.pos.y);
        if c.act == Act::Jump {
            fast = fast.max((c.body.pos - before).xz().length());
        }
        fell |= matches!(c.act, Act::Fall { ninja: false });
        if c.act == Act::Land && landed_unit.is_empty() {
            landed_unit = c.player.name().to_string();
        }
    }
    assert!(air_unit && top > 1.0, "air {air_unit} top {top}");
    // 0.12 m a frame at the start, eased toward 0.24.
    assert!(fast > 0.15, "peak speed {fast}");
    assert_eq!(landed_unit, "pl0010_6023", "landing {landed_unit} (fall seen {fell})");
}

/// Out of the idle the jump stays action 4: take-off `0x5C` (`0030`), the
/// steering goal 0.12.
#[test]
#[ignore]
fn plain_jump_is_action_4() {
    let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 60.0))]);
    let mut c = Controller::new(jump_lib(), Vec3::ZERO, 0.0);
    for _ in 0..30 {
        c.tick(&PadState::default(), 0.0, &w);
    }
    let jump = PadState { held: action::JUMP, pressed: action::JUMP, left: Vec2::new(0.0, -1000.0), ..Default::default() };
    c.tick(&jump, 0.0, &w);
    assert_eq!(c.act, Act::Jump);
    assert!(!c.air.run && c.player.is("pl0010_0030"), "{:?}", c.player.name());
    let hold = PadState { held: action::JUMP, left: Vec2::new(0.0, -1000.0), ..Default::default() };
    let mut peak = 0.0f32;
    for _ in 0..60 {
        let before = c.body.pos;
        c.tick(&hold, 0.0, &w);
        peak = peak.max((c.body.pos - before).xz().length());
    }
    assert!(peak < 0.15, "peak speed {peak}");
}

/// Run held with the stick pushed from the idle: the jump input's free-run
/// entry (`0x00B94500`) wins and the press is dropped.
#[test]
#[ignore]
fn run_button_before_jump_enters_the_run() {
    let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 60.0))]);
    let mut c = Controller::new(jump_lib(), Vec3::ZERO, 0.0);
    for _ in 0..30 {
        c.tick(&PadState::default(), 0.0, &w);
    }
    let both = PadState { held: action::NINJA_RUN | action::JUMP, pressed: action::JUMP, left: Vec2::new(0.0, -1000.0), ..Default::default() };
    c.tick(&both, 0.0, &w);
    assert_ne!(c.act, Act::Jump);
    assert_eq!(c.jump_buffer, 0);
}

/// A strong press in the ninja run (run button held, stick pushed) is action
/// `0x7A`: unit `0x4B` (`0x00B9D430`), not the ordinary strong chain; without
/// the run button it is the chain's `0x51`. The motion ends in Idle / the run.
#[test]
#[ignore]
fn ninja_run_strong_is_action_7a() {
    let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 60.0))]);
    let mut c = Controller::new(jump_lib(), Vec3::new(0.0, 0.0, -20.0), 0.0);
    let run = PadState { held: action::NINJA_RUN, left: Vec2::new(0.0, -1000.0), ..Default::default() };
    for _ in 0..120 {
        c.tick(&run, 0.0, &w);
    }
    assert_eq!(c.act, Act::NinjaRun);
    let strong = PadState { held: action::NINJA_RUN | action::STRONG_ATTACK, pressed: action::STRONG_ATTACK, ..run };
    c.tick(&strong, 0.0, &w);
    assert_eq!(c.act, Act::FreeStrong { second: false });
    let unit = c.lib.map.get(0x4B).unwrap().motion.clone();
    assert!(c.player.is(&unit), "{:?} vs {unit}", c.player.name());
    assert!(!c.drawn && c.work.pad.counters.strong_press == 0);
    let mut ticks = 1;
    let mut seen = Vec::new();
    while matches!(c.act, Act::FreeStrong { .. }) && ticks < 400 {
        let (f0, _) = c.player.flags();
        let atk = c.player.cur.as_ref().map_or(0, |t| t.seq.attacks.iter().filter(|a| a.no > 0).count());
        if seen.last().is_none_or(|s: &(u32, usize)| s.0 != f0) {
            seen.push((f0, atk));
        }
        c.tick(&run, 0.0, &w);
        ticks += 1;
    }
    println!("0x7A: {ticks} ticks, flag0 windows {seen:x?}, ended in {:?}", c.act);
    assert!(ticks < 400 && matches!(c.act, Act::NinjaRun | Act::Idle | Act::Walk | Act::Run), "{:?}", c.act);
    // Without the run button: the ordinary chain.
    let mut c = Controller::new(jump_lib(), Vec3::new(0.0, 0.0, -20.0), 0.0);
    let idle = PadState::default();
    for _ in 0..30 {
        c.tick(&idle, 0.0, &w);
    }
    let strong = PadState { held: action::STRONG_ATTACK, pressed: action::STRONG_ATTACK, ..idle };
    c.tick(&strong, 0.0, &w);
    assert!(matches!(c.act, Act::Attack { chain: Chain::Strong, .. }), "{:?}", c.act);
}

/// After a landed blow of `0x7A`, a light or strong press in the motion's
/// flag-11 window starts `0x79` (unit `0x2A9`, blade drawn; `0x00C0B9F0`).
#[test]
#[ignore]
fn free_strong_follows_up_after_a_hit() {
    let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 60.0))]);
    let mut c = Controller::new(jump_lib(), Vec3::new(0.0, 0.0, -20.0), 0.0);
    let run = PadState { held: action::NINJA_RUN, left: Vec2::new(0.0, -1000.0), ..Default::default() };
    for _ in 0..120 {
        c.tick(&run, 0.0, &w);
    }
    let strong = PadState { held: action::NINJA_RUN | action::STRONG_ATTACK, pressed: action::STRONG_ATTACK, ..run };
    c.tick(&strong, 0.0, &w);
    assert_eq!(c.act, Act::FreeStrong { second: false });
    let mut second = false;
    for _ in 0..120 {
        if c.player.flags().0 & (1 << 11) != 0 {
            c.attack_hit = true;
            c.tick(&strong, 0.0, &w);
            second = c.act == (Act::FreeStrong { second: true });
            break;
        }
        c.tick(&run, 0.0, &w);
    }
    assert!(second, "{:?}", c.act);
    let unit = c.lib.map.get(0x2A9).unwrap().motion.clone();
    assert!(c.player.is(&unit) && c.drawn);
}

/// A face leaning 15 degrees (normal `n`) and Raiden on it at the tower run's
/// start; `b` runs along the face.
fn tower_setup() -> (Controller, CollisionWorld, Vec3, Vec3) {
    use crate::collision::Tri;
    let vfs = mgrr_vfs::Vfs::open_default().unwrap();
    let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
    let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
    let n = Vec3::new(0.0, 15f32.to_radians().sin(), -15f32.to_radians().cos());
    let (a, b) = (Vec3::X, n.cross(Vec3::X).normalize());
    let corner = |i: f32, j: f32| a * i * 100.0 + b * j * 300.0;
    let mut w = CollisionWorld::default();
    for (p, q, r) in [(corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0)), (corner(-1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0))] {
        w.tris.push(Tri { a: p, b: q, c: r, n, body: 0, solid: false });
    }
    w.bodies.push(crate::collision::BodyInfo { name: "face".into(), material: None, flags: None, main_attr: 0, attr_flags: 0, source: String::new(), instance: None });
    w.build();
    let start = b * 50.0;
    let mut c = Controller::new(lib, start, 0.0);
    let up = Controller::tower_face_up(&w, start + n * 0.5).unwrap_or(n);
    c.start_tower_run(start, 0.0, up);
    (c, w, n, b)
}

/// The tower family (`0x3A` -> `0x38` -> `0x39` -> `0x38` -> `0x3A`): the stick
/// pulled back past 400 brakes (`0x00B7FD70`), the brake returns to the run
/// after more than eight frames of its loop with the stick under 300
/// (`0x00B7FCB0`); the jump button jumps off the face (`0x39`), rising
/// along the face's normal and landing back in the brake (`0x00B7FD30`).
#[test]
#[ignore]
fn tower_run_brake_and_jump() {
    let (mut c, w, n, _) = tower_setup();
    let fwd = PadState { left: Vec2::new(0.0, -1000.0), ..Default::default() };
    let back = PadState { left: Vec2::new(0.0, 1000.0), ..Default::default() };
    let jump = PadState { pressed: action::JUMP, held: action::JUMP, left: Vec2::new(0.0, -1000.0), ..Default::default() };
    for _ in 0..30 {
        c.tick(&fwd, 0.0, &w);
    }
    assert_eq!(c.act, Act::TowerRun);
    // Pulled back: the brake, through its stop (sub-state 4) into the loop.
    c.tick(&back, 0.0, &w);
    assert_eq!(c.act, Act::TowerBrake);
    assert_eq!(c.tower.step, 4);
    let mut seen_loop = false;
    for _ in 0..120 {
        c.tick(&back, 0.0, &w);
        seen_loop |= c.tower.step == 3;
        assert!(c.body.pos.dot(n).abs() < 0.05, "off the face: {:?}", c.body.pos);
    }
    assert!(seen_loop && c.act == Act::TowerBrake, "{:?} step {}", c.act, c.tower.step);
    // The stick forward again: the run, after more than eight loop frames.
    for _ in 0..40 {
        c.tick(&fwd, 0.0, &w);
        if c.act == Act::TowerRun {
            break;
        }
    }
    assert_eq!(c.act, Act::TowerRun);
    // The jump button: off the face, then down again into the brake.
    c.tick(&jump, 0.0, &w);
    assert_eq!(c.act, Act::TowerJump);
    let mut high = 0.0f32;
    let mut back_in_brake = false;
    for _ in 0..400 {
        c.tick(&fwd, 0.0, &w);
        high = high.max(c.body.pos.dot(n));
        if c.act == Act::TowerBrake {
            back_in_brake = true;
            break;
        }
    }
    assert!(high > 1.5, "the jump rose {high} m");
    assert!(back_in_brake, "{:?} at {:?}", c.act, c.body.pos);
    assert_eq!(c.tower.step, 2);
    assert!(c.body.pos.dot(n).abs() < 0.1, "landed off the face: {:?}", c.body.pos);
}

/// The long-fall re-jump (`0x00BC03D0`): after more than 120 frames
/// without support the fall asks for the jump with `+0x2C5C` = 7, and the
/// jump rises 0.03 a frame in its air steps whatever the button does
/// (`0x00BBF670`).
#[test]
#[ignore]
fn long_fall_rejumps() {
    let vfs = mgrr_vfs::Vfs::open_default().unwrap();
    let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
    let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
    let w = box_world(&[(Vec3::new(-10.0, -3005.0, -30.0), Vec3::new(10.0, -3000.0, 40.0))]);
    let mut c = Controller::new(lib, Vec3::new(0.0, 0.0, 0.0), 0.0);
    let pad = PadState::default();
    let (mut forced_at, mut rose) = (None, false);
    for i in 0..600 {
        c.tick(&pad, 0.0, &w);
        if forced_at.is_none() && c.act == Act::Jump && c.jump_force >= 0.0 {
            forced_at = Some(i);
        }
        if forced_at.is_some() && c.air.vel.y > 0.1 {
            rose = true;
            break;
        }
    }
    let at = forced_at.expect("no re-jump");
    assert!(at > 120, "re-jump after only {at} frames");
    assert!(rose, "the forced jump did not rise: {:?}", c.air);
}

/// `0x00BBDC50`: while invincible only a hit with the instant-death flag
/// (`+0x8C` bit 2) lands, and it kills.
#[test]
#[ignore]
fn instant_death_hits_land_through_invincibility() {
    let vfs = mgrr_vfs::Vfs::open_default().unwrap();
    let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
    let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
    let mut c = Controller::new(lib, Vec3::ZERO, 0.0);
    c.invincible = 30.0;
    let spec = |f8c| crate::player::damage::HitSpec { level: 1, f8c, f90: 0 };
    let (r, _) = c.on_enemy_hit(Vec3::Z, 10, spec(0));
    assert_eq!(r, HitResult::Ignored);
    assert!(c.hp > 0);
    let (r, _) = c.on_enemy_hit(Vec3::Z, 10, spec(super::reactions::INSTANT_DEATH_F8C));
    assert_eq!(r, HitResult::Damaged);
    assert_eq!(c.hp, 0);
    assert_eq!(c.damage_action, 0xDA);
}

/// The free-run strong's Zangeki jump, trigger to end (`0x00C0B9F0` ->
/// `0x00B7DF20` / `0x00B89C20` -> event 8 `0x00BCDBC0` / `0x00BF9C40`, with
/// `Et000d` action 4 `0x005CCB80`): LT in `0x7A`'s flag-11 window enters the
/// event's Blade Mode (`7503` from frame 6, then the air stance `0x13E`),
/// Raiden held in place while `Et000d` runs its `7500` forward at the world
/// rate; LT let go -> 15 frames (16 counts) -> action 0x37 -> Raiden 0.1 m
/// above `Et000d`'s last position, facing as at the start, falling.
#[test]
#[ignore]
fn free_strong_zangeki_jump_trigger_to_end() {
    let vfs = mgrr_vfs::Vfs::open_default().unwrap();
    let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 60.0))]);
    let mut c = Controller::new(jump_lib(), Vec3::new(0.0, 0.0, -20.0), 0.0);
    c.et000d_jump = crate::player::et000d::EtMotion::load(&vfs, crate::player::et000d::JUMP_MOTION).map(std::sync::Arc::new);
    assert!(c.et000d_jump.is_some());
    let run = PadState { held: action::NINJA_RUN, left: Vec2::new(0.0, -1000.0), ..Default::default() };
    for _ in 0..120 {
        c.tick(&run, 0.0, &w);
    }
    let strong = PadState { held: action::NINJA_RUN | action::STRONG_ATTACK, pressed: action::STRONG_ATTACK, ..run };
    c.tick(&strong, 0.0, &w);
    assert_eq!(c.act, Act::FreeStrong { second: false });
    // LT (no run button) in the flag-11 window with the blade gate open.
    let lt = PadState { held: action::BLADE_MODE, pressed: action::BLADE_MODE, ..Default::default() };
    let mut started = false;
    for _ in 0..120 {
        let (f0, _) = c.player.flags();
        if f0 & (1 << 11) != 0 && f0 & ((1 << 23) | (1 << 1)) != 0 && c.body.grounded {
            c.tick(&lt, 0.0, &w);
            started = c.zangeki_jump.is_some();
            break;
        }
        c.tick(&run, 0.0, &w);
    }
    assert!(started, "no jump: {:?} flags {:x?}", c.act, c.player.flags());
    assert_eq!(c.act, Act::Blade);
    assert_eq!(c.blade.as_ref().and_then(|b| b.event), Some(zangeki_jump::EVENT));
    let u7503 = c.lib.map.get(zangeki_jump::UNIT).unwrap().motion.clone();
    assert!(c.player.is(&u7503), "{:?}", c.player.name());
    let start = c.zangeki_jump.as_ref().unwrap().et.pos;
    let yaw0 = c.zangeki_jump.as_ref().unwrap().keep_yaw;
    let held = PadState { held: action::BLADE_MODE, ..Default::default() };
    c.tick(&held, 0.0, &w);
    let air = c.lib.map.get(blade::anim::AIR_IDLE).unwrap().motion.clone();
    assert!(c.player.is(&air), "{:?}", c.player.name());
    for _ in 0..40 {
        c.tick(&held, 0.0, &w);
        assert_eq!(c.act, Act::Blade);
        assert!((c.body.pos - start).length() < 1e-3, "Raiden moved: {:?}", c.body.pos);
    }
    let j = c.zangeki_jump.as_ref().unwrap();
    assert_eq!(j.et.step, 1);
    assert!(j.et.frame > 0.0 && j.et.pos.z > start.z, "Et000d did not run: {:?}", j.et);
    // LT let go: step 2 at once, 16 counts, step 3 ends the event.
    let none = PadState::default();
    let mut ticks = 0;
    while c.zangeki_jump.is_some() && ticks < 40 {
        c.tick(&none, 0.0, &w);
        ticks += 1;
    }
    assert_eq!(ticks, 18, "end after {ticks} frames");
    // `0x00B95140`: `+0x10A8` = 0x2AA, so action 0x49 plays `7502`.
    assert_eq!(c.act, Act::EventUnit);
    assert_eq!(c.unit_10a8, zangeki_jump::AFTER_UNIT);
    let u7502 = c.lib.map.get(zangeki_jump::AFTER_UNIT as u32).unwrap().motion.clone();
    assert!(c.player.is(&u7502), "{:?}", c.player.name());
    assert!(c.blade.is_none() && !c.pinned);
    assert!((c.yaw - yaw0).abs() < 1e-5);
    println!("Zangeki jump: {start:?} -> {:?}", c.body.pos);
    // Along `Et000d`'s yaw (Raiden's at the start), nothing sideways.
    let d = c.body.pos - start;
    let fwd = Vec3::new(yaw0.sin(), 0.0, yaw0.cos());
    assert!(d.dot(fwd) > 0.01 && (d - fwd * d.dot(fwd)).with_y(0.0).length() < 1e-3, "{d:?}");
    assert!(c.body.pos.y > start.y + 0.05 && c.body.pos.y < start.y + 0.11, "{:?}", c.body.pos);
}

/// `0x00BC32B0` / `0x00BDA140` / `0x00416D50(0)`: the jump's energy gates.
#[test]
#[ignore]
fn zangeki_jump_gates() {
    let p = BladeParams::default();
    let mut c = Controller::new(jump_lib(), Vec3::ZERO, 0.0);
    c.energy = Energy::new(false, &p, 0);
    assert!(c.zangeki_jump_allowed(), "one full cell");
    c.energy.cells[0].0 = 100.0;
    assert!(!c.zangeki_jump_allowed(), "one partly filled cell");
    c.energy = Energy::new(false, &p, 1);
    c.energy.cells[0].0 = 100.0;
    assert!(c.zangeki_jump_allowed(), "two cells hold energy");
    c.energy.cells[0].0 = 0.0;
    c.energy.cells[1].0 = 0.0;
    assert!(!c.zangeki_jump_allowed(), "empty");
    c.energy = Energy::new(true, &p, 0);
    assert!(!c.zangeki_jump_allowed(), "prologue");
}


/// Event QTE 9 (`zangeki_vault.rs`): in MiddleOverJump's `0xAB` with a slow
/// running, LT in the `Flag0` bit-23 window puts `Et000d` (`6062`, action
/// 9) at Raiden; he rides its bone 0 (turning about X from 130° to 180°)
/// in the enter's chance slow until it ends (30 motion frames, 16 counts,
/// one more), then falls levelled, his yaw what the exe's Euler split
/// leaves (π − yaw past 90°).
#[test]
#[ignore]
fn vault_zangeki_event9() {
    let vfs = mgrr_vfs::Vfs::open_default().unwrap();
    let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 60.0))]);
    let yaw0 = 2.5;
    let mut c = Controller::new(jump_lib(), Vec3::new(0.0, 1.0, 0.0), yaw0);
    c.et000d_vault = crate::player::et000d::EtMotion::load(&vfs, crate::player::et000d::VAULT_MOTION).map(std::sync::Arc::new);
    assert!(c.et000d_vault.is_some());
    c.set(Act::Vault);
    c.vault = VaultWork { middle: true, unit: anim::MIDDLE_JUMP_DOWN, last: true, height_scale: 1.0, ..Default::default() };
    c.play_vault_unit(anim::MIDDLE_JUMP_DOWN, Vec3::ONE, 0.0);
    let lt = PadState { held: action::BLADE_MODE, ..Default::default() };
    // No slow running: no event.
    c.tick(&lt, 0.0, &w);
    c.tick(&lt, 0.0, &w);
    assert!(c.zangeki_jump.is_none() && c.act == Act::Vault);
    // A slow from elsewhere (`0x00416DB0`).
    c.slow.start(60.0, 0.5, 0.5, false, 0.1);
    c.tick(&lt, 0.0, &w);
    assert_eq!(c.act, Act::Blade);
    let j = c.zangeki_jump.as_ref().expect("event 9");
    assert_eq!((j.event, j.et.action), (zangeki_vault::EVENT, 9));
    assert_eq!(c.blade.as_ref().and_then(|b| b.event), Some(zangeki_vault::EVENT));
    // The enter's slow: 180 frames at the strong rates, chance flag on, no
    // 斬 (one frame already counted this tick; the execute holds it at 180).
    let (pl, wo) = c.blade_params.rates[1];
    assert_eq!((c.slow.timer + 1.0, c.slow.target_player, c.slow.target_world, c.slow.flag, c.slow.zan_disp), (180.0, pl, wo, true, false));
    let mut ticks = 0;
    let mut min_up: f32 = 1.0;
    while c.zangeki_jump.is_some() && ticks < 80 {
        c.tick(&lt, 0.0, &w);
        ticks += 1;
        if let Some(j) = c.zangeki_jump.as_ref() {
            // No stick: the angles stay at 1e-4, Raiden on the bone in
            // its frame.
            let (p, rot) = j.et.bone0_world(&j.motion);
            assert!((c.body.pos - p).length() < 1e-3, "{:?} vs {p:?}", c.body.pos);
            assert!((c.up - rot * Vec3::Y).length() < 1e-3 && (c.body_rotation() * Vec3::Z - rot * Vec3::Z).length() < 1e-3);
            assert!(c.slow.timer == 179.0);
            min_up = min_up.min(c.up.y);
        }
    }
    assert_eq!(ticks, 47);
    assert!(min_up < -0.99, "{min_up}");
    // `0x00B95140`: `+0x10A8` = 0x52A, action 0x49 (`6066`).
    assert_eq!(c.act, Act::EventUnit);
    assert_eq!(c.unit_10a8, zangeki_vault::AFTER_UNIT);
    assert!(c.blade.is_none() && !c.pinned && c.up == Vec3::Y && c.roll == 0.0 && c.slow.timer <= 0.0);
    assert!((c.yaw - (std::f32::consts::PI - yaw0)).abs() < 1e-4, "{}", c.yaw);
}

/// AvoidMiddleOverJump (`avoid_vault.rs`): a soldier 1.2 m ahead while the
/// ninja run's start unit plays → state 6: `0xA8`, `0xAA` with message 0x24
/// to it, `0xAB`, then the landing; a Gekko there is not vaulted.
#[test]
#[ignore]
fn ninja_run_vaults_a_soldier() {
    let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 60.0))]);
    let pad = PadState { held: action::NINJA_RUN, left: Vec2::new(0.0, -1000.0), ..Default::default() };
    for (object, want) in [(0x20010, true), (0x20030, false)] {
        let mut c = Controller::new(jump_lib(), Vec3::ZERO, 0.0);
        let target = avoid_vault::VaultTarget { index: 3, object, pos: Vec3::new(0.0, 0.0, 1.2), listed: true, accepts: true };
        c.combat.vault_targets = vec![target];
        let mut units = Vec::new();
        let mut sent = None;
        for _ in 0..200 {
            c.tick(&pad, 0.0, &w);
            if c.act == Act::Vault && c.vault.avoid && units.last() != Some(&c.vault.unit) {
                units.push(c.vault.unit);
            }
            sent = sent.or(c.vault_message.take());
            if !matches!(c.act, Act::Vault | Act::NinjaRun | Act::Run) {
                break;
            }
        }
        if want {
            assert_eq!(units, [anim::MIDDLE_JUMP_OFF, anim::MIDDLE_JUMP_OVER, anim::MIDDLE_JUMP_DOWN]);
            assert_eq!(sent, Some(3));
            assert!(matches!(c.act, Act::Land | Act::Fall { .. }), "{:?}", c.act);
        } else {
            assert!(units.is_empty() && sent.is_none(), "{units:?}");
        }
    }
}

/// The directional attack's input (`0x00C09930`): a light press in the first
/// unit's combo window starts the pair's follow-up (`0x00B9A3D0` phase 2).
#[test]
#[ignore]
fn directional_follow_up() {
    let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 60.0))]);
    let mut c = Controller::new(jump_lib(), Vec3::new(0.0, 0.0, 0.0), 0.0);
    c.combat.target = Some(Vec3::new(3.0, 0.0, 0.0));
    let idle = PadState::default();
    c.dir_side = 1;
    c.dir_pair = 0;
    c.enter(Act::Attack { chain: Chain::Directional, step: 0x25B }, &idle, 0.0);
    assert!(!c.dir_follow);
    let light = PadState { held: action::LIGHT_ATTACK, pressed: action::LIGHT_ATTACK, ..Default::default() };
    let mut took = false;
    for _ in 0..120 {
        if c.player.flags().0 & 2 != 0 {
            c.tick(&light, 0.0, &w);
            took = true;
            break;
        }
        c.tick(&idle, 0.0, &w);
    }
    assert!(took);
    assert_eq!(c.act, Act::Attack { chain: Chain::Directional, step: 0x25C });
    assert!(c.dir_follow);
}

/// The heavy reaction `0xC6`'s input (`0x00C0FBA0`) has no walk / run: a
/// pushed stick does nothing until the reaction ends.
#[test]
#[ignore]
fn heavy_reaction_takes_no_walk() {
    let w = box_world(&[(Vec3::new(-10.0, -5.0, -30.0), Vec3::new(10.0, 0.0, 60.0))]);
    let mut c = Controller::new(jump_lib(), Vec3::new(0.0, 0.0, 0.0), 0.0);
    c.start_reaction(0xC6, 0.0);
    let push = PadState { left: Vec2::new(0.0, -1000.0), ..Default::default() };
    let mut prev = c.act;
    for _ in 0..400 {
        c.tick(&push, 0.0, &w);
        if c.act != Act::Damage {
            break;
        }
        prev = c.act;
    }
    assert_eq!(prev, Act::Damage);
    assert_eq!(c.act, Act::Idle);
}
