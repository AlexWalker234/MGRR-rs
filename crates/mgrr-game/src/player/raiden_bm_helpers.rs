//! Raiden's Blade Mode energy HUD feed, the gated drain, the held-list
//! test, the blade-contact effects, the area button prompts and the
//! dive-kill marker (`0x00BC2BD0`–`0x00BC8DE0`, functions.md "Raiden:
//! inputs, Blade Mode energy, effect zones, multipliers").
//!
//! Pure functions over the fields the exe reads; the engine side effects
//! (HUD records, effect spawns, physics casts) come back as values for the
//! caller to perform.

use super::blade::Energy;
use super::energy::{EnergyClock, EnergyParams};
use super::vitals::Life;

// ---------------------------------------------------------------- 0x00BC2BD0

/// What `0x00BC2BD0` sends to the HUD.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EnergyHud<'a, C> {
    /// Single-gauge mode (`DAT_01BEA090` bit 31): `0x00CB8BF0(life, max)`,
    /// both converted to float; the flags go to `DAT_01DC0DF0` (critical)
    /// and `DAT_01DC0DEC` (low).
    Gauge { life: f32, max: f32 },
    /// Otherwise each cell `i` goes to `0x00CB7A60(i, &cell)`, then
    /// `0x00CB7A40(count)`; the flags go to `DAT_01DC089C` / `DAT_01DC0898`
    /// and `+0x33E0` to `DAT_01DC088C`.
    Cells { cells: &'a [C], w_33e0: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnergyHudOut<'a, C> {
    pub hud: EnergyHud<'a, C>,
    /// `0x00B7CB80`: life below 10 %.
    pub critical: bool,
    /// `0x00B7CC20`: life below 30 %.
    pub low: bool,
}

/// `enabled` is `+0x3B98`; `cells` the `+0x3820` array (`+0x3828` long).
/// Original: 0x00BC2BD0 (Raiden: energy / life HUD feed)
pub fn energy_hud<'a, C>(enabled: bool, life: &Life, cells: &'a [C], w_33e0: u32) -> Option<EnergyHudOut<'a, C>> {
    if !enabled {
        return None;
    }
    let hud = if life.prologue {
        EnergyHud::Gauge { life: life.current as f32, max: life.max() as f32 }
    } else {
        EnergyHud::Cells { cells, w_33e0 }
    };
    Some(EnergyHudOut { hud, critical: life.below_tenth(), low: life.below_third() })
}

// ---------------------------------------------------------------- 0x00BC31D0

/// `0x00BC3000` unless `DAT_01BEA090` bit 1 is set or `+0x3854` (a
/// no-drain timer) is still positive. Returns whether it drained.
/// Original: 0x00BC31D0 (Raiden: gated energy drain)
pub fn gated_consume(
    global_flags: u32,
    no_drain: f32,
    clock: &mut EnergyClock,
    e: &mut Energy,
    p: &EnergyParams,
    amount: f32,
) -> bool {
    if global_flags & 2 != 0 || no_drain > 0.0 {
        return false;
    }
    clock.consume(e, p, amount);
    true
}

// ---------------------------------------------------------------- 0x00BC4610

/// Whether `target` is one of the handles in the list at `+0x1044`
/// (`+0x104C` entries), each resolved through `0x00A81330`; a null target
/// or unresolved handles never match.
/// Original: 0x00BC4610 (Raiden: list holds process)
pub fn list_holds<H, P: PartialEq>(list: &[H], target: Option<&P>, mut resolve: impl FnMut(&H) -> Option<P>) -> bool {
    let Some(t) = target else { return false };
    list.iter().any(|h| resolve(h).as_ref() == Some(t))
}

// ---------------------------------------------------- 0x00BC89D0 / 0x00BC8A30

/// An effect request (`0x004039A0(id, owner object, 0)`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FxRequest {
    pub id: u32,
    /// `0x00DFFB20(binding)` when nonzero.
    pub binding: Option<u32>,
    /// `0x00A8C930(0, ..)` at this position; `None`: `0x00A8C8B0` to the
    /// `+0x4B0` attachment.
    pub at: Option<[f32; 4]>,
}

/// The request `0x00BC89D0` sends to `+0x4B0`.
/// Original: 0x00BC89D0 (Raiden: attached effect)
pub fn attached_fx(id: u32, binding: u32) -> FxRequest {
    FxRequest { id, binding: (binding != 0).then_some(binding), at: None }
}

/// One record of the blade contact query (`+0xDD4`): byte `+0x18` and the
/// rigid body at `+0x10`, with its user word 9 (`0x00915990(9)`, material).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactHit {
    pub kind: u8,
    pub has_body: bool,
    pub material: u32,
}

