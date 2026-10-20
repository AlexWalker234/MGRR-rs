use super::*;

impl EffectInstance {
    /// Appends this frame's GPU multi-particle draws (types 41 / 45).
    pub fn multi_draws(&self, lib: &EffectLibrary, out: &mut Vec<MultiOut>) {
        let cam = esp::Camera { right: self.cam_right, up: self.cam_up, look: self.fwd, eye: self.eye };
        for e in &self.emitters {
            let r = &self.records[e.record];
            if class_of(r.part.kind) != KindClass::MultiGpu {
                continue;
            }
            let Some(look) = Look::of(lib, self.pack, r) else { continue };
            let blocks = Blocks::object(&r.raw);
            for p in &e.particles {
                if p.esp.cond_hidden {
                    continue;
                }
                let Some(m) = &p.multi else { continue };
                let vis = p.esp.visibility(&blocks.tex, self.eye);
                let color = p.esp.draw_color(&blocks.mv, vis) * Vec4::new(1.0, 1.0, 1.0, self.alpha);
                if color.w <= 0.0 {
                    continue;
                }
                let bone = if p.esp.attached { self.bone_of(r).map(|b| b.1) } else { None };
                let world = p.esp.oriented_matrix(&blocks.tex, &cam, bone.as_ref());
                let draw = m.draw_work(&p.esp, &blocks, &r.raw, world, color, self.fwd);
                if draw.count == 0 || draw.draw_type == 0 {
                    continue;
                }
                let (texture, mask) = look.keys(r, p);
                out.push(MultiOut { draw, texture, mask, blend: look.blend, work: p.esp.draw_work(&blocks.tex) });
            }
        }
        for c in &self.children {
            c.multi_draws(lib, out);
        }
    }

