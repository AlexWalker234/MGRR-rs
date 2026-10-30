//! Raiden's skill gates, the costume-8/9 test and small tables of the
//! `0x00B865A0..0x00B88E20` range (`docs/re/functions.md`, raiden pass).
//! Pure functions over the values the exe reads from the player manager
//! (`0x00C13920`: vt+0x68 mode, vt+0x6c costume, vt+0x58 value, vt+0xac skill
//! test) and `Pl0000` fields. Engine handle, bone, effect and sound work of
//! the same range is not modelled and stays documented.

use bevy::prelude::Vec3;

use super::controller::wrap_angle;
use crate::camera_core::{transform_normal, Mat};

/// The manager state the gates read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gate {
    /// Manager vt+0x68.
    pub mode: i32,
    /// `Pl0000 +0x1400`.
    pub v1400: bool,
}

impl Gate {
    /// Mode 5 with `+0x1400` set shuts the gate.
    fn shut(&self) -> bool {
        self.mode == 5 && self.v1400
    }

    /// Original: 0x00B868A0 (Raiden: skill 1 gate)
    pub fn skill1(&self, has: impl Fn(u32) -> bool) -> bool {
        !self.shut() && has(1)
    }

    /// Original: 0x00B868E0 (Raiden: skill 2 gate)
    pub fn skill2(&self, has: impl Fn(u32) -> bool) -> bool {
        !self.shut() && has(2)
    }

    /// Original: 0x00B86920 (Raiden: skill 4 / 0x40 gate) -- mode 2 asks
    /// for 0x40, any other mode for 4.
    pub fn skill_4_40(&self, has: impl Fn(u32) -> bool) -> bool {
        !self.shut() && has(if self.mode == 2 { 0x40 } else { 4 })
    }

    /// Original: 0x00B86980 (Raiden: skill 8 / 0x80 gate) -- mode 2 asks
    /// for 0x80, any other mode for 8.
    pub fn skill_8_80(&self, has: impl Fn(u32) -> bool) -> bool {
        !self.shut() && has(if self.mode == 2 { 0x80 } else { 8 })
    }

    /// Original: 0x00B86A20 (Raiden: skill 0x20 / 0x100 gate) -- mode 2
    /// asks for 0x100; otherwise 0x20, unless mode 5 with `+0x1400`.
    pub fn skill_20_100(&self, has: impl Fn(u32) -> bool) -> bool {
        if self.mode == 2 {
            has(0x100)
        } else {
            has(0x20) && !self.shut()
        }
    }

    /// Original: 0x00B86A90 (Raiden: skill 0x2000 gate) -- only in modes 0 and
    /// 5. The listing (`0x00B86AB3` `CMP EAX,5` / `JZ` to the skill test) passes
    /// mode 5 whatever `+0x1400`; the `+0x1400` test sits behind a third read of
    /// the mode that is 5 only when the mode changed between the reads.
    pub fn skill_2000(&self, has: impl Fn(u32) -> bool) -> bool {
        (self.mode == 0 || self.mode == 5) && has(0x2000)
    }
}

/// Original: 0x00B87070 (Raiden: can act) -- `flag_1fc` / `flag_230` are
/// vt+0x1FC / vt+0x230 (both must be clear); `+0x7CC` set with the
/// `0x00D82980(0x20)` test true blocks; the action must not be 0x13.
pub fn can_act(flag_1fc: bool, flag_230: bool, v7cc: bool, test_20: bool, action: i32) -> bool {
    if flag_1fc || flag_230 {
        return false;
    }
    if v7cc && test_20 {
        return false;
    }
    action != 0x13
}

/// Original: 0x00B870C0 (Raiden: can act, not in the 0xC9..0xD6 states) --
/// `flag_230` (vt+0x230) and `0x00B7E4C0` must be clear.
pub fn can_act_free(flag_230: bool, b7e4c0: bool, action: i32) -> bool {
    !matches!(action, 0xC9 | 0xCA | 0xCB | 0xD5 | 0xD6) && !flag_230 && !b7e4c0 && action != 0x13
}

/// Original: 0x00B876D0 (Raiden: costume 8/9 special) -- `bit` is
/// `DAT_01BEA090` byte 3 bit 0 (set: false); `hash_owned` is `0x0094E5E0` of
/// [`costume_special_hash`] and `count_nonzero` is `0x00949770 != 0`.
pub fn costume_special(bit: bool, costume: i32, dat_1bea010: u32, hash_owned: bool, count_nonzero: bool) -> bool {
    if bit || (costume != 9 && costume != 8) {
        return false;
    }
    if dat_1bea010 & 0x8000_0003 == 1 {
        return true;
    }
    hash_owned && count_nonzero
}

/// The item hash `0x00B876D0` asks `0x0094E5E0` about.
pub fn costume_special_hash(costume: i32) -> u32 {
    if costume == 9 { 0x4B21_1EB7 } else { 0x2A56_86E6 }
}

/// Original: 0x00B87840 (Raiden: take life) -- with cells present, the life
/// goes down by `n`; the no-death flag (`DAT_01BEA094 & 0x4000`) keeps 1,
/// and it never drops below 0.
pub fn take_life(life: &mut i32, cell_count: i32, n: i32, no_death: bool) {
    if cell_count == 0 {
        return;
    }
    *life -= n;
    if no_death && *life < 2 {
        *life = 1;
    }
    if *life < 0 {
        *life = 0;
    }
}

