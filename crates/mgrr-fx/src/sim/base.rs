use super::*;

impl EffectInstance {
    /// Starts effect `pack`/`id` with the top-level group.
    pub fn new(lib: &EffectLibrary, pack: PackId, id: u32, transform: Mat4, seed: u32) -> Option<EffectInstance> {
        EffectInstance::with_group(lib, pack, id, transform, seed, Part::TOP_GROUP, VARIANT_DEFAULT)
    }

    /// Starts the records of group `group` of effect `pack`/`id`.
    pub fn with_group(lib: &EffectLibrary, pack: PackId, id: u32, transform: Mat4, seed: u32, group: u8, variant: u32) -> Option<EffectInstance> {
        let def = lib.effect(pack, id)?;
        EffectInstance::from_def_group(def, pack, transform, seed, group, variant)
    }

    /// Starts a given table (e.g. an `.sst` with the id of an `.est`).
    pub fn from_def(def: &crate::EffectDef, pack: PackId, transform: Mat4, seed: u32) -> Option<EffectInstance> {
        EffectInstance::from_def_group(def, pack, transform, seed, Part::TOP_GROUP, VARIANT_DEFAULT)
    }

    pub(super) fn from_def_group(def: &crate::EffectDef, pack: PackId, transform: Mat4, seed: u32, group: u8, variant: u32) -> Option<EffectInstance> {
        let id = def.id;
        let records = def.records.clone();
        let pending: Vec<usize> =
            records.iter().enumerate().filter(|(i, r)| r.part.group == group && variant_ok(r, variant) && is_simulated(r) && debug_record_ok(id, *i)).map(|(i, _)| i).collect();
        Some(EffectInstance {
            pack,
            id,
            records,
            transform,
            frame: 0,
            scale: 1.0,
            size_scale: None,
            ctl_hit: None,
            group,
            variant,
            sub_id: 0xFF,
            alpha: 1.0,
            flags: 0,
            ar: false,
            persistent: false,
            enable: Default::default(),
            pause: Default::default(),
            enable_counted: 0,
            screen: None,
            view_proj: None,
            attach: None,
            bone: None,
            local: Mat4::IDENTITY,
            age: 0.0,
            seed,
            rng: esp::EspRng(seed),
            seed_acc: seed,
            cam_right: Vec3::X,
            cam_up: Vec3::Y,
            sun: None,
            pending,
            emitters: Vec::new(),
            children: Vec::new(),
            stopped: false,
            attr_calls: Vec::new(),
            idle: 0.0,
            eye: Vec3::ZERO,
            fwd: Vec3::Z,
            lights: Vec::new(),
            sounds: Vec::new(),
            shakes: Vec::new(),
            blurs: Vec::new(),
        })
    }

    /// Changes the colour set before the effect starts its records (the
    /// pending ones are re-filtered).
    pub fn set_variant(&mut self, variant: u32) {
        self.variant = variant;
        let records = self.records.clone();
        let group = self.group;
        let id = self.id;
        self.pending = records.iter().enumerate().filter(|(i, r)| r.part.group == group && variant_ok(r, variant) && is_simulated(r) && debug_record_ok(id, *i)).map(|(i, _)| i).collect();
    }

