use super::*;

/// `esp18` (`0x00F32A90`): the flare follows its source (its own position,
/// or the sun 1000 m from the camera, `0x009CDEB0`) projected to the
/// 1280×720 screen (`0x00EA0000`); it fades in the edge band (FWK[5]) and
/// between the fade-start and maximum distances (FWK[7] / FWK[6]), and is
/// hidden behind the camera; occlusion is tested by the renderer against
/// the scene depth at the source. DEVIATION: the facing-angle limits
/// (FWK[3] / FWK[4]) and the occlusion helpers `0x00EDBF30` / `0x00EDC040`
/// are not reproduced.
pub(super) fn flare_anchor(v: &ViewInfo, a: &mut ScreenAnchor) {
    let p = a.params;
    if p.sun {
        let Some(sun) = v.sun else {
            a.alpha = 0.0;
            return;
        };
        a.source = v.eye + sun * 1000.0 + p.offset;
    }
    let c = v.view_proj * a.source.extend(1.0);
    if c.w <= 1e-4 {
        a.alpha = 0.0;
        return;
    }
    let ndc = c.truncate() / c.w;
    a.pixel = Vec2::new(ndc.x * 640.0, ndc.y * 360.0);
    let band = |d: f32, half: f32| {
        let (inner, outer) = if p.edge < 0.0 { (half, half * (1.0 - p.edge * 0.01)) } else { (half * (1.0 - p.edge * 0.01).max(0.0), half) };
        if outer <= inner {
            return if d.abs() <= outer { 1.0 } else { 0.0 };
        }
        1.0 - ((d.abs() - inner) / (outer - inner)).clamp(0.0, 1.0)
    };
    let mut alpha = band(a.pixel.x, 640.0) * band(a.pixel.y, 360.0);
    if p.far > 0.0 && !p.sun {
        let d = a.source.distance(v.eye);
        if d > p.far {
            alpha = 0.0;
        } else if p.fade_from > 0.0 && p.fade_from < p.far && d > p.fade_from {
            alpha *= 1.0 - (d - p.fade_from) / (p.far - p.fade_from);
        }
    }
    a.alpha = alpha;
}

/// `esp19` mode 1 (`FWK` s0 = 1, init `0x00F34080`): the owner's bone
/// (`FWK` s1, −1 = the model's own position) whose projection anchors the
/// object's pixel offsets.
pub(super) fn projected_bone(r: &RecordDef) -> Option<i16> {
    let f = r.free_work?;
    (f.shorts[0] == 1).then_some(f.shorts[1])
}

/// Type 114's (value `FWK` s0, priority s1, camera distance `FVWK` f0);
/// `None` = the init fails (`0x009D94E0`: value 0..2, priority ≥ 0,
/// distance ≥ 0).
pub(super) fn global_request(r: &RecordDef) -> Option<(i32, i32, f32)> {
    let s = r.free_work.map_or([0i16; 16], |f| f.shorts);
    let dist = r.free_vec.map_or(0.0, |v| v[0]);
    let (value, prio) = (s[0] as i32, s[1] as i32);
    ((0..3).contains(&value) && prio >= 0 && dist >= 0.0).then_some((value, prio, dist))
}

/// Strip length of a trail particle: 4 + FWK[0] samples (as `cEspStrip2p`;
/// DEVIATION: `cEspStrip`'s own init `0x00F2DEC0` not traced).
pub(super) fn trail_samples(r: &RecordDef) -> usize {
    let n = r.free_work.map_or(0, |f| f.shorts[0].max(0) as usize);
    (4 + n).min(64)
}

