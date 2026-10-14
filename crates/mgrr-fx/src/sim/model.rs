use super::*;

/// The fx pass draws the effect models' stand-in triangles; cleared by a
/// host whose model renderer draws `models` with the game's shaders.
pub static MODEL_STAND_IN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

impl EffectInstance {
    /// The effect models (`esp12`) of this step, for the model renderer
    /// (`esp_model::ModelDraw`: model, world matrix, batch range, `Vfx*`
    /// shader, colour, constants, textures).
    pub fn models(&self, lib: &EffectLibrary, out: &mut Vec<ModelOut>) {
        self.own_models(lib, out);
        for c in &self.children {
            c.models(lib, out);
        }
    }

    /// The shells (`esp60`) of this step, for the renderer of the model
    /// this effect follows (`attach`); `(effect pack, draw)`.
    pub fn shells(&self, out: &mut Vec<(PackId, ShellDraw)>) {
        for e in &self.emitters {
            for p in &e.particles {
                if let Some(d) = p.shell.as_ref().and_then(|s| s.draw(&p.esp, self.alpha)) {
                    out.push((self.pack, d));
                }
            }
        }
        for c in &self.children {
            c.shells(out);
        }
    }

    pub(super) fn own_models(&self, lib: &EffectLibrary, out: &mut Vec<ModelOut>) {
        let cam = esp::Camera { right: self.cam_right, up: self.cam_up, look: self.fwd, eye: self.eye };
        for e in &self.emitters {
            let r = &self.records[e.record];
            if !matches!(class_of(r.part.kind), KindClass::Model | KindClass::Debris) {
                continue;
            }
            let blocks = Blocks::object(&r.raw);
            let mb = ModelBlocks::of(&r.raw);
            for p in &e.particles {
                let bone = if p.esp.attached { self.bone_of(r).map(|b| b.1) } else { None };
                let draw = match (&p.model, &p.debris) {
                    (Some(mp), _) => mp.draw(&p.esp, &blocks, &mb, &cam, bone.as_ref(), self.alpha),
                    (None, Some(dp)) => dp.draw(&p.esp, &blocks, &cam, bone.as_ref(), self.alpha),
                    _ => continue,
                };
                let Some(pack) = lib.model_pack(self.pack, draw.model as u32) else { continue };
                out.push(ModelOut { pack, effect_pack: self.pack, draw, blend: Blend::from_index(r.texture.blend) });
            }
        }
    }

    /// Stand-in drawing of the effect models (`models`) as world-space
    /// triangles in the fx pass, until the model renderer draws them with
    /// their `Vfx*` shaders. DEVIATION: unlit, the colour map (`MJCM`, kind
    /// 1, at its frame and UV transform `uv · (su, −sv) + offset`; else the
    /// model's own texture) × the draw colour × the vertex colour, the
    /// record's blend (alpha drawn additive, *inferred*: the glowing arcs of
    /// footage); the fresnel / distortion / normal / mask maps are not used.
    pub(super) fn model_triangles(&self, lib: &EffectLibrary, out: &mut Vec<crate::trail::Ribbon>) {
        use crate::trail::RibbonVertex;
        if !MODEL_STAND_IN.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let mut models = Vec::new();
        self.own_models(lib, &mut models);
        for m in &models {
            let d = &m.draw;
            if !d.visible {
                continue;
            }
            let Some(mesh) = lib.model(m.pack, d.model as u32) else { continue };
            let cm = d.textures.iter().find(|t| t.kind == 1);
            let (texture, uv) = match cm.and_then(|t| lib.texture(m.effect_pack, t.file).map(|(tp, tf)| (t, tp, tf))) {
                Some((t, tp, tf)) => (TexKey { pack: tp as u16, file: t.file, frame: (t.frame as usize % tf.frames.max(1)) as u16 }, t.uv),
                None => {
                    let own = (crate::MODEL_TEXTURE | d.model as u32) as u16;
                    let Some((tp, _)) = lib.texture(m.pack, own) else { continue };
                    (TexKey { pack: tp as u16, file: own, frame: 0 }, [1.0, 1.0, 0.0, 0.0])
                }
            };
            let mut vertices = Vec::new();
            for (bi, &(start, count)) in mesh.batches.iter().enumerate() {
                if bi < d.first as usize || bi > d.last as usize {
                    continue;
                }
                for &i in &mesh.indices[start as usize..(start + count) as usize] {
                    let i = i as usize;
                    let c = mesh.colors[i];
                    let t = mesh.uvs[i];
                    vertices.push(RibbonVertex {
                        position: d.world.transform_point3(Vec3::from(mesh.positions[i])),
                        uv: Vec2::new(t[0] * uv[0] + uv[2], t[1] * uv[1].abs() + uv[3]),
                        color: d.color * Vec4::new(c[0], c[1], c[2], c[3]),
                    });
                }
            }
            if vertices.is_empty() {
                continue;
            }
            let blend = if m.blend == Blend::Alpha { Blend::Additive } else { m.blend };
            out.push(crate::trail::Ribbon { vertices, texture, blend, shimmer: None, draw: None });
        }
    }
}