/// Original: 0x00B88550 (Raiden: manager value is 4 or 8) -- vt+0x58.
pub fn manager58_is_4_or_8(v: i32) -> bool {
    v == 4 || v == 8
}

/// Original: 0x00B87970 (the sound pitch part) -- the pitch the exe passes
/// to `0x00E36720(0, pitch)` for the manager value vt+0x58; skipped when the
/// gate is shut (mode 5 with `+0x1400`). The sound calls themselves are not
/// modelled.
pub fn voice_pitch(gate: Gate, manager58: i32) -> Option<f32> {
    if gate.shut() {
        return None;
    }
    match manager58 {
        3 => Some(0.9),
        7 => Some(1.15),
        5 | 6 => Some(1.1),
        _ => None,
    }
}

/// Sheath bone offsets `0x00B887D0` writes into bone 6's `+0x30..` (position)
/// and `+0x20..` (rotation, radians), by costume (vt+0x6c).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SheathOffset {
    pub pos: [f32; 3],
    pub rot: [f32; 3],
}

/// Original: 0x00B887D0 (Raiden: sheath offsets)
pub fn sheath_offset(costume: u32) -> SheathOffset {
    match costume {
        1 => SheathOffset { pos: [-0.027, -0.003, -0.017], rot: [1.3962634, 0.43633232, -0.08726646] },
        2 | 3 => SheathOffset { pos: [-0.009, 0.0, 0.01], rot: [1.7453293, 0.7853982, 0.0] },
        4 => SheathOffset { pos: [-0.01, -0.005, -0.007], rot: [1.3962634, 0.43633232, 0.0] },
        7 => SheathOffset { pos: [0.07, -0.09, 0.024], rot: [-1.9198622, -1.0471976, 1.2217305] },
        _ => SheathOffset::default(),
    }
}

/// Original: 0x00B88710 (the bone-0x710 offset part) -- position written at
/// `+0x50..` and rotation at `+0x90..` of bone 0x710.
pub const BONE_710_POS: [f32; 3] = [0.03664, -0.00781, -0.2008];
pub const BONE_710_ROT: [f32; 3] = [0.0, 0.0, 0.0];

/// `DAT_016492A4`: the squared yaw `0x00B865A0` needs the target to be off by.
pub const OFF_SIDE_MIN_SQ: f32 = 0.7615436;

/// Original: 0x00B865A0 (Raiden: target off to the side) -- `found` is the
/// handle `0x00B85BE0(arg == 0)` returns, `target` the `(x, z)` that
/// `0x00C15010` fills, `(x, z, yaw)` the player's `+0x40 / +0x48 / +0x94`.
/// The handle comes back only when the wrapped yaw to the target, squared,
/// is at least [`OFF_SIDE_MIN_SQ`].
#[allow(dead_code)] // tested pure port; 0x00B85BE0 / 0x00C15010 are not modelled
pub fn off_side_target<T>(found: Option<T>, target: (f32, f32), x: f32, z: f32, yaw: f32) -> Option<T> {
    let found = found?;
    let d = wrap_angle((target.0 - x).atan2(target.1 - z) - yaw);
    (d * d >= OFF_SIDE_MIN_SQ).then_some(found)
}

/// Original: 0x00B866C0 / 0x00B866E0 (Raiden: entry list hooks) -- after
/// `0x00A92550` / `0x00A92520`, the exe goes on to `0x00B849E0` /
/// `0x00B84980` only when `+0x7C4` is set.
#[allow(dead_code)] // tested pure port; the list calls themselves are not modelled
pub fn entry_list_follows(v7c4: u32) -> bool {
    v7c4 != 0
}

/// The tint state `0x00B87120` / `0x00B87260` keep at `+0x730..+0x750`. The
/// values are opaque 32-bit words handed on to `0x00E04A00(b, a, 0)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ColourSet {
    /// `+0x4F0`: the model; nothing happens without it.
    pub model: bool,
    /// `+0x730`: the current `a`.
    pub a: u32,
    /// `+0x734` / `+0x738`: frames left and the pending `b`.
    pub frames: i32,
    pub b: u32,
    /// `+0x73C` / `+0x740` / `+0x744`: the first delayed set.
    pub t1: i32,
    pub a1: u32,
    pub b1: u32,
    /// `+0x748` / `+0x74C` / `+0x750`: the second delayed set.
    pub t2: i32,
    pub a2: u32,
    pub b2: u32,
}

/// Counts a positive int timer down; true when it just reached zero.
fn count_down(t: &mut i32) -> bool {
    if *t > 0 {
        *t -= 1;
        *t < 1
    } else {
        false
    }
}

impl ColourSet {
    /// Original: 0x00B87120 (Raiden: set tint) -- with `frames` the set is
    /// deferred to [`Self::tick`]; otherwise it applies now and `(b, a)` is
    /// returned (the exe sends it to the model, the handle and the two
    /// attached bodies). Raiden's vtable `+0x214`: the Blade Mode slashes'
    /// per-cut speed set (`blade_states::CutStopParams`, retail `(3, 0.01, 0)`:
    /// speed 0.01 over 3 frames, applied now).
    pub fn set(&mut self, a: u32, b: u32, frames: i32) -> Option<(u32, u32)> {
        if !self.model {
            return None;
        }
        if frames != 0 {
            self.frames = frames;
            self.b = b;
            self.a = a;
            return None;
        }
        self.frames = 0;
        Some((b, a))
    }

