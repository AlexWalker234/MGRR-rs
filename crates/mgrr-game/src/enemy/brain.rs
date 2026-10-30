//! One enemy's brain, whatever its class: the cyborg soldier `Em0010`
//! (`em0010.rs`) or the Gekko `Em0030` (`em0030.rs`). The world (`enemy_tick`,
//! `combat`) talks to every class through this enum.

use super::em0010::{self, Caution, Soldier, TickIn, TickOut};
use super::em0020::{self, Sam};
use super::em0030::{self, Gekko};
use super::ray::{self, Ray};
use crate::player::motion::{AttackSeq, MotionPlayer};
use crate::player::physics::{Body, CapsuleShape};
use bevy::prelude::*;
use mgrr_formats::battle_param::BattleParams;
use std::sync::Arc;

/// The datsu target's size (`DAT_0163B618` = 10, in centimetres: the test
/// multiplies it by `0.01`).
pub const DATSU_TARGET_SIZE: f32 = 10.0;

/// The enemy class (the object id's family).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// `Em0010`: `em0010` / `em0140` / `em0142` / `em0144` bodies.
    Soldier,
    /// `Em0030`: `em0030`.
    Gekko,
    /// `Em0200` / `Em020a`: Metal Gear RAY (`em0200`, the roof `em020a`).
    Ray,
    /// `Em0020`: Jetstream Sam (R-00's end).
    Sam,
}

impl Class {
    pub fn of(id: u32) -> Option<Class> {
        match id {
            0x20010 | 0x20140 | 0x20142 | 0x20144 => Some(Class::Soldier),
            0x20030 => Some(Class::Gekko),
            ray::RAY01 | ray::RAY02 => Some(Class::Ray),
            em0020::SAM => Some(Class::Sam),
            _ => None,
        }
    }

    /// The object whose effect pack the class's `EffectTrack` / vtable
    /// +0x358 effects come from (`EffDataId`).
    pub fn effect_data(self) -> u32 {
        match self {
            Class::Soldier => 0x20010,
            Class::Gekko => 0x20030,
            Class::Ray => ray::RAY01,
            Class::Sam => em0020::SAM,
        }
    }
}

/// The brain component.
#[derive(Component)]
pub enum Brain {
    Soldier(Box<Soldier>),
    Gekko(Box<Gekko>),
    Ray(Box<Ray>),
    Sam(Box<Sam>),
}

macro_rules! each {
    ($self:expr, $b:ident => $e:expr) => {
        match $self {
            Brain::Soldier($b) => $e,
            Brain::Gekko($b) => $e,
            Brain::Ray($b) => $e,
            Brain::Sam($b) => $e,
        }
    };
}

impl Brain {
    pub fn class(&self) -> Class {
        match self {
            Brain::Soldier(_) => Class::Soldier,
            Brain::Gekko(_) => Class::Gekko,
            Brain::Ray(_) => Class::Ray,
            Brain::Sam(_) => Class::Sam,
        }
    }

    pub fn ray(&self) -> Option<&Ray> {
        match self {
            Brain::Ray(r) => Some(r),
            _ => None,
        }
    }

    pub fn ray_mut(&mut self) -> Option<&mut Ray> {
        match self {
            Brain::Ray(r) => Some(r),
            _ => None,
        }
    }

    /// The object's mesh alpha (`0x00AC8F80`; 1 = opaque): the soldier's
    /// give-up fade (`0x00B2F940`), the Gekko's after its explosion
    /// (`0x00B6CFB0` step 3: 1 / 90 a frame, *inferred* from our 90-frame
    /// `fade` counter).
    pub fn mesh_alpha(&self) -> f32 {
        match self {
            Brain::Soldier(s) => s.alpha,
            Brain::Gekko(g) if g.exploded => (g.fade / 90.0).clamp(0.0, 1.0),
            _ => 1.0,
        }
    }

    pub fn soldier(&self) -> Option<&Soldier> {
        match self {
            Brain::Soldier(s) => Some(s),
            _ => None,
        }
    }

    pub fn soldier_mut(&mut self) -> Option<&mut Soldier> {
        match self {
            Brain::Soldier(s) => Some(s),
            _ => None,
        }
    }

    pub fn gekko(&self) -> Option<&Gekko> {
        match self {
            Brain::Gekko(g) => Some(g),
            _ => None,
        }
    }

    pub fn gekko_mut(&mut self) -> Option<&mut Gekko> {
        match self {
            Brain::Gekko(g) => Some(g),
            _ => None,
        }
    }

    pub fn tick(&mut self, input: &TickIn) -> TickOut {
        each!(self, b => b.tick(input))
    }

    pub fn alive(&self) -> bool {
        each!(self, b => b.alive())
    }

