use super::*;

/// What `0x00B3B110` does for a Zandatsu cut (kind `0x10`) of piece kind
/// `sub`, given the motion's `FlagsTrack` bits 5 and 6.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct DatsuFollow {
    /// The function returned true (the reaction is taken).
    pub handled: bool,
    /// `+0x4E4` = 1.
    pub dying: bool,
    /// The legless mode starts (`+0x1744` = 1) and `SetWait` (vtable
    /// `+0x34C`) runs.
    pub legless: bool,
    /// The action requested (`0x00B39F00`); the last request wins.
    pub request: Option<u32>,
}

/// Original: 0x00B3B110 (the Zandatsu cut's follow-up, pure decision)
///
/// By the piece kind under kind `0x10`: the body kinds (1, 2, 3, 0xA..0xD,
/// 0x13..0x1A) kill and vanish the soldier (`0xB0002`, then the kill record
/// `0x00B354B0(1, 1)`, not modelled); the legs (4, 5, 8, 9) turn it legless
/// at flag 5 and ask `0xA001D` at flag 6; the arms and the others (6, 7,
/// 0x11, 0x12, 0x1B, 0x1E) get up (`0xA0010` at flag 5, `0xA0011` at flag
/// 6); 0xE turns it legless; 0xF asks `0xA001D`. The exe also sets
/// `+0xDA8` / `+0xDB0` to -1 on the leg and 0xE branches (not modelled).
#[cfg_attr(not(test), allow(dead_code))]
pub fn datsu_follow(sub: u32, flag5: bool, flag6: bool) -> DatsuFollow {
    let done = DatsuFollow { handled: true, ..Default::default() };
    match sub {
        1 | 2 | 3 | 0xA | 0xB | 0xC | 0xD | 0x13..=0x1A => DatsuFollow { dying: true, request: Some(action::CUT), ..done },
        4 | 5 | 8 | 9 => DatsuFollow {
            handled: flag5 || flag6,
            legless: flag5,
            request: flag6.then_some(action::LEGLESS_CUT),
            ..Default::default()
        },
        6 | 7 | 0x11 | 0x12 | 0x1B | 0x1E => DatsuFollow {
            handled: flag5 || flag6,
            request: if flag6 {
                Some(action::GET_UP)
            } else if flag5 {
                Some(action::GET_UP_HOLD)
            } else {
                None
            },
            ..Default::default()
        },
        0xE => DatsuFollow { legless: true, ..done },
        0xF => DatsuFollow { request: Some(action::LEGLESS_CUT), ..done },
        _ => DatsuFollow::default(),
    }
}

impl Soldier {
    /// Original: 0x00B3B110
    ///
    /// The reactions' Zandatsu test (called from the ends of the reaction
    /// steps in the exe): with the last cut kind `0x10`, the piece kind
    /// (`cut_sub`) decides (`datsu_follow`). True: the caller stops. Inert
    /// in the port so far: `combat` applies the piece kind of a Zandatsu cut
    /// at once (`cut_reaction_for`, `cut_whole`) and never leaves
    /// `cut_kind` = 0x10, so no reaction step calls this yet.
    #[allow(dead_code)] // tested pure port; no reaction step leaves cut_kind = 0x10 yet
    pub(super) fn datsu_followup(&mut self) -> bool {
        if self.cut_kind != 0x10 {
            return false;
        }
        let f = datsu_follow(self.cut_sub, self.flag(5), self.flag(6));
        if f.dying {
            self.dying = true;
        }
        if f.legless {
            self.limb.mode = 1;
            self.set_wait();
        }
        if let Some(a) = f.request {
            self.request(a);
        }
        f.handled
    }

