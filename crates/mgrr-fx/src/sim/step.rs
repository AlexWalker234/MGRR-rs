use super::*;
use crate::esp_enable::{enable_test, pause_test, EnableFlags, PauseIn};

impl EffectInstance {
    /// `step` with the world's ray test (the debris of type 32 bounce on
    /// it, `esp_debris::RayFn`).
    pub fn step_with(&mut self, lib: &EffectLibrary, dt: f32, view: Option<&ViewInfo>, ray: Option<RayFn>) {
        self.lights.clear();
        self.shakes.clear();
        self.blurs.clear();
        if let Some(v) = view {
            self.eye = v.eye;
            self.fwd = v.forward;
            self.cam_right = v.right;
            self.cam_up = v.up;
            self.view_proj = Some(v.view_proj);
            self.sun = v.sun;
        }
        let prev = if self.frame == 0 { -1.0 } else { self.age };
        if self.frame > 0 {
            self.age += dt;
        }
        // `0x00F12490`: start the records whose delay this step crossed.
        if !self.stopped {
            let (age, records) = (self.age, self.records.clone());
            let mut started = Vec::new();
            self.pending.retain(|&i| {
                let d = records[i].emitter.delay as f32;
                if prev < d && d <= age {
                    started.push(i);
                    false
                } else {
                    true
                }
            });
            for i in started {
                let r = &records[i];
                // `0x00F12490`: the instance's seed advances by a random
                // 0..0xFFFF per record started (`+0x4D0`).
                self.seed_acc = self.seed_acc.wrapping_add(self.rng.int(0, 0xFFFF) & 0xFFFF);
                let seed = self.seed_acc;
                let (bone, bone_m) = match self.bone_of(r) {
                    Some((b, m)) => (b, Some(m)),
                    None => (r.part.bone, None),
                };
                let base = self.emitter_base(r, bone_m.is_some());
                let emt = esp::Emitter::init(&Blocks::emitter(&r.raw), &r.raw, base, seed, bone, bone_m);
                self.emitters.push(EmitterState {
                    record: i,
                    emt,
                    bone: bone_m.map(|_| bone),
                    done: false,
                    rng: Rng::new(seed.wrapping_mul(31).wrapping_add(i as u32 * 7919)),
                    particles: Vec::new(),
                });
            }
        }
        let scale = self.scale;
        let size_scale = self.size_scale;
        let ctl_hit = self.ctl_hit;
        let inst_alpha = self.alpha;
        let records = self.records.clone();
        let frames: Vec<Mat4> = self.emitters.iter().map(|e| self.frame_of(&records[e.record])).collect();
        // The bones the attached emitters follow, this step.
        let bones: Vec<Option<Mat4>> = self
            .emitters
            .iter()
            .map(|e| {
                let a = self.attach.as_ref()?;
                match e.bone? {
                    b if b >= 0 => a.bone(b),
                    _ => Some(a.root),
                }
            })
            .collect();
        let bases: Vec<Mat4> = self.emitters.iter().zip(&bones).map(|(e, b)| self.emitter_base(&records[e.record], b.is_some())).collect();
        let mut spawns: Vec<Spawn> = Vec::new();
        let mut lights = Vec::new();
        let mut sounds = Vec::new();
        let mut shakes = Vec::new();
        // The screen blurs (`esp09`) draw with the game's shader through
        // the effect draws (`esp_screen`); none go to the separate pass.
        let blurs: Vec<ScreenBlur> = Vec::new();
        let (eye, fwd, flags, ar) = (self.eye, self.fwd, self.flags, self.ar);
        // tan(fov / 2) of the camera (`0x00FE0AC0`): 1 / the projection's y scale.
        let fov_tan = self.view_proj.map_or(0.466, |vp| {
            let k = Vec3::new(vp.x_axis.y, vp.y_axis.y, vp.z_axis.y).length();
            if k > 0.0 { 1.0 / k } else { 0.466 }
        });
        let mut emissions = Vec::new();
        let view_proj = self.view_proj;
        let mut attr_calls = Vec::new();
        let cam = esp::Camera { right: self.cam_right, up: self.cam_up, look: self.fwd, eye: self.eye };
        // The followed model's bones (−1 its root): the strips' second
        // point (`0x00A12290`).
        let attach = self.attach.clone();
        let bone_of = move |id: i16| -> Option<Mat4> {
            let a = attach.as_ref()?;
            if id == -1 {
                Some(a.root)
            } else {
                a.bone(id)
            }
        };
        // The enable test's state (`0x009D5B00`): the owner's part, the
        // effect flags, AR, and the pause test (`0x009D58F0`) with the
        // step's rate as the objects' speed handle (*inferred*: `+0x7C`
        // is the instance's speed).
        let mut env = self.enable;
        env.fx_flags = flags;
        env.ar = ar;
        env.paused = pause_test(&PauseIn { fx_flags: flags, speed: Some(dt), ..self.pause });
        let mut enable_counted = 0u32;
        for (((e, &m), &bone), &base) in self.emitters.iter_mut().zip(&frames).zip(&bones).zip(&bases) {
            let r = &records[e.record];
            let class = class_of(r.part.kind);
            let blocks = Blocks::object(&r.raw);
            for p in &mut e.particles {
                // The enable test (`0x009D5B00`): no update, no draw.
                let mut o = EnableFlags { f30: p.esp.f30, f34: p.esp.f34, f38: p.esp.f38, f3c: p.esp.f3c, f40: p.esp.f40, f44: p.esp.f44 };
                let en = enable_test(&mut o, &env);
                p.esp.f44 = o.f44;
                enable_counted += en.counted as u32;
                p.esp.cond_hidden = !en.enabled;
                if p.esp.cond_hidden {
                    continue;
                }
                // `0x00F12A40` (the shared object step).
                let ctx = StepCtx { time_scale: dt, bone: if p.esp.attached { bone } else { None } };
                p.esp.ctl_size = size_scale;
                if let Some(ov) = &p.overlay {
                    p.esp.col.w = ov.alpha;
                }
                if let Some(mp) = p.model.as_mut() {
                    // `0x00F23160` → `0x00F15F30`.
                    mp.step(&mut p.esp, &blocks, &ModelBlocks::of(&r.raw), &ctx, eye);
                } else if let Some(sp) = p.shell.as_mut() {
                    // `0x009E5290` → `0x009DBA90`.
                    sp.step(&mut p.esp, &blocks, &ModelBlocks::of(&r.raw), &ctx, eye);
                } else if let Some(tp) = p.tile.as_mut() {
                    // `0x00F16B60`.
                    tp.step(&mut p.esp, fwd, |o| o.step(&blocks, &ctx));
                } else if let Some(tr) = p.trail2.as_mut() {
                    // `0x00F12E40` / `0x00F2A260`.
                    p.esp.step(&blocks, &ctx);
                    tr.step(&mut p.esp, ctx.bone.as_ref(), ray, &bone_of);
                } else if let Some(bp) = p.beam.as_mut() {
                    // `0x00F23880`.
                    p.esp.step(&blocks, &ctx);
                    bp.step(&mut p.esp, ctx.bone.as_ref(), ray, ctl_hit);
                } else if let Some(sp) = p.strip.as_mut() {
                    // `0x00F13B20` / `0x00F1A9B0`.
                    p.esp.step(&blocks, &ctx);
                    sp.step(&p.esp, ctx.bone.as_ref(), &bone_of);
                } else if let Some(dp) = p.debris.as_mut() {
                    // `0x00F2A8A0`: the shared step, the bounces; the draw's
                    // visibility (`0x00F04AC0`).
                    p.esp.step(&blocks, &ctx);
                    if let Some(g) = dp.collide(&mut p.esp, ray) {
                        spawns.push(Spawn { target: Target::OwnGroup, group: g.group, at: g.at, flare: None, frame: esp::euler_xyz(g.rot) });
                    }
                    p.esp.vis = p.esp.visibility(&blocks.tex, eye);
                } else {
                    match p.multi.as_mut() {
                        Some(mu) => mu.step(&mut p.esp, &blocks, &ctx, eye, fov_tan),
                        None => p.esp.step(&blocks, &ctx),
                    }
                }
                // `0x00F14960`: the screen position and its fades.
                if let Some(ov) = p.overlay.as_mut() {
                    ov.update(&mut p.esp, view_proj, eye);
                }
                // `0x009F6AA0`: the attribute call, once.
                if let Some(a) = p.attr.as_mut() {
                    if !p.esp.dead() {
                        if let Some(c) = a.fire(&mut p.esp, &blocks, &cam) {
                            attr_calls.push(c);
                        }
                    }
                }
                // `0x00F17840`: the camera shake, every update.
                if let Some(sp) = &p.shake {
                    if !p.esp.dead() {
                        if let Some(s) = sp.fire(&p.esp, &blocks, eye, inst_alpha) {
                            shakes.push(match s {
                                EspShake::Jitter { amp, period, priority, .. } => ShakeRequest { amplitude: amp, period, priority: priority as i8, axis: None },
                                EspShake::Axis { pos, rot, priority } => ShakeRequest { amplitude: 1.0, period: 1.0, priority: priority as i8, axis: Some((pos, rot)) },
                            });
                        }
                    }
                }
                if class == KindClass::Ambient {
                    // World positions wrapped into the box around its
                    // centre (`0x00F0DD70`).
                    let c = ambient_centre(r, eye, fwd);
                    let (rr, hh) = ambient_box(r);
                    let wrap = |x: f32, h: f32| (x + h).rem_euclid(2.0 * h) - h;
                    let rel = p.esp.pos.truncate() - c;
                    let w = c + Vec3::new(wrap(rel.x, rr), wrap(rel.y, hh), wrap(rel.z, rr));
                    let d = w - p.esp.pos.truncate();
                    p.esp.pos += d.extend(0.0);
                    p.esp.wpos += d.extend(0.0);
                }
                p.sync();
                match class {
                    KindClass::Trail => {
                        let world = if p.world { p.pos } else { m.transform_point3(p.pos) };
                        let n = trail_samples(r);
                        if let Some(t) = p.trail.as_mut() {
                            t.push_front(world);
                            t.truncate(n);
                        }
                    }
                    KindClass::Spawner | KindClass::SubEffect if !p.fired => {
                        p.fired = true;
                        let world = if p.world { p.pos } else { m.transform_point3(p.pos) };
                        if let Some(mut s) = spawn_request(r, flags, world, &mut e.rng) {
                            // The child takes the spawner object's own
                            // rotation too (e.g. `pl000f` 420's `esp02` tilts
                            // core 006's slash arc into the swing plane).
                            let q = Quat::from_rotation_z(p.rot.z) * Quat::from_rotation_y(p.rot.y) * Quat::from_rotation_x(p.rot.x);
                            s.frame = m * Mat4::from_quat(q);
                            spawns.push(s);
                        }
                        // `esp01` kills itself once it has spawned.
                        if class == KindClass::Spawner {
                            p.dead = true;
                        }
                    }
                    // `0x00F17700`: mode 1 follows the owner's bone until the
                    // object's age crosses `PART+0x10` (`0x00F39810`).
                    KindClass::Projected => {
                        if let Some(b) = projected_bone(r) {
                            if !p.anchor_frozen {
                                match bone_of(b) {
                                    Some(m) => p.anchor = Some(m.w_axis.truncate()),
                                    None => {
                                        p.dead = true;
                                        continue;
                                    }
                                }
                                let d = esp::Blk(r.raw.block(0).unwrap_or(&[])).s(0x10) as f32;
                                if p.esp.prev < d && d <= p.esp.age {
                                    p.anchor_frozen = true;
                                }
                            }
                        }
                    }
                    // `0x00F18B70`: post once, then follow or end.
                    KindClass::Sound => {
                        let Some((event, follow, _)) = sound_params(r) else {
                            p.dead = true;
                            continue;
                        };
                        let position = p.esp.wpos.truncate();
                        if !p.fired {
                            p.fired = true;
                            p.sound_obj = 0x00E5_0000_0000 | SOUND_OBJECTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            sounds.push(SoundCue { event, position, object: p.sound_obj, post: true });
                        } else if follow {
                            sounds.push(SoundCue { event, position, object: p.sound_obj, post: false });
                        }
                        if !follow {
                            p.dead = true;
                        }
                    }
                    // `0x00F00AD0`: the light handed to the scene.
                    KindClass::Light => {
                        if let Some(l) = p.light.as_ref().and_then(|lp| lp.light(&p.esp, &blocks, eye, inst_alpha)) {
                            if l.radius.x > 0.0 {
                                lights.push(Light { position: l.position, color: l.color, radius: l.radius.x });
                            }
                        }
                    }
                    _ => {}
                }
            }
            e.particles.retain(|p| !p.dead);
            if !e.done {
                // `0x00F1DAD0`: the emitter's step and the objects it creates
                // (`0x00F2D190` each, then scaled by the emitter).
                e.emt.base = base;
                let ctx = StepCtx { time_scale: dt, bone };
                emissions.clear();
                e.emt.step(&Blocks::emitter(&r.raw), &ctx, &mut emissions);
                for em in &emissions {
                    if e.particles.len() >= MAX_PARTICLES {
                        break;
                    }
                    let s = esp::Spawn {
                        matrix: em.matrix,
                        seed: em.seed,
                        bone: e.emt.obj.bone,
                        bone_matrix: if e.emt.obj.attached && r.emitter.substeps == 0 { bone } else { None },
                        frames: r.frames as u32,
                        inst_scale: scale,
                    };
                    let mut o = Esp::init(&blocks, &s);
                    o.ctl_size = size_scale;
                    e.emt.adopt(&mut o, &blocks.mv, em.rot_add);
                    let multi = if class == KindClass::MultiGpu {
                        match Multi::init(&mut o, &blocks, &r.raw) {
                            Some(m) => Some(m),
                            None => continue,
                        }
                    } else {
                        None
                    };
                    // `0x00F38E60`: the effect model and its jack.
                    let model = if class == KindClass::Model {
                        let id = r.model.map_or(0, |m| m.0);
                        let batches = lib.model_pack(self.pack, id).and_then(|p| lib.packs[p].meshes.iter().find(|(i, _)| *i == id)).map(|(_, m)| m.batches.len());
                        let pack = self.pack;
                        let frames = |f: u16| lib.texture(pack, f).map(|(_, t)| t.frames.min(u16::MAX as usize) as u16);
                        match ModelProxy::init(&mut o, &blocks, &ModelBlocks::of(&r.raw), batches, frames) {
                            Some(m) => Some(m),
                            None => continue,
                        }
                    } else {
                        None
                    };
                    // `0x00F35BC0`: the debris model.
                    let mut debris_start = None;
                    let debris = if class == KindClass::Debris {
                        let id = blocks.tex.h(4) as u32;
                        let batches = lib.model_pack(self.pack, id).and_then(|p| lib.packs[p].meshes.iter().find(|(i, _)| *i == id)).map(|(_, m)| m.batches.len());
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        match DebrisProxy::init(&mut o, &blocks, &blk(8), &blk(7), batches) {
                            Some((d, start)) => {
                                debris_start = start.map(|g| g.group);
                                Some(d)
                            }
                            None => continue,
                        }
                    } else {
                        None
                    };
                    // The `cEspStrip` trails (`esp_trail`): 3 `0x00F2DF00`, 24
                    // `0x00F34B70`, 27 `0x00F34FF0`, 29 `0x00F35560`, 31
                    // `0x00F358C0`, 33 `0x00F35FA0`, 50 `0x00F38380`.
                    let trail2 = if class == KindClass::Trail {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        let bm = s.bone_matrix;
                        o.world(&blocks, bm.as_ref());
                        match TrailProxy::init(r.part.kind, &mut o, &blk(8), &blk(7), bm.as_ref(), &bone_of) {
                            Some(t) => Some(t),
                            None => continue,
                        }
                    } else {
                        None
                    };
                    // `0x00F34080`: mode 1 needs bone −3 and a model.
                    if class == KindClass::Projected && projected_bone(r).is_some() && (r.part.bone != Part::BONE_SCREEN || bone_of(-1).is_none()) {
                        continue;
                    }
                    // `0x009D94E0`: type 114's fields must be valid.
                    if class == KindClass::GlobalValue && global_request(r).is_none() {
                        continue;
                    }
                    // `0x00F2FBC0`: the tiled quad.
                    let tile = if r.part.kind == 13 {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        match TileProxy::init(&mut o, &blocks.tex, &blk(8), &blk(7)) {
                            Some(t) => Some(t),
                            None => continue,
                        }
                    } else {
                        None
                    };
                    // `0x00F2E570` / `0x00F360D0`: the strips.
                    let strip = if class == KindClass::Strip {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        let bm = s.bone_matrix;
                        o.world(&blocks, bm.as_ref());
                        o.draw_size(&blocks, bm.as_ref());
                        let sp = match r.part.kind {
                            34 => StripProxy::init_34(&mut o, &blk(8), &blk(7), bm.as_ref()),
                            6 => StripProxy::init_6(&o, &blk(8), &blk(7), &bone_of),
                            21 => StripProxy::init_21(&mut o, &blocks.tex, &blk(8), &blk(7), bm.as_ref()),
                            _ => StripProxy::init_5(&mut o, &blocks, &blk(8), &blk(7), bm.as_ref(), &bone_of),
                        };
                        match sp {
                            Some(sp) => Some(sp),
                            None => continue,
                        }
                    } else {
                        None
                    };
                    // `0x00F352F0`: the beam.
                    let beam = if class == KindClass::Beam {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        o.world(&blocks, s.bone_matrix.as_ref());
                        o.draw_size(&blocks, s.bone_matrix.as_ref());
                        match BeamProxy::init(&mut o, &blk(8), &blk(7)) {
                            Some(b) => Some(b),
                            None => continue,
                        }
                    } else {
                        None
                    };
                    // `0x009F5C20`: the shell over the model followed.
                    let shell = if class == KindClass::Shell {
                        let pack = self.pack;
                        let frames = |f: u16| lib.texture(pack, f).map(|(_, t)| t.frames.min(u16::MAX as usize) as u16);
                        match ShellProxy::init(&mut o, &blocks, &ModelBlocks::of(&r.raw), frames) {
                            Some(s) => Some(s),
                            None => continue,
                        }
                    } else {
                        None
                    };
                    let attr = if class == KindClass::AttrCall {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        match AttrProxy::init(&mut o, &blocks, &blk(8), &blk(7), em.matrix, s.bone_matrix.as_ref()) {
                            Some(a) => Some(a),
                            None => continue,
                        }
                    } else {
                        None
                    };
                    o.world(&blocks, s.bone_matrix.as_ref());
                    o.draw_size(&blocks, s.bone_matrix.as_ref());
                    let mut p = new_particle(o, r, &mut e.rng);
                    p.multi = multi;
                    p.attr = attr;
                    p.model = model;
                    p.shell = shell;
                    p.debris = debris;
                    p.strip = strip;
                    p.beam = beam;
                    p.tile = tile;
                    p.trail2 = trail2;
                    if let Some(group) = debris_start {
                        spawns.push(Spawn { target: Target::OwnGroup, group, at: p.esp.wpos.truncate(), flare: None, frame: Mat4::IDENTITY });
                    }
                    if class == KindClass::Light {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        p.light = Some(LightProxy::init(&blk(8), &blk(7)));
                    }
                    if class == KindClass::Flare {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        match FlareProxy::init(&mut p.esp, &blocks.mv, &blk(8), &blk(7)) {
                            Some(f) => p.flare = Some(f),
                            None => continue,
                        }
                    }
                    if class == KindClass::Overlay {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        match ScreenProxy::init(&mut p.esp, &blocks.tex, &blk(8), &blk(7)) {
                            Some(s) => p.overlay = Some(s),
                            None => continue,
                        }
                    }
                    if class == KindClass::Shake {
                        let blk = |i: usize| esp::Blk(r.raw.block(i).unwrap_or(&[]));
                        p.shake = Some(ShakeProxy::init(&blk(8), &blk(7)));
                    }
                    e.particles.push(p);
                }
                e.done = e.emt.done;
            }
        }
        self.lights = lights;
        self.enable_counted = enable_counted;
        self.sounds.extend(sounds);
        self.attr_calls.extend(attr_calls);
        self.shakes = shakes;
        self.blurs = blurs;
        for s in spawns {
            self.start_child(lib, s, view);
        }
        // Flares: follow their source on the screen.
        if let Some(v) = view {
            for c in &mut self.children {
                if let Some(anchor) = c.screen.as_mut() {
                    flare_anchor(v, anchor);
                    c.alpha = anchor.alpha;
                }
            }
        }
        for c in &mut self.children {
            c.flags = self.flags;
            c.ar = self.ar;
            c.ctl_hit = self.ctl_hit;
            c.step_with(lib, dt, view, ray);
        }
        self.children.retain(|c| !c.finished());
        // Objects without lifetime / fade / flipbook end live until their
        // owner stops them (`Effects::stop_id` / `stop_all` / `stop_global`,
        // `0x00EAA5B0` / `0x00EAA6E0` / `0x00F430B0`): objects outlive their
        // instance in the exe and nothing else ends them. Diagnostic only:
        // an instance whose emitters all stopped 10 s ago but still has
        // objects is reported once (an owner stop not wired yet).
        if !self.persistent && self.pending.is_empty() && self.emitters.iter().all(|e| e.done) {
            let before = self.idle;
            self.idle += dt;
            if before <= 600.0 && self.idle > 600.0 && self.particle_count() > 0 {
                log::debug!("fx {}:{}: {} objects 10 s after its emitters stopped (no owner stop)", self.pack, self.id, self.particle_count());
            }
        }
        self.frame += 1;
    }