    /// Original: 0x00B87260 (Raiden: tint timers) -- each of the three int
    /// timers that is positive counts down; on reaching zero the first two
    /// store their `a` in `+0x730` and every one applies its `(b, a)`, in
    /// that order. Raiden's vtable `+0x218` (`Pl0000::vftable` `0x0169C8EC`
    /// slot `0x0169CB04`), called every frame by the object update
    /// `0x00ABB300` right after its vtable `+0x3C0` call (`0x00ABB31D`).
    pub fn tick(&mut self) -> Vec<(u32, u32)> {
        let mut out = Vec::new();
        if !self.model {
            return out;
        }
        if count_down(&mut self.t1) {
            self.a = self.a1;
            out.push((self.b1, self.a1));
        }
        if count_down(&mut self.t2) {
            self.a = self.a2;
            out.push((self.b2, self.a2));
        }
        if count_down(&mut self.frames) {
            out.push((self.b, self.a));
        }
        out
    }
}

impl ColourSet {
    /// Original: 0x00ABB300 (the `+0x730` part, right after its vtable
    /// `+0x218` call) -- with no deferred set pending (`+0x734` <= 0) a
    /// positive `+0x730` counts down by one (`0x00ABB329..0x00ABB33C`).
    pub fn count_in(&mut self) {
        if self.frames <= 0 && (self.a as i32) > 0 {
            self.a = (self.a as i32 - 1) as u32;
        }
    }
}

/// Original: 0x00B87BD0 (Raiden: back to idle) -- after `0x00B7FA30(0)` and
/// `+0x26E0 = 0` the exe requests action 0, then action 1 as well when
/// `0x00A8D9D0` is true, and finally calls vt+0x39C.
#[allow(dead_code)] // tested pure port; the vt+0x39C / 0x00B7FA30 calls are not modelled
pub fn idle_actions(a8d9d0: bool) -> &'static [i32] {
    if a8d9d0 { &[0, 1] } else { &[0] }
}

/// Original: 0x00B87DF0 (the angle part) -- `(dx, dz)` is the target minus
/// the player after both went through the `+0xF0` matrix; true when the
/// wrapped yaw off `yaw`, squared, is at most `limit` squared.
pub fn within_yaw(dx: f32, dz: f32, yaw: f32, limit: f32) -> bool {
    let d = wrap_angle(dx.atan2(dz) - yaw);
    d * d <= limit * limit
}

/// `v * M` with the translation row (the full point transform).
fn transform_point(v: Vec3, m: &Mat) -> Vec3 {
    transform_normal(v, m) + Vec3::new(m[12], m[13], m[14])
}

/// Original: 0x00B87DF0 (Raiden: target within yaw) -- `target` the
/// resolved handle's `+0x40`, `own` the player's `+0x50`, `m` the `+0xF0`
/// matrix. A missing handle is false.
#[allow(dead_code)] // tested pure port; the parry caller has no +0xF0 matrix and uses within_yaw
pub fn target_within_yaw(target: Option<Vec3>, own: Vec3, m: &Mat, yaw: f32, limit: f32) -> bool {
    let Some(t) = target else { return false };
    let d = transform_point(t, m) - transform_point(own, m);
    within_yaw(d.x, d.z, yaw, limit)
}

/// The bones `0x00B87F20` / `0x00B87FF0` pin, in slot order (slot `i` is
/// stored at `+0x2330 + 0x10 * i` and flagged at `+0x2370 + 4 * i`).
pub const PIN_BONES: [u32; 4] = [0x91, 0xD1, 0x12, 0x16];

/// The slot order `0x00B87FF0` applies them in: bones 0x12, 0x16, 0x91,
/// 0xD1 (`0x00B88000`, `0x00B880F6`, `0x00B881ED`, `0x00B882E4`).
pub const PIN_APPLY_ORDER: [usize; 4] = [2, 3, 0, 1];

/// The four pinned bone positions and their enable flags.
///
/// The flags `+0x2370..+0x237C` are never raised in the exe: the only stores
/// (instruction search over `0x00400000..0x01500000`) are the zeroing in the
/// constructors `0x00AC2180` / `0x00C02660` and at the end of `0x00B87FF0`,
/// so the pin is never applied in retail and the port's flags stay false.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BonePins {
    pub stored: [[f32; 4]; 4],
    pub flags: [bool; 4],
}

impl BonePins {
    /// Original: 0x00B87F20 (Raiden: store bone pins) -- copies the world
    /// position (`+0x40..+0x4C`) of each found bone (`0x00A12210`).
    #[allow(dead_code)] // tested pure port; the flags it serves are never raised (see BonePins)
    pub fn store(&mut self, bone: impl Fn(u32) -> Option<[f32; 4]>) {
        for (slot, id) in PIN_BONES.iter().enumerate() {
            if let Some(p) = bone(*id) {
                self.stored[slot] = p;
            }
        }
    }

