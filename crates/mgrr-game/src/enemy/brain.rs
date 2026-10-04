//! One enemy's brain, whatever its class: the cyborg soldier `Em0010`
//! (`em0010.rs`) or the Gekko `Em0030` (`em0030.rs`). The world (`enemy_tick`,
//! `combat`) talks to every class through this enum.

use super::em0010::{self, Caution, Soldier, TickIn, TickOut};
use super::em0030::{self, Gekko};
use super::ray::{self, Ray};
use crate::player::motion::{AttackSeq, MotionPlayer};
use crate::player::physics::{Body, CapsuleShape};
use bevy::prelude::*;
use mgrr_formats::battle_param::BattleParams;
use std::sync::Arc;

/// The enemy class (the object id's family).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// `Em0010`: `em0010` / `em0140` / `em0142` / `em0144` bodies.
    Soldier,
    /// `Em0030`: `em0030`.
    Gekko,
    /// `Em0200` / `Em020a`: Metal Gear RAY (`em0200`, the roof `em020a`).
    Ray,
}

impl Class {
    pub fn of(id: u32) -> Option<Class> {
        match id {
            0x20010 | 0x20140 | 0x20142 | 0x20144 => Some(Class::Soldier),
            0x20030 => Some(Class::Gekko),
            ray::RAY01 | ray::RAY02 => Some(Class::Ray),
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
        }
    }
}

/// The brain component.
#[derive(Component)]
pub enum Brain {
    Soldier(Box<Soldier>),
    Gekko(Box<Gekko>),
    Ray(Box<Ray>),
}

macro_rules! each {
    ($self:expr, $b:ident => $e:expr) => {
        match $self {
            Brain::Soldier($b) => $e,
            Brain::Gekko($b) => $e,
            Brain::Ray($b) => $e,
        }
    };
}

impl Brain {
    pub fn class(&self) -> Class {
        match self {
            Brain::Soldier(_) => Class::Soldier,
            Brain::Gekko(_) => Class::Gekko,
            Brain::Ray(_) => Class::Ray,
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
        }
    }

    /// In an attack's swing (for the "attack coming" cue).
    pub fn swinging(&self) -> bool {
        match self {
            Brain::Soldier(s) => s.attacking(),
            Brain::Gekko(g) => g.attacking(),
            // RAY's attacks warn through their `No` 0 areas only.
            Brain::Ray(_) => false,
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
        }
    }

    pub fn gravity(&self) -> f32 {
        match self {
            Brain::Soldier(_) => em0010::GRAVITY,
            Brain::Gekko(_) => em0030::GRAVITY,
            Brain::Ray(_) => ray::GRAVITY,
        }
    }

    /// Raiden's hit (damage, the hit level / power, the yaw the blow travels
    /// along, heavy).
    pub fn take_hit(&mut self, damage: i32, level: i32, dir: f32, heavy: bool) {
        match self {
            Brain::Soldier(s) => {
                // Stagger gauge (`+0x174C`): hit levels above 4 wear it down.
                let mut heavy = heavy;
                if level > 4 {
                    s.stagger -= level;
                    if s.stagger <= 0 {
                        heavy = true;
                        s.stagger = crate::combat::STAGGER;
                    }
                }
                s.take_hit(damage, dir, heavy, false)
            }
            Brain::Gekko(g) => g.take_hit(damage, level, dir, heavy),
            Brain::Ray(r) => {
                r.take_hit(damage, "");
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
                g.action = em0030::action::CUT;
            }
            Brain::Ray(r) => {
                r.hp = 0;
                r.beam = None;
                r.action = ray::action::CUT;
            }
        }
    }

    pub fn found(&mut self) -> TickOut {
        let mut out = TickOut::default();
        match self {
            Brain::Soldier(s) => s.found(&mut out),
            Brain::Gekko(g) => g.found(&mut out),
            Brain::Ray(r) => r.caution = Caution::Battle,
        }
        out
    }

    /// Open to a Blade Mode cut through the body: stunned by a perfect
    /// parry, or at most 40 % of its hit points; a Gekko once a leg is off
    /// (*inferred*, see `docs/combat.md`).
    pub fn cut_ready(&self) -> bool {
        let low = self.hp() as f32 <= self.max_hp() as f32 * crate::combat::CUT_HP_RATIO;
        match self {
            Brain::Soldier(s) => s.stunned > 0.0 || low,
            Brain::Gekko(g) => g.legless() || g.stunned > 0.0 || low,
            // RAY is cut only by the scripted free cut (`crate::boss`).
            Brain::Ray(_) => false,
        }
    }
}
