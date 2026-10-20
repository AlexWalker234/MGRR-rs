//! Item possessions (`cItemPossessionBase` and its Gun / Grenade / Cure /
//! HeatKnife subclasses): how many of an item Raiden holds, the gun magazine,
//! and what using a cure item gives.
//!
//! The exe keeps one possession object per item in the list at
//! `PTR_DAT_01886EA4`. Each object copies the item's 0x48-byte description
//! (`0x00949290`) to `+0x08` and keeps the count at `+0x54`, the maximum at
//! `+0x58` and the flags at `+0x04` (`0x10000` = empty).
//!
//! Engine side effects (the get message `0x00CBAC80`, sound effects
//! `0x00E5E050`, the heal / energy calls `0x00B94770` / `0x00BE8310`, the HUD
//! vfunc `+0x70` of `0x00C1B9A0`) are returned as [`Effect`]s, not performed.
//! Not ported: the object at `+0x50` (`0x00949590` runs it through
//! `0x00A7CE90`; the destructors free it with `0x00A805F0`).

/// The empty flag at `+0x04`.
pub const FLAG_EMPTY: u32 = 0x10000;

/// Costume ids (`DAT_01BEA024`) that raise a cap.
pub const COSTUME_GUN_CAP: u32 = 12;
pub const COSTUME_GRENADE_CAP: u32 = 11;
pub const COSTUME_CURE_CAP: u32 = 10;

/// Item hashes that the cure code tests.
pub const ID_ELECTROLYTE: u32 = 0x0D92_BB0F;
pub const ID_REPAIR: u32 = 0x23A6_F56D;

/// The parts of the 0x48-byte description that the possessions read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Desc {
    /// `+0x00` (possession `+0x08`).
    pub d00: u32,
    /// `+0x04` (possession `+0x0C`): the kind; 7 adds through vfunc `+0x18`.
    pub kind: i32,
    /// `+0x08` (possession `+0x10`): the item hash.
    pub id: u32,
    /// `+0x10`: the maximum count.
    pub max: i32,
    /// `+0x38`: copied by the cure init to `+0x5C`.
    pub d38: i32,
    /// `+0x3C`: the gun reload amount.
    pub d3c: i32,
    /// `+0x40`: the gun ammo cap.
    pub d40: i32,
    /// `+0x44`: the costume cap (gun / grenade / cure).
    pub d44: i32,
}

/// What a possession call asks the engine to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// `0x00CBAC80(n, msg)`: the "got n" message.
    GetMessage { count: i32, msg: u32 },
    /// `0x00E5E050(name, 0)`.
    Se(&'static str),
    /// `0x00B94770(v)`: give life (raw table word).
    Repair(u32),
    /// `0x00BE8310(v)`: give fuel-cell energy (raw table word).
    Electro(u32),
    /// `0x00949BE0` / inline: `DAT_01DC08B0` = not `DAT_01BEA094` bit 18.
    RepairFlag,
    /// `0x00C1B9A0` vfunc `+0x70`: the HUD life refresh.
    HudRefresh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Base,
    Gun,
    Grenade,
    Cure,
    HeatKnife,
}

impl Kind {
    /// The class name and its parent's name.
    /// Original: 0x009496E0 0x009496F0 0x00949910 0x00949920 0x00949B40 0x00949B50 0x0094DAE0 0x0094DAF0 0x0094C290 0x0094C2A0
    pub fn class_names(self) -> (&'static str, &'static str) {
        match self {
            Kind::Base => ("cItemPossessionBase", "cItemBase"),
            Kind::Gun => ("cItemPossessionWeaponGun", "cItemPossessionBase"),
            Kind::Grenade => ("cItemPossessionWeaponGranade", "cItemPossessionBase"),
            Kind::Cure => ("cItemPossessionCure", "cItemPossessionBase"),
            Kind::HeatKnife => ("cItemPossessionWeaponHeatKnife", "cItemPossessionBase"),
        }
    }
}

/// The root item class name.
/// Original: 0x009491E0
pub const ITEM_BASE_NAME: &str = "cItemBase";

