//! Screen motion blur (`0x00A30620`, `0x00A30B00`, `0x00A20440`,
//! `0x00A2EB50`, `0x00A2EBE0`, `0x00A2EC40`, `0x00A2F0C0`, `0x00A2F820`,
//! `0x00A208E0`, `0x00A22620`).
//!
//! The exe registers draw slots on the render queue object 0x01B83C38
//! when the blur is on: it saves the render-target set, renders a velocity
//! map (camera-only or per object), then runs three blur passes through
//! the quarter-size targets of the post chain.
//!
//! DEVIATION: motion blur is not drawn yet (the wgpu post chain has no
//! velocity target).  This module ports the switches, the slot list, the
//! shader table and the pass constants so the renderer can follow them.

/// `DAT_01BEA084` bit that forces the per-object velocity map.
pub const FLAG_OBJECT_VELOCITY: u32 = 0x4000_0000;
/// `DAT_01BEA080` bit set by 0x00A28830 (always set on PC).
pub const FLAG_A28830: u32 = 0x0020_0000;
/// `DAT_01BEA084` bit gating 0x00A2F0D0 (depth filter, not this module).
pub const FLAG_DEPTH_FILTER: u32 = 0x0008_0000;

/// The two switches 0x00A30620 writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlurSwitches {
    /// +0x80 (`DAT_01B83CB8`): blur slots are registered.
    pub enabled: bool,
    /// +0x7C (`DAT_01B83CB4`): per-object velocity pass (slot 0x48).
    pub object_velocity: bool,
}

/// Original: 0x00A30620 (update the motion blur switches).  `requested` is
/// +0x70; `flags_080` / `flags_084` are `DAT_01BEA080` / `DAT_01BEA084`.
pub fn update_switches(requested: bool, flags_080: u32, flags_084: u32) -> BlurSwitches {
    let obj = flags_084 & FLAG_OBJECT_VELOCITY != 0;
    BlurSwitches {
        enabled: requested && (flags_080 & FLAG_A28830 == 0 || obj),
        object_velocity: obj,
    }
}

/// Motion Blur option (`DAT_01B6EFB8`, 0 = on) with the rule that it is
/// forced off when the device has no ps_3_0.
pub fn option_enabled(option_value: u32, ps_3_0: bool) -> bool {
    ps_3_0 && option_value == 0
}

/// Draw functions referenced by the slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlurDraw {
    /// 0x00A20440: save the target set, sRGB write off, state reset.
    SaveTargets,
    /// 0x00A2EB50: previous matrix to c189, clear the velocity target.
    ObjectVelocityBegin,
    /// 0x00A2EBE0: bind the velocity target viewport.
    BindVelocityTarget,
    /// 0x00A2EC40: velocity map and the three blur passes.
    BlurPasses,
    /// 0x00A2F0C0: restore the target set.
    RestoreTargets,
}

/// One 0x00F9AEA0(1, slot, phase, 0, fn, ctx) registration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlurSlot {
    pub slot: u32,
    pub phase: u32,
    pub draw: BlurDraw,
    /// Context pointer 0x01B83CE8 (the saved target set) is passed.
    pub with_target_set: bool,
}

/// Original: 0x00A30B00 (register the motion blur draw slots, in this
/// order; nothing when the blur is off).
pub fn register_slots(sw: BlurSwitches) -> Vec<BlurSlot> {
    if !sw.enabled {
        return Vec::new();
    }
    let s = |slot, phase, draw, with_target_set| BlurSlot { slot, phase, draw, with_target_set };
    let mut v = vec![
        s(0x47, 0, BlurDraw::SaveTargets, true),
        s(0x49, 0, BlurDraw::BindVelocityTarget, false),
        s(0x49, 2, BlurDraw::BlurPasses, false),
        s(0x4A, 2, BlurDraw::RestoreTargets, true),
    ];
    if sw.object_velocity {
        v.push(s(0x48, 0, BlurDraw::ObjectVelocityBegin, false));
    }
    v
}

/// Original: 0x00A20440 (render states set after saving the targets):
/// SRGBWRITEENABLE 0 (0x00F9D720), 0x00F9D7A0(0), 0x00F9D8F0(0),
/// 0x00F9D6E0(3).
pub const SAVE_TARGETS_STATES: [(u32, u32); 4] =
    [(0xF9D720, 0), (0xF9D7A0, 0), (0xF9D8F0, 0), (0xF9D6E0, 3)];

