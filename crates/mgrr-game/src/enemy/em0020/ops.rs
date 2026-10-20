//! Sam (`Em0020`): the engine calls his exe functions make, as a trait, and
//! his work fields (`this + offset`) as a typed struct. The ports in
//! `fx41.rs`, `setup3.rs`, `leap.rs`, `attacks.rs`, `finish2.rs` and
//! `battle2.rs` run over these, so they keep the exe's control flow (the
//! order of queries and calls) without the engine being built yet; Sam is
//! not reached in R-00 beyond his finish grab. Tests drive them with
//! [`Rec`], which records every call.
#![allow(dead_code, clippy::too_many_arguments)]

/// Sam's attached objects (`Em0020_*` parts, linked by `0x00430F60`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// `+0xF7C` `Em0020_FACE`.
    Face,
    /// `+0xF80` `Em0020_HAIR`.
    Hair,
    /// `+0xF84` `Em0020_SCABBARD`.
    Scabbard,
    /// `+0xF88` `Em0020_BLADE`.
    Blade,
    /// `Em0020_MASK` (not stored).
    Mask,
}

/// The four ground probes `+0x119C..+0x11A8` (`0x00907640` on each).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    P119c,
    P11a0,
    P11a4,
    P11a8,
}

/// Global flag set `DAT_01BEA060` bits used by Sam.
pub const GF_EVENT: u32 = 0x4200_0000;
pub const GF_2000000: u32 = 0x0200_0000;

/// Sam's work fields touched by the ported functions (named by offset).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Work {
    /// `+0x40` root position.
    pub v40: [f32; 4],
    /// `+0x50` position.
    pub pos: [f32; 4],
    /// `+0x90` rotation (x, yaw, z, w); `+0x94` is the yaw.
    pub rot: [f32; 4],
    /// `+0x61C` the action's step.
    pub step: u32,
    /// `+0x618` the requested / current action id.
    pub v618: u32,
    /// `+0x620` the sub-step (`0x00A8CAD0` / `0x00A8CCC0`).
    pub v620: u32,
    pub v928: f32,
    pub v1260: i32,
    pub v870: i32,
    pub v874: i32,
    /// `+0x894` the motion speed scale.
    pub v894: f32,
    pub v8a0: i32,
    pub v920: f32,
    pub v924: f32,
    pub v95c: i32,
    /// `+0x910` the frame delta.
    pub v910: f32,
    /// `+0xA20`, `+0xA24` (air flag / air time).
    pub va20: i32,
    pub va24: f32,
    /// `+0xA8C` the distance to Raiden.
    pub va8c: f32,
    pub vdc0: i32,
    pub vdc4: f32,
    pub vdd0: u32,
    pub vea0: u32,
    pub v1060: i32,
    pub v1064: u32,
    pub v1068: i32,
    pub v1070: [f32; 4],
    pub v1080: i32,
    pub v1084: u32,
    pub v108c: i32,
    pub v1098: u32,
    pub v10b4: i32,
    pub v10a0: i16,
    pub v10a4: f32,
    pub v10bc: i32,
    pub v10cc: i32,
    pub v10d8: i32,
    pub v10dc: f32,
    pub v10e0: f32,
    pub v10e4: f32,
    pub v10e8: i32,
    pub v10ec: i32,
    pub v1100: u32,
    pub v1104: u32,
    pub v1108: i32,
    pub v11e0: [f32; 4],
    pub v1200: i32,
    pub v1208: i32,
    pub v1214: i32,
    pub v1218: i32,
    pub v121c: i32,
    pub v1230: i32,
    pub v1240: [f32; 4],
    pub v1250: [f32; 4],
    pub v12b4: i32,
    pub v12b8: i32,
    pub v12bc: i32,
    pub v12c0: i32,
    pub v12c4: i32,
    pub v12cc: i32,
    pub v12d0: f32,
    pub v1370: i32,
    pub v1374: i32,
    pub v137c: f32,
    pub v1380: f32,
    pub v1384: i32,
    pub v1388: i32,
    pub v138c: i32,
    pub v1390: i32,
    pub v1394: i32,
    pub v1398: i32,
    pub v139c: i32,
    pub v13a0: f32,
    pub v13a4: i32,
    pub v13a8: i32,
    pub v13ac: i32,
    pub v1414: f32,
    /// `+0x1420..+0x142C`: the arc of the leaps (`0x00422440`).
    pub v1420: [f32; 4],
    /// `+0x1484` the dash speed (`0x00418220`).
    pub v1484: f32,
    pub v1480: f32,
    pub v14b0: i16,
    pub v14b2: i16,
    pub v14b8: i16,
    pub v14ba: i16,
    pub v14cc: i32,
    pub v14d0: f32,
    pub v14d4: f32,
    pub v14d8: f32,
    pub v14dc: f32,
    pub v14e0: i32,
    pub v14e4: i32,
    /// `+0x93C` the leap's last height step.
    pub v93c: f32,
    /// `+0x10F0` the leap's target point.
    pub v10f0: [f32; 4],
    pub v12c8: i32,
    /// `+0x11CC` the rush's reach distance, `+0x11D0` its root-motion rate.
    pub v11cc: f32,
    pub v11d0: f32,
    /// `+0xF98` the attached attack object is set.
    pub vf98: bool,
    pub vf90: i32,
    pub vf9c: i32,
    pub v4c0: u32,
    pub v1320: i32,
    pub v13e0: i32,
    pub v13f0: [f32; 4],
    pub v1404: f32,
    pub v1408: f32,
    pub v140c: f32,
    pub v1410: f32,
    pub v14a0: [f32; 4],
}