    /// Stops spawning and removes the objects that would never end on their
    /// own (no lifetime, no fade, no flipbook end): the motion that started
    /// the effect is over. DEVIATION / inferred: the engine's `EffectTrack`
    /// bookkeeping is not traced; looping QTE motions otherwise stack their
    /// glows every loop.
    pub fn release(&mut self) {
        let records = self.records.clone();
        // Records still waiting for their start delay play unless they are
        // endless or emit forever.
        self.pending.retain(|&i| !endless(&records[i]) && records[i].emitter.duration != 0);
        for e in &mut self.emitters {
            let r = &records[e.record];
            if r.emitter.duration == 0 {
                e.done = true;
            }
            if endless(r) {
                e.done = true;
                e.particles.clear();
            } else if r.part.lifetime == 0 {
                // Owner-ended objects with a colour animation (pl000f 368's
                // light in Sam's finish event) hold their last colour and
                // would outlive the motion: they stop with it too (*inferred*).
                e.done = true;
                for p in &mut e.particles {
                    p.esp.stop(0.0, 0.01, false);
                }
            }
        }
        for c in &mut self.children {
            c.release();
        }
    }

    /// The owner's stop (`0x00F430B0` / `0x00EAA5B0` → `0x00EDBE30` on each
    /// live object and emitter): after `delay` frames everything fades out
    /// over `fade` frames (0 becomes 0.01); objects whose movement block
    /// has 0x8000 are left alone unless `all` (emitters: their `EMMV`,
    /// taken as the record's `MOVE` here).
    pub fn fade_out(&mut self, delay: f32, fade: f32, all: bool) {
        let fade = if fade == 0.0 { 0.01 } else { fade };
        self.stop_objects(delay, fade, all);
    }