    /// A limb cut off (ours): an arm → a heavy hit, then on without it (the
    /// weapon arm drops the weapon); a leg → thrown down to stay down.
    /// The cut reactions (`action::LEG_CUT` ..): the kind's motion (blend 2
    /// frames for legs / arms when `0x00AC82F0`, 10 for the others), then
    /// `SetWait` (vtable `+0x34C`) in the legless (`+0x1744` = 1) or armless
    /// (2) mode — ours: `set_wait` with the severed segments.
    pub(super) fn cut_reaction(&mut self) {
        match self.step {
            0 => {
                let k = self.cut_kind;
                let (id, blend, mirrored) = match self.action {
                    // 0x364; kinds 8 / 9 0x48F (8 mirrored).
                    action::LEG_CUT => (if matches!(k, 8 | 9) { 0x48F } else { 0x364 }, 2.0, k == 8),
                    action::ARM_CUT => (0x379, 2.0, false),
                    action::ARM_CUT_MIRRORED => (0x379, 2.0, true),
                    action::LEGLESS_CUT => (0x4E9, 10.0, false),
                    action::FOOT_CUT => (if k == 0x12 { 0x4EB } else { 0x4EC }, 10.0, false),
                    _ => (0x4EE, 10.0, false),
                };
                self.play_flags(id, blend / 60.0, 1.0, mirrored);
                self.step = 1;
            }
            1 if self.finished() => {
                // Legs / arms: `+0x1088` = attack interval × 60 (+120 with
                // `SetFlag` 0x40). DEVIATION: the leg reaction's
                // `0x00B3B110` reaction-time test is not ported.
                if matches!(self.action, action::LEG_CUT | action::ARM_CUT | action::ARM_CUT_MIRRORED) {
                    self.arm_attack_cooldown();
                }
                self.set_wait();
            }
            _ => {}
        }
    }

