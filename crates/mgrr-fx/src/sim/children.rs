use super::*;

impl EffectInstance {
    /// Removes everything at once (the owner is gone).
    pub fn kill(&mut self) {
        self.stopped = true;
        self.pending.clear();
        for e in &mut self.emitters {
            e.done = true;
            e.particles.clear();
        }
        self.children.clear();
    }

    pub(super) fn start_child(&mut self, lib: &EffectLibrary, s: Spawn, view: Option<&ViewInfo>) {
        let (pack, id) = match s.target {
            Target::OwnGroup => (self.pack, self.id),
            Target::Core(id) => (CORE_PACK, id),
            Target::Own(id) => (self.pack, id),
        };
        let seed = self.next_seed();
        let (rot, scale) = {
            let (sc, rot, _) = s.frame.to_scale_rotation_translation();
            (rot, sc)
        };
        let transform = Mat4::from_scale_rotation_translation(scale, rot, s.at);
        let Some(mut child) = EffectInstance::with_group(lib, pack, id, transform, seed, s.group, self.variant) else { return };
        child.scale = self.scale;
        child.persistent = self.persistent;
        if let Some(params) = s.flare {
            let mut anchor = ScreenAnchor { pixel: Vec2::ZERO, source: s.at, alpha: 0.0, params };
            if let Some(v) = view {
                flare_anchor(v, &mut anchor);
            }
            child.alpha = anchor.alpha;
            child.screen = Some(anchor);
        } else if let Some(a) = self.screen {
            child.screen = Some(a);
        }
        if !child.is_empty() {
            self.children.push(child);
        }
    }

    /// Every emitter and object with its state (verification output of
    /// `mgrr-tool fx-sim`).
    pub fn debug_dump(&self) -> String {
        use std::fmt::Write;
        let mut s = String::new();
        for e in &self.emitters {
            let r = &self.records[e.record];
            let o = &e.emt.obj;
            let _ = writeln!(
                s,
                "rec {:>2} kind {:>3} emt age {:.2} timer {:.3} emitted {:.3} spawned {} done {} pos {:.3?} draw {:.3?} col {:.3?} objs {}",
                e.record,
                r.part.kind,
                o.age,
                e.emt.timer,
                e.emt.emitted,
                e.emt.spawned,
                e.done,
                o.pos.truncate(),
                o.draw_size,
                o.col,
                e.particles.len()
            );
            for p in &e.particles {
                let o = &p.esp;
                let _ = writeln!(
                    s,
                    "   age {:.2} wpos {:.4?} vel {:.4?} rot {:.3?} draw {:.4?} col {:.4?} frame {} rng {:08x} f30 {:08x}",
                    o.age,
                    o.wpos.truncate(),
                    o.vel.truncate(),
                    o.wrot.truncate(),
                    o.draw_size,
                    o.col,
                    o.frame,
                    o.rng.0,
                    o.f30
                );
                // Type 12: the jack (`+0x450..`) and the model's batches.
                if let Some(m) = &p.model {
                    let cam = esp::Camera { right: self.cam_right, up: self.cam_up, look: self.fwd, eye: self.eye };
                    let d = m.draw(o, &Blocks::object(&r.raw), &ModelBlocks::of(&r.raw), &cam, None, 1.0);
                    let _ = writeln!(
                        s,
                        "     model {:04x} batches {}..={} {:?} vis {} col {:.4?} world t {:.4?} x {:.4?} y {:.4?} z {:.4?}",
                        d.model,
                        d.first,
                        d.last,
                        d.shader,
                        d.visible,
                        d.color,
                        d.world.w_axis.truncate(),
                        d.world.x_axis.truncate(),
                        d.world.y_axis.truncate(),
                        d.world.z_axis.truncate()
                    );
                    let _ = writeln!(s, "     consts {:?}", d.consts);
                    for t in &d.textures {
                        let _ = writeln!(s, "     tex kind {} file {} frame {} uv {:.4?}", t.kind, t.file, t.frame, t.uv);
                    }
                }
            }
        }
        for c in &self.children {
            let _ = writeln!(s, "child {}:{:03} group {}", c.pack, c.id, c.group);
            s.push_str(&c.debug_dump());
        }
        s
    }
}
