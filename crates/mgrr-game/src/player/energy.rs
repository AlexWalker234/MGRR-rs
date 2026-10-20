//! Raiden's Blade Mode energy rules around the fuel cells (`blade::Energy`):
//! the drain factor, the energy from hits, the regeneration clock, the
//! gauge state and the queries other code asks (`docs/blademode.md`
//! "Energy").
//!
//! The cells themselves (`+0x3820`, 0x18 bytes each: display value `+0`,
//! current `+4`, display max `+8`, max `+0xC`, `+0x10`, disabled `+0x14`)
//! live in `blade::Energy`; the port has no disabled cells, so the
//! "unlocked only" variants equal the plain ones. The prologue's single
//! gauge (`DAT_01BEA090` bit 31, `+0x3830` / `+0x3834`) is `Energy::prologue`.
//!
//! Not ported: the `DAT_01BEA090 & 2`, `+0x13E4` bit 2 and
//! `DAT_01BEA010 % 4 = 2` drain gates of `0x00BC3000` (no such modes in the
//! port), the drain factors' weapon upgrades (`0x00BC4C20` takes them at
//! upgrade 0, costume 0; the hit energy uses the player manager), weapon 8's `+0x17F8` / `+0x17F4` (not
//! written by `0x00B7EF20`; *not found*), and the mode table `+0x1DFC`
//! slot 0, which `0x00B7EF20` leaves unwritten (id −1; every written slot
//! is 1.0 in the data, slot 0 taken as 1, *inferred*).

use super::blade::Energy;
use mgrr_formats::battle_param::BattleParams;

/// Parameters from `pl0010_battleParameter.bin`, read by Raiden's init
/// `0x00C02660` through `0x00B7EDD0` (f0, or the difficulty's override).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnergyParams {
    /// `0xDB` → `+0x3388`: the gain scale of `0x00BDA1B0` (2.8 on Normal).
    pub gain: f32,
    /// `0xDC` → `+0x338C`: the Blade Mode drain per frame (3.85 on Normal).
    pub drain: f32,
    /// `0xE0` → `+0x3398`: the regen delay a drain sets (0 in the data).
    pub regen_delay: f32,
    /// `0xE1` → `+0x339C`: the regen step every second (0 in the data).
    pub regen_step: f32,
    /// `0x18D` → `+0x3410`: drain scale while cell 0 is not full (0.24 on
    /// Normal; 0.14 / 0.34 / 0.44 / 0.54 on the other difficulties).
    pub last_bar_drain: f32,
    /// `0x18E` → `+0x3414`: gain scale while cell 0 is not full (2.2).
    pub last_bar_gain: f32,
    /// `0x00B7EF20`'s 5-float records, column f3 (`+0x1438`, weapon 0
    /// upgrade 0: record `0x10E`) and the costume record `0x179` (`+0x1CA8`):
    /// the drain factors of `0x00BC4C20`.
    pub weapon_drain: f32,
    pub costume_drain: f32,
    /// Column f2 of the same records (`+0x1434` / `+0x1CA4`, read by
    /// `0x00B8DCC0`) at weapon 0 upgrade 0 / costume 0. The live hit energy
    /// takes the full multipliers (`MultTables::attack_mult` /
    /// `attack_mult2` with the player manager, `Controller::hit_energy_scale`).
    pub weapon_gain: f32,
    pub costume_gain: f32,
}

impl Default for EnergyParams {
    /// The retail values on Normal.
    fn default() -> Self {
        EnergyParams { gain: 2.8, drain: 3.85, regen_delay: 0.0, regen_step: 0.0, last_bar_drain: 0.24, last_bar_gain: 2.2, weapon_drain: 1.0, costume_drain: 1.0, weapon_gain: 1.0, costume_gain: 1.0 }
    }
}

