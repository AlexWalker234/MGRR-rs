//! Em0010 small helpers, class gates and action steps of the block `0x00B2E1C0..0x00B34C00`.
//! Engine calls come back as `Eff` values in call order; values the engine returns are inputs.

use super::eff::*;

/// Class descriptor addresses used with `0x00DD6D80` (the `+4` vtable call fills them in).
pub const CLASS_DESC_1BE9D28: u32 = 0x01BE_9D28;
pub const CLASS_DESC_1BE9D2C: u32 = 0x01BE_9D2C;
pub const CLASS_DESC_1BE9D30: u32 = 0x01BE_9D30;
pub const CLASS_DESC_1B34EB0: u32 = 0x01B3_4EB0;

/// Original: 0x00B2E550 (vt+0x25C(-1,0,0) on the held weapon, run twice; each run only when
/// the `0x00A81330` handle and the `0x00A7C8A0` object exist). Returns the argument triples of
/// the calls actually made.
pub fn weapon_vt25c_b2e550(first_ok: bool, second_ok: bool) -> Vec<[i32; 3]> {
    [first_ok, second_ok].into_iter().filter(|ok| *ok).map(|_| [-1, 0, 0]).collect()
}

/// Original: 0x00B2EB60 (position fetch: callee `0x00AC8270` when `+0xDD8` has bit 0x2000000,
/// otherwise `0x00AC81F0`; both get `this+0x40`, the result is the first out value).
pub fn pos_callee_b2eb60(w_dd8: u32) -> u32 {
    if w_dd8 & 0x0200_0000 != 0 {
        0x00AC_8270
    } else {
        0x00AC_81F0
    }
}

/// Original: 0x00B2F250 (deleting-destructor call `vt[0](1)` when the object exists)
pub fn delete_b2f250(obj_present: bool) -> bool {
    obj_present
}

/// Shared shape of the class gates: the object pointer when present and its class descriptor
/// check (`0x00DD6D80`) passes, else null (`false` here).
fn class_gate(obj_present: bool, class_ok: bool) -> bool {
    obj_present && class_ok
}

/// Original: 0x00B2FBF0 (pointer argument is of class descriptor `0x01BE9D28`)
pub fn is_class_9d28_b2fbf0(obj_present: bool, class_ok: bool) -> bool {
    class_gate(obj_present, class_ok)
}

/// Original: 0x00B2FC20 (pointer argument is of class descriptor `0x01BE9D2C`)
pub fn is_class_9d2c_b2fc20(obj_present: bool, class_ok: bool) -> bool {
    class_gate(obj_present, class_ok)
}

/// Original: 0x00B32FA0 (held object, found through two `0x00A81330`/`0x00A7C8A0` lookups,
/// is of class descriptor `0x01B34EB0`)
pub fn held_class_b32fa0(has_a81330: bool, first_obj: bool, second_obj: bool, class_ok: bool) -> bool {
    has_a81330 && first_obj && class_gate(second_obj, class_ok)
}

/// Original: 0x00B333B0 (held object is of class descriptor `0x01BE9D28`)
pub fn held_class_9d28_b333b0(has_a81330: bool, obj_present: bool, class_ok: bool) -> bool {
    has_a81330 && class_gate(obj_present, class_ok)
}

/// Original: 0x00B33480 (held object is of class descriptor `0x01BE9D30`)
pub fn held_class_9d30_b33480(has_a81330: bool, obj_present: bool, class_ok: bool) -> bool {
    has_a81330 && class_gate(obj_present, class_ok)
}

/// Original: 0x00B335D0 (held object is of class descriptor `0x01BE9D2C`)
pub fn held_class_9d2c_b335d0(has_a81330: bool, obj_present: bool, class_ok: bool) -> bool {
    has_a81330 && class_gate(obj_present, class_ok)
}

