//! Stage drops (`cItemStageDrop` and its Instant / Collectable / Viscera /
//! CollectableDlc subclasses): the dropped item's flags, its lifetime timer and
//! the pick-up decision.
//!
//! The object at `+0x50` (spawn `0x00A82090`, class casts, motion and mesh
//! calls) is the engine's; its answers are passed in through [`ObjState`].

/// `+0x04` flags.
pub const F_DEAD: u32 = 0x1;
pub const F_HIDDEN: u32 = 0x100;
pub const F_NO_FOLLOW: u32 = 0x2000;
pub const F_NO_TIMEOUT: u32 = 0x4000;
pub const F_COLLECTABLE: u32 = 0x10000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropKind {
    Base,
    Instant,
    Collectable,
    Viscera,
    CollectableDlc,
}

impl DropKind {
    /// The class name and its parent's name.
    /// Original: 0x0094CDE0 0x0094CDF0 0x0094D1B0 0x0094D1C0 0x0094D280 0x0094D290 0x0094D420 0x0094D430
    pub fn class_names(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            DropKind::Base => ("cItemStageDrop", "cItemBase"),
            DropKind::Instant => ("cItemStageDropInstant", "cItemStageDrop"),
            DropKind::Collectable => ("cItemStageDropCollectable", "cItemStageDrop"),
            DropKind::Viscera => ("cItemStageDropViscera", "cItemStageDropInstant"),
            // The DLC drop's name functions are not in this batch.
            DropKind::CollectableDlc => return None,
        })
    }
}

/// One drop.
#[derive(Debug, Clone, PartialEq)]
pub struct StageDrop {
    pub kind: DropKind,
    pub flags: u32,
    /// `+0x58`: seconds left.
    pub timer: f32,
    /// `+0x5C`.
    pub x5c: f32,
    /// `+0x64`, `+0x68`: the set ids (−1 = none).
    pub x64: i32,
    pub x68: i32,
    /// `+0x70..+0x7C`: the follow offset.
    pub offset: [f32; 4],
    /// `+0x90`.
    pub x90: u32,
    /// `+0x94`.
    pub x94: u8,
    /// `+0xA0..+0xAC`: the stored position. The viscera constructor writes
    /// −1 (all bits set) into `+0xA0`.
    pub pos: [f32; 4],
}

/// The parameter block `DAT_01B37438`: `+0x10` is the lifetime,
/// `+0x0C` the `+0x5C` copy.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DropParams {
    pub x0c: f32,
    pub lifetime: f32,
}

/// What the engine object answers this frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ObjState {
    /// `+0x50` is set.
    pub present: bool,
    /// The `+0x50` object is of the drop's item class (`DAT_01B35390` cast).
    pub is_item: bool,
    /// `0x00A7C7E0`.
    pub alive: bool,
    /// vfunc `+0x300` (1 = shown).
    pub shown: i32,
    /// vfunc `+0x68`.
    pub pos: [f32; 4],
    /// `0x00A7C8B0()` `+4`, checked even with no object.
    pub y: f32,
}

impl StageDrop {
    /// The constructors.
    /// Original: 0x0094D160 0x0094D230 0x0094D3C0 0x0094F1B0
    pub fn new(kind: DropKind, p: DropParams) -> Self {
        let mut d = StageDrop {
            kind,
            flags: 0x1100,
            timer: p.lifetime,
            x5c: p.x0c,
            x64: -1,
            x68: -1,
            offset: [0.0; 4],
            x90: 0,
            x94: 0,
            pos: [0.0; 4],
        };
        match kind {
            DropKind::Viscera => d.pos[0] = f32::from_bits(u32::MAX),
            DropKind::CollectableDlc => d.flags = 0x5100,
            _ => {}
        }
        d
    }

    /// Store the drop position.
    /// Original: 0x00949660
    pub fn set_pos(&mut self, pos: [f32; 4]) {
        self.pos = pos;
    }