pub(super) fn trail_ribbon(t: &VecDeque<Vec3>, eye: Vec3, width: f32, color: Vec4, texture: TexKey, blend: Blend) -> crate::trail::Ribbon {
    use crate::trail::RibbonVertex;
    let n = t.len();
    let pts: Vec<Vec3> = t.iter().copied().collect();
    let mut vertices = Vec::with_capacity(n * 6);
    let side_at = |i: usize| {
        let a = pts[i];
        let dir = if i + 1 < n { pts[i + 1] - a } else { a - pts[i - 1] };
        dir.cross(eye - a).normalize_or_zero() * (width * 0.5)
    };
    let last = (n - 1) as f32;
    for i in 0..n - 1 {
        let (s0, s1) = (side_at(i), side_at(i + 1));
        let (v0, v1) = (i as f32 / last, (i + 1) as f32 / last);
        // DEVIATION: the strip fades toward its tail.
        let c0 = Vec4::new(color.x, color.y, color.z, color.w * (1.0 - v0));
        let c1 = Vec4::new(color.x, color.y, color.z, color.w * (1.0 - v1));
        let a = RibbonVertex { position: pts[i] - s0, uv: Vec2::new(0.0, v0), color: c0 };
        let b = RibbonVertex { position: pts[i] + s0, uv: Vec2::new(1.0, v0), color: c0 };
        let c = RibbonVertex { position: pts[i + 1] - s1, uv: Vec2::new(0.0, v1), color: c1 };
        let d = RibbonVertex { position: pts[i + 1] + s1, uv: Vec2::new(1.0, v1), color: c1 };
        vertices.extend_from_slice(&[a, b, c, b, d, c]);
    }
    crate::trail::Ribbon { vertices, texture, blend, shimmer: None, draw: None }
}

/// The sub-particles of a multi burst at the object's age (the formula of
/// `espshadermultimoveparticlebillbord.vso`): start delay `rand³ · FWK[1]`,
/// position `rand · extent + (velocity + rand · velocity range) · d(t) +
/// accel · t² / 2` with `d(t) = (1 − drag^t) / (1 − drag)`, size reduced by
/// `rand²`. DEVIATION: the shader constants come from CPU code not traced
/// (`0x00F1BE10` / `0x00F1C960`); they are taken from the record's MOVE.
pub(super) fn multi_sprites(r: &RecordDef, p: &Particle, subs: &[Sub], base: &Sprite, m: Mat4, ms: f32, out: &mut Vec<Sprite>) {
    let mv = &r.movement;
    let vel = Vec3::from(mv.velocity);
    let range = Vec3::from(mv.velocity_random);
    let ext = Vec3::from(mv.spawn_extent);
    let accel = if mv.flags & Move::FLAG_ACCEL != 0 { Vec3::from(mv.accel) } else { Vec3::ZERO };
    let drag = mv.drag;
    let spin = mv.spin[2].to_radians();
    for s in subs {
        let t = p.age - s.delay;
        if t <= 0.001 {
            continue;
        }
        let d = if (drag - 1.0).abs() < 1e-5 || drag <= 0.0 { t } else { (1.0 - drag.powf(t)) / (1.0 - drag) };
        let local = p.pos + s.pos * ext + (vel + range * s.dir) * d + accel * (0.5 * t * t);
        let mut sp = *base;
        sp.position = m.transform_point3(local);
        sp.size = Vec2::new(p.size.x * s.size, p.size.x * p.size.y * s.size) * ms;
        sp.color.w *= s.alpha;
        sp.rotation = s.phase + spin * t;
        out.push(sp);
    }
}

/// Kind 45's draw selector (`FWK` byte 0x16, `0x00F37C90`: table
/// `0x016DF7D8` = draw types 0x5E / 0x5F): 0 = `espshaderpolyline` (each
/// sub-particle a camera-facing streak along its own trajectory), 1 =
/// `espshaderMultiDirBillbord`.
pub fn is_polyline(r: &RecordDef) -> bool {
    r.part.kind == 45 && r.free_work.is_none_or(|f| f.shorts[11] & 0xFF == 0)
}

/// A sub-particle's position (object space) `t` frames after the burst.
pub(super) fn sub_position(r: &RecordDef, p: &Particle, s: &Sub, t: f32) -> Vec3 {
    let mv = &r.movement;
    let vel = Vec3::from(mv.velocity);
    let range = Vec3::from(mv.velocity_random);
    let ext = Vec3::from(mv.spawn_extent);
    let accel = if mv.flags & Move::FLAG_ACCEL != 0 { Vec3::from(mv.accel) } else { Vec3::ZERO };
    let drag = mv.drag;
    let t = t.max(0.0);
    let d = if (drag - 1.0).abs() < 1e-5 || drag <= 0.0 { t } else { (1.0 - drag.powf(t)) / (1.0 - drag) };
    p.pos + s.pos * ext + (vel + range * s.dir) * d + accel * (0.5 * t * t)
}