/// Original: 0x00B32BB0 (action steps 0..3). `blend` is the float at `0x0163D214`,
/// `a94ce0` = motion finished.
pub fn steps_b32bb0(step: i32, blend: f32, a94ce0: bool) -> Out {
    let mut step = step;
    let mut effs = Vec::new();
    match step {
        0 | 1 => {
            if step == 0 {
                effs.push(play(0x3F1, blend, 0x0800_0000));
                effs.push(Eff::Call(0x00B2_D210));
                step += 1;
            }
            effs.push(Eff::Update);
            if a94ce0 {
                step += 1;
            }
        }
        2 => {
            effs.push(play(0x3F2, 0.0, 0));
            step += 1;
            effs.push(Eff::Update);
        }
        3 => effs.push(Eff::Update),
        _ => {}
    }
    Out { step, effs }
}

/// Original: 0x00B32F20 (motion 0x410 then wait for it, then `EndState`)
pub fn steps_b32f20(step: i32, a94ce0: bool) -> Out {
    let mut step = step;
    let mut effs = Vec::new();
    if step == 0 {
        effs.push(play(0x410, 0.0, 0x0800_0000));
        step += 1;
    } else if step != 1 {
        return Out { step, effs };
    }
    effs.push(Eff::Update);
    if a94ce0 {
        effs.push(Eff::EndState);
    }
    Out { step, effs }
}

/// Original: 0x00B33170 (motion `motion_b33170(+0x4B0)`, blend `0x0163D214`, flag 0x8000000 on
/// step 0; then `0x00AC80A0(1, 1)` and, when `0x00A94CE0(0)` answers, vt+0x34C).
pub fn steps_b33170(step: i32, w4b0: i32, a94ce0: bool) -> Out {
    let mut step = step;
    let mut effs = Vec::new();
    if step == 0 {
        effs.push(play(super::b3_helpers::motion_b33170(w4b0) as i32, 1.0 / 6.0, 0x0800_0000));
        step += 1;
    } else if step != 1 {
        return Out { step, effs };
    }
    effs.push(Eff::Update);
    if a94ce0 {
        effs.push(Eff::EndState);
    }
    Out { step, effs }
}

/// Original: 0x00B33200. `b322b0` is the result of `0x00B322B0`; `w7b0` is the object pointer
/// at `+0x7B0` (0 = none) and `w7b0_vt8` its `vt+8` answer; `b760` is the word at
/// `0x0163B760`. Returns whether the function succeeded and the effects.
pub fn start_b33200(b322b0: bool, w7b0: u32, w7b0_vt8: bool, b760: i32) -> (bool, Vec<Eff>) {
    if !b322b0 {
        return (false, vec![]);
    }
    let mut v = vec![
        Eff::Set(0x8D0, 0),
        Eff::Set(0x8D4, 0),
        Eff::Set(0x87C, 0),
        Eff::Set(0x8DC, 0x32),
        Eff::Set(0x8D8, 0x32),
        Eff::CallN(0x0041_0540, vec![8, 0x01B7_BD48]),
        Eff::CallI(0x00AA_39C0, 1),
    ];
    if w7b0 != 0 && w7b0_vt8 {
        v.push(Eff::CallI(0x008F_1600, 0x100));
        v.push(Eff::CallI(0x008F_1600, 0x80));
        v.push(Eff::CallI(0x008F_1600, 8));
        v.push(Eff::CallN(0x00A9_3B70, vec![w7b0 as i32, 2]));
        v.push(Eff::CallI(0x00AA_3A90, 0));
        v.push(Eff::CallI(0x00A9_3730, 0x12));
        v.push(Eff::ObjVtI { ptr: 0x7B0, vt: 0x58, arg: b760 });
    }
    (true, v)
}

/// Original: 0x00B332E0 (`0x00B32420`, then `+0x87C = 1` when `0x00A81330` finds nothing)
pub fn after_b332e0(has_a81330: bool) -> Vec<Eff> {
    let mut v = vec![Eff::Call(0x00B3_2420)];
    if !has_a81330 {
        v.push(Eff::Set(0x87C, 1));
    }
    v
}

/// Original: 0x00B33310. `h` is the `0x00A81330` handle, `obj` the `0x00A7C8A0` object (only
/// asked when `h != 0`), `step` the word at `+0x618`. Ends in `vt+0x64`.
pub fn restart_b33310(h: u32, obj: u32, step: i32) -> Vec<Eff> {
    let mut v = vec![Eff::Set(0x878, 0), Eff::Set(0x874, h)];
    if h != 0 {
        v.push(Eff::Set(0x878, obj));
    }
    v.push(Eff::Call(0x00A8_B7F0));
    match step {
        0 => v.push(Eff::Call(0x00B2_E050)),
        1 => v.push(Eff::Call(0x00B2_E0B0)),
        _ => {}
    }
    v.push(Eff::Vt(0x64));
    v
}