    /// The frame update. `dt` is `0x00E03A90(0)` (frames), `pause` is
    /// `DAT_01BEA094 & 0x200`, `has_follow` is `+0x60` set. Returns the
    /// follow position written to `+0x60` (then `0x00D903D0`).
    /// The `0x009F8AE0(+0x80)` and `0x005E86C0(flags & 0x2000)` object calls
    /// are the caller's.
    /// Original: 0x0094CE50
    pub fn update(&mut self, o: ObjState, p: DropParams, dt: f32, pause: bool, has_follow: bool) -> Option<[f32; 4]> {
        let mut shown = 1;
        let mut follow = None;
        if o.present {
            if o.is_item {
                shown = o.shown;
                if has_follow && self.flags & F_NO_FOLLOW == 0 {
                    follow = Some([
                        o.pos[0] + self.offset[0],
                        o.pos[1] + self.offset[1],
                        o.pos[2] + self.offset[2],
                        o.pos[3] + self.offset[3],
                    ]);
                }
            }
            if o.is_item && o.shown != 1 {
                self.flags |= F_HIDDEN;
            } else {
                self.flags &= !F_HIDDEN;
            }
        }
        if o.y <= -1000.0 {
            self.flags |= F_DEAD;
            self.timer = 0.0;
        }
        if self.flags & F_NO_TIMEOUT == 0 && !pause && shown != 0 {
            self.timer -= dt * (1.0 / 60.0);
            if self.timer <= 0.0 {
                self.flags |= F_DEAD;
                self.timer = 0.0;
            }
        } else {
            self.timer = p.lifetime;
        }
        follow
    }

    /// Hidden unless the object is there, alive and shown.
    /// Original: 0x0094D060
    pub fn refresh_hidden(&mut self, o: ObjState) {
        if o.present && o.alive && o.shown == 1 {
            self.flags &= !F_HIDDEN;
        } else {
            self.flags |= F_HIDDEN;
        }
    }

    /// The collectable update: hidden by the shown state, dead below −1000.
    /// The object's own `0x009F8AE0(+0x80)` call is the caller's.
    /// Original: 0x0094D480
    pub fn update_collectable(&mut self, o: ObjState) {
        if o.present && o.is_item {
            if o.shown == 1 {
                self.flags &= !F_HIDDEN;
            } else {
                self.flags |= F_HIDDEN;
            }
        }
        if o.y <= -1000.0 {
            self.flags |= F_DEAD;
            self.timer = 0.0;
        }
    }

    /// Instant: take the source's `+0x54` when its `+0x4C` has bit 29.
    /// Original: 0x0094D200
    pub fn take_source(&mut self, src: Option<(u32, u32)>) {
        if let Some((x4c, x54)) = src {
            if x4c & 0x2000_0000 != 0 {
                self.x94 = 1;
                self.x90 = x54;
            }
        }
    }

    /// Collectable: `+0x90` = the colour kind; returns it when the object is
    /// there and of the item class, for `0x005E9780` (see
    /// `item_collect::kind_tint`). `0x0094D320` takes it from a source's
    /// `+0x5C` and does nothing without a source.
    /// Original: 0x0094D2D0 0x0094D320
    pub fn set_colour_kind(&mut self, kind: u32, o: ObjState) -> Option<u32> {
        self.x90 = kind;
        (o.present && o.is_item).then_some(kind)
    }
}

/// Whether the pick-up display (`0x00CBB410(obj, −1, get_message(id), 0xF00)`)
/// runs: only with an object, and not for a collectable while
/// `0x00D46780() || 0x00D467A0()` when the first `DAT_01886D84` entry keyed
/// `+0x68` has `0x40000` in its `+0x4C`.
/// Original: 0x009500F0
pub fn show_get(drop: &StageDrop, present: bool, in_group: bool, entry_flags: Option<u32>) -> bool {
    present && !(in_group && drop.flags & F_COLLECTABLE != 0 && entry_flags.is_some_and(|f| f & 0x40000 != 0))
}

