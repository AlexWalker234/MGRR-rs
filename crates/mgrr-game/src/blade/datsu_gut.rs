//! `BehaviorDatsu` (the gut object) pure parts: rise sequences, glow colour,
//! lifetime and kind dispatch. Engine calls are returned as [`GutCall`].

/// Frame threshold after which the gut may be taken (`+0x904` > 250).
pub const RISE_FRAMES: f32 = 250.0;
/// Frame threshold of the final stage (`+0x904` > 6000).
pub const RISE_END_FRAMES: f32 = 6000.0;
/// Lifetime in frames before deletion (99 s).
pub const LIFETIME_FRAMES: f32 = 5940.0;

/// Calls the rise sequences make into the engine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GutCall {
    /// Show the object once (kinds 0 / 3 stage 1).
    ShowOnce,
    /// Attach step on the held target.
    AttachIfTarget,
    /// Play the default motion (kinds 1 / 2).
    PlayDefaultMotion,
    /// Kind 1 stage 0: flag the parent object.
    ParentFlag,
    /// Kind 2 stage 0: notify the Raiden object (1).
    NotifyRaiden1,
    /// Object vfunc +0x20 (kinds 0 / 3 when stage 2 completes).
    Vfunc20,
    /// Notify the Raiden object (2) once the final threshold passes.
    NotifyRaiden2,
}

/// Mutable fields of the gut used by the rise sequences.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RiseState {
    /// `+0x61C`: stage.
    pub stage: i32,
    /// `+0x900`: rise timer (set to 214).
    pub rise_timer: f32,
    /// `+0x8FC`.
    pub f8fc: i32,
    /// `+0x904`: frame counter.
    pub frames: f32,
    /// `+0x910`: lifetime-armed flag.
    pub armed: i32,
}

/// Rise variants by kind `+0x870` (`0x00ACE2A0` switch; 0 is the default).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiseVariant {
    /// 0x00AC66E0, kind 0.
    K0,
    /// 0x00AC67C0, kind 1.
    K1,
    /// 0x00AC68A0, kind 2.
    K2,
    /// 0x00AC6980, kind 3.
    K3,
}

impl RiseVariant {
    /// Original: 0x00ACE2A0 (gut rise sequence by kind `+0x870`).
    pub fn from_kind(kind: i32) -> RiseVariant {
        match kind {
            1 => RiseVariant::K1,
            2 => RiseVariant::K2,
            3 => RiseVariant::K3,
            _ => RiseVariant::K0,
        }
    }
}

/// Original: 0x00AC66E0 / 0x00AC67C0 / 0x00AC68A0 / 0x00AC6980 (gut rise
/// sequences). `taken_blocks` only matters for kind 0. Returns the engine
/// calls made, in order.
pub fn rise_step(v: RiseVariant, s: &mut RiseState, taken_blocks: bool, has_parent: bool, raiden: bool) -> Vec<GutCall> {
    let mut c = Vec::new();
    match v {
        RiseVariant::K0 | RiseVariant::K3 => {
            if s.stage == 1 {
                c.push(GutCall::ShowOnce);
                s.rise_timer = 214.0;
                s.f8fc = 0;
                c.push(GutCall::AttachIfTarget);
                s.stage += 1;
            } else if s.stage != 2 {
                if s.stage == 3 && s.frames > RISE_END_FRAMES {
                    c.push(GutCall::NotifyRaiden2);
                }
                return c;
            }
            let blocked = v == RiseVariant::K0 && taken_blocks;
            if !blocked && s.frames > RISE_FRAMES {
                s.armed = 0;
                c.push(GutCall::Vfunc20);
                s.stage += 1;
            }
        }
        RiseVariant::K1 | RiseVariant::K2 => {
            if s.stage == 0 {
                if v == RiseVariant::K2 && raiden {
                    c.push(GutCall::NotifyRaiden1);
                }
                s.rise_timer = 214.0;
                c.push(GutCall::PlayDefaultMotion);
                s.stage += 1;
                if v == RiseVariant::K1 && has_parent {
                    c.push(GutCall::ParentFlag);
                }
            } else if s.stage != 1 {
                if s.stage == 2 && s.frames > RISE_END_FRAMES {
                    c.push(GutCall::NotifyRaiden2);
                }
                return c;
            }
            if s.frames > RISE_FRAMES {
                s.stage += 1;
                s.armed = 0;
            }
        }
    }
    c
}