/// Request record built by `0x00B33820` / `0x00B33940` for the probe call `0x0090F3B0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProbeReq {
    /// offset of the probe slot inside the enemy (`0x191C` / `0x1910`)
    pub slot: u32,
    pub kind: u32,
    pub from: [f32; 4],
    pub to: [f32; 4],
    /// `id << 16 | 7` with `id` the result of `0x009F8B40`
    pub flags: u32,
    pub extra: u32,
    pub range: u32,
    pub name: &'static str,
}

#[allow(clippy::too_many_arguments)]
fn probe(slot: u32, extra: u32, range: u32, name: &'static str, me: [f32; 4], tgt: [f32; 4], lift: f32, id: u32) -> ProbeReq {
    ProbeReq {
        slot,
        kind: 0xF,
        from: [me[0], me[1] + lift, me[2], me[3]],
        to: [tgt[0], tgt[1] + lift, tgt[2], tgt[3]],
        flags: id << 16 | 7,
        extra,
        range,
        name,
    }
}

/// Original: 0x00B33820 (path probe "Em0010UsePath"; `me` = `this+0x40..`, `tgt` = the
/// object at `+0xA84`, `lift` = float at `0x0163B5E4`, `id` = `0x009F8B40`)
pub fn use_path_probe_b33820(me: [f32; 4], tgt: [f32; 4], lift: f32, id: u32) -> ProbeReq {
    probe(0x191C, 0x03FF_001B, 0x10, "Em0010UsePath", me, tgt, lift, id)
}

/// Original: 0x00B33940 (path probe "Em0010Obstacle", same inputs as `0x00B33820`)
pub fn obstacle_probe_b33940(me: [f32; 4], tgt: [f32; 4], lift: f32, id: u32) -> ProbeReq {
    probe(0x1910, 0, 0x78, "Em0010Obstacle", me, tgt, lift, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gates() {
        assert_eq!(weapon_vt25c_b2e550(true, false), vec![[-1, 0, 0]]);
        assert_eq!(pos_callee_b2eb60(0x200_0000), 0xAC_8270);
        assert_eq!(pos_callee_b2eb60(0), 0xAC_81F0);
        assert!(held_class_b32fa0(true, true, true, true));
        assert!(!held_class_b32fa0(true, true, false, true));
        assert!(!held_class_9d28_b333b0(false, true, true));
    }

    #[test]
    fn steps() {
        let o = steps_b32bb0(0, 0.2, true);
        assert_eq!(o.step, 2);
        assert_eq!(o.effs.len(), 3);
        let o = steps_b32bb0(2, 0.2, false);
        assert_eq!(o.step, 3);
        assert_eq!(steps_b32f20(1, true).effs, vec![Eff::Update, Eff::EndState]);
        assert_eq!(steps_b32f20(0, false).step, 1);
        assert_eq!(steps_b32f20(5, true).effs.len(), 0);
        let o = steps_b33170(0, 0x2_0150, false);
        assert_eq!(o.step, 1);
        assert_eq!(o.effs, vec![play(0x461, 1.0 / 6.0, 0x0800_0000), Eff::Update]);
        assert_eq!(steps_b33170(1, 0, true).effs, vec![Eff::Update, Eff::EndState]);
    }

    #[test]
    fn misc() {
        assert!(!start_b33200(false, 1, true, 0).0);
        assert_eq!(start_b33200(true, 0, false, 0).1.len(), 7);
        assert_eq!(after_b332e0(false).len(), 2);
        assert_eq!(restart_b33310(0, 0, 1).len(), 5);
        let p = use_path_probe_b33820([1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0], 1.0, 3);
        assert_eq!((p.flags, p.from[1], p.to[1]), (0x30007, 3.0, 7.0));
        assert_eq!(obstacle_probe_b33940([0.0; 4], [0.0; 4], 0.0, 0).range, 0x78);
    }
}
