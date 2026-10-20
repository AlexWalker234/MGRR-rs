use super::*;
use crate::RawRecord;
use mgrr_formats::est::{Emitter, TexInfo};

fn put_f(b: &mut [u8], w: usize, v: f32) {
    b[w * 4..w * 4 + 4].copy_from_slice(&v.to_le_bytes());
}
fn put_h(b: &mut [u8], off: usize, v: u16) {
    b[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

/// A record as raw blocks: moving (accel -0.01, speed 0.1 up), alpha
/// × 0.9 per frame, `count` objects every `interval + 1` frames for
/// `duration` frames.
struct Raw {
    part: Vec<u8>,
    mv: Vec<u8>,
    emif: Vec<u8>,
    tex: Vec<u8>,
    frames: usize,
}

impl Raw {
    fn new(duration: u16, count: u16, interval: u16) -> Raw {
        let mut part = vec![0u8; 0x40];
        part[0x14] = Part::TOP_GROUP;
        put_h(&mut part, 0xE, (-2i16) as u16);
        let mut mv = vec![0u8; 0x180];
        mv[0..4].copy_from_slice(&(Move::FLAG_ACCEL | Move::FLAG_COLOR_ANIM).to_le_bytes());
        put_f(&mut mv, 0x21, 1.0);
        put_f(&mut mv, 0x20, 1.0);
        put_f(&mut mv, 0x0D, 1.0);
        for w in 0x32..0x36 {
            put_f(&mut mv, w, 1.0);
        }
        put_f(&mut mv, 0x3E, 0.9);
        put_f(&mut mv, 0x3B, 1.0);
        put_f(&mut mv, 0x3C, 1.0);
        put_f(&mut mv, 0x3D, 1.0);
        put_f(&mut mv, 0x0F, -0.01);
        put_f(&mut mv, 0x08, 0.1);
        let mut emif = vec![0u8; 0x30];
        put_h(&mut emif, 0, count);
        put_h(&mut emif, 2, interval);
        put_h(&mut emif, 0xA, duration);
        let mut tex = vec![0u8; 0xB0];
        put_f(&mut tex, 0, 1.0);
        Raw { part, mv, emif, tex, frames: 1 }
    }

    fn def(&self) -> RecordDef {
        let mut blocks = vec![Vec::new(); mgrr_formats::est::BLOCK_TYPES.len()];
        blocks[0] = self.part.clone();
        blocks[1] = self.mv.clone();
        blocks[2] = self.emif.clone();
        blocks[3] = self.tex.clone();
        RecordDef {
            part: Part::from_bytes(&self.part),
            movement: Move::from_bytes(&self.mv),
            emitter: Emitter::from_bytes(&self.emif),
            texture: TexInfo::from_bytes(&self.tex),
            emitter_movement: None,
            free_work: None,
            free_vec: None,
            model: None,
            pos_sine: None,
            rot_sine: None,
            frames: self.frames,
            raw: Arc::new(RawRecord { blocks }),
        }
    }
}

fn instance(records: Vec<RecordDef>) -> EffectInstance {
    let pending = (0..records.len()).collect();
    EffectInstance {
        pack: 0,
        id: 0,
        records: Arc::new(records),
        transform: Mat4::IDENTITY,
        frame: 0,
        scale: 1.0,
        size_scale: None,
        ctl_hit: None,
        group: Part::TOP_GROUP,
        variant: VARIANT_DEFAULT,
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
        seed: 1,
        rng: esp::EspRng(1),
        seed_acc: 1,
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
    }
}

fn lib() -> EffectLibrary {
    EffectLibrary::default()
}

#[test]
fn one_burst_then_fade() {
    let lib = lib();
    let mut fx = instance(vec![Raw::new(1, 5, 0).def()]);
    fx.step(&lib, 1.0, None);
    assert_eq!(fx.particle_count(), 5);
    for _ in 0..10 {
        fx.step(&lib, 1.0, None);
    }
    assert_eq!(fx.particle_count(), 5, "single burst only");
    let y = fx.emitters[0].particles[0].pos.y;
    assert!(y > 0.0);
    for _ in 0..200 {
        fx.step(&lib, 1.0, None);
    }
    assert!(fx.finished(), "alpha 0.9^n drops below 0.01 and the emitter is done");
}

#[test]
fn continuous_interval() {
    let lib = lib();
    // interval 2 -> an event every 2.999999 frames (`0x00F1DAD0`).
    let mut fx = instance(vec![Raw::new(0, 1, 2).def()]);
    for _ in 0..30 {
        fx.step(&lib, 1.0, None);
    }
    let n = fx.particle_count();
    assert!((9..=11).contains(&n), "{n}");
    assert!(!fx.finished());
}

#[test]
fn start_delay_and_groups() {
    let lib = lib();
    let mut late = Raw::new(1, 1, 0);
    put_h(&mut late.emif, 8, 10);
    let mut child = Raw::new(1, 3, 0);
    child.part[0x14] = 4;
    let mut fx = instance(vec![late.def(), child.def()]);
    // Only top-level records start.
    fx.pending.retain(|&i| fx.records[i].part.group == Part::TOP_GROUP);
    for _ in 0..10 {
        fx.step(&lib, 1.0, None);
    }
    assert_eq!(fx.emitters.len(), 0, "not started before frame 10");
    fx.step(&lib, 1.0, None);
    assert_eq!(fx.emitters.len(), 1);
    assert_eq!(fx.particle_count(), 1);
}

#[test]
fn flipbook_dies_at_end() {
    let lib = lib();
    let mut r = Raw::new(1, 1, 0);
    // Flipbook on (MOVE 0x4000000), no fade; 4 frames, one per step.
    let flags = Move::FLAG_ACCEL | 0x0400_0000;
    r.mv[0..4].copy_from_slice(&flags.to_le_bytes());
    r.frames = 4;
    put_h(&mut r.tex, 0x1C, 100);
    let mut fx = instance(vec![r.def()]);
    for _ in 0..3 {
        fx.step(&lib, 1.0, None);
    }
    assert_eq!(fx.particle_count(), 1);
    for _ in 0..4 {
        fx.step(&lib, 1.0, None);
    }
    assert_eq!(fx.particle_count(), 0, "no loop / hold: the object dies after its last frame");
    r.tex[0x20..0x24].copy_from_slice(&TexInfo::ANIM_LOOP.to_le_bytes());
    let mut fx = instance(vec![r.def()]);
    for _ in 0..20 {
        fx.step(&lib, 1.0, None);
    }
    assert_eq!(fx.particle_count(), 1, "looping flipbook keeps it");
}

#[test]
fn blend_table() {
    assert_eq!(Blend::from_index(0), Blend::Alpha);
    assert_eq!(Blend::from_index(1), Blend::Additive);
    assert_eq!(Blend::from_index(2), Blend::Subtract);
    assert!(premultiplies(3) && !premultiplies(1));
}

#[test]
fn exe_rng() {
    // `0x00DDE300` / the inline symmetric form, from seed 1.
    let mut r = esp::EspRng(1);
    assert_eq!(r.step(), 0x3C6E_F35F + 0x0019_660D);
    let mut r = esp::EspRng(0);
    let s = r.sym();
    assert!((s - (1.0 - 2.0 * (0x3C6E_F35Fu32 >> 8) as f32 * 5.960_465e-8)).abs() < 1e-6);
}