impl EnergyParams {
    pub fn from_table(t: &BattleParams, difficulty: u32) -> EnergyParams {
        let d = EnergyParams::default();
        let p = |id: u32, def: f32| t.float_for_difficulty(id, difficulty).unwrap_or(def);
        // `0x00B7EE70`: the difficulty's override, 1 when it is not above 0.
        let scale = |id: u32| {
            let r = t.get(id);
            let v = match (r, BattleParams::difficulty_column(difficulty)) {
                (Some(r), Some(c)) => r.by_difficulty[c],
                _ => 0.0,
            };
            if v > 0.0 {
                v
            } else {
                1.0
            }
        };
        let col = |id: u32, c: usize, def: f32| t.float(id, c).map_or(def, |v| v * scale(id));
        EnergyParams {
            gain: p(0xDB, d.gain),
            drain: p(0xDC, d.drain),
            regen_delay: p(0xE0, d.regen_delay),
            regen_step: p(0xE1, d.regen_step),
            last_bar_drain: p(0x18D, d.last_bar_drain),
            last_bar_gain: p(0x18E, d.last_bar_gain),
            weapon_drain: col(0x10E, 3, 1.0),
            costume_drain: col(0x179, 3, 1.0),
            weapon_gain: col(0x10E, 2, 1.0),
            costume_gain: col(0x179, 2, 1.0),
        }
    }
}

/// `+0x3920`: the HUD gauge state `0x00BE8330` keeps (each change calls
/// Raiden's `0x00B78F70` / `0x00B79000` / `0x00B79090`, not traced).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GaugeState {
    #[default]
    Normal,
    /// One cell holding energy and cell 0 partly filled (`0x00BC32B0`).
    OneCell,
    /// Empty (`0x00BDA020` ≤ 0).
    Empty,
}

/// The cell queries (`Pl0000` `0x00BC2F00` .. `0x00BDA170`).
impl Energy {
    /// `0x00BC2F00`: the total capacity (the prologue's maximum).
    /// Original: 0x00BC2F00 (Pl0000_energyCapacity)
    pub fn capacity(&self) -> f32 {
        if self.prologue {
            self.prologue_max
        } else {
            self.cells.iter().map(|c| c.1).sum()
        }
    }

    /// `0x00BC3100`: empties the cells, then fills them in order with
    /// `x` (the prologue gauge: `x` up to its maximum).
    /// Original: 0x00BC3100 (Pl0000_setEnergy)
    pub fn set(&mut self, x: f32) {
        if self.prologue {
            self.prologue_value = x.min(self.prologue_max);
            return;
        }
        let mut left = x;
        for c in &mut self.cells {
            c.0 = 0.0;
        }
        for c in &mut self.cells {
            if left <= c.1 {
                c.0 += left;
                return;
            }
            c.0 += c.1;
            left -= c.1;
        }
    }

    /// `0x00BC3230`: the total is at least the capacity.
    /// Original: 0x00BC3230 (Pl0000_energyFull)
    pub fn is_full(&self) -> bool {
        self.total() >= self.capacity()
    }

    /// `0x00B878B0(0)`: cell 0 neither empty nor full (the prologue: its
    /// maximum is 0).
    /// Original: 0x00B878B0 (Pl0000_cellPartial)
    pub fn cell0_partial(&self) -> bool {
        if self.prologue {
            return self.prologue_max == 0.0;
        }
        match self.cells.first() {
            Some(&(cur, max)) => cur != 0.0 && cur != max,
            None => false,
        }
    }

    /// Cell `n` not above its maximum (`cur <= max`; the prologue gauge:
    /// always true).
    /// Original: 0x00B87910 (Pl0000_cellWithinMax)
    pub fn cell_within_max(&self, n: usize) -> bool {
        if self.prologue {
            return true;
        }
        match self.cells.get(n) {
            Some(&(cur, max)) => cur <= max,
            None => false,
        }
    }

    /// Cell 0 below its maximum (`0x00BC4C20` / `0x00BDA1B0`: also with no
    /// cells).
    pub fn cell0_short(&self) -> bool {
        self.cells.first().is_none_or(|&(cur, max)| max > cur)
    }

    /// `0x00BC32B0`: at most one cell holds energy and cell 0 is partly
    /// filled; false with the prologue gauge.
    /// Original: 0x00BC32B0 (Pl0000_oneCellPartial)
    pub fn one_cell_partial(&self) -> bool {
        if self.prologue {
            return false;
        }
        self.cells.iter().filter(|c| c.0 > 0.0).count() <= 1 && self.cell0_partial()
    }

