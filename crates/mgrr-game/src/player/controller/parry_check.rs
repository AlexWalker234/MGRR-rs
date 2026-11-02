//! Raiden's parry check (`Pl0000_enemyHitCheck` `0x00BE9590`), the first
//! step of the damage handler `0x00C04430`, and the parry arm of
//! `Pl0000_tryParry` (`0x00B8CD60`).

use super::*;

/// The parry's hit stop: `0x00B7AB80(15, 0.1)` (`DAT_0163BCD4`,
/// `DAT_0163B728`).
pub const PARRY_HIT_STOP: (f32, f32) = (15.0, 0.1);
/// The parry's pad rumble `0x00DDA360(0, 1.0, 1.0, 8)`.
pub const PARRY_RUMBLE: (f32, f32, u32) = (1.0, 1.0, 8);
/// `Flag1` bit 1 (flag 0x21): `0x00B8CD60` only arms the parry counter
/// (no stance), and `0x00BE9590` parries outside the stance in it.
pub const FLAG1_PARRY_ARM: u32 = 1 << 1;
/// `0x00BE9590` takes no parry while `Flag0` bit 7 is set.
pub const FLAG0_NO_PARRY_CHECK: u32 = 1 << 7;
/// The guard-broken unit (actions 0xBB / 0xBC → 0x3DC `4614`).
pub const GUARD_BROKEN_UNIT: u32 = 0x3DC;

/// The record flags the parry check reads (`+0x8C`).
pub mod f8c {
    /// Guard break: actions 0xBB / 0xBC instead of the parry.
    pub const GUARD_BREAK: u32 = 0x100;
    /// No perfect parry (0xB8) for this attack.
    pub const NO_PERFECT: u32 = 0x1000;
    /// Never parried.
    pub const UNPARRIABLE: u32 = 0x2000;
    /// The grab record (action 0x4D, `+0x2824`): not ported.
    pub const GRAB: u32 = 0x40_0000;
}

/// What `0x00BE9590` makes of a parryable record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParryKind {
    /// 0xB9 / 0xBA (word 2 to the attacker).
    Parry { heavy: bool },
    /// 0xB8 (word 4).
    Perfect,
    /// 0xBB / 0xBC (word 8).
    GuardBroken { heavy: bool },
}

/// The decision of `0x00BE9590` for one record. `stance` = `vtable +0x360`
/// (`0x00AC0B30`: actions 0xB7..0xBA / 0xBD..0xBF with step ≤ 1), `armed` =
/// the parry counter `+0xB90` running, `f0` / `f1` the motion flag words,
/// `perfect_bit` the difficulty's `Flag1` bit (flags 0x2C / 0x2D / 0x2E),
/// `level` the record's `+0x11` (`+0x2C18` = level > 5: 0xBA / 0xBC).
/// Original: 0x00BE9590 (Pl0000_enemyHitCheck)
pub fn parry_decision(stance: bool, armed: bool, f0: u32, f1: u32, perfect_bit: u32, f8c_word: u32, level: u8) -> Option<ParryKind> {
    if f0 & FLAG0_NO_PARRY_CHECK != 0 || f8c_word & (f8c::UNPARRIABLE | f8c::GRAB) != 0 || !armed {
        return None;
    }
    let ok = if stance { f0 & GUARD_WINDOW_FLAG0 != 0 } else { f1 & FLAG1_PARRY_ARM != 0 };
    if !ok {
        return None;
    }
    let heavy = level > 5;
    if f8c_word & f8c::GUARD_BREAK != 0 {
        return Some(ParryKind::GuardBroken { heavy });
    }
    if f1 & perfect_bit != 0 && f8c_word & f8c::NO_PERFECT == 0 {
        return Some(ParryKind::Perfect);
    }
    Some(ParryKind::Parry { heavy })
}

