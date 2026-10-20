//! The per-frame push of a cut piece (`0x00C45FD0`, game-work managers
//! `0x00C20180..0x00C4D770`): while the piece is young it is pushed away from
//! its cut faces, sideways, and away from Raiden, all fading out as
//! (1 − t/T)².

use bevy::prelude::*;

use crate::engine_math::normalize_or_copy;

/// Scale of the push along the cut normal (`0x0163D2DC`).
pub const NORMAL_SCALE: f32 = -0.02;
/// Scale of the x and z lanes of the cut normal (`0x0163B7D4`).
pub const FLAT_SCALE: f32 = 0.2;
/// The turn of the sideways push about +Y (`0x0163B744`).
pub const TWIST_ANGLE: f32 = std::f32::consts::FRAC_PI_2;
/// Scale of the sideways push (`0x0163CCE0`).
pub const TWIST_SCALE: f32 = 0.01;
/// Scale of the push away from Raiden (`0x0163DAFC`).
pub const AWAY_SCALE: f32 = 0.001;

/// What one call reads.
pub struct CutPiece<'a> {
    /// The frame count before this call (the second argument).
    pub frame: f32,
    /// The push duration in frames (`this+0x26C`).
    pub frames: f32,
    /// The push power (`this+0x270`).
    pub power: f32,
    /// The count tested `> 0` before anything runs (`+0xCC`).
    pub cut_count: i32,
    /// The normals (`+0x10..+0x18`) of the piece model's cut faces
    /// (`model+0xC0`, `model+0xC4` of them, stride 0x70).
    pub normals: &'a [Vec3],
    /// The piece's position (`obj+0x40`, 4 lanes).
    pub piece_pos: Vec4,
    /// Raiden's position (`+0x40`, 4 lanes).
    pub raiden_pos: Vec4,
}

/// The mean of the face normals: faces with a NaN lane are skipped but still
/// counted in the divisor.
fn mean_normal(normals: &[Vec3]) -> Vec3 {
    if normals.is_empty() {
        return Vec3::ZERO;
    }
    let sum: Vec3 = normals.iter().filter(|n| !n.is_nan()).copied().sum();
    sum / normals.len() as f32
}

