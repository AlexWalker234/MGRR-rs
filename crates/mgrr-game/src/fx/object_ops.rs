//! Small effect-object operations of the effect manager (`0x00EC6FF0`,
//! `0x00EC9740`, `0x00ED4CA0`, `0x00EDBE30`, `0x00F42F70`), as pure functions
//! over the fields they touch (names are object offsets).

/// Original: 0x00EC6FF0 (effect light requests of the frame)
///
/// Each 0x60-byte record runs the handler `PTR_016D6E94[kind]` (kind at `+0x2C`)
/// when the effect system is active (`0x00A4D630`). Returns the handler indices
/// to run, in order.
pub fn light_request_handlers(active: bool, kinds: &[u32]) -> Vec<u32> {
    if active {
        kinds.to_vec()
    } else {
        Vec::new()
    }
}

/// Fields of a point-light request record read by `0x00EC9740`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LightRecord {
    pub w10: u32,
    pub w14: u32,
    pub pos30: u32,
    pub pos34: u32,
    pub pos38: u32,
    pub f3c: u32,
    pub u16_40: u16,
    pub b42: u8,
    pub b43: u8,
    /// `+0x48..+0x5C`, the six words of the `cLightApplyScale`.
    pub scale: [u32; 6],
}

/// Arguments of the light-manager call `0x00A382A0` built from a record.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PointLightCall {
    /// First two words of the stack header (`+0x10`, `+0x14`).
    pub header: [u32; 2],
    pub pos: [u32; 3],
    pub u16_40: u16,
    pub f3c: u32,
    pub b42: u8,
    pub b43: u8,
    pub scale: [u32; 6],
}

/// Original: 0x00EC9740 (point-light handler: record to the light-manager call)
pub fn point_light_call(r: &LightRecord) -> PointLightCall {
    PointLightCall {
        header: [r.w10, r.w14],
        pos: [r.pos30, r.pos34, r.pos38],
        u16_40: r.u16_40,
        f3c: r.f3c,
        b42: r.b42,
        b43: r.b43,
        scale: r.scale,
    }
}

/// Object flag set by the controller override (`+0x30`).
pub const FLAG_OVERRIDE: u32 = 0x40000;

/// Effect object fields touched by the override and stop calls.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EffectObject {
    pub flags_30: u32,
    pub byte_6c: u8,
    pub byte_40e: u8,
    pub byte_40f: u8,
    pub f_90: f32,
    pub f_94: f32,
    pub f_98: f32,
    pub f_9c: f32,
    pub f_a0: f32,
    /// `+0x384`, `+0x388`, `+0x38C`, `+0x390`, `+0x394`.
    pub override_384: [u32; 5],
}

/// Original: 0x00ED4CA0 (flag 0x40000 and the controller's five override values)
///
/// The arguments are `(a2, a3, a4, a5, a6)`; `a2` goes to `+0x384` and `a3` to
/// `+0x388`, the rest follow in order.
pub fn apply_override(o: &mut EffectObject, a2: u32, a3: u32, a4: u32, a5: u32, a6: u32) {
    o.flags_30 |= FLAG_OVERRIDE;
    o.override_384 = [a2, a3, a4, a5, a6];
}

/// Original: 0x00EDBE30 (stop with a delay and a fade)
pub fn stop(o: &mut EffectObject, delay: f32, fade: f32) {
    if (o.byte_6c & 0x20) != 0 && (o.flags_30 & 0x0400_0000) != 0 {
        return;
    }
    o.flags_30 |= 0x10;
    let mut delay = delay;
    if o.byte_40e != 0 {
        delay = o.byte_40e as f32;
    }
    let mut fade = fade;
    if o.byte_40f != 0 {
        fade = o.byte_40f as f32;
        if fade == 0.0 {
            fade = 1.0;
        }
    }
    if o.f_90 == 0.0 || fade < o.f_90 {
        o.f_90 = fade;
        if o.f_9c == 0.0 || fade < o.f_9c {
            o.f_9c = fade;
            o.f_a0 = fade - 1.0;
            o.f_94 = delay;
            o.f_98 = delay - 1.0;
        }
    }
}

/// An object in the manager's live list.
pub trait LiveObject {
    fn flags_30(&self) -> u32;
    fn set_flags_30(&mut self, v: u32);
    /// Slot 6 (`+0x18`): does this object match the argument?
    fn matches(&self, arg: u32) -> bool;
    /// Slot 3 (`+0x0C`): finish the object.
    fn finish(&mut self);
}

/// Original: 0x00F42F70 (kill every live object whose slot 6 matches)
///
/// The dead list is drained first by the caller. Objects with flag
/// 0x80000000 or 0x40000000 are skipped. A match gets 0x80000000, is finished,
/// then gets 0x08000000.
pub fn kill_matching<T: LiveObject>(live: &mut [T], arg: u32) {
    for o in live.iter_mut() {
        if o.flags_30() & 0xC000_0000 != 0 {
            continue;
        }
        if o.matches(arg) {
            let f = o.flags_30() | 0x8000_0000;
            o.set_flags_30(f);
            o.finish();
            let f = o.flags_30() | 0x0800_0000;
            o.set_flags_30(f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn override_sets_flag_and_values() {
        let mut o = EffectObject::default();
        apply_override(&mut o, 1, 2, 3, 4, 5);
        assert_eq!(o.flags_30, FLAG_OVERRIDE);
        assert_eq!(o.override_384, [1, 2, 3, 4, 5]);
    }

    #[test]
    fn stop_guard_and_first_request_wins() {
        let mut o = EffectObject { byte_6c: 0x20, flags_30: 0x0400_0000, ..Default::default() };
        stop(&mut o, 5.0, 3.0);
        assert_eq!(o.flags_30, 0x0400_0000);
        let mut o = EffectObject::default();
        stop(&mut o, 5.0, 3.0);
        assert_eq!((o.f_90, o.f_9c, o.f_a0, o.f_94, o.f_98), (3.0, 3.0, 2.0, 5.0, 4.0));
        assert_eq!(o.flags_30 & 0x10, 0x10);
        stop(&mut o, 9.0, 4.0);
        assert_eq!(o.f_94, 5.0);
        stop(&mut o, 9.0, 1.0);
        assert_eq!((o.f_9c, o.f_94), (1.0, 9.0));
    }

    struct Obj(u32, bool, u32);
    impl LiveObject for Obj {
        fn flags_30(&self) -> u32 {
            self.0
        }
        fn set_flags_30(&mut self, v: u32) {
            self.0 = v;
        }
        fn matches(&self, arg: u32) -> bool {
            self.1 && arg == 7
        }
        fn finish(&mut self) {
            self.2 += 1;
        }
    }

    #[test]
    fn kill_skips_dead_and_marks() {
        let mut v = [Obj(0, true, 0), Obj(0x4000_0000, true, 0), Obj(0, false, 0)];
        kill_matching(&mut v, 7);
        assert_eq!((v[0].0, v[0].2), (0x8800_0000, 1));
        assert_eq!(v[1].2, 0);
        assert_eq!(v[2].0, 0);
    }

    #[test]
    fn handlers_follow_activity() {
        assert_eq!(light_request_handlers(true, &[8, 8, 3]), vec![8, 8, 3]);
        assert!(light_request_handlers(false, &[8]).is_empty());
    }
}
