//! Sam (`Em0020`): the small helpers of 0x004170E0..0x0041D980 (probes,
//! look-at, attachments, camera targets, the grab test, the datsu target),
//! over [`SamOps`].
#![allow(dead_code)]

use super::ops::{Call, CamWho, Part, Probe, SamOps, Work, GF_EVENT};

/// Original: 0x004170E0. The probe `+0x119C` (`0x00907640(slot, 0, 0)`);
/// the exe passes its answer back in `eax` (callers such as `0x0042E3D0`
/// test it).
pub fn probe_119c(o: &mut impl SamOps) -> bool {
    o.probe(Probe::P119c)
}

/// Original: 0x00417120. The probe `+0x11A0`.
pub fn probe_11a0(o: &mut impl SamOps) -> bool {
    o.probe(Probe::P11a0)
}

/// Original: 0x00417160. The probe `+0x11A4`.
pub fn probe_11a4(o: &mut impl SamOps) -> bool {
    o.probe(Probe::P11a4)
}

/// Original: 0x004171A0. The probe `+0x11A8`.
pub fn probe_11a8(o: &mut impl SamOps) -> bool {
    o.probe(Probe::P11a8)
}

/// Original: 0x00417250. The look-at target is the player's position
/// 1.2 m up (zero without a player); both look-at nodes get it, enabled
/// unless the event flags `0x42000000`, his `+0x1064` bits `0x3A000000`
/// or motion flag 0x13.
pub fn look_at_targets(w: &Work, o: &mut impl SamOps) {
    let mut t = [0.0f32; 4];
    if let Some(p) = o.player_pos() {
        t = [p[0], p[1] + 1.2, p[2], p[3]];
    }
    let gate = o.global_flags() & GF_EVENT == 0 && w.v1064 & 0x3A00_0000 == 0;
    let on = !o.motion_flag(0x13) && gate;
    for node in 0..2 {
        o.emit(Call::LookAt { node, target: t, on });
    }
}

/// Original: 0x0041BA60. The idle unit `0xD5`, looping (`0x8000010`), no blend.
pub fn idle_loop(o: &mut impl SamOps) {
    o.emit(Call::PlayLoop { unit: 0xD5, flags: 0x800_0010 });
}

/// Original: 0x0041C610 (`vt` 0x48), 0x0041C670 (0x50), 0x0041C6D0 (0x54):
/// the hair and the scabbard get the virtual call while `+0x1060` is set.
pub fn parts_vcall(w: &Work, o: &mut impl SamOps, vt: u32) {
    if w.v1060 == 0 {
        return;
    }
    for part in [Part::Hair, Part::Scabbard] {
        if o.has_part(part) {
            o.part_vcall(part, vt);
        }
    }
}

/// Look-at limit constants of 0x0041D070 (radians).
pub const HEAD_YAW: (f32, f32) = (0.104_719_76, -0.174_532_92);
pub const HEAD_PITCH: (f32, f32) = (0.349_065_84, -0.349_065_84);
pub const SPINE_YAW: (f32, f32) = (0.174_532_92, -0.174_532_92);
pub const SPINE_PITCH: (f32, f32) = (0.174_532_92, -0.174_532_92);

/// Original: 0x0041D070. The head (bone set 4, `+0xDD0` |= 2) and spine
/// (set 5, `+0xEA0` |= 2) limits, then flag 0x80 on the bones
/// `0x7A0`..`0x7A2`.
pub fn look_at_limits(w: &mut Work, o: &mut impl SamOps) {
    w.vdd0 |= 2;
    o.emit(Call::LookLimits { set: 4, yaw: HEAD_YAW, pitch: HEAD_PITCH });
    w.vea0 |= 2;
    o.emit(Call::LookLimits { set: 5, yaw: SPINE_YAW, pitch: SPINE_PITCH });
    for bone in 0x7A0..=0x7A2 {
        o.emit(Call::BoneFlag { bone, bits: 0x80 });
    }
}