/// What a pick-up does, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickUp {
    /// Possession vfunc `+0x18(+0x44)` (kind 7) or `+0x1C()`.
    Add { by_arg: bool },
    Se(&'static str),
    /// `0x0094F090(id)`.
    Show(u32),
    /// Object vfunc `+0x20`.
    Kill,
    /// `0x0094E3E0(+0x68)`.
    MarkTaken(i32),
}

/// Pick the drop up. `possession` is the first `DAT_01886EA4` possession with
/// the drop's id: `Some(full)` with its vfunc `+0x2C`. Nothing happens without
/// one or when it is full. `kind` is the drop's `+0x0C`.
/// Original: 0x009501D0
pub fn pick_up(drop: &mut StageDrop, id: u32, possession: Option<bool>, kind: i32, present: bool) -> Vec<PickUp> {
    let mut v = Vec::new();
    if possession != Some(false) {
        return v;
    }
    v.push(PickUp::Add { by_arg: kind == 7 });
    v.push(PickUp::Se("core_se_sys_item_get"));
    v.push(PickUp::Show(id));
    if present {
        v.push(PickUp::Kill);
    }
    drop.flags |= F_DEAD;
    if drop.flags & F_COLLECTABLE != 0 {
        v.push(PickUp::MarkTaken(drop.x68));
    }
    v
}

/// The InfoChip drop: with no object it asks for the "InfoChip" spawn at the
/// stored position (the `+0xB0` / `0x005E8A40(+0xB4)` follow-up is the
/// caller's); else dead when not alive, hidden by the shown state.
/// Original: 0x009502C0
pub fn info_chip(drop: &mut StageDrop, o: ObjState) -> Option<&'static str> {
    if !o.present {
        return Some("InfoChip");
    }
    if !o.alive {
        drop.flags |= F_DEAD;
    } else if o.shown == 1 {
        drop.flags &= !F_HIDDEN;
    } else {
        drop.flags |= F_HIDDEN;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: DropParams = DropParams { x0c: 0.0, lifetime: 2.0 };

    #[test]
    fn timer_runs_only_while_shown() {
        let mut d = StageDrop::new(DropKind::Instant, P);
        let o = ObjState { present: true, is_item: true, alive: true, shown: 1, pos: [0.0; 4], y: 0.0 };
        d.update(o, P, 60.0, false, false);
        assert_eq!(d.timer, 1.0);
        d.update(ObjState { shown: 0, ..o }, P, 60.0, false, false);
        assert_eq!(d.timer, 2.0);
        assert_ne!(d.flags & F_HIDDEN, 0);
        d.update(o, P, 120.0, false, false);
        assert_ne!(d.flags & F_DEAD, 0);
    }

    #[test]
    fn falls_out_of_the_world() {
        let mut d = StageDrop::new(DropKind::CollectableDlc, P);
        assert_eq!(d.flags, 0x5100);
        let o = ObjState { present: true, is_item: true, alive: true, shown: 1, pos: [0.0; 4], y: -1000.0 };
        let f = d.update(o, P, 1.0, false, true);
        assert!(f.is_some());
        assert_ne!(d.flags & F_DEAD, 0);
        // No object: the timer still runs.
        let mut d = StageDrop::new(DropKind::Instant, P);
        d.update(ObjState::default(), P, 60.0, false, false);
        assert_eq!(d.timer, 1.0);
    }

    #[test]
    fn pick_up_order() {
        let mut d = StageDrop::new(DropKind::Collectable, P);
        d.flags |= F_COLLECTABLE;
        d.x68 = 9;
        assert!(pick_up(&mut d, 5, Some(true), 7, true).is_empty());
        assert_eq!(d.flags & F_DEAD, 0);
        let v = pick_up(&mut d, 5, Some(false), 7, true);
        assert_eq!(v[0], PickUp::Add { by_arg: true });
        assert_eq!(v[1], PickUp::Se("core_se_sys_item_get"));
        assert_eq!(v.last(), Some(&PickUp::MarkTaken(9)));
        assert!(!show_get(&d, true, true, Some(0x40000)));
        assert!(show_get(&d, true, false, Some(0x40000)));
        assert!(!show_get(&d, false, false, None));
    }
}
