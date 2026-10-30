//! Collision shape factories and the per-owner effect-slot flag switch
//! (`docs/re/functions.md`, "Collision factories, effect areas, ...").
//!
//! The allocation, the shared init (`0x00D7C050`) and the per-shape setup
//! calls are engine work; they go through [`CollisionHost`].

/// The two shape kinds these factories build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    /// `CollisionSphere` vtable, object size 0x530, setup `0x00A6B210`.
    Sphere,
    /// `CollisionMesh` vtable, object size 0x520, setup `0x00A6B960`.
    Mesh,
    /// `CollisionCylinder` vtable, object size 0x580, setup `0x00A6B3C0`.
    Cylinder,
    /// `CollisionBox` vtable, object size 0x560, setup `0x00A6B870`.
    Box,
    /// `CollisionCapsule` vtable, object size 0x5A0, setup `0x00A6B690`.
    Capsule,
}

impl ShapeKind {
    /// Bytes the original allocates from heap `DAT_01b7c0b8`.
    pub fn alloc_size(self) -> usize {
        match self {
            ShapeKind::Sphere => 0x530,
            ShapeKind::Mesh => 0x520,
            ShapeKind::Cylinder => 0x580,
            ShapeKind::Box => 0x560,
            ShapeKind::Capsule => 0x5A0,
        }
    }
}

/// Engine side of the factories.
pub trait CollisionHost {
    type Handle: Copy;
    /// `FUN_00dd3500(size, heap)`; `None` when the heap is exhausted.
    fn alloc(&mut self, size: usize) -> Option<Self::Handle>;
    /// `FUN_00d7c050(obj + 0x110, p1, p2, p3)`.
    fn init_base(&mut self, obj: Self::Handle, p1: u32, p2: u32, p3: u32);
    /// Install the vtable and run the kind's setup (`0x00A6B210` / `0x00A6B960`).
    fn setup(&mut self, obj: Self::Handle, kind: ShapeKind);
}

fn create<H: CollisionHost>(host: &mut H, kind: ShapeKind, p1: u32, p2: u32, p3: u32) -> Option<H::Handle> {
    let obj = host.alloc(kind.alloc_size())?;
    host.init_base(obj, p1, p2, p3);
    host.setup(obj, kind);
    Some(obj)
}

/// Original: 0x00D7DF90
pub fn create_sphere<H: CollisionHost>(host: &mut H, p1: u32, p2: u32, p3: u32) -> Option<H::Handle> {
    create(host, ShapeKind::Sphere, p1, p2, p3)
}

/// Original: 0x00D7E080
pub fn create_mesh<H: CollisionHost>(host: &mut H, p1: u32, p2: u32, p3: u32) -> Option<H::Handle> {
    create(host, ShapeKind::Mesh, p1, p2, p3)
}

/// Original: 0x00D7DEF0
pub fn create_cylinder<H: CollisionHost>(host: &mut H, p1: u32, p2: u32, p3: u32) -> Option<H::Handle> {
    create(host, ShapeKind::Cylinder, p1, p2, p3)
}

/// Original: 0x00D7DF40
pub fn create_box<H: CollisionHost>(host: &mut H, p1: u32, p2: u32, p3: u32) -> Option<H::Handle> {
    create(host, ShapeKind::Box, p1, p2, p3)
}

/// Original: 0x00D7DEA0 (the capsule: 0x5A0 bytes, shared init, vtable,
/// setup `0x00A6B690`; used by RAY's laser and stream missiles).
pub fn create_capsule<H: CollisionHost>(host: &mut H, p1: u32, p2: u32, p3: u32) -> Option<H::Handle> {
    create(host, ShapeKind::Capsule, p1, p2, p3)
}

/// Highest slot index the original accepts (`slot > 0x3F` logs `DAT_016c1b60`).
pub const MAX_SLOT: u16 = 0x3F;

/// One entry of the list at `DAT_01dc538c`. Only the fields the switch reads.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotOwner {
    /// `+0x3024`.
    pub owner_id: u32,
    /// The word at `entry + (slot * 3 + 3) * 0x40` for slots 0..=0x3F.
    pub slot_words: [u32; 64],
}