/// The engine calls. Each method names the exe function it stands for.
pub trait SamOps {
    // ---- stage / globals ----
    /// `DAT_018B9174 - 0xA00 < 0x100`: the phase is R-00's.
    fn in_r00(&self) -> bool;
    /// `DAT_018B9174` the phase id.
    fn phase(&self) -> u32;
    /// `DAT_018B925C == DAT_0163D100`: R-00's named sub-phase.
    fn in_named_subphase(&self) -> bool;
    fn global_flags(&self) -> u32;
    fn set_global_flags(&mut self, v: u32);
    /// `0x00DDE2A0(lo, hi)` integer draw.
    fn rand_i(&mut self, lo: i32, hi: i32) -> i32;
    /// `0x00DDE300(lo, hi)` float draw.
    fn rand_f(&mut self, lo: f32, hi: f32) -> f32;

    // ---- motion ----
    /// `0x00A8CAB0` the current action id.
    fn action(&self) -> u32;
    /// `0x00AA4080(unit, 0, blend, 1, flags, -1, 1)`.
    fn play(&mut self, unit: u32, blend: f32, flags: u32);
    /// `0x00AA4080` on an attached part (its own motion).
    fn play_part(&mut self, part: Part, unit: u32, blend: f32);
    /// `0x0041C730(unit, arg)`: the scabbard's unit.
    fn scabbard_unit(&mut self, unit: u32, arg: u32);
    /// `0x00A96070(0, 0x8000000, 1)`.
    fn set_layer_flag(&mut self);
    /// `0x00AC80A0(rate, 1)`.
    fn update(&mut self, rate: f32);
    /// `0x00A94CE0(0)`.
    fn finished(&self) -> bool;
    /// `0x00A959F0(0)` the motion's frame.
    fn frame(&self) -> i32;
    /// `0x00A8C760(n)` motion flag `n`.
    fn motion_flag(&self, n: u32) -> bool;
    /// `0x00A958C0` → `0x00A95E60` → part vt+0x64: the part's frame follows his.
    fn sync_part_frame(&mut self, part: Part);
    /// Whether the part object exists (`+0xF7C..+0xF88` and `0x00A7C8A0`).
    fn has_part(&self, part: Part) -> bool;
    /// Part vt call (`+0x1C` show, `+0x20` hide, `+0x48`, `+0x4C`, `+0x50`,
    /// `+0x54`, `+0x104`).
    fn part_vcall(&mut self, part: Part, vt: u32);
    /// `0x00A9E060(slot)` + `0x00A8C5F0(slot, parent, part, bone, sub)`:
    /// re-link a part; `on_scabbard` puts it on the scabbard object.
    fn relink(&mut self, part: Part, slot: u32, on_scabbard: bool, bone: u32, sub: u32);