    /// A cut piece's kind applied (`0x00B4C530`, the piece that goes on as
    /// the soldier): `segments` are the limb segments it lost (drawn with
    /// the debris), `dir` the cut's direction. Kinds 4..9, 0xE, 0xF, 0x11,
    /// 0x12, 0x1B, 0x1E; the death kinds and the Zandatsu go through
    /// `Brain::set_cut`.
    pub fn cut_reaction_for(&mut self, kind: u32, segments: &[&'static str], dir: f32) {
        if !self.alive() {
            return;
        }
        for s in segments {
            if !self.severed.contains(s) {
                self.severed.push(s);
            }
        }
        self.caution = Caution::Battle;
        self.hit_dir = wrap(dir - self.yaw);
        if segments.iter().any(|s| s.starts_with("R_arm_")) {
            // The gun-type weapons drop (`0x00B3EE20` / `0x00B3F0B0`: weapon
            // types 3, 5, 6, 7; ours: the weapon arm).
            self.drawn = false;
            self.weapons[0] = 0;
        }
        let previous = self.cut_kind;
        self.cut_kind = kind;
        if kind != 0xE {
            self.set_limb_mode(kind);
        }
        let a = match kind {
            // The same leg kind again: no new reaction.
            4 | 5 | 8 | 9 if previous == kind => return,
            4 | 5 | 8 | 9 => action::LEG_CUT,
            6 => action::ARM_CUT,
            7 => action::ARM_CUT_MIRRORED,
            0xE => {
                // `0x00B4C530`: the same kind again, or legless already (and
                // not by kind 8 / 9) → `0x60007`; else the legless mode
                // starts (`+0x1744` = 1) with `SetWait`.
                if previous == kind || (self.limb.mode == 1 && !self.limb.leg89) {
                    self.request(action::LEGLESS_HIT);
                } else {
                    self.limb.mode = 1;
                    self.set_wait();
                }
                return;
            }
            0xF => action::LEGLESS_CUT,
            0x11 | 0x12 => action::FOOT_CUT,
            0x1B => action::BELT_CUT,
            // 0x1E: the light hit `0xA0000`; 0x1C (`0xA0020`) as one
            // (DEVIATION: `0xA0020` not traced).
            _ => {
                self.take_hit(0, dir, false, false);
                return;
            }
        };
        self.request(a);
    }

    pub(super) fn limb_cut(&mut self) {
        let back = self.hit_dir * self.hit_dir < 2.467_4;
        match self.step {
            0 => {
                if self.legless() {
                    self.play(if back { 0x4C7 } else { 0x4C3 }, 2.0 / 60.0, 1.0);
                    self.step = 1;
                } else {
                    self.play(0x1A0, 2.0 / 60.0, 1.0);
                    self.step = 10;
                }
            }
            1 if self.finished() => {
                self.play(if back { 0x4C8 } else { 0x4C4 }, 0.0, 1.0);
                self.step = 3;
            }
            10 if self.finished() => self.set_wait(),
            _ => {}
        }
    }

    /// The slash actions: `0x10000` / `0x10005` (`0x00B44640`), `0x10001`
    /// (`0x00B574D0`), `0x10002` (`0x00B44850`), `0x10004` (`0x00B44B20`),
    /// `0x10008` (`0x00B44D10`), `0x10009` (`0x00B308E0`). The first frame
    /// faces the target and arms the shared cooldown (`0x00C27260`); at the
    /// end the own cooldown, `SetWait` and the follow-ups within 2.5 m (the
    /// shared cooldown over): beyond 60° the second slash, beyond 120° the
    /// turning slash; after the second slash 1 in 4 a jump slash within 6 m
    /// beyond 90°. The jump slash's root motion is scaled by the distance
    /// (√d² × 0.2222, 0.2..1.3).
    pub(super) fn attack(&mut self, input: &TickIn, out: &mut TickOut) {
        let t = &input.target;
        let a = self.action;
        // Turn limits on flag 0 (the first frame uses the same rate).
        let max = match a {
            action::JUMP_SLASH | action::COUNTER_SLASH => 1f32,
            action::SLASH_3 => 10f32,
            action::RUN_SLASH => 3f32,
            _ => 5f32,
        };
        if self.step == 0 {
            let (id, blend) = match a {
                action::SLASH => (0x1E8, 0.1),
                action::TURN_SLASH => (0x1F3, 0.1),
                action::SLASH_2 => (0x1E9, 0.1),
                action::COMBO => (0x1F0, 0.1),
                action::SLASH_3 => (table::SLASH_3, 2.0 / 60.0),
                action::RUN_SLASH => (table::RUN_SLASH, 2.0 / 60.0),
                action::COUNTER_SLASH => (table::COUNTER_SLASH, 0.1),
                _ => (table::JUMP_SLASH, 0.1),
            };
            self.play(id, blend, 1.0);
            if matches!(a, action::JUMP_SLASH | action::COUNTER_SLASH) && t.present {
                self.root_scale((t.dist2.sqrt() * 0.222_222_22).clamp(0.2, 1.3));
            }
            self.step = 1;
            if a != action::RUN_SLASH {
                out.arm_cooldown = Some(self.attack_interval);
                let first = if matches!(a, action::JUMP_SLASH | action::COUNTER_SLASH) { 10f32 } else { 5f32 };
                if a != action::SLASH_3 {
                    self.turn(0.1, 0.1f32.to_radians(), first.to_radians());
                }
            }
            return;
        }
        let rate = if a == action::SLASH_3 { 0.2 } else { 0.1 };
        if self.flag(0) || a == action::SLASH_3 {
            self.turn(rate, 0.1f32.to_radians(), max.to_radians());
        }
        if !self.finished() {
            return;
        }
        if a == action::SLASH_3 || a == action::RUN_SLASH {
            self.set_wait();
            return;
        }
        self.arm_attack_cooldown();
        self.set_wait();
        if !t.present || input.global_cooldown > 0.0 || self.weapons[0] != 1 {
            return;
        }
        if a == action::SLASH_2 && self.no_jump() {
            return;
        }
        if t.dist2 < 6.25 {
            if t.abs_rel_yaw > 60f32.to_radians() {
                self.request(action::SLASH_2);
            }
            if t.abs_rel_yaw > 120f32.to_radians() {
                self.request(action::TURN_SLASH);
            }
        }
        if a == action::SLASH_2 && t.dist2 < 36.0 && t.abs_rel_yaw > 90f32.to_radians() && self.rng.int(0, 3) == 0 {
            self.request(action::JUMP_SLASH);
            // Faced at once (rate 1, up to 180°).
            self.turn(1.0, 0.1f32.to_radians(), std::f32::consts::PI);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datsu_followups_by_piece_kind() {
        // Body kinds kill and vanish at once.
        let f = datsu_follow(2, false, false);
        assert!(f.handled && f.dying && f.request == Some(action::CUT));
        assert!(datsu_follow(0x19, false, false).dying && !datsu_follow(0x1B, true, true).dying);
        // Legs: legless at flag 5, 0xA001D at flag 6, nothing without flags.
        assert_eq!(datsu_follow(4, false, false), DatsuFollow::default());
        let f = datsu_follow(8, true, false);
        assert!(f.handled && f.legless && f.request.is_none());
        let f = datsu_follow(9, false, true);
        assert!(f.handled && !f.legless && f.request == Some(action::LEGLESS_CUT));
        // Arms: flag 5 holds, flag 6 gets up (the later request wins).
        assert_eq!(datsu_follow(6, true, false).request, Some(action::GET_UP_HOLD));
        assert_eq!(datsu_follow(0x1E, true, true).request, Some(action::GET_UP));
        assert!(!datsu_follow(7, false, false).handled);
        // 0xE and 0xF ignore the flags; unknown kinds do nothing.
        assert!(datsu_follow(0xE, false, false).legless);
        assert_eq!(datsu_follow(0xF, false, false).request, Some(action::LEGLESS_CUT));
        assert!(!datsu_follow(0x10, true, true).handled && !datsu_follow(0, true, true).handled);
    }
}