    pub fn attacking(&self) -> bool {
        match self {
            Brain::Soldier(s) => s.attacking() || s.action == em0010::action::JUMP_SLASH,
            Brain::Gekko(g) => g.attacking(),
            Brain::Ray(r) => r.attacking(),
            Brain::Sam(s) => s.attacking(),
        }
    }

    /// In an attack's swing (for the "attack coming" cue).
    pub fn swinging(&self) -> bool {
        match self {
            Brain::Soldier(s) => s.attacking(),
            Brain::Gekko(g) => g.attacking(),
            // RAY's attacks warn through their `No` 0 areas only.
            Brain::Ray(_) => false,
            Brain::Sam(s) => s.attacking(),
        }
    }

    pub fn body(&self) -> &Body {
        each!(self, b => &b.body)
    }

    pub fn body_mut(&mut self) -> &mut Body {
        each!(self, b => &mut b.body)
    }

    pub fn yaw(&self) -> f32 {
        each!(self, b => b.yaw)
    }

    pub fn motion(&self) -> &MotionPlayer {
        each!(self, b => &b.motion)
    }

    pub fn motion_mut(&mut self) -> &mut MotionPlayer {
        each!(self, b => &mut b.motion)
    }

    pub fn skeleton(&self) -> &mgrr_anim::Skeleton {
        each!(self, b => &b.lib.skeleton)
    }

    pub fn action(&self) -> u32 {
        each!(self, b => b.action)
    }

    pub fn hp(&self) -> i32 {
        each!(self, b => b.hp)
    }

    pub fn max_hp(&self) -> i32 {
        each!(self, b => b.max_hp)
    }

    pub fn caution(&self) -> Caution {
        each!(self, b => b.caution)
    }

    pub fn stunned(&self) -> bool {
        each!(self, b => b.stunned > 0.0)
    }

    pub fn params(&self) -> &Arc<BattleParams> {
        each!(self, b => &b.params)
    }

    pub fn hit_done(&mut self) -> &mut Vec<(String, u32, u32)> {
        each!(self, b => &mut b.hit_done)
    }

    pub fn active_attacks(&self) -> Vec<(AttackSeq, String)> {
        each!(self, b => b.active_attacks())
    }

    pub fn capsule(&self) -> CapsuleShape {
        match self {
            Brain::Soldier(_) => em0010::CAPSULE,
            Brain::Gekko(_) => em0030::CAPSULE,
            Brain::Ray(_) => ray::CAPSULE,
            Brain::Sam(_) => em0020::CAPSULE,
        }
    }

    pub fn gravity(&self) -> f32 {
        match self {
            Brain::Soldier(_) => em0010::GRAVITY,
            Brain::Gekko(_) => em0030::GRAVITY,
            Brain::Ray(_) => ray::GRAVITY,
            Brain::Sam(_) => em0020::GRAVITY,
        }
    }

    /// One of Raiden's blows with its hit record (`crate::raiden_hits`):
    /// the soldiers' handler `Em0010_onHit` reads the whole record; the
    /// others take its damage and level (`heavy`: the old strong-blow
    /// rule they still use).
    /// `bone` = the bone of the hit body the blow touched; `energy` =
    /// Raiden's energy is usable (`0x00BDA170`: the prologue's single gauge,
    /// or energy left). The reply's `word` is what the handler relays back
    /// to Raiden (his `+0x27D0`, `0x00BDA310`); RAY's is not traced (`None`).
    pub fn raiden_hit(&mut self, hit: &crate::raiden_hits::RaidenHit, dir: f32, heavy: bool, bone: i16, energy: bool) -> em0010::HitReply {
        match self {
            Brain::Soldier(s) => s.on_hit(hit, dir, energy),
            Brain::Gekko(g) => g.on_hit(hit, dir, em0030::hit_part(bone), energy),
            Brain::Sam(s) => s.on_hit(hit, dir),
            _ => {
                self.take_hit(hit.damage.max(1), i32::from(hit.level), dir, heavy);
                em0010::HitReply { outcome: em0010::HitOutcome::Hit, word: None }
            }
        }
    }

    /// The time-group channel the enemy's frame time comes from (`0x00A92FB0`
    /// → `0x00E049B0`): every enemy class is bound to channel 2.
    pub fn time_channel(&self) -> u32 {
        crate::blade::ENEMY_CHANNEL
    }

    /// The enemy's own time rate (the soldiers' hit stop).
    pub fn time_scale(&self) -> f32 {
        match self {
            Brain::Soldier(s) => s.time_scale(),
            Brain::Gekko(g) => g.time_scale(),
            Brain::Sam(s) => s.time_scale(),
            _ => 1.0,
        }
    }