/// One possession.
#[derive(Debug, Clone, PartialEq)]
pub struct Possession {
    pub kind: Kind,
    pub flags: u32,
    pub desc: Desc,
    /// `+0x54`.
    pub count: i32,
    /// `+0x58`.
    pub max: i32,
    /// `+0x5C`: gun reserve; grenade costume max; cure `desc+0x38`.
    pub x5c: i32,
    /// `+0x60`: gun cap; cure costume max.
    pub x60: i32,
    /// `+0x64`: gun costume cap.
    pub x64: i32,
    /// `+0x68`: gun magazine.
    pub x68: i32,
    /// `+0x6C`: gun reload amount.
    pub x6c: i32,
    /// `+0x64` of a cure: the value words, five per use (one per
    /// difficulty): repair at words 0 / 5 / 10, electrolyte at 15; the
    /// difficulty is added to the word index (`0x0094DB50`).
    pub cure_table: Vec<u32>,
}

/// The message id of an item hash for the get display.
/// Original: 0x0094AA20
pub fn get_message(id: u32) -> u32 {
    match id {
        0x3855_170F => 0x7D,
        0x4CBF_DA41 => 0x7E,
        0x0D92_BB0F => 0x73,
        0x23A6_F56D => 0x74,
        0x5E77_DF51 => 0x78,
        0x6F23_96E8 => 0x7F,
        0x2A56_86E6 => 0x70,
        0x4B21_1EB7 => 0x71,
        0x3800_CB76 => 0x69,
        0x7089_ED6C => 0x6A,
        0x4B20_F7AE => 0x6B,
        0x20CE_B102 => 0x6C,
        0x126F_FCBB => 0x6D,
        0x70DC_E4D0 => 0x6E,
        0x2250_063D => 0x6F,
        0x1E2E_EB96 => 0x96,
        0x18BA_9938 => 0x97,
        0x53E6_4A9D => 0x98,
        0x154B_4AAB => 0x99,
        0x6929_DB00 => 0x9A,
        0x36F0_36E1 | 0x75D7_5FE5 | 0x2C88_CE8D | 0x4909_6F56 | 0x263B_6DAE | 0x513C_5D38 => 0x90,
        _ => 0x76,
    }
}

/// Possession-block part → its sub-range start.
/// Original: 0x0094A8E0
pub fn part_start(part: i32) -> i32 {
    match part {
        8 => 11,
        9 => 20,
        _ => 0,
    }
}

/// The 11 ids of `DAT_0164FA8C`.
pub const SPECIAL_IDS: [u32; 11] =
    [0x70600, 0x70610, 0x70620, 0xD6022, 0x71002, 0x71003, 0x70630, 0x70640, 0xD6023, 0x71004, 0x71005];

/// Is `id` in `DAT_0164FA8C`.
/// Original: 0x0094BB80
pub fn is_special_id(id: u32) -> bool {
    SPECIAL_IDS.contains(&id)
}

/// The difficulty index for the cure table: the chosen difficulty
/// (`DAT_01B76230`) unless `0x00D46710` is set or the phase is in
/// 0xE00..=0xE20, then the phase difficulty (`0x009C4BF0`).
pub fn cure_difficulty(chosen: usize, phase: u32, d46710: bool, phase_difficulty: usize) -> usize {
    if !d46710 && !(0xE00..=0xE20).contains(&phase) {
        chosen
    } else {
        phase_difficulty
    }
}

impl Possession {
    /// Copies the description (`0x00949290`) then runs the kind's init.
    /// Original: 0x00949290 0x00949780 0x00949970 0x00949BA0 0x00949C60
    pub fn new(kind: Kind, desc: Desc) -> Self {
        let mut p = Possession {
            kind,
            flags: 0,
            desc,
            count: 0,
            max: desc.max,
            x5c: 0,
            x60: 0,
            x64: 0,
            x68: 0,
            x6c: 0,
            cure_table: Vec::new(),
        };
        match kind {
            Kind::Base | Kind::HeatKnife => {}
            Kind::Gun => {
                p.x5c = 0;
                p.x60 = desc.d40;
                p.x68 = 0;
                p.x6c = desc.d3c;
                p.x64 = desc.d44;
            }
            Kind::Grenade => p.x5c = desc.d44,
            Kind::Cure => {
                p.x5c = desc.d38;
                p.x60 = desc.d44;
            }
        }
        p
    }