    /// `0x00EDBE30` on every live object and emitter of this effect, as
    /// the effect controller's stops call it (`0x00EAA5B0` by id: every
    /// object, `all`; `0x00EAA6E0`: all but the movement flag 0x8000):
    /// after `delay` frames they fade out over `fade` frames — a fade of 0
    /// hides them at once (`stop_fade` 0) and they end next step.
    pub fn stop_objects(&mut self, delay: f32, fade: f32, all: bool) {
        self.stop_objects_except(delay, fade, all, None);
    }

    /// `stop_objects` leaving the objects of PART type `except` (object
    /// `+0x4C`) running: the bullet controller's end (`0x009E85D0`) skips
    /// type 0x65.
    pub fn stop_objects_except(&mut self, delay: f32, fade: f32, all: bool, except: Option<i16>) {
        self.pending.clear();
        let records = self.records.clone();
        for e in &mut self.emitters {
            let r = &records[e.record];
            let keep = (!all && r.movement.flags & 0x8000 != 0) || except == Some(r.part.kind);
            if keep {
                continue;
            }
            if e.emt.obj.f30 & 0xC000_0000 == 0 {
                e.emt.obj.stop(delay, fade, false);
            }
            for p in &mut e.particles {
                if p.esp.f30 & 0xC000_0000 == 0 {
                    p.esp.stop(delay, fade, false);
                }
            }
        }
        for c in &mut self.children {
            c.stop_objects_except(delay, fade, all, except);
        }
    }
}
