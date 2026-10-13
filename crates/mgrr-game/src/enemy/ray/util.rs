use super::*;

/// The hit kind of an `AttackTrack` `No` (vtable 76, `0x00AEBA00`); `No` 0
/// (the warning areas) maps to itself.
pub fn hit_kind(no: u32) -> Option<u32> {
    Some(match no {
        0 => 0,
        4 => 0xAF,
        6 => 0xB0,
        8 => 0xB1,
        10 => 0xB2,
        0xC | 0x16 => 0xB3,
        0xE => 0xB4,
        0x10 => 0xB5,
        0x12 => 0xB7,
        0x14 => 0xB8,
        0x18 => 0x147,
        _ => return None,
    })
}

/// Damage of a RAY attack without its own battle parameter record (`No`
/// 0xE / 0x10 / 0x12): the records' common 80 (*inferred*).
pub const DEFAULT_DAMAGE: i32 = 80;

pub(super) fn wrap(a: f32) -> f32 {
    let mut a = a % std::f32::consts::TAU;
    if a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    } else if a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

/// Point `i` of the run's lane (`0x0054B430`; `up` = the loop's + 5 m).
pub fn run_point(i: usize, up: bool) -> Vec3 {
    Vec3::new(RUN_LANE_X[i % 3] - 18.5, RUN_LANE_Y[i % 30] + if up { 5.0 } else { 0.0 }, 115.0 - 17.5)
}

/// `0x00A981B0`: `cur` moves by (target − cur) × `k`, at most `max`; a
/// step under `eps` lands on the target.
pub fn approach(cur: f32, target: f32, k: f32, eps: f32, max: f32) -> f32 {
    let d = (target - cur) * k;
    if d * d > max * max {
        return cur + max.copysign(d);
    }
    if d * d < eps * eps {
        return target;
    }
    cur + d
}

/// A per-difficulty value of the exe's pattern `x; if d == 2 → y; if d > 2 → z`.
pub(super) fn by_difficulty(d: u32, normal: f32, hard: f32, very_hard: f32) -> f32 {
    if d > 2 {
        very_hard
    } else if d == 2 {
        hard
    } else {
        normal
    }
}

/// A part pool from its battle parameter (float column on Normal, the
/// per-difficulty floats otherwise: `0x26` = 170 / 120 / 230 / 400 / 400).
pub(super) fn pool(p: &BattleParams, id: u32, difficulty: u32) -> i32 {
    let Some(r) = p.get(id) else { return 1 };
    let v = match difficulty {
        1 => r.floats[0],
        0 => r.by_difficulty[0],
        2 => r.by_difficulty[1],
        3 => r.by_difficulty[2],
        _ => r.by_difficulty[3],
    };
    (if v > 0.0 { v } else { r.floats[0] }).round().max(1.0) as i32
}

/// The leap's path (`0x00AFB2B0`): seven control points of two cubic
/// Bezier segments from `from` to `to`. The apex is the middle raised to
/// `from`'s height + 30 m (35 beyond 60 m); either side of it the points a
/// sixth of the leap away; the second and sixth points a sixth of the
/// leap's length from the ends toward their neighbours.
pub fn leap_curve(from: Vec3, to: Vec3) -> [Vec3; 7] {
    let d = to - from;
    let len = d.length();
    let h = if len > 60.0 { 35.0 } else { 30.0 };
    let apex = Vec3::new((from.x + to.x) * 0.5, from.y + h, (from.z + to.z) * 0.5);
    let a = apex - d / 6.0;
    let b = apex + d / 6.0;
    let p1 = from + (a - from).normalize_or(Vec3::Y) * (len / 6.0);
    let p5 = to + (b - to).normalize_or(Vec3::Y) * (len / 6.0);
    [from, p1, a, apex, b, p5, to]
}

/// The leap path at parameter `t` in 0..2 (`0x00A581B0` with no distance:
/// segment `floor(t)` at `t - floor(t)`, a cubic Bezier `0x00A56C00`).
pub fn bezier2(c: &[Vec3; 7], t: f32) -> Vec3 {
    let t = t.clamp(0.0, 2.0);
    let i = (t.floor() as usize).min(1);
    let u = t - i as f32;
    let (p0, p1, p2, p3) = (c[i * 3], c[i * 3 + 1], c[i * 3 + 2], c[i * 3 + 3]);
    let v = 1.0 - u;
    p0 * (v * v * v) + p1 * (3.0 * u * v * v) + p2 * (3.0 * u * u * v) + p3 * (u * u * u)
}

/// The look-at controllers' set-up: `Em0200`'s `0x00AF6E90` (bones 4 / 5 /
/// 6 with flag 2, 1 / 2 / 3 with flag 0x20; the bone `0x17` controller
/// `+0x1060` with its axis mode 0x10 is driven only by the arm slams and is
/// left out) and `Em020a`'s `0x0054D190` (bone 6). Arguments of
/// `0x00A82840` / `0x00A82870`: max, min, rate, cap, step.
pub(super) fn look_controllers(kind: RayBody) -> Vec<crate::boss::lookat::LookAt> {
    use crate::boss::lookat::LookAt;
    const D10: f32 = 0.174_532_92;
    const D6: f32 = 0.104_719_76;
    const CAP: f32 = 0.000_174_532_92;
    const STEP: f32 = 0.008_726_646;
    match kind {
        RayBody::Ray02 => vec![LookAt::new(6, Some([D10, -D10, 0.06, CAP, 0.004_363_323]), Some([0.261_799_4, -0.261_799_4, 0.06, CAP, 0.004_363_323]))],
        RayBody::Ray01 => {
            let spine = |bone: i16, lim: f32| {
                let mut c = LookAt::new(bone, None, Some([lim, -lim, 0.1, CAP, STEP]));
                c.model_axis = true;
                c
            };
            vec![
                spine(1, 0.087_266_46),
                spine(2, D10),
                spine(3, 0.349_065_84),
                LookAt::new(4, Some([D6, -D10, 0.1, CAP, STEP]), Some([D6, -D6, 0.1, CAP, STEP])),
                LookAt::new(5, Some([D10, -D10, 0.1, CAP, STEP]), Some([D10, -D10, 0.1, CAP, STEP])),
                LookAt::new(6, Some([D10, -D10, 0.1, CAP, STEP]), Some([D10, -D10, 0.1, CAP, STEP])),
            ]
        }
    }
}