    /// Original: 0x00949770
    pub fn count(&self) -> i32 {
        self.count
    }

    /// The maximum; a costume raises it for grenades and cures.
    /// Original: 0x00949790 0x00949BC0 0x00949C40
    pub fn max_count(&self, costume: u32) -> i32 {
        match self.kind {
            Kind::Grenade if costume == COSTUME_GRENADE_CAP => self.x5c,
            Kind::Cure if costume == COSTUME_CURE_CAP => self.x60,
            _ => self.max,
        }
    }

    /// Empty: the flag, or for a gun an empty magazine.
    /// Original: 0x00949870 0x0094D9A0
    pub fn is_empty(&self) -> bool {
        match self.kind {
            Kind::Gun => self.x68 == 0,
            _ => self.flags & FLAG_EMPTY != 0,
        }
    }

    /// Full.
    /// Original: 0x00949850 0x00949B00
    pub fn is_full(&self, costume: u32) -> bool {
        match self.kind {
            Kind::Gun => self.gun_cap(costume) <= self.x68 + self.x5c,
            _ => self.max <= self.count,
        }
    }

    /// Use one if not empty; returns whether it was not empty.
    /// Original: 0x009497A0 0x009497D0 0x00949800
    pub fn try_use(&mut self) -> bool {
        if self.is_empty() {
            return false;
        }
        self.consume();
        true
    }

    /// Add `n`, clamped to the maximum, without a message.
    /// Original: 0x009498B0
    pub fn add_quiet(&mut self, n: i32) {
        self.count = (self.count + n).min(self.max);
    }

    /// Add one / `n` with the get message. Over the maximum it clamps and
    /// shows nothing.
    /// Original: 0x0094D820 0x0094D870 0x0094D9B0 0x0094DA00 0x0094C2F0 0x0094C360
    pub fn add(&mut self, n: i32, costume: u32) -> Vec<Effect> {
        let gained = match self.kind {
            Kind::Gun => {
                let cap = self.gun_cap(costume);
                self.x5c += n;
                if self.x5c > cap {
                    self.x5c = cap;
                    return Vec::new();
                }
                n
            }
            Kind::HeatKnife => {
                // 0x0094C2F0 / 0x0094C360 always add 3.
                self.flags &= !FLAG_EMPTY;
                let old = self.count;
                self.count += 3;
                if self.count > self.max {
                    self.count = self.max;
                    if self.count <= old {
                        return Vec::new();
                    }
                    self.count - old
                } else {
                    3
                }
            }
            _ => {
                self.flags &= !FLAG_EMPTY;
                self.count += n;
                if self.count > self.max {
                    self.count = self.max;
                    return Vec::new();
                }
                n
            }
        };
        vec![Effect::GetMessage { count: gained, msg: get_message(self.desc.id) }, Effect::Se("core_se_sys_item_get")]
    }

    /// Take one.
    /// Original: 0x0094D8D0
    pub fn consume(&mut self) {
        self.consume_n(1)
    }

    /// Take `n`; at less than 1 it is empty with count 0.
    /// Original: 0x0094D8F0
    pub fn consume_n(&mut self, n: i32) {
        self.count -= n;
        if self.count < 1 {
            self.flags |= FLAG_EMPTY;
            self.count = 0;
        }
    }

    /// Set the count: 0 sets the empty flag, else clears it; clamped.
    /// Original: 0x0094D910
    pub fn set_count(&mut self, n: i32) {
        if n == 0 {
            self.flags |= FLAG_EMPTY;
        } else {
            self.flags &= !FLAG_EMPTY;
        }
        self.count = n.min(self.max);
    }

    // ---- gun ----