/// Original: 0x00ACE440 (gut lifetime). Counts a frame unless `frozen`
/// (`+0x908`); returns true when the gut must be deleted (armed and past
/// 5940 frames and the delete check passes; the arm flag is cleared either
/// way).
pub fn lifetime_step(s: &mut RiseState, frozen: bool, delete_ok: bool) -> bool {
    if frozen {
        return false;
    }
    s.frames += 1.0;
    if s.armed != 0 && s.frames > LIFETIME_FRAMES {
        s.armed = 0;
        return delete_ok;
    }
    false
}

/// Original: 0x00AC6A70 (glow timer part): adds the frame delta to `+0x880`
/// and wraps to 0 once above 30.
pub fn glow_timer_step(timer: f32, dt: f32) -> f32 {
    let t = timer + dt;
    if 30.0 < t {
        0.0
    } else {
        t
    }
}

/// Original: 0x00AC6A70 (glow colour by `+0x87C`): ARGB. 1 red, 2 yellow,
/// 3 white, 4 a 30-frame rainbow cycle, otherwise cyan.
pub fn glow_colour(colour: i32, timer: f32) -> u32 {
    match colour {
        1 => 0xFFFF_0000,
        2 => 0xFFFF_FF00,
        3 => 0xFFFF_FFFF,
        4 => {
            let u = timer * 0.033333335 * 6.2831855;
            let ch = |p: f32| ((((u + p).sin() + 1.0) * 136.0).round_ties_even() as i32 as u32) & 0xFF;
            let r = ch(5.2359877);
            let g = ch(3.1415927);
            let b = ch(1.0471976);
            0xFF00_0000 | (r << 16) | (g << 8) | b
        }
        _ => 0xFF00_FFFF,
    }
}

/// Mesh names tinted by the glow, by kind `+0x870` (`0x00AC6A70`).
pub fn glow_meshes(kind: i32) -> &'static [&'static str] {
    match kind {
        0 => &["blue_dai", "blue_tyu"],
        3 => &["light_mesh"],
        _ => &[],
    }
}

/// The tint as float RGBA (`byte * 0.003921569`), order (r, g, b, a).
pub fn glow_rgba(argb: u32) -> [f32; 4] {
    let k = 0.003921569f32;
    [
        (argb >> 16 & 0xFF) as f32 * k,
        (argb >> 8 & 0xFF) as f32 * k,
        (argb & 0xFF) as f32 * k,
        (argb >> 24) as f32 * k,
    ]
}

/// One 0x70-byte model mesh as the glow pass sees it: its name (`+0x60`
/// → `+0x40`), the colour words `+0x10..+0x1C` (r, g, b, a) and the flag
/// word `+0x38`.
#[derive(Debug, Clone, PartialEq)]
pub struct GlowMesh {
    pub name: String,
    pub colour: [f32; 4],
    pub flags_38: u32,
}

/// Mesh names that get flag bit 0 of `+0x38` while `+0x884` is 0
/// (exact match; `DAT_0169F640` "naizou_dai" and "blue_dai").
pub const GLOW_FLAG_MESHES: [&str; 2] = ["naizou_dai", "blue_dai"];

/// The whole glow pass: steps the timer `+0x880`, picks the colour from
/// `+0x87C`, writes it to every mesh whose name contains one of
/// [`glow_meshes`] (by kind `+0x870`, one pass per name in table order),
/// and, while `f884` is 0, sets bit 0 of `+0x38` on meshes named exactly
/// [`GLOW_FLAG_MESHES`]. Returns the ARGB colour used.
///
/// Original: 0x00AC6A70
pub fn glow_apply(timer: &mut f32, dt: f32, colour: i32, kind: i32, f884: i32, meshes: &mut [GlowMesh]) -> u32 {
    *timer = glow_timer_step(*timer, dt);
    let argb = glow_colour(colour, *timer);
    let rgba = glow_rgba(argb);
    for name in glow_meshes(kind) {
        for m in meshes.iter_mut().filter(|m| m.name.contains(name)) {
            m.colour = rgba;
        }
    }
    if f884 == 0 {
        for name in GLOW_FLAG_MESHES {
            for m in meshes.iter_mut().filter(|m| m.name == name) {
                m.flags_38 |= 1;
            }
        }
    }
    argb
}