impl Controller {
    /// `0x00BE9590` on one enemy hit: `Some` when parried (or guard broken).
    /// Not ported: the sword-lock reply 3 of the attacker's `vtable +0x184`
    /// (no port enemy answers anything but −1), the push record `0x400000`
    /// (action 0x4D `0x00BE9BE0`: read, needs the hit entry's point `+0x130`,
    /// whose writer is not traced), the air variants 0xBD..0xC0 (`+0x68C`: the air parry
    /// needs skill 0x1000 in `0x00B8CD60`), `+0x90` = 0, the game work's `+0x40`
    /// call, the energy take `0x00BC31D0(0)`, the screen slot
    /// `0x00DA0F50(1, 15, 1)` (camera slot not live) and RAY's hint
    /// `R00h1000_121010` after a perfect parry (`0x00D450C0`: no sub-phase in
    /// the controller).
    /// Original: 0x00BE9590 (Pl0000_enemyHitCheck)
    pub(super) fn parry_check(&mut self, yaw_to: f32, damage: i32, spec: super::super::damage::HitSpec, f0: u32, f1: u32, sounds: &mut Vec<(f32, String)>) -> Option<HitResult> {
        // `vtable +0x360` (`0x00AC0B30`): the stance and the parried actions
        // 0xB8..0xBA at step ≤ 1. `0x00B96FA0` only ever reaches step 1, so
        // that is their whole length; 0xBB / 0xBC are not in the list.
        let stance = self.act == Act::Guard || (matches!(self.act, Act::Parry { .. }) && !self.parry_broken);
        let armed = self.guard_frames <= GUARD_FRAMES;
        let kind = parry_decision(stance, armed, f0, f1, perfect_parry_flag1(self.difficulty), spec.f8c, spec.level)?;
        // `+0xB90` = 0: the counter is spent.
        self.guard_frames = GUARD_FRAMES + 1.0;
        let perfect = kind == ParryKind::Perfect;
        self.set(Act::Parry { perfect });
        self.parry_broken = matches!(kind, ParryKind::GuardBroken { .. });
        self.yaw = yaw_to;
        self.drawn = true;
        self.rumble = Some(PARRY_RUMBLE);
        // The parried behaviour's first frame (`0x00B96FA0`, entry pass
        // falls through to its per-frame tail): the bit-11 test reads the
        // flags still of the stance, inside its bit-11 window here, so the
        // 45-frame 0.1 slow starts at once. `+0x790` is only written by
        // `0x00A96270` from the object's `0x00AA36F0` slot, which neither
        // `0x00AA4080` nor `0x00B96FA0` calls.
        if f0 & GUARD_WINDOW_FLAG0 != 0 {
            self.slow.start(45.0, 1.0, 0.1, false, 0.1);
        }
        let res = match kind {
            ParryKind::GuardBroken { .. } => {
                // No sound, hit stop or invincibility on this path.
                self.play_id(GUARD_BROKEN_UNIT, 2.0);
                HitResult::GuardBroken
            }
            ParryKind::Perfect | ParryKind::Parry { .. } => {
                match kind {
                    ParryKind::Parry { heavy } => self.play_id(anim::PARRY[heavy as usize], 2.0),
                    _ => self.play_id(anim::PARRY_COUNTER, 2.0),
                };
                // The sound object's `vtable +0x14(0xD)`.
                sounds.push((0.0, "core_se_grd_sword".into()));
                self.slow.hit_stop(PARRY_HIT_STOP.0, PARRY_HIT_STOP.1);
                self.invincible = HIT_INVINCIBLE;
                if perfect { HitResult::PerfectParry } else { HitResult::Parried }
            }
        };
        // `0x00B80980` (sub-weapon mode 5 with `+0x1400`): half the damage
        // still lands (`vtable +0x30C(damage / 2, 1)`).
        if crate::player::weapons_targeting::manager_mode5_active(self.manager.sub_weapon_kind(), self.work.f1400) {
            self.take_damage(damage / 2, 1);
            self.life = self.hp as f32 / MAX_HP as f32;
        }
        Some(res)
    }

    /// `0x00B8CD60`'s effect once it accepts the press: invincibility
    /// cleared (`vtable +0x220(0)`), the parry counter `+0xB90` = 90; the
    /// stance 0xB7 only without `Flag1` bit 1. `true` = armed only (no
    /// action change).
    /// Original: 0x00B8CD60 (Pl0000_tryParry)
    pub(super) fn parry_arm(&mut self) -> bool {
        self.invincible = 0.0;
        self.guard_frames = 0.0;
        let (_, f1) = self.player.flags();
        // `0x00B8CD60` itself spends nothing: the press goes in the stance's
        // step 0 (`vtable +0x394`), which this path does not reach.
        f1 & FLAG1_PARRY_ARM != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parry_decisions() {
        let p = perfect_parry_flag1(1);
        let w = GUARD_WINDOW_FLAG0;
        assert_eq!(parry_decision(true, true, w, 0, p, 0, 3), Some(ParryKind::Parry { heavy: false }));
        assert_eq!(parry_decision(true, true, w, 0, p, 0, 6), Some(ParryKind::Parry { heavy: true }));
        assert_eq!(parry_decision(true, true, w, p, p, 0, 6), Some(ParryKind::Perfect));
        assert_eq!(parry_decision(true, true, w, p, p, f8c::NO_PERFECT, 2), Some(ParryKind::Parry { heavy: false }));
        assert_eq!(parry_decision(true, true, w, p, p, f8c::GUARD_BREAK, 7), Some(ParryKind::GuardBroken { heavy: true }));
        assert_eq!(parry_decision(true, false, w, 0, p, 0, 3), None);
        assert_eq!(parry_decision(true, true, 0, FLAG1_PARRY_ARM, p, 0, 3), None);
        assert_eq!(parry_decision(false, true, w, 0, p, 0, 3), None);
        assert_eq!(parry_decision(false, true, 0, FLAG1_PARRY_ARM, p, 0, 3), Some(ParryKind::Parry { heavy: false }));
        assert_eq!(parry_decision(true, true, w | FLAG0_NO_PARRY_CHECK, 0, p, 0, 3), None);
        assert_eq!(parry_decision(true, true, w, 0, p, f8c::UNPARRIABLE, 3), None);
        assert_eq!(parry_decision(true, true, w, 0, p, f8c::GRAB, 3), None);
    }
}
