//! Raiden items / energy / missile-run rows of batch 13: the parts of `0x00BE8330`,
//! `0x00BC2E10`, `0x00BC3370`, `0x00BC3690`, `0x00BDA230`, `0x00BD9E50`, `0x00BDC0F0`,
//! `0x00BD9460`, `0x00BF6B80` and `0x00BF6DA0` the earlier ports left out. Engine
//! calls are trait methods or returned values, in the exe's order.
#![allow(dead_code)] // tested pure ports; wired by the controller / weapon objects later

use super::blade::Energy;

// ---------------------------------------------------------------- 0x00BE8330

/// Original: 0x00C1BD80 -- the regen gate: the low 4 bits of the word it reads.
pub fn regen_busy(word: u32) -> bool {
    word & 0xF != 0
}

/// Original: 0x0085C0E0 -- the game state `+0xAB0` follows: 0 with `DAT_01BEA090`
/// bit 31; 2 when `0x00B7CDA0` is 1; 1 when neither `0x00BC32B0` nor `0x00BDA140`;
/// else 0.
pub fn game_state(single_gauge: bool, b7cda0: i32, bc32b0: bool, bda140: bool) -> i32 {
    if single_gauge {
        0
    } else if b7cda0 == 1 {
        2
    } else if !bc32b0 && !bda140 {
        1
    } else {
        0
    }
}

/// The calls of [`ab0_switch`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ab0Call {
    /// `0x00B7C8A0` (`helpers_b7c::state_exit_c8a0`).
    C8a0,
    /// `0x00B7C900` (`helpers_b7c::state_exit_c900`).
    C900,
    /// `+0xAB0` = 0, `0x00EAA6E0(10.0, 0)`, `+0xB70` = 0.
    Reset,
}

/// Original: 0x00BE8330 (`+0xAB0` switch) -- `state` is `0x0085C0E0` (the exe calls it
/// again for each test; it does not change within the frame). 0: state 1 → `C8a0`,
/// state 2 → `C900`. 1: state 0 → reset, else state 2 → `C900`. 2: state 0 → reset,
/// else state 1 → `C8a0`. Other values: nothing.
pub fn ab0_switch(ab0: &mut i32, state: i32) -> Option<Ab0Call> {
    let call = match (*ab0, state) {
        (0, 1) | (2, 1) => Some(Ab0Call::C8a0),
        (0, 2) | (1, 2) => Some(Ab0Call::C900),
        (1, 0) | (2, 0) => Some(Ab0Call::Reset),
        _ => None,
    };
    if call == Some(Ab0Call::Reset) {
        *ab0 = 0;
    }
    call
}

// ---------------------------------------------------------------- 0x00BC2E10

/// Original: 0x00BC2E10 (refill) -- with cells: every cell's current = its maximum
/// (with `full` also the enabled cells, the port has no disabled ones); returns the new
/// life maximum `+0x870` = `+0x874` + (outside `DAT_01BEA090` bit 31, with the player
/// manager) its `vtable +0x98` (max-life upgrades) × `+0x1E40`; the prologue gauge
/// `+0x3830` = `+0x3834`. Without cells nothing changes (`None`).
pub fn refill(e: &mut Energy, _full: bool, single_gauge: bool, f874: i32, upgrades: Option<i32>, f1e40: i32) -> Option<i32> {
    if e.cells.is_empty() {
        return None;
    }
    for c in &mut e.cells {
        c.0 = c.1;
    }
    let mut life = f874;
    if !single_gauge {
        if let Some(u) = upgrades {
            life += u * f1e40;
        }
    }
    e.prologue_value = e.prologue_max;
    Some(life)
}

// ---------------------------------------------------------------- 0x00BC3370

/// Original: 0x00BC3370 (Pl0000_specialAllowed) -- false under `DAT_01BEA060`
/// bits 0x2000000 / 0x40000000 / 0x8000000 / 0x20000000 or `DAT_01BEA070` 0x200000, or
/// in mode 2 (`DAT_01BEA010 % 4`) while in Blade Mode (`vtable +0x32C`); else the
/// energy is full (`0x00BC3230(0)`).
pub fn special_allowed_gated(e: &Energy, f060: u32, f070: u32, f010: i32, in_blade: bool) -> bool {
    if f060 & 0x6A00_0000 != 0 || f070 & 0x20_0000 != 0 {
        return false;
    }
    if f010 % 4 == 2 && in_blade {
        return false;
    }
    e.is_full()
}

// ---------------------------------------------------------------- 0x00BC3690 (tail)

