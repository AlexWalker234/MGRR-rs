//! Filter-pass members from the engine pass: the sun direction
//! (`0x00EB1EB0` / `0x00EB1FB0`), the visible-quad ranking of
//! `0x00EB2490` (partial), the GAD set lookups (`0x00EB3F70`,
//! `0x00EB3FE0`, `0x00EBA270`), the filter blend start (`0x00EB5CF0`) with
//! its record copies (`0x00EC3380`, `0x00EC24A0`), the filter quad draw
//! (`0x00EB76A0`), the frame copy (`0x00EB9070`), the resource attach
//! (`0x00EC4720`) and two trivial members (`0x00EB3850`, `0x00EC4790`).
//!
//! D3D9 work goes through the `FilterDraw` / `FilterResource` traits.
#![allow(dead_code)] // tested pure ports; the live filter is `render::filter`

use bevy::math::{Vec2, Vec3, Vec4};

use crate::fx::esp_controller::clip_polygon;

/// The degrees-to-radians constant the exe reads (`0x016CA688`, a double
/// holding `pi / 180` rounded to float precision).
pub const DEG_TO_RAD: f64 = f64::from_bits(0x3F91_DF46_A000_0000);

/// The sun words of the filter object.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SunWords {
    /// `+0x5D0..+0x5D8`: angles (pitch, yaw) on input, the direction after.
    pub dir: Vec3,
    /// `+0x5DC`.
    pub w: f32,
    /// `+0x61C`: follow the live light.
    pub follow_light: bool,
}

/// The engine calls of `0x00EB1EB0`.
pub trait SunHost {
    /// `0x00A28680` on `+0x5C0` with the argument (render settings copy).
    fn copy_settings(&mut self, arg: u32);
    /// The current light position (`0x00A1FFE0` on `0x01B83D20`).
    fn light_position(&self) -> Vec3;
}

impl SunWords {
    /// Copies the settings, then either takes the live light position or
    /// turns the stored angles (degrees: `+0x5D0` pitch, `+0x5D4` yaw)
    /// into a direction (`sin p sin a`, `cos p`, `sin p cos a`).
    /// Original: 0x00EB1EB0
    pub fn update(&mut self, host: &mut impl SunHost, arg: u32) {
        host.copy_settings(arg);
        if self.follow_light {
            self.dir = host.light_position();
            // The exe stores 1.0 and then 0 here.
            self.w = 1.0;
            self.w = 0.0;
        } else {
            let p = self.dir.x as f64 * DEG_TO_RAD;
            let a = self.dir.y as f64 * DEG_TO_RAD;
            let sp = (p as f32).sin();
            self.dir = Vec3::new(sp * (a as f32).sin(), (p as f32).cos(), sp * (a as f32).cos());
        }
    }
}

/// Null-guarded `0x00EB1EB0`.
/// Original: 0x00EB1FB0
pub fn update_sun(sun: Option<&mut SunWords>, host: &mut impl SunHost, arg: u32) {
    if let Some(s) = sun {
        s.update(host, arg);
    }
}

/// `0x00EB3850`: the four words `{0, 0, 0, 1}`.
/// Original: 0x00EB3850
pub fn identity_words(out: &mut [u32; 4]) {
    *out = [0, 0, 0, 1];
}

/// `0x00EC4790`: empty member.
/// Original: 0x00EC4790
pub fn nop() {}

// ---------------------------------------------------------------- 0x00EB2490

/// Area of a projected polygon: the sum over the fan triangles from
/// vertex 0 of `|cross(v_k - v0, v_k+1 - v0)|` (twice the area, as the exe).
/// Area part of 0x00EB2490.
pub fn fan_area(v: &[Vec2]) -> f32 {
    if v.len() < 3 {
        return 0.0;
    }
    v.windows(2).skip(1).map(|w| (w[0] - v[0]).perp_dot(w[1] - v[0]).abs()).sum()
}

/// Clips a polygon by each plane in turn (`0x00EAF160`), stopping when
/// nothing is left. Clip part of 0x00EB2490.
pub fn clip_planes(poly: &[Vec4], planes: &[(Vec3, f32)], mut warn: impl FnMut()) -> Vec<Vec4> {
    let mut cur = poly.to_vec();
    for &(n, d) in planes {
        cur = clip_polygon(&cur, n, d, &mut warn);
        if cur.is_empty() {
            break;
        }
    }
    cur
}