/// Original: 0x0041D5B0 (vt+0x104). Base pre-draw (`0x00A93130`), the
/// look-at targets, the face part's vt+0x104.
pub fn pre_draw(w: &Work, o: &mut impl SamOps) {
    o.emit(Call::Named("0x00A93130"));
    look_at_targets(w, o);
    if o.has_part(Part::Face) {
        o.part_vcall(Part::Face, 0x104);
    }
}

/// Original: 0x0041D5E0 (vt+0x54). Base hide (`0x00ACEE90`) and the parts'
/// vt+0x54.
pub fn hide(w: &Work, o: &mut impl SamOps) {
    o.emit(Call::Named("0x00ACEE90"));
    parts_vcall(w, o, 0x54);
}

/// Original: 0x0041D610 (vt+0x248). Event-camera targets: his model as 0,
/// the blade `+0xF88` as 1, the scabbard `+0xF84` as 2, Raiden as 5 and
/// Raiden's `+0x1190` as 6.
pub fn camera_targets(o: &mut impl SamOps) {
    o.emit(Call::Named("0x00E00900"));
    o.emit(Call::CamTarget { who: CamWho::SamModel, slot: 0 });
    if o.has_part(Part::Blade) {
        o.emit(Call::CamTarget { who: CamWho::Part(Part::Blade), slot: 1 });
    }
    if o.has_part(Part::Scabbard) {
        o.emit(Call::CamTarget { who: CamWho::Part(Part::Scabbard), slot: 2 });
    }
    if o.has_raiden() {
        o.emit(Call::CamTarget { who: CamWho::Raiden, slot: 5 });
        if o.raiden_attachment() {
            o.emit(Call::CamTarget { who: CamWho::RaidenAttachment, slot: 6 });
        }
    }
}

/// Original: 0x0041D700 (vt+0x17C). Motion flag 0x32, Raiden the player and
/// his vt+0x1FC false.
pub fn can_grab(o: &impl SamOps) -> bool {
    o.motion_flag(0x32) && o.raiden_is_player() && !o.raiden_invulnerable()
}

/// Original: 0x0041D980. When the slot `+0x1378` is free: the datsu target
/// on bone `0x507`, 20 / 5, registered and enabled.
pub fn datsu_reregister(o: &mut impl SamOps) {
    if !o.datsu_registered() {
        o.datsu_register(0x507, 20.0, 5.0);
    }
}

#[cfg(test)]
mod tests {
    use super::super::ops::Rec;
    use super::*;

    #[test]
    fn look_at_and_parts() {
        let mut o = Rec { raiden: true, raiden_pos: [1.0, 2.0, 3.0, 1.0], ..Default::default() };
        let mut w = Work::default();
        look_at_targets(&w, &mut o);
        assert!(o.has("LookAt { node: 0, target: [1.0, 3.2, 3.0, 1.0], on: true }"));
        w.v1064 = 0x0800_0000;
        o.log.clear();
        look_at_targets(&w, &mut o);
        assert!(o.log[1].ends_with("on: false }"));
        o.log.clear();
        o.parts = true;
        parts_vcall(&w, &mut o, 0x48);
        assert!(o.log.is_empty());
        w.v1060 = 1;
        parts_vcall(&w, &mut o, 0x48);
        assert_eq!(o.log, ["pvt Hair 0x48", "pvt Scabbard 0x48"]);
    }

    #[test]
    fn grab_and_targets() {
        let mut o = Rec { raiden: true, flags: vec![0x32], ..Default::default() };
        assert!(can_grab(&o));
        o.invulnerable = true;
        assert!(!can_grab(&o));
        datsu_reregister(&mut o);
        assert!(o.has("datsu 0x507 20 5"));
        o.parts = true;
        o.log.clear();
        camera_targets(&mut o);
        assert_eq!(o.log.len(), 6);
        let mut w = Work::default();
        look_at_limits(&mut w, &mut o);
        assert_eq!((w.vdd0, w.vea0), (2, 2));
    }
}