/// The mash-out timers at the end of `0x00BC3690` (`+0x2BA8` active, `+0x2BAC`,
/// `+0x2BB0`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MashOut {
    pub active: bool,
    pub t2bac: f32,
    pub t2bb0: f32,
}

/// What [`MashOut::tick`] asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MashCall {
    /// `0x00EAA6E0(30.0, 0)` (the effect fades).
    Fade30,
    /// `vtable +0x30C(1, 0)`.
    Vt30c,
    /// `vtable +0x38C()` (life `+0x870` below 1).
    Vt38c,
}

impl MashOut {
    /// Original: 0x00BC3690 (mash-out tail) -- while active: `+0x2BAC` −= dt (below 0:
    /// inactive and the 30-frame fade); `+0x2BB0` −= dt + 5 × (a press `+0xCFC` + the
    /// `+0x2600` word); below 0 and `+0x4E4` clear: `+0x2BB0` = 6, `vtable +0x30C(1, 0)`
    /// and, with life below 1, `vtable +0x38C`.
    pub fn tick(&mut self, dt: f32, cfc: u32, f2600: u32, f4e4: u32, life: i32) -> Vec<MashCall> {
        let mut out = Vec::new();
        if !self.active {
            return out;
        }
        self.t2bac -= dt;
        if self.t2bac < 0.0 {
            self.active = false;
            out.push(MashCall::Fade30);
        }
        let k = (cfc != 0) as u32 + (f2600 != 0) as u32;
        self.t2bb0 = self.t2bb0 - dt - k as f32 * 5.0;
        if self.t2bb0 < 0.0 && f4e4 == 0 {
            self.t2bb0 = 6.0;
            out.push(MashCall::Vt30c);
            if life < 1 {
                out.push(MashCall::Vt38c);
            }
        }
        out
    }
}

/// Original: 0x00BC3690 (`DAT_01BEAA88` bit 31) -- set while the kind-0 zone flag
/// `+0x2BA0` is on at the start of the zone pass (also on the frame it is left).
pub fn zone_sets_aa88(inside_kind0: bool) -> bool {
    inside_kind0
}

// ---------------------------------------------------------------- 0x00BDA230

/// Original: 0x00BDA230 (Pl0000_hitEnergy) -- the amount handed to `0x00BDA1B0`: a
/// record with `+0x8C` bit 3 scales by `vtable +0x3A8` (`0x00B8DCC0`); mode 5
/// (`0x00C13920` `vtable +0x68`) with `+0x1400` gives the amount unscaled; else by
/// `vtable +0x3AC` (`0x00B8DD50`).
pub fn hit_energy_amount(amount: f32, f8c: u32, mode: i32, f1400: u32, w3a8: f32, w3ac: f32) -> f32 {
    if f8c & 8 != 0 {
        w3a8 * amount
    } else if mode == 5 && f1400 != 0 {
        amount
    } else {
        w3ac * amount
    }
}

// ---------------------------------------------------------------- 0x00BD9E50

/// The engine calls of [`fuel_pickup`].
pub trait FuelPickupEngine {
    /// `vtable +0x368`: the pickup applies.
    fn applies(&mut self) -> bool;
    /// `0x00C13920` `vtable +0x6C`: the mode.
    fn mode(&mut self) -> i32;
    /// `0x0094E5E0(id)`: the effect object.
    fn effect(&mut self, id: u32) -> bool;
    /// The custom weapon (`0x00A81330` → `0x00A7C8A0`, class `0x01BE9DBC`) exists.
    fn custom_weapon(&mut self) -> bool;
    /// `0x004039A0(0x14, weapon, 0)` + `0x00A8C8B0(weapon +0x4B0)`: effect 0x14 on it.
    fn weapon_effect(&mut self, id: u32);
    /// The effect object's `vtable +0x34`.
    fn play(&mut self);
}

/// Original: 0x00BD9E50 (fuel cell pickup effect) -- when it applies: the effect
/// (`thrown_weapon::fuel_effect_id`), effect 0x14 on the custom weapon, then the
/// effect plays unless `DAT_01BEA010 % 4` is 1.
pub fn fuel_pickup(counter_010: i32, e: &mut impl FuelPickupEngine) {
    if !e.applies() {
        return;
    }
    let id = super::thrown_weapon::fuel_effect_id(e.mode());
    if !e.effect(id) {
        return;
    }
    if e.custom_weapon() {
        e.weapon_effect(0x14);
    }
    if super::thrown_weapon::fuel_effect_plays(counter_010) {
        e.play();
    }
}

// ---------------------------------------------------------------- 0x00BDC0F0

