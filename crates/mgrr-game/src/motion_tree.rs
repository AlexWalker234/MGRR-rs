//! Motion blend-tree node arithmetic (batch 10, "Engine: motion runtime"
//! rows 0x00E2E390..0x00E2F510). Child virtual calls are closures; the
//! plain forwarding methods (children vtable +8/+0x14/+0x18/+0x1C/...) go
//! through `motion_runtime::for_each_child` / `any_child`.
#![allow(dead_code)]

use bevy::prelude::Vec4;

/// Node flag: children are exclusive, only the heaviest stays active.
pub const NODE_EXCLUSIVE: u32 = 0x2000;
/// Node flag: rate comes from the global clock (0x009313F0).
pub const NODE_GLOBAL_RATE: u32 = 0x80_0000;
/// Flag passed to children that are muted by 0x00E2E7B0.
pub const CHILD_MUTED: u32 = 0x1000;

/// Original: 0x00E2E410. Sets or clears `bits` in the flag word `+0x64`
/// (the call is then forwarded to every child).
pub fn set_flags(flags_64: &mut u32, bits: u32, on: bool) {
    if on {
        *flags_64 |= bits;
    } else {
        *flags_64 &= !bits;
    }
}

/// Original: 0x00E2E650. Effective rate `+0x78` = parent's `+0x78` (1 at
/// the root) * `+0x70` * `+0x74`.
pub fn effective_rate(parent_78: Option<f32>, rate_70: f32, scale_74: f32) -> f32 {
    parent_78.unwrap_or(1.0) * rate_70 * scale_74
}

/// Original: 0x00E2E770. Effective weight `+0x6C` = parent's `+0x6C` (1 at
/// the root) * `+0x68`.
pub fn effective_weight(parent_6c: Option<f32>, weight_68: f32) -> f32 {
    parent_6c.unwrap_or(1.0) * weight_68
}

/// Original: 0x00E2E690. Weighted mean of `(value, weight)` pairs from the
/// children (vtable +0x40). Weight sum above FLT_EPSILON gives
/// `(sum v*w / sum w, sum w)`; otherwise the plain mean with weight 0, or
/// `(0, 0)` with no children. 0x00E2EB10 / 0x00E2F1B0 store the result at
/// `+0xA8` / `+0x90`.
pub fn weighted_mean(pairs: impl IntoIterator<Item = (f32, f32)>) -> (f32, f32) {
    let (mut svw, mut sw, mut sv, mut n) = (0.0f32, 0.0f32, 0.0f32, 0u32);
    for (v, w) in pairs {
        svw += v * w;
        sw += w;
        sv += v;
        n += 1;
    }
    if sw > f32::EPSILON {
        (svw / sw, sw)
    } else if n > 0 {
        (sv / n as f32, 0.0)
    } else {
        (0.0, 0.0)
    }
}

/// Original: 0x00E2E7B0 (exclusive part). With [`NODE_EXCLUSIVE`], returns
/// for every child whether it is muted: all but the first child with the
/// largest weight `+0x68` (search starts at -1.0, strict greater).
pub fn exclusive_mutes(weights_68: &[f32]) -> Vec<bool> {
    let mut best = None;
    let mut max = -1.0f32;
    for (i, &w) in weights_68.iter().enumerate() {
        if w > max {
            max = w;
            best = Some(i);
        }
    }
    (0..weights_68.len()).map(|i| Some(i) != best).collect()
}

/// Original: 0x00E2E9E0. Scales a requested play rate onto the children:
/// each child gets `child_len * (v / first_len)` (lengths are vtable
/// +0x3C). `Err` when another owner holds the node (`+0x60`, warning
/// DAT_016CD3D8). The same owner check guards 0x00E2F1E0 / 0x00E2F230
/// (DAT_016CD418 / DAT_016CD458).
pub fn scale_to_children(v: f32, owner_ok: bool, lens_3c: &[f32]) -> Result<Vec<f32>, ()> {
    if !owner_ok {
        return Err(());
    }
    let Some(&first) = lens_3c.first() else { return Ok(Vec::new()) };
    let k = v / first;
    Ok(lens_3c.iter().map(|&l| l * k).collect())
}

/// Owner test shared by 0x00E2E9E0 / 0x00E2F1E0 / 0x00E2F230: passes when
/// the caller is the node itself, the node has no owner, or it is the owner.
pub fn owner_ok(is_self: bool, owner_60: Option<usize>, caller: usize) -> bool {
    is_self || owner_60.is_none() || owner_60 == Some(caller)
}

/// Original: 0x00E2EA70. Node position from its first child: `self_len *
/// child_pos / child_len` (child vtable +0x34 / +0x3C), -1 when there is
/// no child or either value is -1.
pub fn position_from_child(self_len_3c: f32, child: Option<(f32, f32)>) -> f32 {
    match child {
        Some((a, b)) if a != -1.0 && b != -1.0 => self_len_3c * a / b,
        _ => -1.0,
    }
}