/// `espshaderpolyline.vso`: every sub-particle is a strip through its own
/// positions over the last `L` frames (the vertex's `v0.w` walks back in
/// time), facing the camera (`g_CamVec`), the texture's U across and V
/// along it. *Inferred* constants (the draw-work fill is not traced): `L` =
/// `1 + FWK[3] / 10` frames (the object's `+0x490`) plus a random part up
/// to `FWK[7] / 10`; half width `0.1 · size²` (the shader multiplies the
/// width constant in twice and by ±0.1).
#[allow(clippy::too_many_arguments)]
pub(super) fn polyline_ribbons(r: &RecordDef, p: &Particle, subs: &[Sub], m: Mat4, ms: f32, eye: Vec3, color: Vec4, texture: TexKey, blend: Blend, out: &mut Vec<crate::trail::Ribbon>) {
    use crate::trail::RibbonVertex;
    let f = r.free_work.map_or([0i16; 16], |f| f.shorts);
    let base_len = (1.0 + f[3] as f32 * 0.1).max(0.3);
    let rand_len = (f[7] as f32 * 0.1).max(0.0);
    let size = p.size.x * ms;
    let half = (0.1 * size * size).max(0.004);
    const SEGMENTS: usize = 4;
    let mut vertices = Vec::with_capacity(subs.len() * SEGMENTS * 6);
    for s in subs {
        let t = p.age - s.delay;
        if t <= 0.001 {
            continue;
        }
        let len = base_len + rand_len * (s.size * 2.0 - 1.0).abs();
        let mut pts = [Vec3::ZERO; SEGMENTS + 1];
        for (k, q) in pts.iter_mut().enumerate() {
            let tk = t - len * k as f32 / SEGMENTS as f32;
            *q = m.transform_point3(sub_position(r, p, s, tk));
        }
        if pts[0].distance_squared(pts[SEGMENTS]) < 1e-8 {
            continue;
        }
        let c = Vec4::new(color.x, color.y, color.z, color.w * s.alpha);
        for k in 0..SEGMENTS {
            let (a, b) = (pts[k], pts[k + 1]);
            let dir = b - a;
            let side = dir.cross(eye - a).normalize_or_zero() * half;
            let (v0, v1) = (k as f32 / SEGMENTS as f32, (k + 1) as f32 / SEGMENTS as f32);
            let w = |q: Vec3, u: f32, v: f32| RibbonVertex { position: q, uv: Vec2::new(u, v), color: c };
            vertices.extend_from_slice(&[w(a - side, 0.0, v0), w(a + side, 1.0, v0), w(b - side, 0.0, v1), w(a + side, 1.0, v0), w(b + side, 1.0, v1), w(b - side, 0.0, v1)]);
        }
    }
    if !vertices.is_empty() {
        out.push(crate::trail::Ribbon { vertices, texture, blend, shimmer: None, draw: None });
    }
}

/// Objects of `r` never end on their own: no lifetime, no fading colour
/// animation, no flipbook that ends.
pub(super) fn endless(r: &RecordDef) -> bool {
    if r.part.lifetime != 0 {
        return false;
    }
    let m = &r.movement;
    let colour = m.flags & Move::FLAG_COLOR_ANIM != 0 && r.part.flags2 & 0x1000_0000 == 0;
    let fades = colour && (m.color_mode == 1 || m.alpha_decay < 0.999);
    let t = &r.texture;
    let flipbook_ends = t.frame_count != 1 && t.frame_rate > 0 && t.anim_flags & (TexInfo::ANIM_LOOP | TexInfo::ANIM_HOLD) == 0;
    !fades && !flipbook_ends
}

/// `esp07` box: half sizes (R, H) from FWK[1] / FWK[2].
pub(super) fn ambient_box(r: &RecordDef) -> (f32, f32) {
    let s = r.free_work.map_or([0i16; 16], |f| f.shorts);
    let rr = (s[1] as f32).max(0.01);
    (rr, rr + rr * s[2] as f32 / 100.0)
}