/// Material words that switch the spark effect.
pub const CONTACT_FX: u32 = 0x14B;
pub const CONTACT_FX_ALT: u32 = 0x14C;

/// The first half of `0x00BC8A30`: the `+0xDD8` flag (touching) and the
/// spark effect. `hits` is the previous cast's result (`None` when
/// `0x00907640` has none), `at` its hit position.
/// Original: 0x00BC8A30 (Raiden: blade contact) -- result half
pub fn blade_contact(hits: Option<&[ContactHit]>, at: [f32; 4], action: u32, phase: u32) -> (bool, Option<FxRequest>) {
    let Some(h) = hits.unwrap_or(&[]).iter().find(|h| h.kind == 1 && h.has_body) else {
        return (false, None);
    };
    if action != 1 || phase >= 4 {
        return (true, None);
    }
    let id = if h.material == 8 || h.material == 0x10 { CONTACT_FX_ALT } else { CONTACT_FX };
    (true, Some(FxRequest { id, binding: None, at: Some(at) }))
}

/// The cast `0x00BC8A30` issues for the next frame (`0x0090FB00`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactCast {
    /// Raiden's `+0x40`.
    pub origin: [f32; 4],
    /// The model root (`0x00A12210(0)` `+0x40`) minus `origin`.
    pub delta: [f32; 4],
    pub radius: f32,
    pub mask: u32,
    /// `(0x009F8B40() << 16) | 5`.
    pub filter: u32,
}

pub const CONTACT_RADIUS: f32 = 0.05;
pub const CONTACT_MASK: u32 = 0x3FF_001B;

/// Original: 0x00BC8A30 (Raiden: blade contact) -- cast half
pub fn contact_cast(origin: [f32; 4], root: [f32; 4], group: u32) -> ContactCast {
    let delta = std::array::from_fn(|i| root[i] - origin[i]);
    ContactCast { origin, delta, radius: CONTACT_RADIUS, mask: CONTACT_MASK, filter: (group << 16) | 5 }
}

// ---------------------------------------------------------------- 0x00BC8C50

/// What `0x00BC8C50` does for an area (kind at area `+0x5C`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AreaPrompt {
    /// `0x00CBC8F0(mask, 1)`: the HUD button prompt.
    Button(u32),
    /// `0x00B85350(time, +0x33B0, +0x33B4, 1, 1, 0.1)`: a Chance slow.
    Slow { time: f32, em_rate: f32, pl_rate: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AreaPromptIn {
    /// Area `+0x5C`.
    pub kind: u32,
    /// `DAT_01BEA090` bit 31.
    pub single_gauge: bool,
    /// `0x00BC3230(0)`.
    pub energy_full: bool,
    /// `0x00B80840`.
    pub free_action: bool,
    /// `0x00C15520` (area kind below 0x1000).
    pub area_ok: bool,
    /// `+0xF54`.
    pub slow_enabled: bool,
    /// `+0x33B8` / `+0x33B0` / `+0x33B4`.
    pub slow_time: f32,
    pub em_rate: f32,
    pub pl_rate: f32,
    /// `0x00416D50(0x20)` (not identified).
    pub mode_20: bool,
}

/// Original: 0x00BC8C50 (Raiden: area prompt by kind)
pub fn area_prompt(a: &AreaPromptIn) -> Option<AreaPrompt> {
    let kind_ok = a.kind != 8 || a.single_gauge || a.energy_full;
    if !(a.free_action && kind_ok && a.area_ok) {
        return None;
    }
    let slow = |time| AreaPrompt::Slow { time, em_rate: a.em_rate, pl_rate: a.pl_rate };
    match a.kind {
        1 => Some(AreaPrompt::Button(0x400_0000)),
        2 | 6 | 7 => Some(AreaPrompt::Button(2)),
        3 => Some(AreaPrompt::Button(0x102)),
        4 => a.slow_enabled.then(|| slow(a.slow_time)),
        5 => a.slow_enabled.then(|| slow(90.0)),
        8 if a.mode_20 => None,
        8 | 9 => Some(AreaPrompt::Button(10)),
        _ => Some(AreaPrompt::Button(0x280_0000)),
    }
}

// ---------------------------------------------------------------- 0x00BC8DE0

/// What `0x00BC8DE0` reads of a target (`0x00C4E230`'s candidate or the
/// kept `+0x12B4`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DiveInfo {
    /// `+0x34` nonzero.
    pub alive: bool,
    /// Its handle resolves (`0x00A81330`).
    pub resolves: bool,
    /// `0x00A7C8A0` nonzero.
    pub has_obj: bool,
    /// The enemy's `+0x814` (`0x0085BF90`).
    pub enemy_state: u32,
}