    /// Original: 0x00B87FF0 (Raiden: apply bone pins) -- in the order of
    /// [`PIN_APPLY_ORDER`], for each found (`0x00A12210`), flagged bone the
    /// drift `d = stored - bone` (all four words) has its xyz rotated by
    /// `m_f0` (`D3DXVec3TransformNormal`), the `m_f0` translation x / z added
    /// and y set to 0, then rotated by `m_b0` and its translation added;
    /// that vector goes onto `pos` (`+0x50..+0x58`), `d.w` onto `w`
    /// (`+0x5C`), and `(vector, d.w)` is handed to `0x00A12310` (=
    /// `0x00A07870`), returned here in call order. All flags clear afterwards.
    #[allow(dead_code)] // tested pure port; called by 0x00ABB300 / 0x00C064C0, but the flags are never raised in the exe
    pub fn pin(&mut self, pos: &mut Vec3, w: &mut f32, bone: impl Fn(u32) -> Option<[f32; 4]>, m_f0: &Mat, m_b0: &Mat) -> Vec<[f32; 4]> {
        let mut out = Vec::new();
        for slot in PIN_APPLY_ORDER {
            let Some(b) = bone(PIN_BONES[slot]) else { continue };
            if !self.flags[slot] {
                continue;
            }
            let s = self.stored[slot];
            let drift = Vec3::new(s[0] - b[0], s[1] - b[1], s[2] - b[2]);
            let mut a = transform_point(drift, m_f0);
            a.y = 0.0;
            let v = transform_point(a, m_b0);
            *pos += v;
            let dw = s[3] - b[3];
            *w += dw;
            out.push([v.x, v.y, v.z, dw]);
        }
        self.flags = [false; 4];
        out
    }
}

/// Original: 0x00B88400 (Raiden: mode-2 cue) -- with the handle resolved and
/// the manager mode 2 the exe calls `0x00A9E290(&DAT_0163B5F4, 0, 0, 1.0, 0,
/// -1.0, 1.0)`.
#[allow(dead_code)] // tested pure port; 0x00A9E290 is not modelled
pub fn mode2_cue(resolved: bool, mode: i32) -> bool {
    resolved && mode == 2
}

/// Original: 0x00B88480 (Raiden: typed handle) -- the resolved handle is kept
/// only when its vt+4 type test (`DAT_01BE9F20`, `0x00DD6D80`) passes.
#[allow(dead_code)] // tested pure port; the type test is not modelled
pub fn typed_handle<T>(resolved: Option<T>, is_type: bool) -> Option<T> {
    resolved.filter(|_| is_type)
}

/// The objects `0x00B88960` hands to `0x00E03080`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachTarget {
    Model,
    Weapon,
    Body,
}

/// Original: 0x00B88960 (Raiden: attach layers) -- the `(object, layer)`
/// pairs `0x00E03080` gets in order: the model 0, the weapon 1, the attached
/// body (`+0x4F0`) 2; each later step redoes the earlier ones.
#[allow(dead_code)] // tested pure port; 0x00E00900 / 0x00E03080 are not modelled
pub fn attach_layers(weapon: bool, body: bool) -> Vec<(AttachTarget, u32)> {
    use AttachTarget::*;
    let mut out = vec![(Model, 0)];
    if weapon {
        out.extend([(Model, 0), (Weapon, 1)]);
    }
    if body {
        out.push((Model, 0));
        if weapon {
            out.push((Weapon, 1));
        }
        out.push((Body, 2));
    }
    out
}

/// `DAT_0163CF78`: the timer `0x00B88A80` must be under for the command.
pub const ROTATION_WINDOW: f32 = 30.0;
/// The action `0x00B88A80` requests (`0x00A8CAF0(0x77, 0, 0, 0)`).
pub const ROTATION_ACTION: i32 = 0x77;

/// The `+0x2C2C` timer / `+0x2C30` phase byte / `+0x256C` latch of `0x00B88A80`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RotationCommand {
    pub timer: f32,
    pub phase: u8,
    pub latched: bool,
}

impl RotationCommand {
    /// `DAT_01BEA060` bits that block the command.
    pub const BLOCK_BITS: u32 = 0x0200_0000 | 0x0800_0000 | 0x4000_0000 | 0x400;

    /// Original: 0x00B88A80 (Raiden: command window) -- `blocked` is
    /// `+0x4E4`, vt+0x1FC or a [`Self::BLOCK_BITS`] bit; `pressed` is
    /// `+0xCFC & +0xE24 != 0`. Returns the action to request.
    #[allow(dead_code)] // tested pure port; nothing in the port sets phase 2 yet
    pub fn tick(&mut self, dt: f32, blocked: bool, pressed: bool) -> Option<i32> {
        match self.phase {
            0 => {
                self.timer = 0.0;
                self.phase = 1;
                return None;
            }
            2 => {
                self.phase = 3;
                self.latched = false;
            }
            3 => {}
            _ => return None,
        }
        self.timer -= dt;
        if !(self.timer > 0.0 && !blocked) {
            self.phase = 0;
        }
        if !blocked && (pressed || self.latched) && self.timer < ROTATION_WINDOW {
            self.latched = false;
            return Some(ROTATION_ACTION);
        }
        None
    }
}