/// Original: 0x00A2EB50 constants: the previous view-projection goes to
/// VS register c189 (0xBD), then the velocity target is cleared to this
/// colour with depth 1.0 (0x00F98B60, flags 1).
pub const PREV_MATRIX_REGISTER: u32 = 0xBD;
pub const VELOCITY_CLEAR_COLOUR: u32 = 0x0080_8000;
pub const VELOCITY_CLEAR_DEPTH: f32 = 1.0;

/// Original: 0x00A2EB50 (per-object velocity begin): returns the matrix
/// to upload as c189 and stores the current one for the next frame.
pub fn object_velocity_begin(prev: &mut [f32; 16], current: &[f32; 16]) -> [f32; 16] {
    let upload = *prev;
    *prev = *current;
    upload
}

/// Shader pairs looked up by 0x00A22620 (vertex shader, pixel shader).
pub const SHADERS: [(&str, &str, &str); 7] = [
    // (role, VS, PS)
    ("velocity", "VelocityMap", "VelocityMap"),
    ("scr", "Scr", "Scr"),
    ("scr_i", "Scr", "Scr_I"),
    ("nki", "Nki", "Nki"),
    ("scr_nki", "ScrNki", "ScrNki"),
    ("scr_nki_i", "ScrNki", "ScrNki_I"),
    ("direction", "DirectionVelocityMap", "DirectionVelocityMap"),
];

/// Original: 0x00A2EC40 camera velocity input: `g_VecRate` is the camera
/// motion vector (`DAT_01F6C8F0`) when `DAT_01BE8E54 != 0`, else zero,
/// rotated by −yaw (`DAT_01F6C930`, about Y) then −pitch
/// (`DAT_01F6C92C`, about X), as D3DX row-vector rotations in that order.
pub fn vec_rate(motion: [f32; 3], active: bool, yaw: f32, pitch: f32) -> [f32; 3] {
    if !active {
        return [0.0; 3];
    }
    let (sy, cy) = (-yaw).sin_cos();
    let v = [motion[0] * cy + motion[2] * sy, motion[1], -motion[0] * sy + motion[2] * cy];
    let (sp, cp) = (-pitch).sin_cos();
    [v[0], v[1] * cp - v[2] * sp, v[1] * sp + v[2] * cp]
}

/// Post targets of the blur chain (offsets in the target array at C24).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlurTarget {
    Velocity,
    Quarter0,
    Quarter1,
    Out,
}

/// One blur pass of 0x00A2EC40.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlurPass {
    pub shader: &'static str,
    pub src: BlurTarget,
    pub dst: BlurTarget,
    /// c184 and c185 (x, y; z = w = 0).
    pub c184: [f32; 2],
    pub c185: [f32; 2],
}

/// Original: 0x00A2EC40 pass list for a `w`×`h` velocity map
/// (0x00F98A70 / 0x00F98A80).  Pass 2 does not rebind its shader, so it
/// stays BlurPass2.  The exe only writes the constants when they changed
/// (0x00F99540).
pub fn blur_passes(w: f32, h: f32) -> [BlurPass; 3] {
    let half = [0.5 / w, 0.5 / h];
    let (qw, qh) = (w / 4.0, h / 4.0);
    [
        BlurPass { shader: "DownSampling", src: BlurTarget::Velocity, dst: BlurTarget::Quarter0, c184: half, c185: half },
        BlurPass { shader: "BlurPass2", src: BlurTarget::Quarter0, dst: BlurTarget::Quarter1, c184: half, c185: half },
        BlurPass {
            shader: "BlurPass2",
            src: BlurTarget::Quarter1,
            dst: BlurTarget::Out,
            c184: [0.5 / qw, 0.5 / qh],
            c185: [1.5 / qw, 1.5 / qh],
        },
    ]
}

/// Original: 0x00A2F820 (two DownSampling copies Out → Quarter1; no
/// caller in the exe).
pub const COPY_BACK: [(BlurTarget, BlurTarget); 2] =
    [(BlurTarget::Out, BlurTarget::Quarter1), (BlurTarget::Out, BlurTarget::Quarter1)];

