//! QTE start (`0x00BEE830`) and the QTE pair push-apart capsule (`0x00BEE8D0`).

/// What `0x00BEE830` changes on Raiden.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct QteStartOut {
    /// `+0x3E60..+0x3E6C`: copy of the position `+0x40..+0x4C`.
    pub saved_pos: [f32; 4],
    /// `+0x3E70..+0x3E78`: cleared.
    pub saved_70: [f32; 3],
}

/// Bit or-ed into `DAT_01BEA060` when a QTE starts.
pub const QTE_STATE_FLAG: u32 = 0x0200_0000;
/// Sound effect played at QTE start (`0x00E5E0C0`, Raiden as the source, id -1).
pub const QTE_IN_SE: &str = "core_se_btl_qte_in";

/// Original: 0x00BEE830 (QTE start)
///
/// In order: `+0x90` = 0, `0x00BE8AA0` and `0x00B7AA80` (the caller runs those
/// ports), `DAT_01BEA060 |= 0x2000000`, the position saved to `+0x3E60` with
/// `+0x3E70..+0x3E78` cleared, [`QTE_IN_SE`] played, then `+0x890..+0x898` and
/// `+0x1020..+0x1028` cleared. Here: `f90`, `v890`, `v1020` and `flags_1bea060` are
/// written; the return value carries the `+0x3E60` block.
pub fn qte_start(
    pos: [f32; 4],
    f90: &mut f32,
    v890: &mut [f32; 3],
    v1020: &mut [f32; 3],
    flags_1bea060: &mut u32,
) -> QteStartOut {
    *f90 = 0.0;
    *flags_1bea060 |= QTE_STATE_FLAG;
    *v890 = [0.0; 3];
    *v1020 = [0.0; 3];
    QteStartOut { saved_pos: pos, saved_70: [0.0; 3] }
}

/// Raiden's fields `0x00BEE8D0` reads and writes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PushApartState {
    /// `+0x40..+0x48` position.
    pub pos: [f32; 3],
    /// `+0x50..+0x58` velocity / displacement accumulator the pushes go into.
    pub push_50: [f32; 3],
    /// `+0x94` yaw (capsule rotation).
    pub yaw: f32,
    /// `+0x110C` partner side extent.
    pub f110c: f32,
    /// `+0x1110` shared extent.
    pub f1110: f32,
    /// `+0x1114` Raiden side extent.
    pub f1114: f32,
    /// `+0x1118` capsule initialised.
    pub init_1118: bool,
    /// `+0x111C` gate (non-zero runs the function).
    pub gate_111c: bool,
    /// `+0x1120..+0x1128` capsule centre relative to the position.
    pub offset_1120: [f32; 3],
    /// `+0x1130` capsule radius.
    pub radius_1130: f32,
    /// `+0x1134` allow vertical push (filtered by height).
    pub vertical_1134: bool,
    /// `+0x10F8` capsule enabled.
    pub enabled_10f8: bool,
    /// `+0x1184` one-shot request (read then cleared).
    pub request_1184: bool,
}

/// One hit of the capsule query (`hkpAllCdPointCollector`, 0x30 bytes each).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PushHit {
    /// Hit point y (`+0x4`).
    pub point_y: f32,
    /// Normal (`+0x10..+0x18`).
    pub normal: [f32; 3],
    /// Distance (`+0x1C`, negative = penetrating).
    pub depth: f32,
    /// The collidable's body when its kind byte (`+0x18`) is 1, `None` otherwise.
    pub body_kind1: Option<u32>,
    /// The collidable has a kind-2 owner (such hits are skipped).
    pub has_kind2: bool,
    /// Body type (`body +0x2C & 0x1F`); 0xB is skipped.
    pub body_type: u8,
}

/// The capsule the query is run with (`0x00901900` / `0x0112C440` / `0x00901540(0xC)`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PushCapsule {
    pub centre: [f32; 3],
    pub radius: f32,
    /// `D3DXMatrixRotationY` angle.
    pub yaw: f32,
}

/// Height margin above the capsule centre (`DAT_0163DADC`).
const Y_LIMIT_MARGIN: f32 = 1.1;