/// Update handlers of `BehaviorDatsu` by kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateFn {
    /// 0x00AE4160 (kind 0, default).
    K0,
    /// 0x00AE4390 (kind 1).
    K1,
    /// 0x00AD2EA0 (kind 2).
    K2,
    /// 0x00AE4460 (kind 3).
    K3,
}

/// Original: 0x00AE4E30 (BehaviorDatsu update by kind `+0x870`).
pub fn update_fn(kind: i32) -> UpdateFn {
    match kind {
        1 => UpdateFn::K1,
        2 => UpdateFn::K2,
        3 => UpdateFn::K3,
        _ => UpdateFn::K0,
    }
}

/// Original: 0x00AD3010 (delete handler by kind): 0..3 select
/// `0x00ACE300 / 350 / 3A0 / 3F0`; any other kind runs the generic
/// delete-once.
pub fn delete_fn_addr(kind: i32) -> Option<u32> {
    match kind {
        0 => Some(0x00ACE300),
        1 => Some(0x00ACE350),
        2 => Some(0x00ACE3A0),
        3 => Some(0x00ACE3F0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glow_pass_tints_and_flags() {
        let mk = |n: &str| GlowMesh { name: n.into(), colour: [0.0; 4], flags_38: 0 };
        let mut ms = vec![mk("blue_dai"), mk("x_blue_tyu"), mk("naizou_dai"), mk("light_mesh"), mk("blue_dai2")];
        let mut t = 29.5;
        let c = glow_apply(&mut t, 1.0, 1, 0, 0, &mut ms);
        assert_eq!((t, c), (0.0, 0xFFFF_0000));
        assert_eq!(ms[0].colour, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(ms[1].colour, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(ms[3].colour, [0.0; 4]);
        assert_eq!(ms[4].colour, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!([ms[0].flags_38, ms[2].flags_38, ms[4].flags_38], [1, 1, 0]);
        let mut ms = vec![mk("light_mesh"), mk("blue_dai")];
        glow_apply(&mut t, 1.0, 3, 3, 1, &mut ms);
        assert_eq!(ms[0].colour, [1.0; 4]);
        assert_eq!((ms[1].colour, ms[1].flags_38), ([0.0; 4], 0));
    }

    #[test]
    fn k0_rise_flow() {
        let mut s = RiseState { stage: 1, frames: 300.0, armed: 1, ..Default::default() };
        let c = rise_step(RiseVariant::K0, &mut s, false, false, false);
        assert_eq!(s.stage, 3);
        assert_eq!(s.rise_timer, 214.0);
        assert!(c.contains(&GutCall::Vfunc20));
        let mut s = RiseState { stage: 3, frames: 6001.0, ..Default::default() };
        assert_eq!(rise_step(RiseVariant::K3, &mut s, false, false, false), vec![GutCall::NotifyRaiden2]);
    }

    #[test]
    fn k1_flow_and_lifetime() {
        let mut s = RiseState { stage: 0, frames: 10.0, ..Default::default() };
        rise_step(RiseVariant::K1, &mut s, false, true, false);
        assert_eq!(s.stage, 1);
        s.frames = 251.0;
        rise_step(RiseVariant::K1, &mut s, false, true, false);
        assert_eq!(s.stage, 2);
        let mut l = RiseState { frames: 5940.0, armed: 1, ..Default::default() };
        assert!(lifetime_step(&mut l, false, true));
        assert_eq!(l.armed, 0);
    }

    #[test]
    fn glow() {
        assert_eq!(glow_colour(3, 0.0), 0xFFFF_FFFF);
        assert_eq!(glow_colour(0, 0.0), 0xFF00_FFFF);
        assert_eq!(glow_timer_step(29.5, 1.0), 0.0);
        assert_eq!(glow_colour(4, 0.0) >> 24, 0xFF);
    }
}