/// The engine calls of [`sai_frame_step`].
pub trait SaiStepEngine {
    /// `0x00A92FB0`.
    fn refresh(&mut self);
    /// `0x00E049B0`.
    fn frame_step(&mut self) -> f32;
    /// `0x00BC8A30` (`raiden_bm_helpers::blade_contact` / `contact_cast`).
    fn blade_contact(&mut self);
    /// `0x00A9D2F0`.
    fn a9d2f0(&mut self);
}

/// Original: 0x00BDC0F0 (SaiWeapon frame step) -- refresh, `+0xB74` = the frame step,
/// the blade contact, `0x00A9D2F0`.
pub fn sai_frame_step(w: &mut super::thrown_weapon::ThrownWeapon, e: &mut impl SaiStepEngine) {
    e.refresh();
    let dt = e.frame_step();
    super::thrown_weapon::set_frame_step(w, dt);
    e.blade_contact();
    e.a9d2f0();
}

// ---------------------------------------------------------------- 0x00BD9460

/// `StaticArray<FreeRunActivity::Info, 64>`'s capacity.
pub const FREE_RUN_INFO_CAP: usize = 64;

/// Original: 0x00BD9460 + 0x00BBCC50 -- the array (data inline, count 0, capacity 64)
/// filled with `n` copies of `item` through its `vtable +8` push; a failing push (full)
/// stops the fill (the exe's 0 result, here `false`).
pub fn free_run_infos<T: Clone>(n: usize, item: T) -> (Vec<T>, bool) {
    let mut v = Vec::with_capacity(FREE_RUN_INFO_CAP);
    for _ in 0..n {
        if v.len() >= FREE_RUN_INFO_CAP {
            return (v, false);
        }
        v.push(item.clone());
    }
    (v, true)
}

// ---------------------------------------------------------------- 0x00BF6B80 / 0x00BF6DA0

/// The missile-run handles (resolved from the listings): current `+0x3EE8`, previous
/// `+0x3EEC`, next `+0x3EF0` (set by `0x00BEC070`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MissileHandles<H> {
    pub cur: Option<H>,
    pub prev: Option<H>,
    pub next: Option<H>,
}

impl<H: Copy> MissileHandles<H> {
    /// `prev` = `cur` (only the first retarget of `0x00BF6B80` keeps it), `cur` = `next`.
    fn advance(&mut self, keep_prev: bool) {
        self.prev = if keep_prev { self.cur } else { None };
        self.cur = self.next;
    }
}

/// Original: 0x00BF6B80 (input 0x3D) -- `next` cleared and picked again
/// (`0x00BEC070(1)`, `pick`); with `+0x61C` (`phase`) 3: after 2 frames (`+0x920` ≥ 2)
/// a jump press (`jump_e18`: `+0xCFC & +0xE18`, or `+0x40CC` with the stick past
/// 90000) and a next one → `0x3E` (previous = current, current = next). Then, the
/// current gone (no object or its `+0x4E4` set, `live`) and `0x00B8FC60` 0
/// (`b8fc60`, its handle not resolved): previous cleared, current = next, `0x3E` with
/// a held jump (`jump_cf8`) and a next one, else `0x3F` in phase `0xA15` (`stage`) /
/// `0xD5`; then, the current gone and `0x00B8FC60` non-zero: `0x3F` / `0xD5`.
#[allow(clippy::too_many_arguments)]
pub fn missile_input_3d<H: Copy + PartialEq>(
    h: &mut MissileHandles<H>,
    phase: i32,
    f920: f32,
    jump_e18: bool,
    jump_cf8: bool,
    stage: u32,
    pick: impl FnOnce() -> Option<H>,
    live: impl Fn(H) -> bool,
    b8fc60: impl Fn(&MissileHandles<H>) -> bool,
) -> Vec<u32> {
    let mut out = Vec::new();
    h.next = None;
    h.next = pick();
    if phase == 0 {
        return out;
    }
    let fall = if stage == 0xA15 { 0x3F } else { 0xD5 };
    if phase == 3 && f920 >= 2.0 && jump_e18 && h.next.is_some() {
        h.advance(true);
        out.push(0x3E);
    }
    if phase == 3 {
        let gone = |h: &MissileHandles<H>| h.cur.map_or(true, |c| !live(c));
        if gone(h) && !b8fc60(h) {
            h.advance(false);
            out.push(if jump_cf8 && h.next.is_some() { 0x3E } else { fall });
        }
        if gone(h) && b8fc60(h) {
            out.push(fall);
        }
    }
    out
}