    /// Appends this frame's sprites.
    pub fn sprites(&self, lib: &EffectLibrary, out: &mut Vec<Sprite>) {
        for e in &self.emitters {
            let r = &self.records[e.record];
            let m = self.frame_of(r);
            let ms = 1.0;
            let blocks = Blocks::object(&r.raw);
            let (mv, tex) = (blocks.mv, blocks.tex);
            let cam = esp::Camera { right: self.cam_right, up: self.cam_up, look: self.fwd, eye: self.eye };
            let class = class_of(r.part.kind);
            if !matches!(class, KindClass::Billboard | KindClass::Multi | KindClass::Trail | KindClass::Light | KindClass::Ambient | KindClass::Projected | KindClass::Overlay | KindClass::Flare) {
                continue;
            }
            // `0x00F32A90`: the flares' elements.
            if class == KindClass::Flare {
                if let Some(vp) = self.view_proj {
                    for p in &e.particles {
                        if p.esp.cond_hidden {
                            continue;
                        }
                        if let Some(fp) = &p.flare {
                            self.flare_sprites(lib, r, &blocks, fp, p, vp, out);
                        }
                    }
                }
                continue;
            }
            let centre = (class == KindClass::Ambient).then(|| ambient_centre(r, self.eye, self.fwd));
            let Some(look) = Look::of(lib, self.pack, r) else { continue };
            // `esp19` (draw `0x00F342B0`): the object drawn on the screen at
            // the projection (`0x00EA0000`) of its world position, or (mode
            // 1) of the followed bone plus its own pixel offset.
            // DEVIATION: behind the camera nothing is drawn; the occlusion
            // query (`FVWK` f1, `0x00EC9D50` / `0x00ECA1E0`) is not run.
            let project = |w: Vec3| -> Option<Vec2> {
                let vp = self.view_proj?;
                let c = vp * w.extend(1.0);
                (c.w > 1e-4).then(|| Vec2::new(c.x / c.w * 640.0, c.y / c.w * 360.0))
            };
            let is_projected = class == KindClass::Projected;
            let mode1 = is_projected && projected_bone(r).is_some();
            let is_screen = self.screen.is_some() || r.part.bone == Part::BONE_SCREEN || is_projected;
            for p in &e.particles {
                if p.esp.cond_hidden {
                    continue;
                }
                if p.color.w <= 0.0 || p.size.x <= 0.0 {
                    continue;
                }
                let projected = if !is_projected {
                    None
                } else if mode1 {
                    match p.anchor.and_then(project) {
                        Some(a) => Some(a + Vec2::new(p.pos.x, -p.pos.y)),
                        None => continue,
                    }
                } else {
                    match project(p.pos) {
                        Some(a) => Some(a),
                        None => continue,
                    }
                };
                let (texture, mask) = look.keys(r, p);
                // `0x00F2F790`: the overlay's full-screen quad.
                if let Some(ov) = &p.overlay {
                    let (q, drawn) = ov.quad(&p.esp, &tex);
                    out.push(Sprite {
                        position: q.centre(),
                        rotation: 0.0,
                        axes: Some((q.x.normalize_or_zero(), q.y.normalize_or_zero())),
                        rate: 0.0,
                        size: Vec2::new(q.x.length(), q.y.length()),
                        pivot: Vec2::splat(0.5),
                        draw: Some(drawn.draw_work(&tex)),
                        blend_texture: None,
                        color: drawn.draw_color(&mv, drawn.stop_fade()) * Vec4::new(1.0, 1.0, 1.0, self.alpha),
                        uv: [0.0, 0.0, 1.0, 1.0],
                        texture,
                        mask,
                        mask_mode: look.mask_mode,
                        blend: look.blend,
                        soft: 0.0,
                        space: Space::Screen { source: None },
                        tile: false,
                    });
                    continue;
                }
                let uv = match (p.flip.u, p.flip.v) {
                    (false, false) => [0.0, 0.0, 1.0, 1.0],
                    (true, false) => [1.0, 0.0, 0.0, 1.0],
                    (false, true) => [0.0, 1.0, 1.0, 0.0],
                    (true, true) => [1.0, 1.0, 0.0, 0.0],
                };
                let color = if is_screen { look.color(r, p.color) } else { p.esp.draw_color(&mv, p.esp.visibility(&tex, self.eye)) } * Vec4::new(1.0, 1.0, 1.0, self.alpha);
                let (pos, size, space) = if is_screen {
                    // Screen space (`0x00EFD280`): positions and sizes in
                    // units of 100 pixels of the 1280×720 screen, around the
                    // flare's anchor (the screen centre without one).
                    let anchor = projected.or(self.screen.map(|a| a.pixel)).unwrap_or(Vec2::ZERO);
                    // Records placed on the screen themselves (no flare anchor)
                    // give their position in pixels from the centre, y down
                    // (*inferred* from core 355, the black gauge's electricity;
                    // kept from the front-end branch).
                    let px = match (projected, self.screen) {
                        (Some(_), _) => anchor,
                        (None, Some(_)) => anchor + p.pos.truncate() * 100.0,
                        (None, None) => Vec2::new(p.pos.x, -p.pos.y),
                    };
                    (px.extend(0.0), Vec2::new(p.size.x, p.size.x * p.size.y) * 100.0, Space::Screen { source: self.screen.filter(|a| a.params.occlude).map(|a| a.source) })
                } else {
                    let world = if p.world { p.pos } else { m.transform_point3(p.pos) };
                    (world, Vec2::new(p.size.x, p.size.x * p.size.y), Space::World)
                };
                let mut color = color;
                if space == Space::World {
                    if let Some(c) = centre {
                        // `0x00F0DD70` clamps the faded alpha to [0, 1].
                        color.w = (color.w * ambient_alpha(r, pos - c)).clamp(0.0, 1.0);
                    }
                    // PART+8 0x800 (`0x00EFED20`): × the manager's pitch
                    // fade (`0x00F416F0`: 1 − (|sin pitch| − 0.6) / 0.4).
                    if r.part.flags2 & 0x800 != 0 {
                        let s = self.fwd.normalize_or_zero().y.abs();
                        if s > 0.6 {
                            color.w *= (1.0 - (s.min(1.0) - 0.6) / 0.4).clamp(0.0, 1.0);
                        }
                    }
                    if color.w <= 0.0 {
                        continue;
                    }
                }
                // The quad as the game builds it (`0x00F20370`: `0x00F0D230`
                // oriented, `0x00F0CCE0` camera-facing).
                let quad = (space == Space::World && matches!(class, KindClass::Billboard | KindClass::Ambient)).then(|| {
                    if p.esp.f38 & PART_FLAG_ORIENTED != 0 {
                        let bone = if p.esp.attached { self.bone_of(r).map(|b| b.1) } else { None };
                        p.esp.oriented(&tex, &cam, bone.as_ref())
                    } else {
                        p.esp.billboard(&tex, &cam)
                    }
                });
                // Screen records placed by themselves (no flare anchor):
                // the game's screen quad (`0x00EFD280`), turned into our
                // screen space (pixels from the centre, y up).
                let quad = quad.or_else(|| {
                    (is_screen && projected.is_none() && self.screen.is_none() && class == KindClass::Billboard && r.part.kind != 13).then(|| {
                        let q = p.esp.screen(&tex);
                        let up = |v: Vec3| Vec3::new(v.x, -v.y, 0.0);
                        let o = q.origin;
                        esp::Quad { origin: Vec3::new(o.x - 640.0, 360.0 - o.y, 0.0), x: up(q.x), y: up(q.y) }
                    })
                });
                let color = if quad.is_some() && is_screen { p.esp.draw_color(&mv, p.esp.visibility(&tex, self.eye)) * Vec4::new(1.0, 1.0, 1.0, self.alpha) } else { color };
                let (pos, size, axes) = match quad {
                    Some(q) => (q.centre(), Vec2::new(q.x.length(), q.y.length()), Some((q.x.normalize_or_zero(), q.y.normalize_or_zero()))),
                    None => (pos, size, None),
                };
                if size.x <= 0.0 || size.y <= 0.0 {
                    continue;
                }
                // World-space type 13 draws its 9-slice (`ribbons`).
                if p.tile.is_some() && space == Space::World {
                    continue;
                }
                let base = Sprite {
                    position: pos,
                    rotation: if quad.is_some() { 0.0 } else { p.rot.z },
                    axes,
                    rate: if look.shimmer { look.rate } else { 0.0 },
                    size,
                    pivot: if quad.is_some() { Vec2::splat(0.5) } else { Vec2::from(r.texture.pivot) },
                    draw: quad.map(|_| p.esp.draw_work(&tex)),
                    blend_texture: (p.esp.f38 & 0x80 != 0).then_some(TexKey { frame: p.esp.frame_next.min(look.frames.saturating_sub(1) as u16), ..texture }),
                    color,
                    uv,
                    texture,
                    mask,
                    mask_mode: look.mask_mode,
                    blend: look.blend,
                    // DEVIATION: the ambient haze (`esp07`, no soft flag)
                    // fades into the scene over half its size; hard
                    // intersections of 14 m sprites with the ground showed
                    // as straight lines across the screen.
                    soft: if class == KindClass::Ambient && look.soft == 0.0 { size.x * 0.5 } else { look.soft },
                    space,
                    tile: r.part.kind == 13 && space != Space::World && self.screen.is_none(),
                };
                match &p.subs {
                    // Streaks (`ribbons`).
                    Some(_) if class == KindClass::Multi && is_polyline(r) => {}
                    Some(subs) if class == KindClass::Multi => {
                        multi_sprites(r, p, subs, &base, if p.world { Mat4::IDENTITY } else { m }, ms, out);
                    }
                    // Trail objects draw only their strip (`ribbons`).
                    _ if class == KindClass::Trail => {}
                    // Attribute calls draw nothing (`0x009CFE70`).
                    _ if class == KindClass::AttrCall || class == KindClass::Shake => {}
                    // Lights (`esp08`) draw nothing: `0x00F00AD0` only hands
                    // the light to the light manager (`render::lights`).
                    // Drawing them as `espshaderpointlight3d` glows washed
                    // whatever stood near a light solid white.
                    _ if class == KindClass::Light => {}
                    _ => out.push(base),
                }
            }
        }
        for c in &self.children {
            c.sprites(lib, out);
        }
    }