    /// `0x00BDA140`: no energy (never with the prologue gauge).
    /// Original: 0x00BDA140 (Pl0000_energyEmpty)
    pub fn is_empty(&self) -> bool {
        !self.prologue && self.total() <= 0.0
    }

    /// `0x00BDA170`: energy usable (enemy / weapon code): the prologue
    /// gauge, or energy above 0 and not `one_cell_partial`.
    /// Original: 0x00BDA170 (Pl0000_energyUsable)
    pub fn usable(&self) -> bool {
        self.prologue || (self.total() > 0.0 && !self.one_cell_partial())
    }

    /// `0x00BC4C20` (`Pl0000` slot 236): the drain factor, the weapon's
    /// upgrade × `+0x3410` while cell 0 is not full × the costume's × the
    /// mode's (1).
    /// Original: 0x00BC4C20 (Pl0000_energyDrainFactor)
    pub fn drain_factor(&self, p: &EnergyParams) -> f32 {
        let last = if self.cell0_short() { p.last_bar_drain } else { 1.0 };
        p.weapon_drain * last * p.costume_drain
    }
}

/// The timers of `0x00BC3000` / `0x00BE8330` and the gauge state.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EnergyClock {
    /// `+0x383C`: the regen delay (set to `+0x3398` by each drain).
    pub delay: f32,
    /// `+0x3838`: 600 after each drain (no reader found).
    pub after_drain: f32,
    /// `+0x3840`: the 1-second regen clock.
    pub regen: f32,
    /// `+0x3844`: 0 while regenerating, −1 when cell 0 is full.
    pub regen_state: i32,
    /// `+0x3850`: the total at the last tick.
    pub last_total: f32,
    pub gauge: GaugeState,
}

impl EnergyClock {
    /// `0x00BC3000` (through `0x00BF24F0`): takes `amount`, last cell first,
    /// and restarts the regen delay.
    /// Original: 0x00BC3000 (Pl0000_consumeEnergy)
    pub fn consume(&mut self, e: &mut Energy, p: &EnergyParams, amount: f32) {
        self.delay = p.regen_delay;
        e.consume(amount);
        self.after_drain = 600.0;
    }

    /// `0x00BF24F0`: Blade Mode's drain of the frame, `0x00BC4C20` ×
    /// `+0x338C`; not with the prologue gauge (nor in Ripper Mode, which
    /// the port does not have).
    /// Original: 0x00BF24F0 (Zangeki_drainEnergy)
    pub fn blade_drain(&mut self, e: &mut Energy, p: &EnergyParams) {
        if e.prologue {
            return;
        }
        let amount = e.drain_factor(p) * p.drain;
        self.consume(e, p, amount);
    }

    /// `0x00BE8330` (from the dispatcher, `dt` = `+0x910`): the total, the
    /// delay, the regen step every second until cell 0 is full
    /// (`0x00BDA060(x, 1)`; 0 in the data), and the gauge state. Returns
    /// the new state when it changed (the HUD calls `0x00B78F70` / `0x00B79000` /
    /// `0x00B79090` follow it). The `0x00C1BD80` gate is [`EnergyClock::tick_gated`],
    /// the `+0xAB0` game-state switch `raiden_b13::ab0_switch`.
    /// Original: 0x00BE8330 (Pl0000_energyTick)
    pub fn tick(&mut self, e: &mut Energy, p: &EnergyParams, dt: f32) -> Option<GaugeState> {
        self.tick_gated(e, p, dt, false)
    }