/// Run one frame of the push. Returns the advanced frame (`frame + 1`) when
/// it is still below `frames` and `cut_count > 0`, else `None` and nothing
/// happens. The pushes go through `push` (the piece's vtable `+0x70`), in
/// order: along the cut, sideways, away from Raiden; then `finish`
/// (`0x00A17A40` on the piece) runs. With s = (1 − (frame+1)/frames)² and
/// n the normalised mean cut normal, v = (0.2 nx, ny, 0.2 nz):
/// 1. v · s · −0.02 · power;
/// 2. v turned π/2 about +Y (`0x00DDCFE0`, then `D3DXVec3TransformNormal`)
///    · s · 0.01 · power;
/// 3. (piece − Raiden) · s · 0.001 · power (all 4 lanes).
///
/// The pushes run only when n.y < 0. A zero mean stays zero (no push); a
/// non-positive or NaN length² logs `0x0163D0AC` through `log` and uses
/// (0,1,0) (no push).
///
/// The face loop before the mean (the cut face with the largest `+0x60`, its
/// matrix by its bone, and two `0x00DDBAA0` asin calls whose results are
/// popped) has no observable effect and is not reproduced.
///
/// Original: 0x00C45FD0
pub fn cut_piece_push(
    piece: &CutPiece,
    push: &mut dyn FnMut(Vec4),
    finish: &mut dyn FnMut(),
    log: &mut dyn FnMut(),
) -> Option<f32> {
    let frame = piece.frame + 1.0;
    if !(frame < piece.frames) || piece.cut_count <= 0 {
        return None;
    }
    let mean = mean_normal(piece.normals);
    if piece.normals.is_empty() || mean == Vec3::ZERO {
        return Some(frame);
    }
    let len2 = mean.length_squared();
    if !(len2 > 0.0) || mean.is_nan() {
        log();
        return Some(frame);
    }
    let n = normalize_or_copy(mean);
    if !(n.y < 0.0) {
        return Some(frame);
    }
    let s = (1.0 - frame / piece.frames).powi(2);
    let v = Vec3::new(n.x * FLAT_SCALE, n.y, n.z * FLAT_SCALE);
    // DEVIATION: the w lanes of the first two pushes come from uninitialised
    // stack (the mean's w sum and the w slot TransformNormal leaves alone);
    // they are 0 here.
    push((v * (s * NORMAL_SCALE * piece.power)).extend(0.0));
    // `0x00DDCFE0` = D3DXQuaternionRotationAxis + D3DXMatrixRotationQuaternion;
    // with D3DX's quaternion-to-matrix formula and the row-vector
    // TransformNormal this is the same turn as glam's from_axis_angle
    // (row 0 of the matrix for (0, sin a/2, 0, cos a/2) is (cos a, 0, −sin a),
    // as D3DXMatrixRotationY).
    let twist = Quat::from_axis_angle(Vec3::Y, TWIST_ANGLE) * v;
    push((twist * (s * TWIST_SCALE * piece.power)).extend(0.0));
    push((piece.piece_pos - piece.raiden_pos) * (s * AWAY_SCALE) * piece.power);
    finish();
    Some(frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(normals: &[Vec3]) -> CutPiece<'_> {
        CutPiece {
            frame: 0.0,
            frames: 2.0,
            power: 100.0,
            cut_count: 1,
            normals,
            piece_pos: Vec4::new(10.0, 0.0, 0.0, 1.0),
            raiden_pos: Vec4::new(0.0, 0.0, 0.0, 1.0),
        }
    }

    fn run(p: &CutPiece) -> (Option<f32>, Vec<Vec4>, bool, bool) {
        let (mut pushes, mut fin, mut logged) = (Vec::new(), false, false);
        let r = cut_piece_push(p, &mut |v| pushes.push(v), &mut || fin = true, &mut || logged = true);
        (r, pushes, fin, logged)
    }

    #[test]
    fn pushes_down_facing_cut() {
        let normals = [Vec3::new(0.0, -2.0, 0.0), Vec3::new(f32::NAN, 0.0, 0.0)];
        let (r, pushes, fin, logged) = run(&piece(&normals));
        assert_eq!(r, Some(1.0));
        assert!(fin && !logged);
        // s = (1 - 1/2)^2 = 0.25; n = (0,-1,0).
        let s = 0.25;
        assert!((pushes[0] - Vec4::new(0.0, -1.0, 0.0, 0.0) * (s * NORMAL_SCALE * 100.0)).length() < 1e-6);
        assert!((pushes[1] - Vec4::new(0.0, -1.0, 0.0, 0.0) * (s * TWIST_SCALE * 100.0)).length() < 1e-6);
        assert!((pushes[2] - Vec4::new(10.0, 0.0, 0.0, 0.0) * (s * AWAY_SCALE * 100.0)).length() < 1e-6);
    }

    #[test]
    fn twist_turns_flat_lanes() {
        let normals = [Vec3::new(1.0, -1.0, 0.0)];
        let (_, pushes, _, _) = run(&piece(&normals));
        let n = Vec3::new(1.0, -1.0, 0.0).normalize();
        let k = 0.25 * TWIST_SCALE * 100.0;
        // (0.2 nx, ny, 0) turned +90° about Y: x moves into -z.
        let want = Vec3::new(0.0, n.y, -0.2 * n.x) * k;
        assert!((pushes[1].truncate() - want).length() < 1e-6);
    }

    #[test]
    fn guards() {
        let up = [Vec3::Y];
        let (r, pushes, fin, _) = run(&piece(&up));
        assert_eq!((r, pushes.len(), fin), (Some(1.0), 0, false));
        let mut p = piece(&up);
        p.frame = 1.0;
        assert_eq!(run(&p).0, None);
        p.frame = 0.0;
        p.cut_count = 0;
        assert_eq!(run(&p).0, None);
        let (r, pushes, _, _) = run(&piece(&[]));
        assert_eq!((r, pushes.len()), (Some(1.0), 0));
        let zero = [Vec3::ZERO];
        assert!(!run(&piece(&zero)).3);
    }
}