/// The 12 largest visible quads, largest first.
#[derive(Debug, Clone)]
pub struct RankedQuads<T> {
    pub slots: Vec<(f32, T)>,
}

pub const RANKED_QUADS: usize = 12;

impl<T: Clone> RankedQuads<T> {
    /// `fill` is the empty record (area 0).
    pub fn new(fill: T) -> Self {
        RankedQuads { slots: vec![(0.0, fill); RANKED_QUADS] }
    }

    /// Inserts a record when its area beats the last one: before the first
    /// slot with a smaller area (equal areas stay in front), the rest
    /// shifted down one (`0x00EC24A0`) and the last dropped.
    /// Ranking part of 0x00EB2490.
    pub fn insert(&mut self, area: f32, rec: T) -> Option<usize> {
        if !(self.slots[RANKED_QUADS - 1].0 < area) {
            return None;
        }
        let i = self.slots.iter().position(|s| s.0 < area)?;
        self.slots.pop();
        self.slots.insert(i, (area, rec));
        Some(i)
    }
}

/// One quad through the pass: clipped by the frustum planes, projected
/// (`0x00DA3980` via `project`), measured, ranked. Polygons with 2 or
/// fewer vertices left are skipped.
/// Original: 0x00EB2490
// DEVIATION: partial port; the occlusion drop and the near-plane cut into
// `0x01EDD2A8`, and the plane building from the camera, are not modelled
// (functions.md note).
pub fn rank_quad<T: Clone>(
    ranked: &mut RankedQuads<T>,
    quad: &[Vec4],
    planes: &[(Vec3, f32)],
    project: impl Fn(Vec4) -> Vec2,
    rec: T,
) -> Option<usize> {
    let poly = clip_planes(quad, planes, || ());
    if poly.len() <= 2 {
        return None;
    }
    let pts: Vec<Vec2> = poly.iter().map(|v| project(*v)).collect();
    ranked.insert(fan_area(&pts), rec)
}

// ------------------------------------------------------------ GAD sets

/// One of the 6 GAD filter sets (stride 0x388).
#[derive(Debug, Clone, Default)]
pub struct GadSet {
    pub id: i32,
    /// The slot table (`ptr + 8 + slot * 4`), each a 7-word record.
    pub slots: Vec<Option<[u32; 7]>>,
}

impl GadSet {
    fn slot(&self, slot: usize) -> Option<&[u32; 7]> {
        self.slots.get(slot).and_then(|s| s.as_ref())
    }
}

/// Handle of set `id` with `slot` present: `set_index * 0x100 + slot`;
/// sets with the id but without the slot are passed over. `-1` (with a
/// warning) for id `-1`, or when nothing matched and `slot != 0`.
/// Original: 0x00EB3F70
pub fn find_handle(sets: &[GadSet], id: i32, slot: usize, mut warn: impl FnMut()) -> i32 {
    if id == -1 {
        warn();
        return -1;
    }
    for (k, s) in sets.iter().take(6).enumerate() {
        if s.id == id && s.slot(slot).is_some() {
            return (k * 0x100 + slot) as i32;
        }
    }
    if slot != 0 {
        warn();
    }
    -1
}

/// The record of `slot` in the first set with `id` (no search past it).
/// Original: 0x00EB3FE0
pub fn find_record(sets: &[GadSet], slot: usize, id: i32) -> Option<&[u32; 7]> {
    sets.iter().take(6).find(|s| s.id == id)?.slot(slot)
}

/// `0x00EB3FE0` with the handle split as the exe passes it: the low byte
/// as the slot, bits 8..23 as the id.
/// Original: 0x00EBA270
pub fn record_by_handle(sets: &[GadSet], handle: u32) -> Option<&[u32; 7]> {
    find_record(sets, (handle & 0xFF) as usize, ((handle >> 8) & 0xFFFF) as i32)
}

// ------------------------------------------------------------ record copies

/// Words of a filter record (`0x00EC3380`).
pub const FILTER_RECORD_WORDS: usize = 0x287;