/// `DAT_0164A1D8`: how long the `0x6F` effect of `0x00B88B90` lives.
pub const EFFECT_6F_TIME: f32 = 52.5;

/// What `0x00B88B90` asks the engine for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectEvent {
    /// `0x00ACE4A0(0x6F)` on the live effect.
    Remove,
    /// `0x00A82090(&DAT_016A2250, 0x40501, 0)`.
    Spawn,
}

/// The `+0x10C4` handle / `+0x10C8` state / `+0x10CC` timer of `0x00B88B90`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TimedEffect {
    pub live: bool,
    pub state: i32,
    pub timer: f32,
}

impl TimedEffect {
    /// Original: 0x00B88B90 (Raiden: timed 0x6F effect) -- state 1 replaces
    /// the effect (`spawned` is whether the new handle resolved; the exe then
    /// calls `0x00AE45B0(0x6F)`) and starts [`EFFECT_6F_TIME`], then counts
    /// down like state 2; when the timer goes negative the effect is removed
    /// and the state returns to 0.
    #[allow(dead_code)] // tested pure port; the effect calls are not modelled
    pub fn tick(&mut self, dt: f32, spawned: bool) -> Vec<EffectEvent> {
        let mut out = Vec::new();
        match self.state {
            1 => {
                self.state = 2;
                if self.live {
                    out.push(EffectEvent::Remove);
                }
                out.push(EffectEvent::Spawn);
                self.live = spawned;
                self.timer = EFFECT_6F_TIME;
            }
            2 => {}
            _ => return out,
        }
        self.timer -= dt;
        if self.timer < 0.0 {
            if self.live {
                out.push(EffectEvent::Remove);
            }
            self.live = false;
            self.state = 0;
        }
        out
    }
}

/// The fields `0x00B88C50` (`+0x2970..`) and `0x00B88D30` (`+0x2BA0..`)
/// clear after reserving 0x10 entries of `DAT_01B7BD48` (`0x00B84230` /
/// `0x00B842F0`, not modelled).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BootFields {
    pub v2970: u32,
    pub v2974: u32,
    pub v2ba0: u32,
    pub v2ba4: u32,
    pub v2ba8: u32,
    pub v2bac: f32,
}

impl BootFields {
    /// Original: 0x00B88C50 (the field part) -- `+0x2970 = +0x2974 = 0`.
    #[allow(dead_code)] // tested pure port; the entry reserve is not modelled
    pub fn init_2970(&mut self) {
        self.v2970 = 0;
        self.v2974 = 0;
    }

    /// Original: 0x00B88D30 (the field part) -- `+0x2BAC = -1.0` and
    /// `+0x2BA0..+0x2BA8 = 0`.
    #[allow(dead_code)] // tested pure port; the entry reserve is not modelled
    pub fn init_2ba0(&mut self) {
        self.v2bac = -1.0;
        self.v2ba0 = 0;
        self.v2ba4 = 0;
        self.v2ba8 = 0;
    }
}

/// The record `0x00B88C90` copy-constructs (past its `0x0043E160` base).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HandleRecord {
    /// `+0x100`: copied through `0x00A7C960`.
    pub handle: u32,
    pub v104: u32,
    /// `+0x108` / `+0x10C`: not copied.
    pub v108: u32,
    pub v10c: u32,
    pub v110: u32,
    pub v114: u32,
    pub v118: u32,
    pub v11c: u32,
}

impl HandleRecord {
    /// Original: 0x00B88C90 (copy constructor, the field part) -- everything
    /// but `+0x108` / `+0x10C` comes from `src`; those keep `self`'s values.
    #[allow(dead_code)] // tested pure port; the base copy is not modelled
    pub fn copy_from(&mut self, src: &HandleRecord) {
        let (v108, v10c) = (self.v108, self.v10c);
        *self = *src;
        self.v108 = v108;
        self.v10c = v10c;
    }
}

/// `DAT_0163B618`: the `+0xBA8` hold `0x00B88E20` restarts.
pub const PAD_HOLD: f32 = 10.0;
/// `DAT_0163B73C`: the hold once it ran out.
pub const PAD_HOLD_DONE: f32 = -1.0;
/// `DAT_0163CF70`: the layer-0 blend.
pub const PAD_BLEND: f32 = 0.033333335;
/// `DAT_0163B958` / `DAT_0163B75C`: the idle wait base and its short form.
pub const PAD_IDLE_BASE: f32 = 60.0;
pub const PAD_IDLE_SHORT: f32 = 3.0;
/// The layer-1 motion `0x00B88E20` plays, with flags 0x8040200.
pub const PAD_IDLE_MOTION: i32 = 9;
pub const PAD_IDLE_FLAGS: u32 = 0x0804_0200;

/// The inputs of one `0x00B88E20` step.
pub struct PadInput<'a> {
    pub dt: f32,
    /// `0x00A8C760(button)`.
    pub held: &'a dyn Fn(u32) -> bool,
    /// `0x00DDE300(0, 60)`.
    pub random60: f32,
    /// `0x00DDE2D0(0, 4) == 2`.
    pub roll_is_2: bool,
    /// `0x00A94CE0(layer)`: the motion on that layer ended.
    pub ended: &'a dyn Fn(u32) -> bool,
}