    /// A hit from anything else (damage, the hit level, the yaw the blow
    /// travels along, heavy): blasts, the cut fallbacks.
    pub fn take_hit(&mut self, damage: i32, level: i32, dir: f32, heavy: bool) {
        match self {
            Brain::Soldier(s) => {
                // `+0x174C` loses levels above 4 (nothing in the exe reads it).
                if level > 4 {
                    s.stagger -= level;
                }
                s.take_hit(damage, dir, heavy, false)
            }
            Brain::Gekko(g) => g.take_hit(damage, level, dir, heavy),
            Brain::Ray(r) => {
                r.take_hit(damage, "");
            }
            Brain::Sam(s) => {
                let _ = (level, dir);
                s.take_hit(damage, heavy)
            }
        }
    }

    /// Parried attack `no`: true when it started a scripted event (RAY's
    /// QTE).
    pub fn parried(&mut self, perfect: bool, no: u32) -> bool {
        match self {
            Brain::Soldier(s) => {
                s.parried(perfect);
                false
            }
            Brain::Gekko(g) => {
                g.parried(perfect);
                false
            }
            Brain::Ray(r) => r.parried(no),
            Brain::Sam(s) => {
                s.parried(perfect);
                false
            }
        }
    }

    /// Cut apart (Blade Mode): the body is gone, pieces take over.
    pub fn set_cut(&mut self) {
        match self {
            Brain::Soldier(s) => {
                s.hp = 0;
                s.request(em0010::action::CUT);
                s.action = em0010::action::CUT;
            }
            Brain::Gekko(g) => {
                g.hp = 0;
                // `0x00B693B0`: vt+0x344(3, 1, 1) behind `+0xA50` before the
                // cut deaths `0x80001` / `0x80004`.
                g.kill_reg.get_or_insert((1, true));
                g.action = em0030::action::CUT;
            }
            Brain::Ray(r) => {
                r.hp = 0;
                r.beam = None;
                r.action = ray::action::CUT;
            }
            // R-00's Sam cannot be cut (fixed hit points, no datsu target).
            Brain::Sam(_) => {}
        }
    }

    pub fn found(&mut self) -> TickOut {
        let mut out = TickOut::default();
        match self {
            Brain::Soldier(s) => s.found(&mut out),
            Brain::Gekko(g) => g.found(&mut out),
            Brain::Ray(r) => r.caution = Caution::Battle,
            Brain::Sam(s) => s.caution = Caution::Battle,
        }
        // A battle reached through a group message is not passed on
        // (`0x00A883F0` calls `0x00A88080(0)`).
        out.group_msg = None;
        out
    }

    /// A group message (`0x00B403F0`): 1 notice at `at`, 2 battle.
    pub fn group_message(&mut self, msg: u8, at: Vec3) -> TickOut {
        match (msg, &mut *self) {
            (1, Brain::Soldier(s)) => {
                s.notice_from(at);
                TickOut::default()
            }
            (2, _) => self.found(),
            (0xA, Brain::Soldier(s)) => {
                s.start_attack();
                TickOut::default()
            }
            _ => TickOut::default(),
        }
    }

    /// The datsu target (`_ZanTargetWork` registered through `0x0093C1F0`):
    /// its bone and its size in metres (the entry's size × 0.01, the
    /// distance the cut plane must pass within, `0x00C51ED0`). Soldiers:
    /// type 2 "gut" on bone 2 or 3 (`0x00B34E20`); Gekko: type 4
    /// "mechanical" on bone 7 (`0x00B67A90`); both size 10.
    pub fn datsu_target(&self) -> Option<(i16, f32)> {
        match self {
            Brain::Soldier(s) => Some((s.datsu_bone, DATSU_TARGET_SIZE * 0.01)),
            Brain::Gekko(_) => Some((0x007, DATSU_TARGET_SIZE * 0.01)),
            Brain::Ray(_) | Brain::Sam(_) => None,
        }
    }

    /// Open to the Zandatsu: a Blade Mode cut through the body exposes the
    /// spine (the exe's "Zandatsu-able" flag, vtable +0x1D8 = `+0x68C`, set by
    /// the actions themselves). A soldier while it reels (`0xA0005`..`0xA0008`,
    /// `Soldier::datsu_able`); a Gekko stuck after its jump slam (`0x10003`,
    /// `0x00B6A370` sets the flag every frame), and — *inferred* — legless or
    /// reeling from a perfect parry. Also where its weak-point marker shows
    /// in Blade Mode (`ui::weakpoint`).
    pub fn cut_ready(&self) -> bool {
        match self {
            Brain::Soldier(s) => s.datsu_able(),
            Brain::Gekko(g) => g.cut_ready(),
            // RAY is cut only by the scripted free cut (`crate::boss`).
            Brain::Ray(_) | Brain::Sam(_) => false,
        }
    }
}