    /// [`EnergyClock::tick`] with the `0x00C1BD80` gate: `busy` (the low 4 bits of the
    /// word it reads, `raiden_b13::regen_busy`) skips the regen step. The `+0xAB0`
    /// switch that follows is `raiden_b13::ab0_switch`.
    /// Original: 0x00BE8330 (Pl0000_energyTick, gated)
    pub fn tick_gated(&mut self, e: &mut Energy, p: &EnergyParams, dt: f32, busy: bool) -> Option<GaugeState> {
        self.last_total = e.total();
        if self.delay > 0.0 {
            self.delay -= dt;
        }
        if !busy && self.delay < 0.0 {
            self.regen_state = 0;
            // `0x00B87910(0)`: *inferred* "cell 0 full" (the doc's reading).
            if e.cell0_short() {
                self.regen -= dt;
                if self.regen < 0.0 {
                    crate::enemy::item::add_energy(e, p.regen_step);
                    self.regen = 1.0;
                }
            } else {
                self.regen_state = -1;
            }
        }
        if e.prologue {
            return None;
        }
        let before = self.gauge;
        let empty = e.total() <= 0.0;
        if self.gauge != GaugeState::Normal && !e.one_cell_partial() && !empty {
            self.gauge = GaugeState::Normal;
        }
        if self.gauge != GaugeState::OneCell && e.one_cell_partial() && !empty {
            self.gauge = GaugeState::OneCell;
        }
        if self.gauge != GaugeState::Empty && empty {
            self.gauge = GaugeState::Empty;
        }
        (self.gauge != before).then_some(self.gauge)
    }
}

/// `0x00BDA1B0`: energy into the cells, not in Blade Mode (`vtable
/// +0x32C`): × `+0x3388`, × `+0x3414` while cell 0 is not full, then
/// `0x00BDA060`.
/// Original: 0x00BDA1B0 (Pl0000_addEnergy)
pub fn gain(e: &mut Energy, p: &EnergyParams, amount: f32, in_blade_mode: bool) {
    if in_blade_mode {
        return;
    }
    let mut x = p.gain * amount;
    if e.cell0_short() {
        x *= p.last_bar_gain;
    }
    crate::enemy::item::add_energy(e, x);
}

/// The energy part of Raiden's hit callback `0x00BDA310`: a blow whose
/// result word has bit 0 and none of `0xC0202`, while Raiden's `vtable +0x348`
/// (`0x00B7CDB0`, `vitals::can_take_damage`),
/// the record's `+0x8C` without `0x10100000`, and the victim's `vtable
/// +0x23C` (`0x004ED8F0`, 1: inherited by `Em0010` / `Em0020` / `Em0030` /
/// `Em0200` / `Em020a`; the handle at the record's `+0x120`) → `0x00BDA230(5)`.
/// `scale` is [`hit_scale`].
/// Original: 0x00BDA230 (Pl0000_hitEnergy)
pub fn hit_energy(word: u32, f8c: u32, raiden_ok: bool, victim_ok: bool, scale: f32) -> Option<f32> {
    if word & 1 == 0 || word & 0xC0202 != 0 || !raiden_ok || f8c & 0x1010_0000 != 0 || !victim_ok {
        return None;
    }
    Some(5.0 * scale)
}

/// `0x00BDA230`'s factor: records with `+0x8C` bit 3 take `vtable +0x3A8`
/// (`0x00B8DCC0`, `mult`); the others take 1 when the player manager's slot-2
/// weapon (`0x00C13920` `vtable +0x68`) is 5 with Raiden's `+0x1400` set, else
/// `vtable +0x3AC` (`0x00B8DD50`, `mult2`).
pub fn hit_scale(f8c: u32, sub_weapon: i32, f1400: bool, mult: f32, mult2: f32) -> f32 {
    if f8c & 8 != 0 {
        mult
    } else if sub_weapon == 5 && f1400 {
        1.0
    } else {
        mult2
    }
}

/// `0x00BC3370` (`Pl0000` slot 209, "special allowed"): the energy full.
/// Not ported: the `DAT_01BEA060` / `DAT_01BEA070` event gates and the
/// mode-2 Blade Mode test.
/// Original: 0x00BC3370 (Pl0000_specialAllowed)
pub fn special_allowed(e: &Energy) -> bool {
    e.is_full()
}

/// `0x00BDA2D0`: the energy the HUD and the checks read. The prologue gauge
/// `+0x3830`, else the sum of the enabled cells' current values (the cells'
/// disabled word `+0x14` is not in the port, so this is [`Energy::total`]).
/// Original: 0x00BDA2D0 (Pl0000_currentEnergy)
pub fn current_energy(e: &Energy) -> f32 {
    e.total()
}