/// Original: 0x00A208E0 states: 0x00F9DCF0(0), 0x00F9DA90(1), depth range
/// (0.0, 1.0) via 0x00F98E30; when `DAT_018A0570 == 0` it also calls
/// 0x00FB1610(0x01F8BB78, DAT_01B83C18, 0, 0xB).
pub fn a208e0_needs_fb1610(dat_018a0570: u32) -> bool {
    dat_018a0570 == 0
}

/// Original: 0x00A2EC40 states set before the direction quad and again
/// before the blur quads: 0x00F9D8F0(0), colour blend (SRCALPHA,
/// INVSRCALPHA, ADD) through 0x00F9D970(5, 6, 1), 0x00F9D760(0),
/// 0x00F9DB30(0); samplers 0 / 1 take the states `DAT_01EDD1D8` /
/// `DAT_01EDD200`, the quad's declaration is `PTR_018DA4D8` and each quad
/// is 0x00F9DFB0(5).
pub const BLUR_QUAD_BLEND: (u32, u32, u32) = (5, 6, 1);
pub const BLUR_QUAD_STATES: [(u32, u32); 3] = [(0xF9D8F0, 0), (0xF9D760, 0), (0xF9DB30, 0)];
pub const BLUR_SAMPLER_STATES: [u32; 2] = [0x01ED_D1D8, 0x01ED_D200];

/// Original: 0x00A2EC40: the `DirectionVelocityMap` quad itself is drawn
/// only when `DAT_01BE5550 != 0` (no writer in the image) or `DAT_01BEA084`
/// has bit 0x40000000 (the option); its constants are set either way.
pub fn direction_quad_drawn(dat_01be5550: u32, flags_084: u32) -> bool {
    dat_01be5550 != 0 || flags_084 & FLAG_OBJECT_VELOCITY != 0
}

/// `DAT_01BEA084` bit that lets a null target fall back to the target set
/// `DAT_01BE1E70` (0x00A28210) instead of 0x00FA66D0.
pub const FLAG_TARGET_FALLBACK: u32 = 0x100;

/// Original: 0x00A2EC40 target bind: 0x00FA66D0(target) unless bit 0x100
/// is set, 0x00F99190() returns 0 and the target is null; then the set
/// `DAT_01BE1E70` is bound through 0x00A28210. The last pass (into
/// `+0x50`) always binds through 0x00A28210.
pub fn uses_fallback_set(flags_084: u32, f99190: bool, target_null: bool) -> bool {
    flags_084 & FLAG_TARGET_FALLBACK != 0 && !f99190 && target_null
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_and_slots() {
        let off = update_switches(true, FLAG_A28830, 0);
        assert!(!off.enabled);
        assert!(register_slots(off).is_empty());
        let on = update_switches(true, FLAG_A28830, FLAG_OBJECT_VELOCITY);
        let s = register_slots(on);
        assert_eq!(s.len(), 5);
        assert_eq!((s[4].slot, s[4].draw), (0x48, BlurDraw::ObjectVelocityBegin));
        assert!(update_switches(true, 0, 0).enabled);
        assert!(!option_enabled(0, false));
    }

    #[test]
    fn pass_constants() {
        let p = blur_passes(320.0, 180.0);
        assert_eq!(p[0].c184, [0.5 / 320.0, 0.5 / 180.0]);
        assert_eq!(p[2].c184, [0.5 / 80.0, 0.5 / 45.0]);
        assert_eq!(p[2].c185, [1.5 / 80.0, 1.5 / 45.0]);
        assert_eq!(p[2].shader, "BlurPass2");
    }

    #[test]
    fn vec_rate_off_and_identity() {
        assert_eq!(vec_rate([1.0, 2.0, 3.0], false, 0.3, 0.2), [0.0; 3]);
        assert_eq!(vec_rate([1.0, 2.0, 3.0], true, 0.0, 0.0), [1.0, 2.0, 3.0]);
    }

    #[test]
    fn direction_gate_and_fallback() {
        assert!(!direction_quad_drawn(0, 0));
        assert!(direction_quad_drawn(0, FLAG_OBJECT_VELOCITY));
        assert!(direction_quad_drawn(1, 0));
        assert!(uses_fallback_set(FLAG_TARGET_FALLBACK, false, true));
        assert!(!uses_fallback_set(FLAG_TARGET_FALLBACK, true, true));
        assert!(!uses_fallback_set(0, false, true));
        assert_eq!(BLUR_QUAD_BLEND, (5, 6, 1));
    }
}