    /// Nothing in this effect is simulated (no supported records).
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty() && self.emitters.is_empty() && self.children.is_empty()
    }

    /// Number of emitters running.
    pub fn emitter_count(&self) -> usize {
        self.emitters.len() + self.pending.len() + self.children.iter().map(|c| c.emitter_count()).sum::<usize>()
    }

    pub fn particle_count(&self) -> usize {
        self.emitters
            .iter()
            .map(|e| e.particles.iter().map(|p| p.subs.as_ref().map_or(1, |s| s.len())).sum::<usize>())
            .sum::<usize>()
            + self.children.iter().map(|c| c.particle_count()).sum::<usize>()
    }

    /// Everything started, every emitter done, every object and child gone.
    pub fn finished(&self) -> bool {
        (self.pending.is_empty() || self.stopped)
            && self.emitters.iter().all(|e| e.done && e.particles.is_empty())
            && self.children.iter().all(|c| c.finished())
    }

    /// Stops spawning (looping effects end once their objects fade).
    pub fn stop(&mut self) {
        self.stopped = true;
        self.pending.clear();
        for e in &mut self.emitters {
            e.done = true;
        }
        for c in &mut self.children {
            c.stop();
        }
    }

    /// The global effect flags this effect's live type-105 objects set
    /// (`esp105`: bit `FWK[0]` of `0x01B78874` while alive).
    pub fn own_flags(&self) -> u32 {
        let mut f = 0u32;
        for e in &self.emitters {
            let r = &self.records[e.record];
            if class_of(r.part.kind) == KindClass::Flag && !e.particles.is_empty() {
                let bit = r.free_work.map_or(0, |w| w.shorts[0]).clamp(0, 31) as u32;
                f |= 1 << bit;
            }
        }
        self.children.iter().fold(f, |a, c| a | c.own_flags())
    }

    /// The global value the live type-114 objects request this step
    /// (`0x009D95D0` → `0x009CF120`): (value, priority) of the highest
    /// priority (later requests win ties, `>=`).
    pub fn global_value(&self) -> Option<(i32, i32)> {
        let mut best: Option<(i32, i32)> = None;
        for e in &self.emitters {
            let r = &self.records[e.record];
            if class_of(r.part.kind) != KindClass::GlobalValue {
                continue;
            }
            let Some((value, prio, dist)) = global_request(r) else { continue };
            for p in &e.particles {
                if p.dead || (dist > 0.0 && self.eye.distance(p.esp.wpos.truncate()) > dist) {
                    continue;
                }
                if best.is_none_or(|b| b.1 <= prio) {
                    best = Some((value, prio));
                }
            }
        }
        for c in &self.children {
            if let Some(v) = c.global_value() {
                if best.is_none_or(|b| b.1 <= v.1) {
                    best = Some(v);
                }
            }
        }
        best
    }

    /// The first live beam's (`esp28`) start and end in the world, as the
    /// effect controller hands them to its owner (`0x00EA9EC0` /
    /// `0x00EA9F00`, read by the laser bullet `0x00ACC6E0`).
    pub fn beam(&self) -> Option<(Vec3, Vec3)> {
        for e in &self.emitters {
            for p in &e.particles {
                if let Some(b) = &p.beam {
                    if !p.esp.dead() {
                        return Some((b.start, b.points[0]));
                    }
                }
            }
        }
        self.children.iter().find_map(|c| c.beam())
    }

    /// Lights of the last step (world space).
    pub fn lights(&self, out: &mut Vec<Light>) {
        out.extend_from_slice(&self.lights);
        for c in &self.children {
            c.lights(out);
        }
    }

    /// Camera-shake requests of the last step.
    pub fn shakes(&self, out: &mut Vec<ShakeRequest>) {
        out.extend_from_slice(&self.shakes);
        for c in &self.children {
            c.shakes(out);
        }
    }

    /// Screen blurs (`esp09`) of the last step.
    pub fn screen_blurs(&self, out: &mut Vec<ScreenBlur>) {
        out.extend_from_slice(&self.blurs);
        for c in &self.children {
            c.screen_blurs(out);
        }
    }

    /// Sounds started during the last step (drained).
    /// Moves out the attribute calls (type 104) of the last steps.
    pub fn take_attr_calls(&mut self, out: &mut Vec<AttrCall>) {
        out.append(&mut self.attr_calls);
        for c in &mut self.children {
            c.take_attr_calls(out);
        }
    }

    pub fn take_sounds(&mut self, out: &mut Vec<SoundCue>) {
        out.append(&mut self.sounds);
        for c in &mut self.children {
            c.take_sounds(out);
        }
    }

    /// Effect → world frame of record `r`: its bone (or the caller's) on
    /// the attached character, the character's root for bone -1, else the
    /// effect's own transform.
    pub fn frame_of(&self, r: &RecordDef) -> Mat4 {
        // Bones -4..-13 (`0x00F2D190` flag 0x400, draw layers of
        // `0x009CC5A0`): *inferred* camera-relative (the sky haze of
        // R-00's room effects around the camera).
        if (-13..=-4).contains(&r.part.bone) {
            return Mat4::from_translation(self.eye) * Mat4::from_scale(Vec3::splat(scale_of(&self.transform)));
        }
        let Some(a) = &self.attach else { return self.transform };
        let mut bone = r.part.bone;
        if r.part.group == Part::TOP_GROUP && bone > Part::BONE_FREE {
            if let Some(b) = self.bone {
                bone = b;
            }
        }
        if r.emitter.substeps != 0 {
            bone = Part::BONE_FREE;
        }
        match bone {
            b if b >= 0 => a.bone(b).map_or(self.transform, |m| m * self.local),
            -1 => a.root * self.local,
            _ => self.transform,
        }
    }

    pub(super) fn next_seed(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(0x0019_660D).wrapping_add(0x3C6E_F35F);
        self.seed
    }

    /// The bone a record's emitter follows on the attached character
    /// (`0x00EFCBB0`): its id and world matrix (-1 = the root). `None` =
    /// not attached (free, screen or camera-relative records).
    pub(super) fn bone_of(&self, r: &RecordDef) -> Option<(i16, Mat4)> {
        if (-13..=-4).contains(&r.part.bone) {
            return None;
        }
        let a = self.attach.as_ref()?;
        let mut bone = r.part.bone;
        if r.part.group == Part::TOP_GROUP && bone > Part::BONE_FREE {
            if let Some(b) = self.bone {
                bone = b;
            }
        }
        match bone {
            b if b >= 0 => a.bone(b).map(|m| (b, m)),
            -1 => Some((-1, a.root)),
            _ => None,
        }
    }

    /// The frame an emitter starts from (`+0x4E0`, the instance's matrix):
    /// the offset after the bone for attached records, else the effect's
    /// transform (the camera-relative frame for bones -4..-13).
    pub(super) fn emitter_base(&self, r: &RecordDef, attached: bool) -> Mat4 {
        if attached {
            self.local
        } else {
            self.frame_of(r)
        }
    }

    /// Advances one game frame scaled by `dt` (the world time scale).
    pub fn step(&mut self, lib: &EffectLibrary, dt: f32, view: Option<&ViewInfo>) {
        self.step_with(lib, dt, view, None);
    }
}