/// Whether `0x00EC3380` copies word `i` (padding is skipped: words 9..0xB
/// and words 6, 7, 29..31 of each of the 16 0x20-word records from 0x28).
fn filter_copies(i: usize) -> bool {
    match i {
        0..=8 => true,
        9..=0xB => false,
        0xC..=0x27 => true,
        0x28..=0x227 => !matches!((i - 0x28) % 0x20, 6 | 7 | 29..=31),
        _ => i < FILTER_RECORD_WORDS,
    }
}

/// Copies a filter record without its padding words.
/// Original: 0x00EC3380
pub fn copy_filter_record(dst: &mut [u32; FILTER_RECORD_WORDS], src: &[u32; FILTER_RECORD_WORDS]) {
    for i in 0..FILTER_RECORD_WORDS {
        if filter_copies(i) {
            dst[i] = src[i];
        }
    }
}

/// Copies a 0x30-word ranked-quad record, skipping words 5..7.
/// Original: 0x00EC24A0
pub fn copy_quad_record(dst: &mut [u32; 0x30], src: &[u32; 0x30]) {
    for i in (0..5).chain(8..0x30) {
        dst[i] = src[i];
    }
}

/// The blend words of the filter object.
#[derive(Debug, Clone)]
pub struct FilterBlend {
    /// `+0x2FE0`: the record blended from.
    pub from: Box<[u32; FILTER_RECORD_WORDS]>,
    /// `+0x3A00`: the record blended to.
    pub to: Box<[u32; FILTER_RECORD_WORDS]>,
    /// `+0x4424`: progress.
    pub progress: f32,
    /// `+0x4428`: duration (`0x0163B618`, 10.0).
    pub duration: f32,
    /// `+0x442C`.
    pub weight: f32,
}

impl Default for FilterBlend {
    fn default() -> Self {
        FilterBlend { from: Box::new([0; FILTER_RECORD_WORDS]), to: Box::new([0; FILTER_RECORD_WORDS]), progress: 0.0, duration: 0.0, weight: 0.0 }
    }
}

impl FilterBlend {
    /// Starts a blend: weight stored, either record copied when given,
    /// progress 0, duration 10.
    /// Original: 0x00EB5CF0
    pub fn start(&mut self, from: Option<&[u32; FILTER_RECORD_WORDS]>, to: Option<&[u32; FILTER_RECORD_WORDS]>, weight: f32) {
        self.weight = weight;
        if let Some(a) = from {
            copy_filter_record(&mut self.from, a);
        }
        if let Some(b) = to {
            copy_filter_record(&mut self.to, b);
        }
        self.progress = 0.0;
        self.duration = 10.0;
    }
}

// ------------------------------------------------------------ draws

/// D3D9 blend factors used by the filter pass.
pub const BLEND_ONE: u32 = 2;
pub const BLEND_SRCALPHA: u32 = 5;
pub const BLEND_INVSRCALPHA: u32 = 6;
pub const BLEND_DESTCOLOR: u32 = 9;

/// The blend mode table of `0x00EB76A0`: `None` = blending off, else
/// (source, destination).
pub fn blend_factors(mode: u32) -> Option<(u32, u32)> {
    match mode {
        1 => Some((BLEND_SRCALPHA, BLEND_INVSRCALPHA)),
        2 => Some((BLEND_SRCALPHA, BLEND_ONE)),
        3 => Some((BLEND_ONE, BLEND_ONE)),
        4 => Some((BLEND_DESTCOLOR, BLEND_INVSRCALPHA)),
        _ => None,
    }
}

/// The pixel shader choice of the filter quad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum QuadShader {
    Copy,
    CopyAlpha,
    /// Colour shader with PS `c185` = (1, 1, 1, alpha).
    Colour(f32),
}

impl QuadShader {
    pub fn from_param(p: u32, colour: Vec4) -> Self {
        match p {
            0 => QuadShader::Copy,
            1 => QuadShader::CopyAlpha,
            _ => QuadShader::Colour(colour.w),
        }
    }
}