impl SlotOwner {
    pub fn new(owner_id: u32) -> Self {
        Self { owner_id, slot_words: [0; 64] }
    }
}

/// Why [`set_slot_flag`] did nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotError {
    /// `slot > 0x3F`; the original logs `DAT_016c1b60`.
    SlotRange,
    /// No list entry carries the owner id.
    NoOwner,
}

/// Original: 0x00D81E90
///
/// Sets bit 27 of the slot word, then sets (on) or clears (off) bits 29 and
/// 31. What the bits mean was not found in the exe; the one caller seen
/// (`0x008DCE10`) passes `(0x109, 4, 1)`.
// DEVIATION: the original takes the list's critical section (`DAT_01dc53a0`)
// when `DAT_01dc53b8 != 0`; `&mut` gives the same exclusivity here.
pub fn set_slot_flag(list: &mut [SlotOwner], owner_id: u32, slot: u16, on: bool) -> Result<(), SlotError> {
    if slot > MAX_SLOT {
        return Err(SlotError::SlotRange);
    }
    let entry = list.iter_mut().find(|e| e.owner_id == owner_id).ok_or(SlotError::NoOwner)?;
    let w = &mut entry.slot_words[slot as usize];
    *w |= 0x0800_0000;
    if on {
        *w |= 0xA000_0000;
    } else {
        *w &= 0x5FFF_FFFF;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Host {
        next: u32,
        full: bool,
        log: Vec<(u32, usize, Option<ShapeKind>, (u32, u32, u32))>,
    }

    impl CollisionHost for Host {
        type Handle = u32;
        fn alloc(&mut self, size: usize) -> Option<u32> {
            if self.full {
                return None;
            }
            self.next += 1;
            self.log.push((self.next, size, None, (0, 0, 0)));
            Some(self.next)
        }
        fn init_base(&mut self, obj: u32, p1: u32, p2: u32, p3: u32) {
            self.log.iter_mut().find(|e| e.0 == obj).unwrap().3 = (p1, p2, p3);
        }
        fn setup(&mut self, obj: u32, kind: ShapeKind) {
            self.log.iter_mut().find(|e| e.0 == obj).unwrap().2 = Some(kind);
        }
    }

    #[test]
    fn factories_alloc_init_setup() {
        let mut h = Host::default();
        assert_eq!(create_sphere(&mut h, 1, 2, 3), Some(1));
        assert_eq!(create_mesh(&mut h, 4, 5, 6), Some(2));
        assert_eq!(h.log[0], (1, 0x530, Some(ShapeKind::Sphere), (1, 2, 3)));
        assert_eq!(h.log[1], (2, 0x520, Some(ShapeKind::Mesh), (4, 5, 6)));
        h.full = true;
        assert_eq!(create_sphere(&mut h, 0, 0, 0), None);
    }

    #[test]
    fn cylinder_and_box_factories() {
        let mut h = Host::default();
        assert_eq!(create_cylinder(&mut h, 7, 8, 9), Some(1));
        assert_eq!(create_box(&mut h, 1, 1, 1), Some(2));
        assert_eq!(h.log[0], (1, 0x580, Some(ShapeKind::Cylinder), (7, 8, 9)));
        assert_eq!(h.log[1], (2, 0x560, Some(ShapeKind::Box), (1, 1, 1)));
    }

    #[test]
    fn slot_flag_bits() {
        let mut list = vec![SlotOwner::new(7), SlotOwner::new(0x109)];
        list[1].slot_words[4] = 0x0000_0001;
        set_slot_flag(&mut list, 0x109, 4, true).unwrap();
        assert_eq!(list[1].slot_words[4], 0xA800_0001);
        set_slot_flag(&mut list, 0x109, 4, false).unwrap();
        assert_eq!(list[1].slot_words[4], 0x0800_0001);
        assert_eq!(set_slot_flag(&mut list, 0x109, 0x40, true), Err(SlotError::SlotRange));
        assert_eq!(set_slot_flag(&mut list, 3, 0, true), Err(SlotError::NoOwner));
        assert_eq!(list[0].slot_words[4], 0);
    }
}