/// `0x00BDA2B0`: the thunk that calls `0x00BDA060` with its second argument 0
/// (the "unlocked" variant is the same in the port).
/// Original: 0x00BDA2B0 (Pl0000_addEnergyThunk)
pub fn add_energy_plain(e: &mut Energy, amount: f32) {
    crate::enemy::item::add_energy(e, amount);
}

/// `0x00BD9F60`: a fuel cell is picked up. When the mode check (`0x00C13920`
/// vtable `+0x90`) holds and it is not the prologue, a new cell (100,
/// `+0x33D4`) is added while the count is under `+0x3824`; the HUD cell count
/// is then refreshed (`0x00CB7A40`, the returned count) and every cell refilled
/// (`0x00BC2E10(1)`). Without the mode check only the refill happens (`None`).
/// Original: 0x00BD9F60 (Pl0000_addFuelCell)
pub fn add_fuel_cell(e: &mut Energy, mode_ok: bool, max_cells: usize, cell_max: f32) -> Option<usize> {
    if !mode_ok {
        e.refill();
        return None;
    }
    if e.prologue {
        return None;
    }
    if e.cells.len() < max_cells {
        e.cells.push((100.0, cell_max));
    }
    e.refill();
    Some(e.cells.len())
}

/// The cell array's capacity `0x00BE8060` reserves (`0x00B84400(8)`).
pub const SETUP_CELL_CAPACITY: usize = 8;
/// The prologue gauge's value and maximum after `0x00BE8060`.
pub const PROLOGUE_GAUGE: f32 = 500.0;

/// Original: 0x00BE8060 (Raiden: life / energy set-up, the energy half) --
/// `manager_cells` is the player manager's vt+0x9C (`None`: no manager, one
/// cell). The cells: the first holds `first_cap` (`+0x33D8`) full, the others
/// `other_cap` (`+0x33D4`) empty, never more than [`SETUP_CELL_CAPACITY`]; the
/// prologue gauge is [`PROLOGUE_GAUGE`] / [`PROLOGUE_GAUGE`]. Also returned:
/// the `+0x3850` total (the cells' current sum before the refill, or the
/// prologue gauge). The exe ends with `0x00BC3100(capacity)`, so every cell
/// is full. (The per-cell HUD refresh `0x00CB7A40`, `+0xAB0` = `+0xB70` = 0
/// and the `0x00EAA6E0(10, 0)` effect stop are the caller's.)
pub fn setup(prologue: bool, first_cap: f32, other_cap: f32, manager_cells: Option<i32>) -> (Energy, f32) {
    let n = manager_cells.map_or(1, |c| c + 1).max(0) as usize;
    let mut cells = Vec::with_capacity(SETUP_CELL_CAPACITY);
    for i in 0..n {
        if cells.len() < SETUP_CELL_CAPACITY {
            cells.push(if i == 0 { (first_cap, first_cap) } else { (0.0, other_cap) });
        }
    }
    let mut e = Energy { prologue, cells, prologue_value: PROLOGUE_GAUGE, prologue_max: PROLOGUE_GAUGE };
    let last_total = if prologue { e.prologue_value } else { e.cells.iter().map(|c| c.0).sum() };
    let cap = e.capacity();
    e.set(cap);
    (e, last_total)
}