/// Capsule centre and radius of `0x00BEE8D0`, with `+0x1118` / `+0x1120` / `+0x1130`
/// updated. `partner` is the other QTE body's position (from `0x00A81330` /
/// `0x00A7C8A0`); `self_flag_32c` is Raiden's vtable `+0x32C`.
fn capsule(s: &mut PushApartState, partner: Option<[f32; 3]>, self_flag_32c: bool) -> PushCapsule {
    let p = s.pos;
    let (centre, mut radius) = match partner {
        Some(q) if !self_flag_32c => {
            let mut d = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
            let l2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            if l2 > 0.0 {
                let l = l2.sqrt();
                d = [d[0] / l, d[1] / l, d[2] / l];
            } else {
                // The exe reports an error (0x00DD5650) and uses straight up.
                d = [0.0, 1.0, 0.0];
            }
            let a = s.f1114 + s.f1110;
            let b = s.f110c + s.f1110;
            let p1 = [p[0] + d[0] * a, p[1] + d[1] * a, p[2] + d[2] * a];
            let p2 = [q[0] - d[0] * b, q[1] - d[1] * b, q[2] - d[2] * b];
            let c = [(p1[0] + p2[0]) * 0.5, p[1], (p1[2] + p2[2]) * 0.5];
            let e = [p1[0] - p2[0], p1[1] - p2[1], p1[2] - p2[2]];
            (c, (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt() * 0.5)
        }
        _ => (
            [p[0] + s.offset_1120[0], p[1] + s.offset_1120[1], p[2] + s.offset_1120[2]],
            s.radius_1130,
        ),
    };
    if !s.init_1118 {
        s.init_1118 = true;
        s.radius_1130 = radius;
    } else {
        if radius <= s.radius_1130 {
            s.radius_1130 = radius;
        }
        radius = s.radius_1130;
    }
    s.offset_1120 = [centre[0] - p[0], centre[1] - p[1], centre[2] - p[2]];
    PushCapsule { centre, radius, yaw: s.yaw }
}

/// Original: 0x00BEE8D0 (QTE pair push-apart)
///
/// Runs when `+0x111C` is set and button 0x1E (`button_1e`, `0x00A8C760`) or the
/// one-shot `+0x1184` (always cleared) asks for it, and only with `+0x10F8`. The
/// capsule sits between Raiden and the partner (see `capsule`); every penetrating hit
/// on a new kind-1 body (no kind-2 owner, body type not 0xB) pushes by
/// normal × depth. The vertical part is dropped when `+0x1134` is off, or when it
/// points down below / up above `centre.y + 1.1` at the hit point. The push is added
/// to Raiden's `+0x50`, to the partner's `+0x50` when there is one (same sign), and
/// handed to `0x00B89800` (returned in the list).
///
/// `hits` is the result of the engine capsule query run with the returned capsule
/// (Havok, not ported: callers run it and call [`push_apart_apply`]).
/// DEVIATION: the w lanes (`+0x4C`, `+0x112C`) are not modelled.
pub fn push_apart_capsule(
    s: &mut PushApartState,
    button_1e: bool,
    partner: Option<[f32; 3]>,
    self_flag_32c: bool,
) -> Option<PushCapsule> {
    let request = std::mem::take(&mut s.request_1184);
    if !s.gate_111c || !(button_1e || request) || !s.enabled_10f8 {
        return None;
    }
    Some(capsule(s, partner, self_flag_32c))
}

/// The hit loop of `0x00BEE8D0`. Returns the pushes (each also added to `push_50`
/// and to `partner_push_50` when given) in the order `0x00B89800` receives them.
pub fn push_apart_apply(
    s: &mut PushApartState,
    cap: &PushCapsule,
    hits: &[PushHit],
    mut partner_push_50: Option<&mut [f32; 3]>,
) -> Vec<[f32; 3]> {
    let y_limit = cap.centre[1] + Y_LIMIT_MARGIN;
    let mut last_body = None;
    let mut out = Vec::new();
    for h in hits {
        let Some(body) = h.body_kind1 else { continue };
        if h.has_kind2 || last_body == Some(body) || h.body_type & 0x1F == 0xB {
            continue;
        }
        last_body = Some(body);
        if h.depth >= 0.0 {
            continue;
        }
        let mut v = [h.normal[0] * h.depth, h.normal[1] * h.depth, h.normal[2] * h.depth];
        if !s.vertical_1134
            || (v[1] < 0.0 && h.point_y < y_limit)
            || (v[1] > 0.0 && y_limit < h.point_y)
        {
            v[1] = 0.0;
        }
        for i in 0..3 {
            s.push_50[i] += v[i];
        }
        if let Some(pp) = partner_push_50.as_deref_mut() {
            for i in 0..3 {
                pp[i] += v[i];
            }
        }
        out.push(v);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_writes() {
        let (mut f90, mut a, mut b, mut fl) = (3.0, [1.0; 3], [2.0; 3], 1u32);
        let o = qte_start([1.0, 2.0, 3.0, 4.0], &mut f90, &mut a, &mut b, &mut fl);
        assert_eq!(o.saved_pos, [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(o.saved_70, [0.0; 3]);
        assert_eq!((f90, a, b, fl), (0.0, [0.0; 3], [0.0; 3], 0x0200_0001));
    }

    fn st() -> PushApartState {
        PushApartState {
            gate_111c: true,
            enabled_10f8: true,
            f1110: 0.5,
            f1114: 0.5,
            f110c: 1.0,
            vertical_1134: true,
            ..Default::default()
        }
    }

    #[test]
    fn gates() {
        let mut s = st();
        assert!(push_apart_capsule(&mut s, false, None, false).is_none());
        s.request_1184 = true;
        assert!(push_apart_capsule(&mut s, false, None, false).is_some());
        assert!(!s.request_1184);
        s.gate_111c = false;
        assert!(push_apart_capsule(&mut s, true, None, false).is_none());
    }

    #[test]
    fn capsule_between_pair_and_shrinks_only() {
        let mut s = st();
        // Partner 5 along -x: dir = +x, p1 = 1, p2 = -5 - 1.5 = -6.5.
        let c = push_apart_capsule(&mut s, true, Some([-5.0, 0.0, 0.0]), false).unwrap();
        assert!((c.centre[0] + 2.75).abs() < 1e-6);
        assert!((c.radius - 3.75).abs() < 1e-6);
        assert!(s.init_1118);
        assert!((s.offset_1120[0] + 2.75).abs() < 1e-6);
        // Further apart: radius stays at the stored minimum.
        let c = push_apart_capsule(&mut s, true, Some([-9.0, 0.0, 0.0]), false).unwrap();
        assert!((c.radius - 3.75).abs() < 1e-6);
        // No partner: centre from the stored offset (last call: (1 - 10.5) / 2).
        let c = push_apart_capsule(&mut s, true, None, false).unwrap();
        assert!((c.centre[0] + 4.75).abs() < 1e-6);
        // Coincident: straight up, centre y stays Raiden's.
        let mut s = st();
        let c = push_apart_capsule(&mut s, true, Some([0.0, 0.0, 0.0]), false).unwrap();
        assert_eq!(c.centre[1], 0.0);
        assert!((c.radius - 1.25).abs() < 1e-6);
    }

    #[test]
    fn hit_filter_and_vertical() {
        let mut s = st();
        let cap = PushCapsule { centre: [0.0; 3], radius: 1.0, yaw: 0.0 };
        let h = |body, py, ny| PushHit {
            point_y: py,
            normal: [1.0, ny, 0.0],
            depth: -0.5,
            body_kind1: Some(body),
            has_kind2: false,
            body_type: 0,
        };
        let mut partner = [0.0; 3];
        let hits = [
            h(1, 0.0, 1.0),  // y = -0.5 down, below limit -> 0
            h(1, 0.0, 1.0),  // same body: skipped
            h(2, 2.0, -1.0), // y = +0.5 up, above limit -> 0
            h(3, 0.0, -1.0), // up, below limit -> kept
            PushHit { body_type: 0x2B, ..h(4, 0.0, 0.0) },
            PushHit { has_kind2: true, ..h(5, 0.0, 0.0) },
            PushHit { body_kind1: None, ..h(6, 0.0, 0.0) },
            PushHit { depth: 0.1, ..h(7, 0.0, 0.0) },
        ];
        let out = push_apart_apply(&mut s, &cap, &hits, Some(&mut partner));
        assert_eq!(out, vec![[-0.5, 0.0, 0.0], [-0.5, 0.0, 0.0], [-0.5, 0.5, -0.0]]);
        assert_eq!(s.push_50, [-1.5, 0.5, 0.0]);
        assert_eq!(partner, [-1.5, 0.5, 0.0]);
        s.vertical_1134 = false;
        let out = push_apart_apply(&mut s, &cap, &[h(3, 0.0, -1.0)], None);
        assert_eq!(out[0][1], 0.0);
    }
}