    /// Appends this frame's trail strips (camera-facing, world space) and
    /// effect models (as world-space triangles).
    pub fn ribbons(&self, lib: &EffectLibrary, eye: Vec3, out: &mut Vec<crate::trail::Ribbon>) {
        self.model_triangles(lib, out);
        for e in &self.emitters {
            let r = &self.records[e.record];
            if class_of(r.part.kind) == KindClass::Model {
                continue;
            }
            // `0x00F2FF00`: world-space type 13 (the 9-slice quads).
            if r.part.kind == 13 && self.screen.is_none() && r.part.bone != Part::BONE_SCREEN {
                use crate::trail::RibbonVertex;
                let Some(look) = Look::of(lib, self.pack, r) else { continue };
                let blocks = Blocks::object(&r.raw);
                let cam = esp::Camera { right: self.cam_right, up: self.cam_up, look: self.fwd, eye: self.eye };
                for p in &e.particles {
                    if p.esp.cond_hidden {
                        continue;
                    }
                    let Some(tp) = &p.tile else { continue };
                    let bone = if p.esp.attached { self.bone_of(r).map(|b| b.1) } else { None };
                    let q = if p.esp.f38 & PART_FLAG_ORIENTED != 0 { p.esp.oriented(&blocks.tex, &cam, bone.as_ref()) } else { p.esp.billboard(&blocks.tex, &cam) };
                    let mut vis = p.esp.visibility(&blocks.tex, eye);
                    if r.part.flags2 & 0x800 != 0 {
                        let s = self.fwd.normalize_or_zero().y.abs();
                        if s > 0.6 {
                            vis *= (1.0 - (s.min(1.0) - 0.6) / 0.4).clamp(0.0, 1.0);
                        }
                    }
                    let v = tp.draw(&p.esp, &q, vis, r.texture.blend, blocks.tex.f(10), self.alpha);
                    if v.is_empty() {
                        continue;
                    }
                    let (texture, _) = look.keys(r, p);
                    let vertices = v.iter().map(|t| RibbonVertex { position: t.position, uv: t.uv, color: t.color }).collect();
                    out.push(crate::trail::Ribbon { vertices, texture, blend: look.blend, shimmer: look.shimmer.then_some(look.rate), draw: None });
                }
                continue;
            }
            // `0x00F2A550`: the beams' bands (`0x00EF1C70` positions,
            // `0x00ED8B40` UVs, `0x00EFFA20` colour), 2 · ((n − 4) · sub + 2)
            // vertices. DEVIATION: the exe fills a D3D9 draw item (0x180-byte
            // work, 12-byte position and 8-byte UV streams, `0x00EDC9E0`);
            // here the same strip goes out as a `Ribbon` triangle list.
            if class_of(r.part.kind) == KindClass::Beam {
                use crate::trail::RibbonVertex;
                let Some(look) = Look::of(lib, self.pack, r) else { continue };
                let blocks = Blocks::object(&r.raw);
                for p in &e.particles {
                    if p.esp.cond_hidden {
                        continue;
                    }
                    let Some(bp) = &p.beam else { continue };
                    // DEVIATION: the stage light scale `0x018D5DF0` is taken as 1
                    // (as `esp_tile`), and the controller tint is not modelled.
                    let color = crate::esp_beam::beam_color(&p.esp, p.esp.visibility(&blocks.tex, eye), 1.0, false, None, &blocks.tex) * Vec4::new(1.0, 1.0, 1.0, self.alpha);
                    if color.w <= 0.0 {
                        continue;
                    }
                    let pos = bp.positions(eye, p.esp.draw_size.x, p.esp.draw_size.y);
                    let uv = bp.uvs(p.esp.f38);
                    let mut vertices = Vec::with_capacity(pos.len() * 3);
                    for i in 0..pos.len().min(uv.len()).saturating_sub(2) {
                        let (a, b, c) = if i % 2 == 0 { (i, i + 1, i + 2) } else { (i + 1, i, i + 2) };
                        for k in [a, b, c] {
                            vertices.push(RibbonVertex { position: pos[k], uv: uv[k], color });
                        }
                    }
                    let (texture, mask) = look.keys(r, p);
                    let draw = Some(ribbon_draw(&p.esp, &blocks.tex, color, &look, texture, mask));
                    out.push(crate::trail::Ribbon { vertices, texture, blend: look.blend, shimmer: look.shimmer.then_some(look.rate), draw });
                }
                continue;
            }
            // `0x00F27B30`: the strips' triangle strips.
            if class_of(r.part.kind) == KindClass::Strip {
                use crate::trail::RibbonVertex;
                let Some(look) = Look::of(lib, self.pack, r) else { continue };
                let blocks = Blocks::object(&r.raw);
                for p in &e.particles {
                    if p.esp.cond_hidden {
                        continue;
                    }
                    let Some(sp) = &p.strip else { continue };
                    let color = p.esp.draw_color(&blocks.mv, p.esp.visibility(&blocks.tex, eye)) * Vec4::new(1.0, 1.0, 1.0, self.alpha);
                    if color.w <= 0.0 {
                        continue;
                    }
                    let v = if sp.kind == 21 { sp.vertices_21(p.esp.f38, self.fwd, p.esp.draw_size.truncate()) } else { sp.vertices(p.esp.f38) };
                    let mut vertices = Vec::with_capacity(v.len() * 3);
                    for i in 0..v.len().saturating_sub(2) {
                        let (a, b, c) = if i % 2 == 0 { (i, i + 1, i + 2) } else { (i + 1, i, i + 2) };
                        for k in [a, b, c] {
                            vertices.push(RibbonVertex { position: v[k].0, uv: v[k].1, color });
                        }
                    }
                    let (texture, mask) = look.keys(r, p);
                    let draw = Some(ribbon_draw(&p.esp, &blocks.tex, color, &look, texture, mask));
                    out.push(crate::trail::Ribbon { vertices, texture, blend: look.blend, shimmer: look.shimmer.then_some(look.rate), draw });
                }
                continue;
            }
            if class_of(r.part.kind) == KindClass::Multi && is_polyline(r) && self.screen.is_none() {
                let Some(look) = Look::of(lib, self.pack, r) else { continue };
                let m = self.frame_of(r);
                let ms = scale_of(&m);
                for p in &e.particles {
                    if p.esp.cond_hidden {
                        continue;
                    }
                    let Some(subs) = &p.subs else { continue };
                    if p.color.w <= 0.0 || p.size.x <= 0.0 {
                        continue;
                    }
                    let (texture, _) = look.keys(r, p);
                    let mut color = look.color(r, p.color) * Vec4::new(1.0, 1.0, 1.0, self.alpha);
                    let at = if p.world { p.pos } else { m.transform_point3(p.pos) };
                    color.w *= camera_fade(&r.texture, at, eye);
                    polyline_ribbons(r, p, subs, if p.world { Mat4::IDENTITY } else { m }, ms, eye, color, texture, look.blend, out);
                }
                continue;
            }
            if class_of(r.part.kind) != KindClass::Trail {
                continue;
            }
            let Some(look) = Look::of(lib, self.pack, r) else { continue };
            let blocks = Blocks::object(&r.raw);
            for p in &e.particles {
                if p.esp.cond_hidden {
                    continue;
                }
                // `0x00F27760`: the translated trails' ribbons.
                if let Some(tr) = &p.trail2 {
                    use crate::trail::RibbonVertex;
                    let color = p.esp.draw_color(&blocks.mv, p.esp.visibility(&blocks.tex, eye)) * Vec4::new(1.0, 1.0, 1.0, self.alpha);
                    if color.w <= 0.0 {
                        continue;
                    }
                    let v = tr.vertices(&p.esp, self.fwd, eye, blocks.tex.f(2));
                    let mut vertices = Vec::with_capacity(v.len() * 3);
                    for i in 0..v.len().saturating_sub(2) {
                        let (a, b, c) = if i % 2 == 0 { (i, i + 1, i + 2) } else { (i + 1, i, i + 2) };
                        for k in [a, b, c] {
                            vertices.push(RibbonVertex { position: v[k].0, uv: v[k].1, color });
                        }
                    }
                    let (texture, mask) = look.keys(r, p);
                    let draw = Some(ribbon_draw(&p.esp, &blocks.tex, color, &look, texture, mask));
                    out.push(crate::trail::Ribbon { vertices, texture, blend: look.blend, shimmer: look.shimmer.then_some(look.rate), draw });
                    continue;
                }
                let Some(t) = &p.trail else { continue };
                if t.len() < 2 || p.color.w <= 0.0 {
                    continue;
                }
                let (texture, _) = look.keys(r, p);
                let color = look.color(r, p.color) * Vec4::new(1.0, 1.0, 1.0, self.alpha);
                let width = p.size.x * scale_of(&self.frame_of(r));
                let mut rb = trail_ribbon(t, eye, width, color, texture, look.blend);
                rb.shimmer = look.shimmer.then_some(look.rate);
                out.push(rb);
            }
        }
        for c in &self.children {
            c.ribbons(lib, eye, out);
        }
    }
}

/// The draw of a strip / trail / beam object through the effect draw table
/// (`0x00F27B30`, `0x00F27760`, `0x00F2A550`): the same draw work as a
/// quad's (`0x00F45D50` flags, `0x00F26B40` textures, `0x00F49500`
/// colour, `0x00F49230` constants), only the vertex streams differ.
fn ribbon_draw(o: &Esp, tex: &esp::Blk, color: Vec4, look: &Look, texture: TexKey, mask: Option<TexKey>) -> crate::trail::RibbonDraw {
    let blend_texture = (o.f38 & 0x80 != 0).then_some(TexKey { frame: o.frame_next.min(look.frames.saturating_sub(1) as u16), ..texture });
    crate::trail::RibbonDraw { work: o.draw_work(tex), color, mask, blend_texture }
}
