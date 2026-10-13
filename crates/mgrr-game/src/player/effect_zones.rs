//! Raiden's effect zones (`Pl0000 +0x297C`, 0x20-byte records, count
//! `+0x2984`, capacity `+0x2980`): spheres other objects register around
//! him, with a lifetime, which put an effect on him while he stands inside.
//! Kind 0 shows effect `0x55` (`+0x2990`), kind 1 effect `0x58`
//! (`+0x2A40`, the chaff grenade's glitter: its stop sound is
//! `wp1040_se_grenade_kirakira_stop`).
//!
//! Adders: bullet kinds 0x11 / 0x29 (`0x00AE4E70`, both kinds), `0x0052FF40`,
//! `0x00AD30A0`, `0x00AD33B0`, `0x00AE32E0` (kind 0). None of them is
//! ported, so nothing registers a zone yet.
//!
//! Not ported here: the record's owner handle (`+0x18`, from the adder's
//! `param_2` object), the effects themselves (the caller plays `effect`
//! ids from `ZoneEvent`), the `+0x2BA8` mash-out timer at the end of
//! `0x00BC3690` (its setter was not traced).

use bevy::math::Vec3;

/// The zone kinds (`+0x1C`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneKind {
    /// `0x00BC39F0`.
    Effect55,
    /// `0x00BC3B00`.
    Glitter,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zone {
    pub centre: Vec3,
    /// `+0x10`.
    pub radius: f32,
    /// `+0x14`, frames.
    pub timer: f32,
    pub kind: ZoneKind,
}

/// What `tick` asks the caller to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneEvent {
    /// Effect `0x55` / `0x58` at Raiden (`0x004039A0` → `0x00A8C930`).
    Enter(ZoneKind),
    /// The effect faded over 90 frames (`0x00EAA6E0(90)`); kind 1 also
    /// plays `wp1040_se_grenade_kirakira_stop`.
    Leave(ZoneKind),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct EffectZones {
    pub zones: Vec<Zone>,
    /// `+0x2980`. *not found*: the value the init writes (the port takes 16).
    pub capacity: usize,
    /// `+0x2BA0` / `+0x2BA4`: inside a kind-0 / kind-1 zone at the last tick.
    pub inside: [bool; 2],
}

impl EffectZones {
    pub fn new() -> EffectZones {
        EffectZones { capacity: 16, ..Default::default() }
    }

    /// Adds a zone while below the capacity (under the `+0xBC0` lock).
    /// Original: 0x00BC39F0 (Pl0000_addEffectZone)
    /// Original: 0x00BC3B00 (Pl0000_addGlitterZone)
    pub fn add(&mut self, kind: ZoneKind, centre: Vec3, radius: f32, frames: f32) {
        if self.zones.len() < self.capacity {
            self.zones.push(Zone { centre, radius, timer: frames, kind });
        }
    }

    /// Whether `p` is inside a zone of each kind, with `margin` added to
    /// the radii (inclusive).
    /// Original: 0x00BC3C20 (Pl0000_inEffectZones)
    pub fn test(&self, p: Vec3, margin: f32) -> [bool; 2] {
        let mut out = [false; 2];
        for z in &self.zones {
            let r = z.radius + margin;
            if p.distance_squared(z.centre) <= r * r {
                out[z.kind as usize] = true;
            }
        }
        out
    }

    /// The zones' part of `Pl0000`'s pre-update: timers down by `dt`
    /// (`DAT_01BE942C`; set to −1 under `DAT_01BEA060` `0x40000000` /
    /// `0x8000000`, `flush`), expired zones removed in order, then the
    /// enter / leave of each kind at Raiden's position. While inside a
    /// kind-0 zone the exe also sets `DAT_01BEAA88` bit 31.
    /// Original: 0x00BC3690 (Pl0000_effectZones)
    pub fn tick(&mut self, raiden: Vec3, dt: f32, flush: bool) -> Vec<ZoneEvent> {
        for z in &mut self.zones {
            z.timer -= dt;
            if flush {
                z.timer = -1.0;
            }
        }
        self.zones.retain(|z| z.timer > 0.0);
        let now = self.test(raiden, 0.0);
        let mut ev = Vec::new();
        for (i, kind) in [ZoneKind::Effect55, ZoneKind::Glitter].into_iter().enumerate() {
            if now[i] && !self.inside[i] {
                ev.push(ZoneEvent::Enter(kind));
            } else if !now[i] && self.inside[i] {
                ev.push(ZoneEvent::Leave(kind));
            }
            self.inside[i] = now[i];
        }
        ev
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_expire_leave() {
        let mut z = EffectZones::new();
        z.add(ZoneKind::Glitter, Vec3::ZERO, 2.0, 3.0);
        assert_eq!(z.tick(Vec3::X, 1.0, false), vec![ZoneEvent::Enter(ZoneKind::Glitter)]);
        assert_eq!(z.tick(Vec3::X, 1.0, false), vec![]);
        assert_eq!(z.test(Vec3::new(2.5, 0.0, 0.0), 0.5), [false, true]);
        assert_eq!(z.tick(Vec3::X, 1.0, false), vec![ZoneEvent::Leave(ZoneKind::Glitter)]);
        assert!(z.zones.is_empty());
    }
}