/// Original: 0x00E2F020. Normalises the input weights (from 0x00E26690)
/// so they sum to 1; with a non-positive total every weight becomes 0.
/// Nodes the caller may not touch (`owner_ok` false) are skipped only in
/// the zero case, where the exe logs DAT_016CCE10. Afterwards the node
/// recomputes 0x00E2E690 into `+0xA8`.
pub fn normalize_weights(weights: &[f32], owner_ok: &[bool]) -> (Vec<Option<f32>>, u32) {
    let total: f32 = weights.iter().sum();
    let mut warns = 0;
    let out = weights
        .iter()
        .zip(owner_ok)
        .map(|(&w, &ok)| {
            if total <= 0.0 {
                if ok {
                    Some(0.0)
                } else {
                    warns += 1;
                    None
                }
            } else {
                Some(w / total)
            }
        })
        .collect();
    (out, warns)
}

/// Original: 0x00E2F130. Rate passed down by a sync node: replaced by the
/// global clock with [`NODE_GLOBAL_RATE`], scaled by `+0x90 / s` unless `s`
/// is -1; `None` (no forwarding) when `s` is 0.
pub fn sync_rate(v: f32, global: Option<f32>, avg_90: f32, s: f32) -> Option<f32> {
    let v = global.unwrap_or(v);
    if s == 0.0 {
        None
    } else if s != -1.0 {
        Some(avg_90 / s * v)
    } else {
        Some(v)
    }
}

/// A child's transform sample (vtable +0x48 output): two vec4 halves and
/// the weight at index 0xC.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct XformSample {
    pub a: Vec4,
    pub b: Vec4,
    pub w: f32,
}

/// Original: 0x00E2F280. Sums the samples with a non-zero weight. The exe
/// only zeroes lanes 0..2 of each half before accumulating; `seed_w`
/// carries the caller's lane-3 values. Returns the sum and whether the
/// weight exceeds FLT_EPSILON.
pub fn sum_samples(seed: XformSample, samples: impl IntoIterator<Item = Option<XformSample>>) -> (XformSample, bool) {
    let mut out = XformSample {
        a: Vec4::new(0.0, 0.0, 0.0, seed.a.w),
        b: Vec4::new(0.0, 0.0, 0.0, seed.b.w),
        w: 0.0,
    };
    for s in samples.into_iter().flatten() {
        if s.w != 0.0 {
            out.a += s.a;
            out.b += s.b;
            out.w += s.w;
        }
    }
    let ok = out.w > f32::EPSILON;
    (out, ok)
}

/// Original: 0x00E2F370. Two-output variant (vtable +0x44): each output
/// accumulates only samples whose weight is above 0; true when both
/// weights exceed FLT_EPSILON.
pub fn sum_sample_pairs(
    seeds: (XformSample, XformSample),
    samples: impl IntoIterator<Item = (XformSample, XformSample)>,
) -> ((XformSample, XformSample), bool) {
    let zero = |s: XformSample| XformSample {
        a: Vec4::new(0.0, 0.0, 0.0, s.a.w),
        b: Vec4::new(0.0, 0.0, 0.0, s.b.w),
        w: 0.0,
    };
    let (mut p, mut q) = (zero(seeds.0), zero(seeds.1));
    for (s, t) in samples {
        if s.w > 0.0 {
            p.a += s.a;
            p.b += s.b;
            p.w += s.w;
        }
        if t.w > 0.0 {
            q.a += t.a;
            q.b += t.b;
            q.w += t.w;
        }
    }
    let ok = p.w > f32::EPSILON && q.w > f32::EPSILON;
    ((p, q), ok)
}

/// Original: 0x00E2F510 (tail). After forwarding vtable +0x1C, a node of
/// kind `+0x11C` 1 calls 0x00E40750 and kind 4 calls 0x00E259D0.
pub fn post_update_kind(kind_11c: u32) -> Option<u32> {
    match kind_11c {
        1 => Some(0x00E4_0750),
        4 => Some(0x00E2_59D0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mean_cases() {
        assert_eq!(weighted_mean([(2.0, 1.0), (4.0, 3.0)]), (3.5, 4.0));
        assert_eq!(weighted_mean([(2.0, 0.0), (4.0, 0.0)]), (3.0, 0.0));
        assert_eq!(weighted_mean([]), (0.0, 0.0));
    }

    #[test]
    fn exclusive_keeps_first_max() {
        assert_eq!(exclusive_mutes(&[0.2, 0.7, 0.7]), vec![true, false, true]);
    }

    #[test]
    fn normalize_and_rates() {
        let (w, n) = normalize_weights(&[1.0, 3.0], &[true, true]);
        assert_eq!(w, vec![Some(0.25), Some(0.75)]);
        assert_eq!(n, 0);
        let (w, n) = normalize_weights(&[0.0, 0.0], &[true, false]);
        assert_eq!(w, vec![Some(0.0), None]);
        assert_eq!(n, 1);
        assert_eq!(sync_rate(2.0, None, 3.0, 1.5), Some(4.0));
        assert_eq!(sync_rate(2.0, Some(1.0), 3.0, -1.0), Some(1.0));
        assert_eq!(scale_to_children(1.0, true, &[2.0, 4.0]), Ok(vec![1.0, 2.0]));
        assert_eq!(position_from_child(10.0, Some((-1.0, 2.0))), -1.0);
    }

    #[test]
    fn sums_skip_zero_weight() {
        let s = XformSample { a: Vec4::ONE, b: Vec4::ONE, w: 0.5 };
        let (o, ok) = sum_samples(XformSample::default(), [Some(s), None, Some(XformSample::default()), Some(s)]);
        assert!(ok);
        assert_eq!(o.w, 1.0);
        assert_eq!(o.a, Vec4::splat(2.0));
    }
}