    /// Fire: reload an empty magazine, then take one.
    /// Original: 0x009499A0
    pub fn gun_fire(&mut self) -> bool {
        if self.x68 == 0 {
            self.gun_reload();
        }
        self.x68 -= 1;
        if self.x68 < 0 {
            self.x68 = 0;
            return false;
        }
        true
    }

    /// Reload from the reserve.
    /// Original: 0x009499E0
    pub fn gun_reload(&mut self) -> bool {
        if self.x5c <= 0 {
            return false;
        }
        if self.x6c < self.x60 {
            self.x68 = self.x6c;
            self.x5c -= self.x6c;
            if self.x5c < 0 {
                self.x5c = 0;
            }
        } else {
            self.x68 = self.x5c;
            self.x5c = 0;
        }
        true
    }

    /// Original: 0x00949A20
    pub fn gun_magazine(&self) -> i32 {
        self.x68
    }

    /// Original: 0x00949A30
    pub fn gun_total(&self) -> i32 {
        self.x68 + self.x5c
    }

    /// The ammo cap; costume 12 uses `+0x64`.
    /// Original: 0x00949A40
    pub fn gun_cap(&self, costume: u32) -> i32 {
        if costume == COSTUME_GUN_CAP {
            self.x64
        } else {
            self.x60
        }
    }

    /// Original: 0x00949A60
    pub fn gun_take_reserve(&mut self, n: i32) {
        self.x5c = (self.x5c - n).max(0);
    }

    /// Set the reserve (clamped to the cap) and empty the magazine.
    /// Original: 0x00949A80
    pub fn gun_set_reserve(&mut self, n: i32, costume: u32) {
        self.x5c = n.min(self.gun_cap(costume));
        self.x68 = 0;
    }

    /// Original: 0x00949AB0
    pub fn gun_has_reserve(&self) -> bool {
        self.x5c > 0
    }

    /// Add to the reserve (clamped) and reload an empty magazine.
    /// Original: 0x00949AC0
    pub fn gun_add_quiet(&mut self, n: i32, costume: u32) {
        self.x5c = (self.x5c + n).min(self.gun_cap(costume));
        if self.x68 == 0 {
            self.gun_reload();
        }
    }

    // ---- cure ----

    fn cure_value(&self, difficulty: usize, word: usize) -> u32 {
        self.cure_table.get(word + difficulty).copied().unwrap_or(0)
    }

    /// Use a cure item. With a count it is always consumed; it only gives
    /// something when the player is there (`0x00C13920` vfunc `+0x28`, cast to
    /// `DAT_01BE9DB8`). `slot` picks the vfunc: 0 = `+0x30` (repair at table
    /// word 0, electrolyte first), 1 = `+0x34` (repair at word 5, repair first),
    /// 2 = `+0x38` (repair at word 10 only). Electrolyte energy is word 15.
    /// Original: 0x0094DB50 0x0094DCB0 0x0094DE20 0x00949BE0
    pub fn cure_use(&mut self, slot: u8, player: bool, difficulty: usize) -> (bool, Vec<Effect>) {
        let mut fx = Vec::new();
        if self.count <= 0 {
            return (false, fx);
        }
        let mut ok = false;
        if player {
            let id = self.desc.id;
            let electro = |p: &Self, fx: &mut Vec<Effect>| {
                fx.push(Effect::Electro(p.cure_value(difficulty, 0x3C / 4)));
                fx.push(Effect::Se("core_se_sys_item_electro_repair"));
            };
            let repair = |p: &Self, fx: &mut Vec<Effect>, word: usize| {
                fx.push(Effect::Repair(p.cure_value(difficulty, word)));
                fx.push(Effect::Se("core_se_sys_item_repair"));
                fx.push(Effect::RepairFlag);
                fx.push(Effect::HudRefresh);
            };
            match slot {
                0 => {
                    if id == ID_ELECTROLYTE {
                        electro(self, &mut fx);
                    } else if id == ID_REPAIR {
                        repair(self, &mut fx, 0);
                    }
                }
                1 => {
                    if id == ID_REPAIR {
                        repair(self, &mut fx, 0x14 / 4);
                    } else if id == ID_ELECTROLYTE {
                        electro(self, &mut fx);
                    }
                }
                _ => {
                    if id == ID_REPAIR {
                        repair(self, &mut fx, 0x28 / 4);
                    }
                }
            }
            ok = true;
        }
        self.consume();
        (ok, fx)
    }
}