/// The device side of the filter pass.
pub trait FilterDraw {
    /// Blend state (`0x00F9D970(src, dst, 1)`) or blending off.
    fn set_blend(&mut self, f: Option<(u32, u32)>);
    fn set_z(&mut self, on: bool);
    fn set_shader(&mut self, s: QuadShader);
    /// PS `c185` (cached: only set when it changes).
    fn set_c185(&mut self, v: Vec4);
    fn quad(&mut self, rect: [f32; 4], colour: Vec4);
    fn restore_states(&mut self);
    /// Size of a surface (`None` = back buffer).
    fn size(&self, target: Option<u32>) -> (u32, u32);
    /// StretchRect from the source to a surface (`None` = back buffer) at
    /// `size`.
    fn stretch(&mut self, to: Option<u32>, size: (u32, u32));
    /// Depth range matrix 0..65535.
    fn depth_range(&mut self, lo: f32, hi: f32);
}

/// Draws a filter quad with blend `mode`, z off, and the shader chosen by
/// `shader_param`; states restored after.
/// Original: 0x00EB76A0
pub fn draw_filter_quad(d: &mut impl FilterDraw, rect: [f32; 4], colour: Vec4, mode: u32, shader_param: u32, c185_cache: &mut Option<Vec4>) {
    d.set_blend(blend_factors(mode));
    d.set_z(false);
    let s = QuadShader::from_param(shader_param, colour);
    if let QuadShader::Colour(a) = s {
        let v = Vec4::new(1.0, 1.0, 1.0, a);
        if *c185_cache != Some(v) {
            d.set_c185(v);
            *c185_cache = Some(v);
        }
    }
    d.set_shader(s);
    d.quad(rect, colour);
    d.restore_states();
}

/// Copies the frame into `target`: a straight StretchRect when the sizes
/// match; otherwise through the back buffer at the target size, a copy
/// quad, the StretchRect, and when `second_pass` an alpha-blended quad;
/// then the depth range 0..65535.
/// Original: 0x00EB9070
pub fn copy_frame(d: &mut impl FilterDraw, src: Option<u32>, target: u32, second_pass: bool) {
    let ts = d.size(Some(target));
    if d.size(src) == ts {
        d.set_z(false);
        d.stretch(Some(target), ts);
    } else {
        d.stretch(None, ts);
        let rect = [0.0, 0.0, ts.0 as f32, ts.1 as f32];
        d.set_blend(None);
        d.set_shader(QuadShader::Copy);
        d.quad(rect, Vec4::ONE);
        d.stretch(Some(target), ts);
        if second_pass {
            d.set_blend(Some((BLEND_SRCALPHA, BLEND_INVSRCALPHA)));
            d.quad(rect, Vec4::ONE);
        }
        d.restore_states();
    }
    d.depth_range(0.0, 65535.0);
}

// ------------------------------------------------------------ resource

/// The resource side of `0x00EC4720`.
pub trait FilterResource {
    /// `0x00DE3540`.
    fn attach(&mut self, data: &[u8]);
    /// `0x00DE3D80`: a file of the attached pack.
    fn find(&self, name: &str) -> Option<Vec<u8>>;
    /// `0x00E062B0`.
    fn parse_header(&mut self, bxm: &[u8]) -> bool;
}