/// Original: 0x00BF6DA0 (input 0x3E) -- `next` picked again; with `+0x61C`: the
/// current gone and the next alive → previous cleared, current = next, `0x3E`; with a
/// current and a previous: the "Ray Missile Run" cast (0.3 m, layer 0x1D) from Raiden to
/// the current one's object (`cast_hits`): `+0x948` counts the blocked frames (0 when
/// clear); past 4 with a next one (*inferred*: the handle of that test is the next one,
/// as in the retarget above) → the same retarget and `0x3E`.
pub fn missile_input_3e<H: Copy + PartialEq>(
    h: &mut MissileHandles<H>,
    phase: i32,
    blocked: &mut i32,
    pick: impl FnOnce() -> Option<H>,
    live: impl Fn(H) -> bool,
    cast_hits: impl FnOnce(H) -> i32,
) -> Vec<u32> {
    let mut out = Vec::new();
    h.next = None;
    h.next = pick();
    if phase == 0 {
        return out;
    }
    let cur_gone = h.cur.map_or(true, |c| !live(c));
    if cur_gone && h.next.is_some_and(&live) {
        h.advance(false);
        out.push(0x3E);
    }
    if let (Some(c), Some(_)) = (h.cur, h.prev) {
        if cast_hits(c) < 1 {
            *blocked = 0;
        } else {
            *blocked += 1;
        }
        if *blocked > 4 && h.next.is_some() {
            h.advance(false);
            out.push(0x3E);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ab0_and_game_state() {
        let mut a = 1;
        assert_eq!(ab0_switch(&mut a, 0), Some(Ab0Call::Reset));
        assert_eq!(a, 0);
        assert_eq!(ab0_switch(&mut a, 2), Some(Ab0Call::C900));
        let mut a = 2;
        assert_eq!(ab0_switch(&mut a, 1), Some(Ab0Call::C8a0));
        assert_eq!(ab0_switch(&mut a, 2), None);
        assert_eq!(game_state(false, 1, true, true), 2);
        assert_eq!(game_state(false, 0, false, false), 1);
        assert_eq!(game_state(true, 1, false, false), 0);
        assert!(regen_busy(0x12) && !regen_busy(0x10));
    }

    #[test]
    fn energy_bits() {
        let mut e = Energy { prologue: false, cells: vec![(10.0, 100.0), (0.0, 50.0)], prologue_value: 1.0, prologue_max: 500.0 };
        assert_eq!(refill(&mut e, true, false, 100, Some(2), 25), Some(150));
        assert_eq!(e.cells, vec![(100.0, 100.0), (50.0, 50.0)]);
        assert!(special_allowed_gated(&e, 0, 0, 2, false));
        assert!(!special_allowed_gated(&e, 0, 0, 2, true));
        assert!(!special_allowed_gated(&e, 0x2000_0000, 0, 0, false));
        assert_eq!(hit_energy_amount(5.0, 0, 5, 1, 2.0, 3.0), 5.0);
        assert_eq!(hit_energy_amount(5.0, 8, 5, 1, 2.0, 3.0), 10.0);
        assert_eq!(hit_energy_amount(5.0, 0, 1, 1, 2.0, 3.0), 15.0);
    }

    #[test]
    fn mash_out() {
        let mut m = MashOut { active: true, t2bac: 0.5, t2bb0: 8.0 };
        assert_eq!(m.tick(1.0, 1, 1, 0, 0), vec![MashCall::Fade30, MashCall::Vt30c, MashCall::Vt38c]);
        assert_eq!((m.active, m.t2bb0), (false, 6.0));
        let (v, ok) = free_run_infos(65, 0u8);
        assert_eq!((v.len(), ok), (64, false));
    }

    #[test]
    fn missile_inputs() {
        let mut h = MissileHandles { cur: Some(1), prev: None, next: None };
        let a = missile_input_3d(&mut h, 3, 2.0, true, false, 0, || Some(2), |_| true, |_| false);
        assert_eq!((a, h.cur, h.prev), (vec![0x3E], Some(2), Some(1)));
        let mut h = MissileHandles { cur: Some(1), prev: Some(0), next: None };
        let a = missile_input_3d(&mut h, 3, 0.0, false, false, 0xA15, || None, |c| c != 1, |_| false);
        assert_eq!((a, h.cur, h.prev), (vec![0x3F], None, None));
        let mut h = MissileHandles { cur: Some(1), prev: Some(0), next: None };
        let mut blocked = 4;
        let a = missile_input_3e(&mut h, 1, &mut blocked, || Some(3), |_| true, |_| 1);
        assert_eq!((a, blocked, h.cur, h.prev), (vec![0x3E], 5, Some(3), None));
    }
}
