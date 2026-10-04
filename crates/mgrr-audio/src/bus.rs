//! The bus hierarchy of `Init.bnk` (Wwise `CAkBus`): routing, bus volumes and
//! **auto-ducking** (`docs/audio.md` "Buses and ducking").
//!
//! Every voice and music clip plays into an output bus: the first node of
//! its parent chain with a non-zero `OverrideBusId` (else the master bus).
//! A bus that has sound playing in it (or in a child bus) ducks the buses on
//! its duck list:
//!
//! * the duck ramps the target's volume to `volume_db` over `fade_out_ms`
//!   (linear in dB for curve 4, the only curve MGR:R uses);
//! * after the ducking bus went silent it holds for `recovery_ms`, then
//!   ramps back to 0 dB over `fade_in_ms`;
//! * the ducks on one target add up, floored at the *target's*
//!   `max_duck_db` (BGM: −3 dB; so the radio's −6 dB duck lowers the music by
//!   3 dB and the sound effects (`SE`, no floor) by 6 dB).
//!
//! A voice's gain is the product of its bus chain's (volume + duck) gains,
//! evaluated at both ends of each 800-frame block and ramped linearly
//! between (no zipper noise).
//!
//! DEVIATION: Wwise ducks per audio frame of its own thread (1024 samples);
//! we update once per mixer block. Bus effects, RTPCs, HDR, channel
//! configurations are not applied.

use crate::engine::db_to_gain;
use mgrr_formats::bnk::Bus;
use std::collections::{HashMap, HashSet};

/// `MASTER_AUDIO_BUS` (FNV-1 of the name, `Wwise_IDs.h`).
pub const MASTER_BUS: u32 = 3_803_692_087;

/// One duck entry's envelope: `level` in 0..1 of its `volume_db`.
#[derive(Debug, Clone, Copy, Default)]
struct DuckEnv {
    level: f32,
    /// Output frames the ducking bus has been silent.
    silent: u64,
}

#[derive(Debug, Default)]
pub struct Buses {
    pub buses: HashMap<u32, Bus>,
    envs: HashMap<(u32, usize), DuckEnv>,
    /// Gain of each bus chain at the start of the current block.
    prev: HashMap<u32, f32>,
    /// Gain at the end of the current block.
    cur: HashMap<u32, f32>,
}

impl Buses {
    pub fn insert(&mut self, bus: Bus) {
        self.buses.insert(bus.id, bus);
    }

    pub fn is_empty(&self) -> bool {
        self.buses.is_empty()
    }

    /// The bus and its ancestors up to the master bus.
    pub fn chain(&self, bus: u32) -> Vec<u32> {
        let mut out = Vec::new();
        let mut b = bus;
        while b != 0 && out.len() < 16 && !out.contains(&b) {
            out.push(b);
            b = self.buses.get(&b).map_or(0, |x| x.parent);
        }
        out
    }

    /// Current duck of `target` in dB (≤ 0), floored at its `max_duck_db`.
    pub fn duck_db(&self, target: u32) -> f32 {
        let mut db = 0.0;
        for (&(src, i), env) in &self.envs {
            if let Some(d) = self.buses.get(&src).and_then(|b| b.ducks.get(i)) {
                if d.bus == target {
                    db += env.level * d.volume_db;
                }
            }
        }
        let floor = self.buses.get(&target).map_or(-96.3, |b| b.max_duck_db);
        db.max(floor.min(0.0))
    }

    fn chain_gain(&self, bus: u32) -> f32 {
        self.chain(bus).iter().map(|b| db_to_gain(self.buses.get(b).map_or(0.0, |x| x.volume_db()) + self.duck_db(*b))).product()
    }

    /// Advances the duck envelopes by one block of `frames` frames. `active`
    /// = output buses with sound this block (their ancestors count too).
    pub fn update(&mut self, active: &HashSet<u32>, frames: u64, rate: u32) {
        let mut on: HashSet<u32> = HashSet::new();
        for &b in active {
            on.extend(self.chain(b));
        }
        let ms = |f: u64| f as f32 * 1000.0 / rate as f32;
        let ids: Vec<u32> = self.buses.values().filter(|b| !b.ducks.is_empty()).map(|b| b.id).collect();
        for id in ids {
            let (ducks, recovery) = {
                let b = &self.buses[&id];
                (b.ducks.clone(), b.recovery_ms as f32)
            };
            let playing = on.contains(&id);
            for (i, d) in ducks.iter().enumerate() {
                let env = self.envs.entry((id, i)).or_default();
                if playing {
                    env.silent = 0;
                    env.level = (env.level + ms(frames) / (d.fade_out_ms.max(1) as f32)).min(1.0);
                } else if env.level > 0.0 {
                    env.silent += frames;
                    if ms(env.silent) > recovery {
                        env.level = (env.level - ms(frames) / (d.fade_in_ms.max(1) as f32)).max(0.0);
                    }
                }
            }
        }
        self.envs.retain(|_, e| e.level > 0.0 || e.silent == 0);
        self.prev = std::mem::take(&mut self.cur);
        let all: Vec<u32> = self.buses.keys().copied().collect();
        for b in all {
            let g = self.chain_gain(b);
            self.cur.insert(b, g);
        }
    }

    /// (start, end) gain of output bus `bus` over the current block.
    pub fn block_gain(&self, bus: u32) -> (f32, f32) {
        let end = self.cur.get(&bus).copied().unwrap_or(1.0);
        (self.prev.get(&bus).copied().unwrap_or(end), end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mgrr_formats::bnk::Duck;

    fn bus(id: u32, parent: u32, max_duck_db: f32, ducks: Vec<Duck>) -> Bus {
        Bus {
            id,
            parent,
            props: Vec::new(),
            kill_newest: false,
            use_virtual: false,
            max_instances: 0,
            max_instances_override_parent: false,
            channel_config: 0x3F,
            recovery_ms: 1000,
            max_duck_db,
            ducks,
        }
    }

    /// The radio bus ducks the music −6 dB, floored at the music bus's −3.
    #[test]
    fn radio_ducks_bgm() {
        let mut b = Buses::default();
        b.insert(bus(1, 0, -96.3, vec![]));
        b.insert(bus(2, 1, -3.0, vec![]));
        b.insert(bus(3, 1, -9.0, vec![Duck { bus: 2, volume_db: -6.0, fade_out_ms: 1000, fade_in_ms: 1000, curve: 4, target_prop: 4 }]));
        b.insert(bus(4, 3, -96.3, vec![]));
        let on: HashSet<u32> = [4].into();
        // 0.5 s in: −3 dB (half of −6, at the floor).
        for _ in 0..30 {
            b.update(&on, 800, 48_000);
        }
        assert!((b.duck_db(2) + 3.0).abs() < 1e-3);
        for _ in 0..60 {
            b.update(&on, 800, 48_000);
        }
        assert!((b.duck_db(2) + 3.0).abs() < 1e-3);
        // Silent: held for the recovery second, then back up over 1 s.
        let off = HashSet::new();
        for _ in 0..60 {
            b.update(&off, 800, 48_000);
        }
        assert!((b.duck_db(2) + 3.0).abs() < 1e-3);
        for _ in 0..61 {
            b.update(&off, 800, 48_000);
        }
        assert_eq!(b.duck_db(2), 0.0);
        let (g0, g1) = b.block_gain(2);
        assert!((g0 - 1.0).abs() < 1e-4 && (g1 - 1.0).abs() < 1e-4);
    }
}