/// Attaches the pack `data` (none = failure), stores `a` at `+8`, and
/// parses `header.bxm` when the pack has one (a parse failure fails).
/// Original: 0x00EC4720
pub fn attach_resource(r: &mut impl FilterResource, w_8: &mut u32, a: u32, data: Option<&[u8]>) -> bool {
    let Some(data) = data else { return false };
    r.attach(data);
    *w_8 = a;
    match r.find("header.bxm") {
        Some(h) => r.parse_header(&h),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Sun(Vec<u32>);
    impl SunHost for Sun {
        fn copy_settings(&mut self, a: u32) {
            self.0.push(a);
        }
        fn light_position(&self) -> Vec3 {
            Vec3::new(4.0, 5.0, 6.0)
        }
    }

    #[test]
    fn sun_from_angles_and_light() {
        let mut s = SunWords { dir: Vec3::new(90.0, 0.0, 0.0), ..Default::default() };
        let mut h = Sun(vec![]);
        update_sun(Some(&mut s), &mut h, 3);
        assert!((s.dir - Vec3::Z).length() < 1e-5, "{:?}", s.dir);
        s.dir = Vec3::new(90.0, 90.0, 0.0);
        s.update(&mut h, 4);
        assert!((s.dir - Vec3::X).length() < 1e-5);
        s.follow_light = true;
        s.update(&mut h, 5);
        assert_eq!((s.dir, s.w), (Vec3::new(4.0, 5.0, 6.0), 0.0));
        update_sun(None, &mut h, 6);
        assert_eq!(h.0, [3, 4, 5]);
        assert!((DEG_TO_RAD - std::f64::consts::PI / 180.0).abs() < 1e-8);
    }

    #[test]
    fn trivial_members() {
        let mut w = [9; 4];
        identity_words(&mut w);
        assert_eq!(w, [0, 0, 0, 1]);
        nop();
    }

    #[test]
    fn fan_area_and_ranking() {
        let sq = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
        assert_eq!(fan_area(&sq), 2.0);
        assert_eq!(fan_area(&sq[..2]), 0.0);
        let mut r = RankedQuads::new(0u32);
        assert_eq!(r.insert(0.0, 1), None);
        assert_eq!(r.insert(2.0, 1), Some(0));
        assert_eq!(r.insert(5.0, 2), Some(0));
        assert_eq!(r.insert(2.0, 3), Some(2));
        assert_eq!(r.slots.iter().take(3).map(|s| s.1).collect::<Vec<_>>(), [2, 1, 3]);
        for k in 0..20 {
            r.insert(10.0 + k as f32, 100 + k);
        }
        assert_eq!(r.slots.len(), RANKED_QUADS);
        assert_eq!(r.slots[0].1, 119);
        assert_eq!(r.insert(1.0, 7), None);
    }

    #[test]
    fn rank_quad_clips_and_skips() {
        let quad = [Vec4::new(-1.0, -1.0, 0.0, 1.0), Vec4::new(1.0, -1.0, 0.0, 1.0), Vec4::new(1.0, 1.0, 0.0, 1.0), Vec4::new(-1.0, 1.0, 0.0, 1.0)];
        let mut r = RankedQuads::new(());
        let planes = [(Vec3::X, 0.0)];
        assert_eq!(rank_quad(&mut r, &quad, &planes, |v| v.truncate().truncate(), ()), Some(0));
        assert_eq!(r.slots[0].0, 4.0);
        assert_eq!(rank_quad(&mut r, &quad, &[(Vec3::X, -5.0), (Vec3::Y, 0.0)], |v| v.truncate().truncate(), ()), None);
    }

    #[test]
    fn gad_lookups() {
        let rec = [7u32; 7];
        let sets = vec![
            GadSet { id: 3, slots: vec![None, None] },
            GadSet { id: 3, slots: vec![None, Some(rec)] },
            GadSet { id: 4, slots: vec![Some([1; 7])] },
        ];
        let mut warns = 0;
        assert_eq!(find_handle(&sets, 3, 1, || warns += 1), 0x101);
        assert_eq!(find_handle(&sets, 4, 0, || warns += 1), 0x200);
        assert_eq!(find_handle(&sets, 9, 0, || warns += 1), -1);
        assert_eq!(warns, 0);
        assert_eq!(find_handle(&sets, 9, 2, || warns += 1), -1);
        assert_eq!(find_handle(&sets, -1, 0, || warns += 1), -1);
        assert_eq!(warns, 2);
        assert_eq!(find_record(&sets, 1, 3), None);
        assert_eq!(find_record(&sets, 0, 4), Some(&[1; 7]));
        assert_eq!(record_by_handle(&sets, 0x0400), Some(&[1; 7]));
    }

    #[test]
    fn record_copies_skip_padding() {
        let src: [u32; FILTER_RECORD_WORDS] = std::array::from_fn(|i| i as u32 + 1);
        let mut b = FilterBlend::default();
        b.start(Some(&src), None, 0.5);
        assert_eq!((b.weight, b.progress, b.duration), (0.5, 0.0, 10.0));
        let f = &b.from;
        assert_eq!((f[8], f[9], f[0xB], f[0xC]), (9, 0, 0, 0xD));
        assert_eq!((f[0x28 + 5], f[0x28 + 6], f[0x28 + 7], f[0x28 + 8]), (0x2E, 0, 0, 0x31));
        assert_eq!((f[0x28 + 28], f[0x28 + 29], f[0x28 + 31], f[0x48]), (0x45, 0, 0, 0x49));
        assert_eq!((f[0x228], f[0x286]), (0x229, 0x287));
        assert_eq!(b.to[0], 0);
        let src: [u32; 0x30] = std::array::from_fn(|i| i as u32 + 1);
        let mut d = [0; 0x30];
        copy_quad_record(&mut d, &src);
        assert_eq!((d[4], d[5], d[7], d[8], d[0x2F]), (5, 0, 0, 9, 0x30));
    }

    #[derive(Default)]
    struct Dev {
        log: Vec<String>,
        src: (u32, u32),
    }
    impl FilterDraw for Dev {
        fn set_blend(&mut self, f: Option<(u32, u32)>) {
            self.log.push(format!("blend {f:?}"));
        }
        fn set_z(&mut self, on: bool) {
            self.log.push(format!("z {on}"));
        }
        fn set_shader(&mut self, s: QuadShader) {
            self.log.push(format!("{s:?}"));
        }
        fn set_c185(&mut self, v: Vec4) {
            self.log.push(format!("c185 {}", v.w));
        }
        fn quad(&mut self, _: [f32; 4], _: Vec4) {
            self.log.push("quad".into());
        }
        fn restore_states(&mut self) {
            self.log.push("restore".into());
        }
        fn size(&self, t: Option<u32>) -> (u32, u32) {
            if t.is_some() { (640, 360) } else { self.src }
        }
        fn stretch(&mut self, to: Option<u32>, _: (u32, u32)) {
            self.log.push(format!("stretch {to:?}"));
        }
        fn depth_range(&mut self, _: f32, hi: f32) {
            self.log.push(format!("depth {hi}"));
        }
    }

    #[test]
    fn blend_table() {
        assert_eq!(blend_factors(0), None);
        assert_eq!(blend_factors(1), Some((5, 6)));
        assert_eq!(blend_factors(2), Some((5, 2)));
        assert_eq!(blend_factors(3), Some((2, 2)));
        assert_eq!(blend_factors(4), Some((9, 6)));
    }

    #[test]
    fn quad_draw_caches_c185() {
        let mut d = Dev::default();
        let mut cache = None;
        draw_filter_quad(&mut d, [0.0; 4], Vec4::new(1.0, 1.0, 1.0, 0.5), 1, 2, &mut cache);
        draw_filter_quad(&mut d, [0.0; 4], Vec4::new(1.0, 1.0, 1.0, 0.5), 1, 2, &mut cache);
        assert_eq!(d.log.iter().filter(|l| l.starts_with("c185")).count(), 1);
        assert_eq!(d.log[..5], ["blend Some((5, 6))", "z false", "c185 0.5", "Colour(0.5)", "quad"]);
    }

    #[test]
    fn frame_copy_paths() {
        let mut d = Dev { src: (640, 360), ..Default::default() };
        copy_frame(&mut d, None, 1, true);
        assert_eq!(d.log, ["z false", "stretch Some(1)", "depth 65535"]);
        let mut d = Dev { src: (1280, 720), ..Default::default() };
        copy_frame(&mut d, None, 1, true);
        assert_eq!(d.log, ["stretch None", "blend None", "Copy", "quad", "stretch Some(1)", "blend Some((5, 6))", "quad", "restore", "depth 65535"]);
    }

    struct Res(Option<Vec<u8>>, bool);
    impl FilterResource for Res {
        fn attach(&mut self, _: &[u8]) {}
        fn find(&self, n: &str) -> Option<Vec<u8>> {
            assert_eq!(n, "header.bxm");
            self.0.clone()
        }
        fn parse_header(&mut self, _: &[u8]) -> bool {
            self.1
        }
    }

    #[test]
    fn resource_attach() {
        let mut w = 0;
        assert!(!attach_resource(&mut Res(None, true), &mut w, 5, None));
        assert_eq!(w, 0);
        assert!(attach_resource(&mut Res(None, false), &mut w, 5, Some(&[1])));
        assert_eq!(w, 5);
        assert!(!attach_resource(&mut Res(Some(vec![1]), false), &mut w, 6, Some(&[1])));
        assert!(attach_resource(&mut Res(Some(vec![1]), true), &mut w, 6, Some(&[1])));
    }
}