    // ---- requests ----
    /// `0x00420B80(id, 0, 0, 0, 0)`.
    fn request(&mut self, id: u32);
    /// `0x00A8CAF0(id, 0, 0, 0)` / `0x00A8CB50(id)` (no request hook).
    fn request_direct(&mut self, id: u32);
    /// `0x0041BE30(id)` the dodge chooser's request.
    fn request_dodge(&mut self, id: u32);
    /// `0x00A8CBE0(id)`: whether `id` is queued.
    fn queued(&self, id: u32) -> bool;

    // ---- virtuals of Sam ----
    /// vt+0x1D4(on) the Zandatsu flag.
    fn set_zandatsu(&mut self, on: bool);
    /// vt+0x1D8() true while busy.
    fn vt_1d8(&mut self) -> bool;
    /// vt+0x1F8(0).
    fn vt_1f8(&mut self);
    /// vt+0x1FC() invulnerable.
    fn invulnerable(&mut self) -> bool;
    /// vt+0x220(v) gravity / fall speed.
    fn vt_220(&mut self, v: f32);
    /// vt+0x308(rate, min, max, 0) after `0x00A8E880(target)`: turn to Raiden.
    fn turn_to_raiden(&mut self, rate: f32, min: f32, max: f32);
    /// vt+0x30C(amount, 0) on Sam: his damage (`0x0042C560`).
    fn hurt_self(&mut self, amount: i32);
    /// vt+0x314() stop the voice.
    fn stop_voice(&mut self);
    /// vt+0x318().
    fn vt_318(&mut self);
    /// vt+0x320(h): on the ground within `h`.
    fn grounded(&mut self, h: f32) -> bool;
    /// vt+0x344(a, b, c).
    fn vt_344(&mut self, a: u32, b: u32, c: u32);
    /// vt+0x34C() the exec's end (`SetWait`).
    fn vt_34c(&mut self);
    /// vt+0x17C() his grab test.
    fn can_grab(&mut self) -> bool;

    // ---- Raiden (+0xA84) ----
    /// `+0xA84 != 0`.
    fn has_raiden(&self) -> bool;
    /// `+0xA84` and the RTTI cast to the player (`0x00DD6D80(DAT_01BE9DB8)`).
    fn raiden_is_player(&self) -> bool;
    /// Raiden's `+0x50`.
    fn raiden_pos(&self) -> [f32; 4];
    /// Raiden's `+0x40`.
    fn raiden_v40(&self) -> [f32; 4];
    /// `0x00A8E880(p)` + `0x00A8E9C0()`: the yaw toward a point.
    fn yaw_to(&self, p: [f32; 4]) -> f32;
    /// Raiden vt+0x30C(param, arg): a reaction handed to him.
    fn raiden_react(&mut self, param: i32, arg: i32);
    /// `0x00AC8520(n)` an integer battle parameter.
    fn param_i(&self, n: u32) -> i32;
    /// `0x00AC8570(n)` a float battle parameter.
    fn param_f(&self, n: u32) -> f32;
    /// `+0x754` vt+0x24(n) / vt+0x34(n): the difficulty table.
    fn table_i(&self, n: u32) -> i32;
    fn table_f(&self, n: u32) -> f32;
    /// `0x00FDBC60()` the scaled damage of the hit being handled.
    fn scaled_damage(&self) -> i32;
    /// `0x00A8EEA0()` hit points now.
    fn hp(&self) -> i32;
    /// `0x00A8EE30(n, 0)` hit points taken.
    fn take_hp(&mut self, n: i32);
    /// `0x00B7AB80(power, time)` camera shake on Raiden.
    fn shake(&mut self, power: f32, time: f32);
    /// `0x00A8E520()` Raiden holds the Zandatsu.
    fn zandatsu_held(&self) -> bool;

    // ---- datsu target (+0x1378) ----
    /// `0x00C51A30` the target slot is in use.
    fn datsu_registered(&self) -> bool;
    /// `0x00405140(model, 0x10, bone, 0, 0, size, rate, -1)` + `0x00418130`
    /// + `0x00C5ABE0` + `0x00C52AB0(id, 1)`.
    fn datsu_register(&mut self, bone: u32, size: f32, rate: f32);
    /// `0x00C52770(id, v)`.
    fn datsu_size(&mut self, v: f32);
    /// `0x00C52700(id, on)`.
    fn datsu_enable(&mut self, on: bool);