/// `+0x12B4` (target), `+0x12B8` (timer), `+0x12BC`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DiveMark<H> {
    pub kept: Option<H>,
    pub timer: f32,
    pub w_12bc: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DiveOut {
    /// `0x00EAA6E0(10, 0)` (the marker effect stops).
    pub stop_fx: bool,
    /// Effect `0xF2` at the new target (bound to `+0x12C0`).
    pub spawn_fx: bool,
    /// `+0xBB4 = 3.0`.
    pub hold_bb4: bool,
}

pub const DIVE_FX: u32 = 0xF2;
pub const DIVE_TIMER: f32 = 30.0;
pub const DIVE_RANGE: f32 = 10.0;

/// `blocked` folds the exe's gate: `DAT_01BEA094 & 0x20000000`,
/// `vtable+0x32C`, `DAT_01BEA060 & (0x2000000|0x40000000|0x8000000|0x400)`,
/// `vtable+0x368`, `vtable+0x36C`. `cand` is `0x00C4E230(+0x4F0, 10.0)`.
/// Original: 0x00BC8DE0 (Raiden: dive-kill target mark)
pub fn dive_mark<H: Copy + PartialEq>(
    m: &mut DiveMark<H>,
    blocked: bool,
    cand: Option<H>,
    info: impl Fn(H) -> DiveInfo,
) -> DiveOut {
    let mut out = DiveOut::default();
    if blocked {
        *m = DiveMark { kept: None, timer: 0.0, w_12bc: 0 };
        out.stop_fx = true;
        return out;
    }
    let kept_ok = m.kept.is_some_and(|k| {
        let i = info(k);
        i.resolves && i.alive
    });
    if !kept_ok {
        out.stop_fx = true;
        if let Some(c) = cand {
            let i = info(c);
            if i.alive && i.resolves && i.has_obj && i.enemy_state < 4 {
                m.timer = DIVE_TIMER;
                m.kept = Some(c);
                out.spawn_fx = i.resolves;
            }
        }
    } else if cand.is_none() || m.kept != cand {
        *m = DiveMark { kept: None, timer: 0.0, w_12bc: 0 };
    } else {
        m.kept = cand;
        m.timer = DIVE_TIMER;
    }
    out.hold_bb4 = m.kept.is_some_and(|k| {
        let i = info(k);
        i.resolves && i.alive
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::blade::BladeParams;

    fn life(current: i32, prologue: bool) -> Life {
        Life { current, base_max: 100, per_item: 0, items: Some(0), prologue }
    }

    #[test]
    fn hud_feed() {
        let cells = [(1.0f32, 2.0f32); 3];
        assert!(energy_hud(false, &life(5, false), &cells, 0).is_none());
        let o = energy_hud(true, &life(5, false), &cells, 7).unwrap();
        assert_eq!(o.hud, EnergyHud::Cells { cells: &cells[..], w_33e0: 7 });
        assert!(o.critical && o.low);
        let o = energy_hud(true, &life(20, true), &cells, 7).unwrap();
        assert_eq!(o.hud, EnergyHud::Gauge { life: 20.0, max: 100.0 });
        assert!(!o.critical && o.low);
    }

    #[test]
    fn drain_gate() {
        let p = EnergyParams::default();
        let mut e = Energy::new(false, &BladeParams::default(), 2);
        let full = e.total();
        let mut c = EnergyClock::default();
        assert!(!gated_consume(2, 0.0, &mut c, &mut e, &p, 50.0));
        assert!(!gated_consume(0, 0.1, &mut c, &mut e, &p, 50.0));
        assert_eq!(e.total(), full);
        assert!(gated_consume(0, 0.0, &mut c, &mut e, &p, 50.0));
        assert_eq!(e.total(), full - 50.0);
    }

    #[test]
    fn holds() {
        let list = [1u32, 2, 3];
        let res = |h: &u32| (*h != 2).then_some(*h * 10);
        assert!(list_holds(&list, Some(&30), res));
        assert!(!list_holds(&list, Some(&20), res));
        assert!(!list_holds(&list, None, res));
    }

    #[test]
    fn contact() {
        let h = |kind, has_body, material| ContactHit { kind, has_body, material };
        let at = [1.0, 2.0, 3.0, 1.0];
        assert_eq!(blade_contact(None, at, 1, 0), (false, None));
        assert_eq!(blade_contact(Some(&[h(0, true, 8), h(1, false, 8)]), at, 1, 0), (false, None));
        let (t, fx) = blade_contact(Some(&[h(0, true, 8), h(1, true, 3), h(1, true, 8)]), at, 1, 3);
        assert!(t);
        assert_eq!(fx, Some(FxRequest { id: CONTACT_FX, binding: None, at: Some(at) }));
        assert_eq!(blade_contact(Some(&[h(1, true, 0x10)]), at, 1, 0).1.unwrap().id, CONTACT_FX_ALT);
        assert_eq!(blade_contact(Some(&[h(1, true, 8)]), at, 1, 4), (true, None));
        assert_eq!(blade_contact(Some(&[h(1, true, 8)]), at, 2, 0), (true, None));
        let c = contact_cast([1.0, 1.0, 1.0, 1.0], [2.0, 3.0, 4.0, 1.0], 3);
        assert_eq!(c.delta, [1.0, 2.0, 3.0, 0.0]);
        assert_eq!(c.filter, 0x3_0005);
        assert_eq!(attached_fx(9, 0).binding, None);
        assert_eq!(attached_fx(9, 4).binding, Some(4));
    }

    #[test]
    fn prompts() {
        let base = AreaPromptIn { free_action: true, area_ok: true, slow_time: 40.0, em_rate: 0.5, pl_rate: 0.25, ..Default::default() };
        let k = |kind| area_prompt(&AreaPromptIn { kind, ..base });
        assert_eq!(k(1), Some(AreaPrompt::Button(0x400_0000)));
        assert_eq!(k(6), Some(AreaPrompt::Button(2)));
        assert_eq!(k(3), Some(AreaPrompt::Button(0x102)));
        assert_eq!(k(4), None);
        assert_eq!(k(0), Some(AreaPrompt::Button(0x280_0000)));
        assert_eq!(k(9), Some(AreaPrompt::Button(10)));
        // Kind 8 needs a full gauge (or the single gauge) and flag 0x20 clear.
        assert_eq!(k(8), None);
        assert_eq!(area_prompt(&AreaPromptIn { kind: 8, energy_full: true, ..base }), Some(AreaPrompt::Button(10)));
        assert_eq!(area_prompt(&AreaPromptIn { kind: 8, single_gauge: true, mode_20: true, ..base }), None);
        let slow = AreaPromptIn { slow_enabled: true, ..base };
        assert_eq!(area_prompt(&AreaPromptIn { kind: 4, ..slow }), Some(AreaPrompt::Slow { time: 40.0, em_rate: 0.5, pl_rate: 0.25 }));
        assert_eq!(area_prompt(&AreaPromptIn { kind: 5, ..slow }), Some(AreaPrompt::Slow { time: 90.0, em_rate: 0.5, pl_rate: 0.25 }));
        assert_eq!(area_prompt(&AreaPromptIn { kind: 1, free_action: false, ..base }), None);
        assert_eq!(area_prompt(&AreaPromptIn { kind: 1, area_ok: false, ..base }), None);
    }

    #[test]
    fn dive_marker() {
        let good = DiveInfo { alive: true, resolves: true, has_obj: true, enemy_state: 0 };
        let info = move |h: u32| match h {
            1 | 2 => good,
            3 => DiveInfo { enemy_state: 4, ..good },
            _ => DiveInfo::default(),
        };
        let mut m = DiveMark::default();
        // New mark.
        let o = dive_mark(&mut m, false, Some(1), info);
        assert_eq!(o, DiveOut { stop_fx: true, spawn_fx: true, hold_bb4: true });
        assert_eq!((m.kept, m.timer), (Some(1), DIVE_TIMER));
        // Same candidate: kept, timer refreshed.
        m.timer = 5.0;
        let o = dive_mark(&mut m, false, Some(1), info);
        assert_eq!(o, DiveOut { stop_fx: false, spawn_fx: false, hold_bb4: true });
        assert_eq!(m.timer, DIVE_TIMER);
        // A different candidate drops it (no new mark this frame).
        let o = dive_mark(&mut m, false, Some(2), info);
        assert_eq!(o, DiveOut::default());
        assert_eq!(m.kept, None);
        // An enemy in state 4+ is not marked.
        let o = dive_mark(&mut m, false, Some(3), info);
        assert_eq!(o, DiveOut { stop_fx: true, ..Default::default() });
        // Blocked clears.
        dive_mark(&mut m, false, Some(1), info);
        let o = dive_mark(&mut m, true, Some(1), info);
        assert!(o.stop_fx && !o.hold_bb4);
        assert_eq!(m, DiveMark::default());
    }
}