/// What one `0x00B88E20` step asks for.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PadOutput {
    /// `(layer, motion)` played through `0x00A9F3C0`.
    pub motions: Vec<(u32, i32)>,
    /// `0x00A94BC0(1, 0)` was called.
    pub reset_layer1: bool,
    /// The attached body's vt+0x64 runs.
    pub body_update: bool,
}

/// The two state machines of `0x00B88E20` (`+0xB9C..+0xBB0`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PadMotions {
    /// `+0xB9C` / `+0xBA0` / `+0xBA4` / `+0xBA8`.
    pub phase: i32,
    pub sel: i32,
    pub cur: i32,
    pub hold: f32,
    /// `+0xBAC` / `+0xBB0`.
    pub idle_phase: i32,
    pub idle: f32,
}

/// The last of buttons 0x30..0x37 held, as 1..8 (0: none). The exe checks
/// them in order and each hit overwrites the value.
fn last_held(held: &dyn Fn(u32) -> bool) -> i32 {
    (0..8).filter(|i| held(0x30 + *i as u32)).last().map_or(0, |i| i + 1)
}

impl PadMotions {
    /// Original: 0x00B88E20 (Raiden: attached-body pad motions) -- the exe
    /// only runs it with the attached body resolved (the caller checks).
    #[allow(dead_code)] // tested pure port; the port has no attached body yet
    pub fn tick(&mut self, inp: &PadInput) -> PadOutput {
        let mut out = PadOutput::default();
        let mut p = self.phase;
        loop {
            match p {
                0 => {
                    self.sel = 0;
                    self.phase = 1;
                    out.motions.push((0, self.sel));
                    self.hold = PAD_HOLD;
                    p = 1;
                }
                1 => {
                    self.sel = last_held(inp.held);
                    if self.sel != 0 {
                        self.phase = 2;
                    }
                    self.hold -= inp.dt;
                    if self.hold < 0.0 {
                        self.hold = PAD_HOLD_DONE;
                    }
                    break;
                }
                2 => {
                    self.phase = 3;
                    self.cur = self.sel;
                    out.motions.push((0, self.sel));
                    p = 3;
                }
                3 => {
                    self.hold = PAD_HOLD;
                    self.cur = last_held(inp.held);
                    if self.sel != self.cur {
                        self.sel = self.cur;
                        self.phase = if self.cur == 0 { 0 } else { 2 };
                    }
                    break;
                }
                4 => {
                    self.phase = 5;
                    self.cur = 0;
                    p = 5;
                }
                5 => {
                    self.hold = PAD_HOLD;
                    if (inp.ended)(0) {
                        self.phase = 0;
                    }
                    break;
                }
                _ => break,
            }
        }
        let held_b = (inp.held)(0xB);
        let phase1 = self.phase;
        let mut q = self.idle_phase;
        loop {
            match q {
                0 => {
                    self.idle_phase = 1;
                    self.idle = inp.random60 + PAD_IDLE_BASE;
                    if inp.roll_is_2 {
                        self.idle = PAD_IDLE_SHORT;
                    }
                    out.reset_layer1 = true;
                    q = 1;
                }
                1 => {
                    if phase1 < 4 && !held_b {
                        self.idle -= inp.dt;
                    }
                    if self.idle < 0.0 && !(inp.held)(0xB) {
                        self.idle_phase = 2;
                    }
                    break;
                }
                2 => {
                    self.idle_phase = 3;
                    out.motions.push((1, PAD_IDLE_MOTION));
                    q = 3;
                }
                3 => {
                    if (inp.ended)(1) {
                        self.idle_phase = 0;
                    }
                    break;
                }
                _ => break,
            }
        }
        out.body_update = self.hold >= 0.0 || self.idle_phase >= 2;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_side_and_yaw() {
        // Target straight ahead (+z, yaw 0): not off to the side.
        assert_eq!(off_side_target(Some(7), (0.0, 5.0), 0.0, 0.0, 0.0), None);
        // 90 degrees off: (pi/2)^2 = 2.47 >= 0.7615436.
        assert_eq!(off_side_target(Some(7), (5.0, 0.0), 0.0, 0.0, 0.0), Some(7));
        assert_eq!(off_side_target::<i32>(None, (5.0, 0.0), 0.0, 0.0, 0.0), None);
        // sqrt(0.7615436) = 0.87266 rad (50 degrees): just over / under.
        let a = 0.8727_f32;
        assert!(off_side_target(Some(1), (a.sin(), a.cos()), 0.0, 0.0, 0.0).is_some());
        let a = 0.8726_f32;
        assert!(off_side_target(Some(1), (a.sin(), a.cos()), 0.0, 0.0, 0.0).is_none());
        assert!(within_yaw(0.0, 1.0, 0.0, 0.1));
        assert!(!within_yaw(1.0, 0.0, 0.0, 1.0));
        assert!(within_yaw(1.0, 0.0, std::f32::consts::FRAC_PI_2, 0.01));
        // The matrix translation cancels; a 90-degree yaw turns +x into -z.
        let mut m = crate::camera_core::IDENTITY;
        m[12] = 100.0;
        assert!(target_within_yaw(Some(Vec3::new(0.0, 0.0, 3.0)), Vec3::ZERO, &m, 0.0, 0.1));
        let r: Mat = [0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 0., 0., 0., 0., 1.];
        assert!(target_within_yaw(Some(Vec3::X), Vec3::ZERO, &r, std::f32::consts::PI, 0.01));
        assert!(!target_within_yaw(None, Vec3::ZERO, &m, 0.0, 10.0));
        assert!(entry_list_follows(1) && !entry_list_follows(0));
    }

    #[test]
    fn tint_timers() {
        let mut k = ColourSet { a: 2, frames: 1, ..Default::default() };
        k.count_in();
        assert_eq!(k.a, 2);
        k.frames = 0;
        k.count_in();
        k.count_in();
        k.count_in();
        assert_eq!(k.a, 0);
        let mut c = ColourSet::default();
        assert_eq!(c.set(1, 2, 0), None);
        c.model = true;
        assert_eq!(c.set(1, 2, 0), Some((2, 1)));
        assert_eq!(c.set(3, 4, 2), None);
        assert_eq!((c.a, c.b, c.frames), (3, 4, 2));
        c.t1 = 1;
        c.a1 = 5;
        c.b1 = 6;
        // t1 fires first and its `a` replaces +0x730 before the frames timer.
        assert_eq!(c.tick(), vec![(6, 5)]);
        assert_eq!(c.tick(), vec![(4, 5)]);
        assert_eq!(c.tick(), vec![]);
        assert_eq!(idle_actions(false), &[0]);
        assert_eq!(idle_actions(true), &[0, 1]);
    }

    #[test]
    fn bone_pins() {
        let bones = |id: u32| match id {
            0x91 => Some([1.0, 2.0, 3.0, 1.0]),
            0x12 => Some([0.0, 0.0, 0.0, 1.0]),
            _ => None,
        };
        let mut p = BonePins::default();
        p.store(bones);
        assert_eq!(p.stored[0], [1.0, 2.0, 3.0, 1.0]);
        assert_eq!(p.stored[1], [0.0; 4]);
        p.flags = [true, true, false, true];
        let moved = |id: u32| match id {
            0x91 => Some([0.5, 0.0, 2.0, 0.75]),
            0x16 => Some([1.0, 1.0, 1.0, 1.0]),
            _ => None,
        };
        p.stored[3] = [1.0, 1.0, 2.0, 1.0];
        let mut pos = Vec3::new(10.0, 1.0, 10.0);
        let mut f0 = crate::camera_core::IDENTITY;
        f0[12] = 0.25;
        f0[14] = -0.5;
        let mut b0 = crate::camera_core::IDENTITY;
        b0[13] = 0.1;
        let mut w = 1.0;
        let calls = p.pin(&mut pos, &mut w, moved, &f0, &b0);
        // Bone 0x16 (slot 3) first: drift (0, 0, 1) -> (0.25, 0, 0.5) -> + (0, 0.1, 0);
        // then 0x91 (slot 0): drift (0.5, 2, 1) -> (0.75, 0, 0.5) -> + (0, 0.1, 0).
        assert_eq!(calls.len(), 2);
        assert!((calls[0][0] - 0.25).abs() < 1e-6 && (calls[1][0] - 0.75).abs() < 1e-6);
        assert!((pos - Vec3::new(11.0, 1.2, 11.0)).length() < 1e-6);
        // w: + 0 (slot 3) + 0.25 (slot 0).
        assert!((w - 1.25).abs() < 1e-6);
        assert_eq!(p.flags, [false; 4]);
    }

    #[test]
    fn small_records() {
        assert!(mode2_cue(true, 2) && !mode2_cue(true, 1) && !mode2_cue(false, 2));
        assert_eq!(typed_handle(Some(3), true), Some(3));
        assert_eq!(typed_handle(Some(3), false), None);
        use AttachTarget::*;
        assert_eq!(attach_layers(false, false), vec![(Model, 0)]);
        assert_eq!(
            attach_layers(true, true),
            vec![(Model, 0), (Model, 0), (Weapon, 1), (Model, 0), (Weapon, 1), (Body, 2)]
        );
        assert_eq!(attach_layers(false, true), vec![(Model, 0), (Model, 0), (Body, 2)]);
        let mut f = BootFields { v2970: 1, v2974: 2, v2ba0: 3, v2ba4: 4, v2ba8: 5, v2bac: 6.0 };
        f.init_2970();
        f.init_2ba0();
        assert_eq!(f, BootFields { v2bac: -1.0, ..Default::default() });
        let src = HandleRecord { handle: 1, v104: 2, v108: 3, v10c: 4, v110: 5, v114: 6, v118: 7, v11c: 8 };
        let mut dst = HandleRecord { v108: 30, v10c: 40, ..Default::default() };
        dst.copy_from(&src);
        assert_eq!(dst, HandleRecord { v108: 30, v10c: 40, ..src });
    }

    #[test]
    fn command_window() {
        let mut r = RotationCommand::default();
        assert_eq!(r.tick(1.0, false, true), None);
        assert_eq!(r.phase, 1);
        assert_eq!(r.tick(1.0, false, true), None);
        r.phase = 2;
        r.timer = 40.0;
        // 39 is not under the window yet.
        assert_eq!(r.tick(1.0, false, true), None);
        assert_eq!(r.phase, 3);
        r.latched = true;
        assert_eq!(r.tick(10.0, false, false), Some(ROTATION_ACTION));
        assert!(!r.latched);
        assert_eq!(r.tick(1.0, true, true), None);
        // Blocked: phase drops to 0.
        assert_eq!(r.phase, 0);
        // Timer out but not blocked: phase drops, the command still fires.
        r.phase = 3;
        r.timer = 0.5;
        assert_eq!(r.tick(1.0, false, true), Some(ROTATION_ACTION));
        assert_eq!(r.phase, 0);
    }

    #[test]
    fn timed_effect() {
        let mut e = TimedEffect { live: true, state: 1, timer: 0.0 };
        assert_eq!(e.tick(0.5, true), vec![EffectEvent::Remove, EffectEvent::Spawn]);
        assert_eq!((e.state, e.timer), (2, 52.0));
        assert_eq!(e.tick(52.0, true), vec![]);
        assert_eq!(e.tick(0.5, true), vec![EffectEvent::Remove]);
        assert_eq!((e.state, e.live), (0, false));
        assert_eq!(e.tick(1.0, true), vec![]);
        let mut e = TimedEffect { state: 1, ..Default::default() };
        assert_eq!(e.tick(1.0, false), vec![EffectEvent::Spawn]);
        assert!(!e.live);
    }

    #[test]
    fn pad_motions() {
        let none = |_: u32| false;
        let not_ended = |_: u32| false;
        let mut m = PadMotions::default();
        let o = m.tick(&PadInput { dt: 1.0, held: &none, random60: 12.0, roll_is_2: false, ended: &not_ended });
        assert_eq!(o.motions, vec![(0, 0)]);
        assert!(o.reset_layer1 && o.body_update);
        assert_eq!((m.phase, m.hold, m.idle_phase, m.idle), (1, 9.0, 1, 71.0));
        // Buttons 0x31 and 0x34 held: the last one (5) wins.
        let held = |b: u32| b == 0x31 || b == 0x34;
        m.tick(&PadInput { dt: 1.0, held: &held, random60: 0.0, roll_is_2: false, ended: &not_ended });
        assert_eq!((m.phase, m.sel), (2, 5));
        let o = m.tick(&PadInput { dt: 1.0, held: &held, random60: 0.0, roll_is_2: false, ended: &not_ended });
        assert_eq!(o.motions, vec![(0, 5)]);
        assert_eq!((m.phase, m.cur, m.hold), (3, 5, PAD_HOLD));
        // Released: back to phase 0.
        m.tick(&PadInput { dt: 1.0, held: &none, random60: 0.0, roll_is_2: false, ended: &not_ended });
        assert_eq!((m.phase, m.sel), (0, 0));
        // The idle machine: short wait, then motion 9 on layer 1.
        let mut m = PadMotions { phase: 1, hold: 0.5, ..Default::default() };
        m.tick(&PadInput { dt: 1.0, held: &none, random60: 30.0, roll_is_2: true, ended: &not_ended });
        assert_eq!((m.idle, m.hold), (2.0, PAD_HOLD_DONE));
        let o = m.tick(&PadInput { dt: 2.5, held: &none, random60: 0.0, roll_is_2: false, ended: &not_ended });
        assert_eq!(m.idle_phase, 2);
        assert!(o.body_update);
        let o = m.tick(&PadInput { dt: 0.0, held: &none, random60: 0.0, roll_is_2: false, ended: &not_ended });
        assert_eq!(o.motions, vec![(1, PAD_IDLE_MOTION)]);
        let ended = |l: u32| l == 1;
        m.tick(&PadInput { dt: 0.0, held: &none, random60: 0.0, roll_is_2: false, ended: &ended });
        assert_eq!(m.idle_phase, 0);
        // Button 0xB held: the idle wait does not run down.
        let b = |x: u32| x == 0xB;
        let mut m = PadMotions { phase: 1, idle_phase: 1, idle: 1.0, ..Default::default() };
        let o = m.tick(&PadInput { dt: 5.0, held: &b, random60: 0.0, roll_is_2: false, ended: &not_ended });
        assert_eq!(m.idle, 1.0);
        assert!(!o.body_update);
    }

    #[test]
    fn gates() {
        let g = Gate { mode: 5, v1400: true };
        assert!(!g.skill1(|_| true));
        assert!(Gate { mode: 5, v1400: false }.skill1(|s| s == 1));
        let m2 = Gate { mode: 2, v1400: false };
        assert!(m2.skill_4_40(|s| s == 0x40));
        assert!(m2.skill_20_100(|s| s == 0x100));
        assert!(!Gate { mode: 1, v1400: false }.skill_2000(|_| true));
        assert!(Gate { mode: 5, v1400: false }.skill_2000(|_| true));
        assert!(g.skill_2000(|_| true));
    }

    #[test]
    fn life_and_pitch() {
        let mut l = 10;
        take_life(&mut l, 1, 20, true);
        assert_eq!(l, 1);
        take_life(&mut l, 1, 20, false);
        assert_eq!(l, 0);
        assert_eq!(voice_pitch(Gate { mode: 0, v1400: false }, 7), Some(1.15));
        assert_eq!(voice_pitch(Gate { mode: 5, v1400: true }, 7), None);
        assert!(can_act_free(false, false, 1));
        assert!(!can_act_free(false, false, 0xCA));
    }
}
