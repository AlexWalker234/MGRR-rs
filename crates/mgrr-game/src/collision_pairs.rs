//! The collision manager's group pairs and owner rule (`docs/combat.md`,
//! "Collision groups").
//!
//! Every attack / defence collision gets a group (`0x00D7C050`: the shape
//! maker's first argument to `+0x36C`) and an owner key (second argument
//! to `+0x370`). The manager's pass `0x00D7DC80` tests an attack
//! collision (list `+8`) against a defence collision (list `+0x10`) only
//! when the group mask (`DAT_01DC52E0`, filled by `0x00D791E0`) pairs
//! their groups and they do not share a non-zero owner key; then the
//! owner list and the shape test.
//!
//! Groups in R-00:
//! * attacks of `0x00A9F960` (every character's `AttackTrack` builder):
//!   the owner's `+0x640` (Raiden 1 from his init `0x00C02660`, enemies 2
//!   from `BehaviorEmBase`'s init `0x00AC7C10`), 5 when the record's
//!   `+0x8C` has `0x1000000`, 1 when it has `0x40000` ([`attack_group`]);
//! * Raiden's `DefenseCol`s (`0x00C02660`): the body 1, set 3 3, set 1
//!   `0x10`; the enemies' hit bodies 2 (`0x00A93B70(.., 2)`: soldiers
//!   `0x00B33200` / `0x00B34C00`, the Gekko's startup `0x00B722B0`, RAY's
//!   `0x00AF6E90`, the roof body's `0x0054D190`); RAY's pods' set-0
//!   capsule 2 (`0x00ACBE80`);
//! * bullets: kind 0's hit capsule `0xB` (`0x00AD3C90`; 2 / `0xC` by
//!   `+0x9CC`), the rocket's and the pods' `0xC`, RAY's carried laser `0xE`
//!   (`0x00ACB780`), the impact wave 5 (`0x00ACB220` → `0x00A94010`).
//!
//! Owner keys: a model's key (`0x009F8B40` / `0x009F8B60`, its `+0x4D8` or
//! `*+0x4CC`) for its own hit bodies and `AttackTrack` volumes; a bullet's
//! `+0xB9C` (its description's `+0x170`, which the shooter fills with its
//! own key: the soldier's rifle `0x00B38210` and rocket `0x00B38500`,
//! RAY's lasers `0x00AF95F0` and the tower's `0x005511C0`) for its hit
//! capsule, its set-0 capsule and its blast (`0x00ACB220`: block `+0x138`).

/// Raiden's body (set 0) and the attacks of an owner with `+0x640` 1.
pub const RAIDEN: u32 = 1;
/// The enemies' hit bodies and attacks (`+0x640` 2).
pub const ENEMY: u32 = 2;
/// Raiden's set 3 (the slash deflect window).
pub const MISSILE_SET: u32 = 3;
/// The impact wave.
pub const IMPACT_WAVE: u32 = 5;
/// Kind-0 bullets' hit capsule.
pub const BULLET: u32 = 0xB;
/// The rocket's and RAY's pods' hit capsule.
pub const ROCKET: u32 = 0xC;
/// RAY's carried laser.
pub const LASER: u32 = 0xE;
/// Raiden's set 1 (the free-run deflect).
pub const FREE_RUN_SET: u32 = 0x10;

/// The pairs `0x00D791E0` registers: attack group → the defence groups it
/// meets.
/// Original: 0x00D791E0
pub const PAIRS: [(u32, &[u32]); 13] = [
    (1, &[2, 9, 4]),
    (2, &[1, 9, 4]),
    (5, &[1, 2, 9, 4]),
    (6, &[1]),
    (7, &[2, 8, 9, 4]),
    (8, &[1, 7, 9, 4]),
    (11, &[1, 2, 16, 9, 4]),
    (12, &[1, 2, 9, 4, 3]),
    (14, &[1, 2, 9, 4]),
    (9, &[9, 10]),
    (10, &[9]),
    (15, &[15, 16]),
    (16, &[16]),
];

/// The group mask: does an attack collision of group `attack` meet a
/// defence collision of group `defence`?
/// Original: 0x00D791E0 (the mask `DAT_01DC52E0` it fills)
pub fn meets(attack: u32, defence: u32) -> bool {
    PAIRS.iter().any(|(a, d)| *a == attack && d.contains(&defence))
}

/// The group `0x00A9F960` gives an `AttackTrack` collision: the owner's
/// `+0x640`, 5 with record `+0x8C` bit `0x1000000`, 1 with bit `0x40000`
/// (tested last).
/// Original: 0x00A9F960 (the group argument of the shape makers)
pub fn attack_group(owner_group: u32, f8c: u32) -> u32 {
    let mut g = owner_group;
    if f8c & 0x0100_0000 != 0 {
        g = IMPACT_WAVE;
    }
    if f8c & 0x0004_0000 != 0 {
        g = RAIDEN;
    }
    g
}

/// The manager's group and owner tests for one pair: the mask pairs the
/// groups, and the owner keys (`+0x370`) are not the same non-zero key (a
/// collision never meets its own owner's). `None` is key 0.
/// Original: 0x00D7DC80 (the `DAT_01DC52E0` call and the `+0x370` test)
pub fn pairs<K: PartialEq>(attack: u32, attack_key: Option<K>, defence: u32, defence_key: Option<K>) -> bool {
    let own = matches!((&attack_key, &defence_key), (Some(a), Some(d)) if a == d);
    meets(attack, defence) && !own
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_and_owner_rule() {
        // Raiden's attacks meet the enemies' bodies, not his own sets.
        assert!(meets(RAIDEN, ENEMY));
        assert!(!meets(RAIDEN, RAIDEN));
        // Enemy attacks meet his body only (not sets 3 / 1).
        assert!(meets(ENEMY, RAIDEN) && !meets(ENEMY, MISSILE_SET) && !meets(ENEMY, FREE_RUN_SET));
        // The laser meets his body and enemy bodies, not the deflect sets.
        assert!(meets(LASER, RAIDEN) && meets(LASER, ENEMY) && !meets(LASER, MISSILE_SET));
        // The rocket's capsule meets set 3; kind 0 meets set 1.
        assert!(meets(ROCKET, MISSILE_SET) && meets(BULLET, FREE_RUN_SET));
        assert!(meets(IMPACT_WAVE, ENEMY));
        // Own owner.
        assert!(!pairs(IMPACT_WAVE, Some(7), ENEMY, Some(7)));
        assert!(pairs(IMPACT_WAVE, Some(7), ENEMY, Some(8)));
        assert!(pairs::<u32>(IMPACT_WAVE, None, ENEMY, None));
        assert_eq!(attack_group(ENEMY, 0x0100_0000), IMPACT_WAVE);
        assert_eq!(attack_group(ENEMY, 0x0104_0000), RAIDEN);
        assert_eq!(attack_group(RAIDEN, 0), RAIDEN);
    }
}