    // ---- probes, effects ----
    /// `0x00907640(slot, 0, zero)`.
    fn probe(&mut self, p: Probe) -> bool;
    /// `0x00AC45B0` / `0x00A7C8B0`: the player's position, if there is one.
    fn player_pos(&self) -> Option<[f32; 4]>;
    /// Raiden's `+0x1190` attachment is set.
    fn raiden_attachment(&self) -> bool;
    /// Raiden's vt+0x1FC() (he refuses a grab / hit).
    fn raiden_invulnerable(&self) -> bool;
    /// `DAT_01BEA090`.
    fn bea090(&self) -> u8;
    /// `0x00422440(+0x1420, from, to, a, b)`: build the leap's arc.
    fn arc_build(&mut self, from: [f32; 4], to: [f32; 4], a: f32, b: f32);
    /// `0x00A581B0(&out, speed, t)` on the arc `+0x1420`: the new `t` and point.
    fn arc_follow(&mut self, speed: f32, t: f32) -> (f32, [f32; 3]);
    /// `0x00A82090(name, id, 0)`: create a part object; true when made.
    fn spawn_part(&mut self, part: Part, name: &'static str, id: u32) -> bool;
    /// `0x0090B490(&hit, 0, 0, 0, from, to, 0x1E, name)`: a ground ray.
    fn ray(&mut self, from: [f32; 4], to: [f32; 4], name: &'static str) -> Option<[f32; 4]>;
    /// `DAT_01BEB8C0 + 0x1E4` × 57.29578: the camera's angle in degrees.
    fn cam_deg(&self) -> f32;
    /// The one-off engine calls.
    fn emit(&mut self, c: Call);
}

/// Who an event-camera target is (`0x00E03080` / `0x00E030A0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CamWho {
    /// `0x00A81330(0)` when set, else his model `+0x4F0`.
    SamModel,
    Part(Part),
    Raiden,
    RaidenAttachment,
}

/// One-off engine calls (side effects only).
#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    /// A call without arguments, by its address / name.
    Named(&'static str),
    /// `0x00A84780(target, on, on, 0, 0, 1.0)` on look-at node 0 / 1.
    LookAt { node: u8, target: [f32; 4], on: bool },
    /// `0x00AA4080(unit, 1, 0, 1, flags, 0, 1)`: a looping unit, no blend.
    PlayLoop { unit: u32, flags: u32 },
    /// `0x00A82790(model, set, 0)` + `0x00A82840(yaw+, yaw-, 0.1, 0.01 deg,
    /// 0.5 deg)` + `0x00A82870(pitch+, pitch-, ...)`.
    LookLimits { set: u32, yaw: (f32, f32), pitch: (f32, f32) },
    /// `0x00A12210(bone)` and its `+0xA2` |= bits.
    BoneFlag { bone: u32, bits: u16 },
    /// `0x00E03080` / `0x00E030A0`.
    CamTarget { who: CamWho, slot: u32 },
    /// Raiden-side virtual `+0x150(0x20, model)`.
    RaidenVt150,
    /// `+0x7B0` event voice vt+`vt`(arg).
    EventVoice { vt: u32, arg: u32 },
    /// The attack description (kind 100, 0xF, 0x96, 2) and attack object
    /// `0x00D7DEA0(10)` on `bone` (−1 = the model), sizes `a` / `b`
    /// (`+0x594` / `+0x590`), offset; stored in `+0xF98`.
    AttackObject { bone: i32, a: f32, b: f32, offset: [f32; 3], name: Option<&'static str> },
    /// `0x00C593A0(model, -1, offset, r, h, kind, sub)`, push (`+0x40`, `+0x44`).
    ShockWave { offset: [f32; 3], r: f32, h: f32, kind: u32, sub: u32, push: (f32, f32) },
    /// `0x004206E0(offset, aim)`: one slash wave.
    SlashWave { offset: [f32; 4], aim: [f32; 4] },
    /// `0x00B85350(90, 0.01, 0.01, 1, 1, 0.1)`: Raiden's slow.
    RaidenSlow,
    /// `0x00CBC8F0(button, 1)`: a button prompt.
    Prompt(u32),
    /// `0x00E02CF0(this, est, pos)`: a hit effect.
    Effect { est: u32, pos: [f32; 4] },
    /// `0x004039A0(id, this, 0)` + `0x00E021C0` + `0x00E00B40(0x20020)` +
    /// `0x00A8C930`: a helper call (camera / effect set `id`).
    Helper(u32),
    /// `0x00A8C9B0(0, 6, 2.0, 1.0)`: the QTE camera released.
    CamRelease,
    /// `0x0090B490(.., 0x1E, "em0020_foot")` ground ray under a foot bone,
    /// then `0x00A8C930` at the hit.
    Foot { bone: u32 },
    /// `0x009C4B00(n)` an event flag.
    EventFlag(u32),
    /// `0x0041F670(n)`: the dodge.
    Dodge(u32),
    /// `0x004161B0` + `0x00A9DAC0(+0xF98)`: the attack object freed.
    FreeAttackObject,
}

/// Test recorder: queries answered from fields, calls logged.
#[cfg(test)]
#[derive(Default)]
pub struct Rec {
    pub log: Vec<String>,
    pub r00: bool,
    pub named: bool,
    pub phase: u32,
    pub gflags: u32,
    pub rand_i: Vec<i32>,
    pub rand_f: Vec<f32>,
    pub action: u32,
    pub finished: bool,
    pub frame: i32,
    pub flags: Vec<u32>,
    pub parts: bool,
    pub raiden: bool,
    pub raiden_pos: [f32; 4],
    pub yaw: f32,
    pub grounded: bool,
    pub invulnerable: bool,
    pub busy: bool,
    pub grab: bool,
    pub hp: i32,
    pub scaled: i32,
    pub held: bool,
    pub registered: bool,
    pub probes: [bool; 4],
    pub queued: bool,
}

#[cfg(test)]
impl Rec {
    pub fn has(&self, s: &str) -> bool {
        self.log.iter().any(|l| l == s)
    }
    fn l(&mut self, s: String) {
        self.log.push(s);
    }
}

#[cfg(test)]
impl SamOps for Rec {
    fn in_r00(&self) -> bool { self.r00 }
    fn phase(&self) -> u32 { self.phase }
    fn in_named_subphase(&self) -> bool { self.named }
    fn global_flags(&self) -> u32 { self.gflags }
    fn set_global_flags(&mut self, v: u32) { self.gflags = v; }
    fn rand_i(&mut self, lo: i32, _hi: i32) -> i32 { if self.rand_i.is_empty() { lo } else { self.rand_i.remove(0) } }
    fn rand_f(&mut self, lo: f32, _hi: f32) -> f32 { if self.rand_f.is_empty() { lo } else { self.rand_f.remove(0) } }
    fn action(&self) -> u32 { self.action }
    fn play(&mut self, unit: u32, blend: f32, flags: u32) { self.l(format!("play {unit:#x} {blend} {flags:#x}")); }
    fn play_part(&mut self, part: Part, unit: u32, _blend: f32) { self.l(format!("part {part:?} {unit:#x}")); }
    fn scabbard_unit(&mut self, unit: u32, arg: u32) { self.l(format!("scabbard {unit:#x} {arg}")); }
    fn set_layer_flag(&mut self) { self.l("flag".into()); }
    fn update(&mut self, rate: f32) { self.l(format!("update {rate}")); }
    fn finished(&self) -> bool { self.finished }
    fn frame(&self) -> i32 { self.frame }
    fn motion_flag(&self, n: u32) -> bool { self.flags.contains(&n) }
    fn sync_part_frame(&mut self, part: Part) { self.l(format!("sync {part:?}")); }
    fn has_part(&self, _part: Part) -> bool { self.parts }
    fn part_vcall(&mut self, part: Part, vt: u32) { self.l(format!("pvt {part:?} {vt:#x}")); }
    fn relink(&mut self, part: Part, slot: u32, on_scabbard: bool, bone: u32, sub: u32) {
        self.l(format!("relink {part:?} {slot:#x} {on_scabbard} {bone:#x} {sub:#x}"));
    }
    fn request(&mut self, id: u32) { self.l(format!("req {id:#x}")); }
    fn request_direct(&mut self, id: u32) { self.l(format!("reqd {id:#x}")); }
    fn request_dodge(&mut self, id: u32) { self.l(format!("dodge {id:#x}")); }
    fn queued(&self, _id: u32) -> bool { self.queued }
    fn set_zandatsu(&mut self, on: bool) { self.l(format!("zan {on}")); }
    fn vt_1d8(&mut self) -> bool { self.busy }
    fn vt_1f8(&mut self) { self.l("1f8".into()); }
    fn invulnerable(&mut self) -> bool { self.invulnerable }
    fn vt_220(&mut self, v: f32) { self.l(format!("220 {v}")); }
    fn turn_to_raiden(&mut self, rate: f32, _min: f32, max: f32) { self.l(format!("turn {rate} {max}")); }
    fn hurt_self(&mut self, amount: i32) { self.l(format!("hurt {amount}")); }
    fn stop_voice(&mut self) { self.l("voice".into()); }
    fn vt_318(&mut self) { self.l("318".into()); }
    fn grounded(&mut self, _h: f32) -> bool { self.grounded }
    fn vt_344(&mut self, a: u32, b: u32, c: u32) { self.l(format!("344 {a} {b} {c}")); }
    fn vt_34c(&mut self) { self.l("34c".into()); }
    fn can_grab(&mut self) -> bool { self.grab }
    fn has_raiden(&self) -> bool { self.raiden }
    fn raiden_is_player(&self) -> bool { self.raiden }
    fn raiden_pos(&self) -> [f32; 4] { self.raiden_pos }
    fn raiden_v40(&self) -> [f32; 4] { self.raiden_pos }
    fn yaw_to(&self, _p: [f32; 4]) -> f32 { self.yaw }
    fn raiden_react(&mut self, param: i32, arg: i32) { self.l(format!("react {param} {arg}")); }
    fn param_i(&self, n: u32) -> i32 { n as i32 }
    fn param_f(&self, n: u32) -> f32 { n as f32 }
    fn table_i(&self, n: u32) -> i32 { n as i32 }
    fn table_f(&self, n: u32) -> f32 { n as f32 }
    fn scaled_damage(&self) -> i32 { self.scaled }
    fn hp(&self) -> i32 { self.hp }
    fn take_hp(&mut self, n: i32) { self.hp -= n; self.l(format!("take {n}")); }
    fn shake(&mut self, power: f32, time: f32) { self.l(format!("shake {power} {time}")); }
    fn zandatsu_held(&self) -> bool { self.held }
    fn datsu_registered(&self) -> bool { self.registered }
    fn datsu_register(&mut self, bone: u32, size: f32, rate: f32) { self.l(format!("datsu {bone:#x} {size} {rate}")); }
    fn datsu_size(&mut self, v: f32) { self.l(format!("dsize {v}")); }
    fn datsu_enable(&mut self, on: bool) { self.l(format!("den {on}")); }
    fn probe(&mut self, p: Probe) -> bool {
        let i = p as usize;
        self.l(format!("probe {i}"));
        self.probes[i]
    }
    fn player_pos(&self) -> Option<[f32; 4]> { if self.raiden { Some(self.raiden_pos) } else { None } }
    fn raiden_attachment(&self) -> bool { self.parts }
    fn raiden_invulnerable(&self) -> bool { self.invulnerable }
    fn bea090(&self) -> u8 { 0 }
    fn arc_build(&mut self, _from: [f32; 4], _to: [f32; 4], a: f32, b: f32) { self.l(format!("arc {a} {b}")); }
    fn arc_follow(&mut self, speed: f32, t: f32) -> (f32, [f32; 3]) { (t + speed, [0.0, 1.0, 0.0]) }
    fn emit(&mut self, c: Call) { self.l(format!("{c:?}")); }
    fn ray(&mut self, _from: [f32; 4], _to: [f32; 4], name: &'static str) -> Option<[f32; 4]> { self.l(format!("ray {name}")); if self.grounded { Some([0.0; 4]) } else { None } }
    fn cam_deg(&self) -> f32 { self.yaw }
    fn spawn_part(&mut self, part: Part, name: &'static str, id: u32) -> bool { self.l(format!("spawn {part:?} {name} {id:#x}")); self.parts }
}
