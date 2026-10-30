//! The aerial attack `0x5E` hosted on the Controller: the behaviour
//! `0x00B99D60` (`player/aerial_attack_5e.rs`) and its input `0x00C096E0`
//! (`RaidenWork::aerial_5e`).
//!
//! Field map (the same as the dive `0x5D`'s): `+0x890..+0x898` is
//! `air.vel` (the integrator `0x00B7ADE0`'s velocity), `+0x1020..+0x1028`
//! `homing` (`+0x1024` the fall the phase-3 dive adds −0.03 r a frame to),
//! `+0x910` the player rate, `+0x920` `air_attack.lift`, `+0x924`
//! `air.rise_left`, `+0x61C` `air_attack.step`, `+0x2620` / `+0x2654`
//! `air_attack.light_next` / `.flags`, `+0xB74` `!drawn`, `+0x90` / `+0x94`
//! `pitch` / `yaw`, `+0x8A0` `air.landed`, `+0x27D0` `hit_word`. The
//! phase-3 push `+0xBE0` (added to the swept position `+0x50`) is moved
//! with the proxy (`air.push_step`).
//!
//! `0x00B94790` (called every phase) only touches the `+0x118C` object's
//! `+0x280` bits, the motion rates of `0x00B87970` and the motion
//! bookkeeping `0x00AA36F0` (`raiden_pad::RaidenWork::sound_bits`): nothing
//! of the body, so it has no part here.

use super::*;
use crate::player::aerial_attack_5e::{self as a5e, AerialEngine, AerialState};

/// What the behaviour asked for that needs the pad (applied after it).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Leave {
    /// `vtable +0x388(0)` (`0x00B87BD0`).
    Idle,
    /// `0x00A8CAF0(0xB)`.
    Fall,
}

struct Host<'a> {
    c: &'a mut Controller,
    f0: u32,
    leave: Option<Leave>,
}

impl AerialEngine for Host<'_> {
    // The proxy switch `+0x884` / `+0x764`.`+0x104` (`0x00AC0C90` /
    // `0x00AC0CC0`) is not modelled, as for `0x5D`.
    fn vt_314(&mut self) {}
    fn vt_318(&mut self) {}
    /// `0x00A8C760(id)`: the playing unit's flag word 0 bit `id`.
    fn button(&mut self, id: u32) -> bool {
        id < 32 && self.f0 >> id & 1 != 0
    }
    // `+0x1404` = 1 and the held object's `0x00C11F90`: the held object
    // (`+0x1370` cast to `DAT_01BE9F20`) is not modelled.
    fn b884c0(&mut self) {}
    /// The held target (`+0x1370`): the combat target, as for `0x5D`.
    fn held_target_pos(&mut self) -> Option<[f32; 4]> {
        self.c.combat.target.map(|t| [t.x, t.y, t.z, 1.0])
    }
    /// `0x00A984B0` with speed 1 and the cap pi: the yaw snaps to `face`.
    fn vt_308(&mut self, _yaw: f32, face: f32, _a: f32, _b: f32, _c: f32, _d: u32) -> f32 {
        face
    }
    fn play_unit(&mut self, unit: u32, blend: f32) {
        self.c.play_id_fade(unit, blend * FRAMES_PER_SECOND);
    }
    // `Targeting::choose_attack_target` runs as the act starts (`combat.rs`).
    fn b86010(&mut self, _a: u32) {}
    // The attack-start reset `0x00B94FC0`: as for `0x5D`, not run here.
    fn b94fc0(&mut self) {}
    fn frame(&mut self) -> i32 {
        self.c.player.cur.as_ref().map_or(0.0, |t| t.frame) as i32
    }
    /// `0x00B7B200`, the linked object: not modelled (as `air_attack_choice`).
    fn has_target(&mut self) -> bool {
        false
    }
    /// `0x00B7B230`: the aim point (`0x00C15010` of the target, as the
    /// attack homing reads it).
    fn target_pos(&mut self) -> [f32; 4] {
        let t = self.c.combat.target.unwrap_or(self.c.body.pos);
        [t.x, t.y, t.z, 1.0]
    }
    fn angles(&mut self, t: [f32; 4], pos: [f32; 4]) -> (f32, f32) {
        let d = Vec3::new(t[0] - pos[0], t[1] - pos[1], t[2] - pos[2]);
        (d.y.atan2(d.x.hypot(d.z)), d.x.atan2(d.z))
    }
    fn b94790(&mut self) {}
    fn a92f90(&mut self) {}
    fn motion_end(&mut self) -> bool {
        self.c.player.finished()
    }
    fn transform(&mut self, v: [f32; 4], inverse: bool) -> [f32; 4] {
        let r = self.c.body_rotation();
        let v3 = Vec3::new(v[0], v[1], v[2]);
        let o = if inverse { r.inverse() * (v3 - self.c.body.pos) } else { r * v3 };
        [o.x, o.y, o.z, 0.0]
    }
    fn vt_324(&mut self) -> bool {
        self.c.air.landed
    }
    fn vt_388(&mut self) {
        self.leave.get_or_insert(Leave::Idle);
    }
    // `0x0041CC40(0)` on the `+0x118C` object: not modelled.
    fn c41cc40(&mut self) {}
    fn change_action(&mut self, id: u32) {
        debug_assert_eq!(id, 0xB);
        self.leave.get_or_insert(Leave::Fall);
    }
    fn ease(&mut self, cur: f32, goal: f32, rate: f32, min: f32, max: f32) -> f32 {
        crate::behaviour_utils::angle_step(cur, goal, rate, min, max).0
    }
}