/// Original: 0x00BE8310 (Raiden: energy regain) -- `0x00BDA060` unless
/// `+0x4E4` is set.
#[allow(dead_code)] // tested pure port; the item pickup calls `add_energy` directly (the port has no `+0x4E4` there)
pub fn regen(e: &mut Energy, amount: f32, busy_4e4: bool) {
    if !busy_4e4 {
        crate::enemy::item::add_energy(e, amount);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::blade::BladeParams;

    fn cells() -> Energy {
        Energy::new(false, &BladeParams::default(), 2)
    }

    #[test]
    fn fuel_cell_pickup() {
        let mut e = cells();
        let n = e.cells.len();
        assert_eq!(add_fuel_cell(&mut e, true, n + 1, 200.0), Some(n + 1));
        assert!(e.cells.iter().all(|c| c.0 == c.1));
        assert_eq!(add_fuel_cell(&mut e, true, n + 1, 200.0), Some(n + 1));
        assert_eq!(add_fuel_cell(&mut e, false, 9, 200.0), None);
        assert_eq!(current_energy(&e), e.total());
    }

    #[test]
    fn setup_fills_every_cell() {
        let (e, last) = setup(false, 400.0, 280.0, Some(2));
        assert_eq!(e.cells, vec![(400.0, 400.0), (280.0, 280.0), (280.0, 280.0)]);
        assert_eq!(last, 400.0);
        assert_eq!(e, cells());
        let (e, _) = setup(false, 400.0, 280.0, None);
        assert_eq!(e.cells.len(), 1);
        let (e, _) = setup(false, 400.0, 280.0, Some(20));
        assert_eq!(e.cells.len(), SETUP_CELL_CAPACITY);
        let (e, last) = setup(true, 400.0, 280.0, Some(2));
        assert_eq!((e.prologue_value, e.prologue_max, last), (500.0, 500.0, 500.0));
    }

    #[test]
    fn regen_waits_on_4e4() {
        let mut e = cells();
        e.set(100.0);
        regen(&mut e, 50.0, true);
        assert_eq!(e.total(), 100.0);
        regen(&mut e, 350.0, false);
        assert_eq!(e.cells[..2], [(400.0, 400.0), (50.0, 280.0)]);
    }

    #[test]
    fn queries() {
        let mut e = cells();
        assert_eq!(e.capacity(), 960.0);
        assert!(e.is_full() && e.usable() && !e.cell0_short());
        e.set(500.0);
        assert_eq!(e.cells, vec![(400.0, 400.0), (100.0, 280.0), (0.0, 280.0)]);
        e.set(150.0);
        assert!(e.one_cell_partial() && !e.usable() && !e.is_empty());
        e.set(0.0);
        assert!(e.is_empty() && !e.cell0_partial());
    }

    #[test]
    fn drain_slows_on_the_last_bar() {
        let p = EnergyParams::default();
        let mut c = EnergyClock::default();
        let mut e = cells();
        c.blade_drain(&mut e, &p);
        assert!((e.total() - (960.0 - 3.85)).abs() < 1e-3);
        e.set(200.0);
        c.blade_drain(&mut e, &p);
        assert!((e.total() - (200.0 - 3.85 * 0.24)).abs() < 1e-3);
        assert_eq!(c.after_drain, 600.0);
    }

    #[test]
    fn hit_gain() {
        let p = EnergyParams::default();
        let mut e = cells();
        e.set(0.0);
        let x = hit_energy(1, 0, true, true, 1.0).unwrap();
        gain(&mut e, &p, x, false);
        assert!((e.total() - 5.0 * 2.8 * 2.2).abs() < 1e-3);
        assert!(hit_energy(1 | 2, 0, true, true, 1.0).is_none());
        assert_eq!(hit_scale(8, 5, true, 2.0, 3.0), 2.0);
        assert_eq!(hit_scale(0, 5, true, 2.0, 3.0), 1.0);
        assert_eq!(hit_scale(0, 5, false, 2.0, 3.0), 3.0);
        assert!(hit_energy(1, 0x1000_0000, true, true, 1.0).is_none());
        e.set(400.0);
        gain(&mut e, &p, 5.0, false);
        assert!((e.total() - 414.0).abs() < 1e-3);
        gain(&mut e, &p, 5.0, true);
        assert!((e.total() - 414.0).abs() < 1e-3);
    }

    #[test]
    fn gauge_state() {
        let p = EnergyParams::default();
        let mut c = EnergyClock::default();
        let mut e = cells();
        assert_eq!(c.tick(&mut e, &p, 1.0), None);
        e.set(100.0);
        assert_eq!(c.tick(&mut e, &p, 1.0), Some(GaugeState::OneCell));
        e.set(0.0);
        assert_eq!(c.tick(&mut e, &p, 1.0), Some(GaugeState::Empty));
        e.set(960.0);
        assert_eq!(c.tick(&mut e, &p, 1.0), Some(GaugeState::Normal));
    }
}