/// `esp07` (`0x00F0DD70`): the box centre = camera position (`0x00E9FE70`) +
/// FWK[0] m along the full look direction (target − eye, `0x00E9FEB0`: yaw
/// `atan2(dx, dz)`, pitch `atan2(dy, horizontal)`, both applied, so the
/// pitch counts) + FVWK[0..2], recomputed from the current camera every update.
pub(super) fn ambient_centre(r: &RecordDef, eye: Vec3, fwd: Vec3) -> Vec3 {
    let s = r.free_work.map_or([0i16; 16], |f| f.shorts);
    let look = fwd.normalize_or(Vec3::Z);
    let off = r.free_vec.map_or(Vec3::ZERO, |v| Vec3::new(v[0], v[1], v[2]));
    eye + look * s[0] as f32 + off
}

pub(super) fn ambient_alpha(r: &RecordDef, p: Vec3) -> f32 {
    let s = r.free_work.map_or([0i16; 16], |f| f.shorts);
    let (rr, _) = ambient_box(r);
    let full = (1.0 - s[3] as f32 / 100.0) * rr;
    let d = p.length();
    if d <= full {
        1.0
    } else if d >= rr || rr <= full {
        0.0
    } else {
        (rr - d) / (rr - full)
    }
}

/// Camera-distance fades of `TEX` (`0x00EDBF30` near, `0x00EDC040` far).
pub(super) fn camera_fade(t: &TexInfo, pos: Vec3, eye: Vec3) -> f32 {
    let d = pos.distance(eye);
    let mut a = 1.0;
    if t.near + t.near_len != 0.0 {
        if d < t.near {
            a = 0.0;
        } else if d < t.near + t.near_len && t.near_len > 0.0 {
            a = (d - t.near) / t.near_len;
        }
    }
    if t.far_start + t.far_end != 0.0 && t.far_end > 0.0 {
        if d > t.far_end {
            a = 0.0;
        } else if d > t.far_start && t.far_end > t.far_start {
            a *= 1.0 - (d - t.far_start) / (t.far_end - t.far_start);
        }
    }
    a
}

/// A new object of record `r` (`esp<NN>`), with what the classes not
/// translated yet add: the trail history, the burst's sub-particles.
pub(super) fn new_particle(o: Esp, r: &RecordDef, rng: &mut Rng) -> Particle {
    let class = class_of(r.part.kind);
    let trail = (class == KindClass::Trail).then(VecDeque::new);
    let subs = (class == KindClass::Multi).then(|| {
        let f = r.free_work.unwrap_or(mgrr_formats::est::FreeWork { shorts: [0; 16] });
        let n = (f.shorts[0].max(1) as usize).min(MAX_SUBS);
        let spread = f.shorts[1].max(0) as f32;
        (0..n)
            .map(|_| {
                let d = rng.unit();
                Sub {
                    pos: Vec3::new(rng.signed(), rng.signed(), rng.signed()),
                    dir: Vec3::new(rng.signed(), rng.signed(), rng.signed()),
                    delay: d * d * d * spread,
                    size: 1.0 - {
                        let s = rng.unit();
                        s * s * 0.5
                    },
                    alpha: 1.0,
                    phase: rng.signed() * std::f32::consts::PI,
                }
            })
            .collect()
    });
    let mut p = Particle {
        esp: o,
        multi: None,
        attr: None,
        shake: None,
        overlay: None,
        flare: None,
        light: None,
        model: None,
        shell: None,
        debris: None,
        strip: None,
        beam: None,
        tile: None,
        sound_obj: 0,
        trail2: None,
        anchor: None,
        anchor_frozen: false,
        pos: Vec3::ZERO,
        age: 0.0,
        rot: Vec3::ZERO,
        size: Vec2::ZERO,
        color: Vec4::ZERO,
        frame: 0.0,
        flip: Flip { u: false, v: false },
        world: true,
        dead: false,
        fired: false,
        trail,
        subs,
    };
    if class == KindClass::Ambient {
        ambient_scatter(&mut p.esp, r, rng);
    }
    p.sync();
    p
}

/// `esp07`'s init (`0x00F2F020`): each object starts at a random point of
/// the box, `+0x180` = (U(−R, R), U(−H, H), U(−R, R)) (`0x00DDE300`), as an
/// absolute position that the update (`0x00F0DD70`) then wraps into the box
/// round the camera. Without it every object of the record (70 for R-00's
/// dust `ra00` 021) sat on the emitter point and their 10–17 m sprites
/// stacked into an opaque wall in front of the camera.
/// Original: 0x00F2F020
pub(super) fn ambient_scatter(o: &mut Esp, r: &RecordDef, rng: &mut Rng) {
    let (rr, hh) = ambient_box(r);
    let p = Vec3::new(rr * (rng.unit() * 2.0 - 1.0), hh * (rng.unit() * 2.0 - 1.0), rr * (rng.unit() * 2.0 - 1.0));
    let d = p - o.pos.truncate();
    o.pos += d.extend(0.0);
    o.wpos += d.extend(0.0);
}