impl Controller {
    /// One frame of the aerial `0x5E` (`0x00B99D60`) on the Controller's
    /// fields; then its input `0x00C096E0`.
    pub(super) fn aerial_5e_tick(&mut self, pad: &PadState, cam_yaw: f32) {
        let (f0, _) = self.player.flags();
        let p = self.body.pos;
        let mut s = AerialState {
            pos: [p.x, p.y, p.z, 1.0],
            pitch: self.pitch,
            yaw: self.yaw,
            phase: self.air_attack.step,
            v890: self.air.vel.x,
            v894: self.air.vel.y,
            v898: self.air.vel.z,
            face_yaw: self.air_attack.face_yaw,
            dt: self.player_rate(),
            dive_timer: self.air_attack.lift,
            v924: self.air.rise_left,
            vb74: u32::from(!self.drawn),
            fall: self.homing.y,
            count_2620: self.air_attack.light_next,
            flags_2654: self.air_attack.flags,
            v27d0: self.hit_word,
            ..Default::default()
        };
        let leave = {
            let mut h = Host { c: self, f0, leave: None };
            a5e::update(&mut h, &mut s);
            h.leave
        };
        self.pitch = s.pitch;
        self.yaw = s.yaw;
        self.air_attack.step = s.phase;
        self.air.vel = Vec3::new(s.v890, s.v894, s.v898);
        self.air_attack.face_yaw = s.face_yaw;
        self.air_attack.lift = s.dive_timer;
        self.air.rise_left = s.v924;
        self.drawn = s.vb74 == 0;
        self.homing.y = s.fall;
        self.air.push_step = Vec3::new(s.vel[0], s.vel[1], s.vel[2]);
        self.air_attack.light_next = s.count_2620;
        self.air_attack.flags = s.flags_2654;
        self.hit_word = s.v27d0;
        match leave {
            Some(Leave::Idle) => return self.enter(Act::Idle, pad, cam_yaw),
            Some(Leave::Fall) => return self.enter(Act::Fall { ninja: false }, pad, cam_yaw),
            None => {}
        }
        if self.exe_action_input(super::exe_inputs::ExeInput::Aerial5E, self.air_attack.step, pad, cam_yaw) && self.act == Act::Blade {
            // `0x00C096E0`: `+0x90` = 0 before `0x00B7E090(0)`.
            self.pitch = 0.0;
        }
    }
}