/// `0x00949700` / `0x00949710` / `0x00949720` / `0x00949830` / `0x00949840`
/// return 0; `0x009491F0` / `0x00949200` / `0x00949650` do nothing.
/// Original: 0x00949700 0x00949710 0x00949720 0x00949830 0x00949840
pub fn base_zero() -> i32 {
    0
}

/// The empty base virtuals.
/// Original: 0x009491F0 0x00949200 0x00949650
pub fn base_noop() {}

#[cfg(test)]
mod tests {
    use super::*;

    fn gun() -> Possession {
        Possession::new(Kind::Gun, Desc { id: 1, max: 5, d3c: 10, d40: 30, d44: 60, ..Default::default() })
    }

    #[test]
    fn base_add_clamps_without_message() {
        let mut p = Possession::new(Kind::Base, Desc { id: ID_REPAIR, max: 2, ..Default::default() });
        p.flags = FLAG_EMPTY;
        let fx = p.add(1, 0);
        assert_eq!(fx[0], Effect::GetMessage { count: 1, msg: 0x74 });
        assert!(!p.is_empty());
        assert!(p.add(5, 0).is_empty());
        assert_eq!(p.count, 2);
        p.consume_n(3);
        assert!(p.is_empty());
        assert_eq!(p.count, 0);
    }

    #[test]
    fn heat_knife_adds_three() {
        let mut p = Possession::new(Kind::HeatKnife, Desc { id: 0x2A56_86E6, max: 4, ..Default::default() });
        assert_eq!(p.add(1, 0)[0], Effect::GetMessage { count: 3, msg: 0x70 });
        assert_eq!(p.add(1, 0)[0], Effect::GetMessage { count: 1, msg: 0x70 });
        assert!(p.add(1, 0).is_empty());
    }

    #[test]
    fn gun_reload_and_fire() {
        let mut g = gun();
        assert!(!g.gun_fire());
        g.gun_add_quiet(25, 0);
        assert_eq!((g.x68, g.x5c), (10, 15));
        assert!(g.gun_fire());
        assert_eq!(g.gun_total(), 24);
        assert_eq!(g.gun_cap(COSTUME_GUN_CAP), 60);
        g.gun_set_reserve(100, 0);
        assert_eq!((g.x68, g.x5c), (0, 30));
        assert!(g.is_full(0));
        assert!(g.add(1, 0).is_empty());
    }

    #[test]
    fn cure_use_always_consumes() {
        let mut c = Possession::new(Kind::Cure, Desc { id: ID_REPAIR, max: 3, ..Default::default() });
        c.cure_table = (0..20).collect();
        c.set_count(3);
        let (ok, fx) = c.cure_use(1, true, 0);
        assert!(ok);
        assert_eq!(fx[0], Effect::Repair(5));
        assert_eq!(c.cure_use(2, true, 2).1[0], Effect::Repair(12));
        let (ok, fx) = c.cure_use(0, false, 0);
        assert!(!ok && fx.is_empty());
        assert!(c.is_empty());
        assert_eq!(c.cure_use(0, true, 0).0, false);
    }

    #[test]
    fn lookups() {
        assert_eq!(part_start(8), 11);
        assert_eq!(part_start(9), 20);
        assert_eq!(part_start(1), 0);
        assert!(is_special_id(0x71005));
        assert!(!is_special_id(0x71006));
        assert_eq!(get_message(0x263B_6DAE), 0x90);
        assert_eq!(get_message(0), 0x76);
        assert_eq!(cure_difficulty(2, 0xE10, false, 4), 4);
        assert_eq!(cure_difficulty(2, 0x100, false, 4), 2);
    }
}