impl EffectInstance {
    /// `0x00F32A90`: the elements of a lens flare (`esp_flare`) as screen
    /// quads of draw type 1 (`0x00F29530`), occluded at the source when the
    /// flare queries it (*inferred*: our depth test at the source stands in
    /// for the occlusion query `0x00EC9D50` / `0x00ECA1E0`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn flare_sprites(&self, lib: &EffectLibrary, r: &RecordDef, blocks: &Blocks, fp: &FlareProxy, p: &Particle, vp: Mat4, out: &mut Vec<Sprite>) {
        let source = if fp.sun {
            // `0x009CDEB0`: the sun 1000 m from the camera, + the record's
            // offset; no sun, no flare (`0x009CDEA0`).
            let Some(sun) = self.sun else { return };
            self.eye + sun * 1000.0 + Vec3::new(blocks.mv.f(1), blocks.mv.f(2), blocks.mv.f(3))
        } else {
            p.esp.wpos.truncate()
        };
        // The element records (`0x00F32270`).
        let (pack, list): (PackId, &[RecordDef]) = match fp.mode {
            0 => (self.pack, &self.records[..]),
            1 => match lib.effect(CORE_PACK, fp.est as u32) {
                Some(d) => (CORE_PACK, &d.records[..]),
                None => return,
            },
            _ => match lib.effect(self.pack, fp.est as u32) {
                Some(d) => (self.pack, &d.records[..]),
                None => return,
            },
        };
        let recs: Vec<&RecordDef> = list.iter().filter(|e| e.part.flags & 0x2000_0000 == 0 && e.part.group == fp.group).collect();
        let elements: Vec<(Blocks, u32, u32)> = recs.iter().map(|e| (Blocks::object(&e.raw), e.part.flags, e.part.flags2)).collect();
        let bone = if p.esp.attached { self.bone_of(r).map(|b| b.1) } else { None };
        let list = fp.draw(&p.esp, blocks, source, vp, self.eye, bone.as_ref(), &elements);
        for el in list {
            let er = recs[el.index];
            let Some(look) = Look::of(lib, pack, er) else { continue };
            let eb = &elements[el.index].0;
            let mut o = Esp { f30: 0x100, bone: -3, draw_type: 1, blend: eb.tex.b(0x25), ..Esp::default() };
            o.wpos = Vec3::new(el.pixel.x, el.pixel.y, 0.0).extend(1.0);
            o.wrot = el.rot.extend(0.0);
            o.draw_size = Vec3::new(el.size.x, el.size.y, 1.0);
            let q = o.screen(&eb.tex);
            let up = |v: Vec3| Vec3::new(v.x, -v.y, 0.0);
            let qo = q.origin;
            let q = esp::Quad { origin: Vec3::new(qo.x - 640.0, 360.0 - qo.y, 0.0), x: up(q.x), y: up(q.y) };
            let frame = (eb.tex.b(0x1E) as usize).min(look.frames - 1) as u16;
            let texture = TexKey { pack: look.tex_pack as u16, file: er.texture.texture, frame };
            out.push(Sprite {
                position: q.centre(),
                rotation: 0.0,
                axes: Some((q.x.normalize_or_zero(), q.y.normalize_or_zero())),
                rate: 0.0,
                size: Vec2::new(q.x.length(), q.y.length()),
                pivot: Vec2::splat(0.5),
                draw: Some(o.draw_work(&eb.tex)),
                blend_texture: None,
                color: look.color(er, el.color) * Vec4::new(1.0, 1.0, 1.0, self.alpha),
                uv: [0.0, 0.0, 1.0, 1.0],
                texture,
                mask: None,
                mask_mode: look.mask_mode,
                blend: look.blend,
                soft: 0.0,
                space: Space::Screen { source: fp.query.then_some(source) },
                tile: false,
            });
        }
    }
}
