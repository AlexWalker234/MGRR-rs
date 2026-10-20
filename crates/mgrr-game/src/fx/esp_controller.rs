//! `cEspControler` members from the engine pass: the anchor / colour
//! override stores (`0x00EA9E60`, `0x00EA9FC0`, `0x00EAA7B0`), the
//! destructor pair (`0x00EAAB00`, `0x00EAAD60` over `0x00EAA9B0`), the
//! colour-multiplier reset (`0x00EACEB0`), the polygon clipper
//! (`0x00EAF160`) and the area-shape lookup (`0x00EB1C20`).
//!
//! Engine calls (locks, the object list, `free`, warnings) go through the
//! `EspControlerHost` trait, named by address.
#![allow(dead_code)] // tested pure ports; the live controller is `fx::Effects`

use bevy::math::{Vec3, Vec4};

/// Lock word after a destroyed controller.
pub const MAGIC_DEAD: u32 = 0xDEED_BEEF;
/// Lock word of a live controller.
pub const MAGIC_LIVE: u32 = 0xABCD_ABCD;

/// Effect-object flag bits that mark an object as dying / dead.
pub const OBJECT_DEAD_MASK: u32 = 0xC000_0000;
/// Object flag `0x00ED4CA0` sets when it takes the colour override.
pub const OBJECT_OVERRIDE_FLAG: u32 = 0x40000;

/// The colour / anchor words of `cEspControler`, named by offset.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EspControlerState {
    /// `+0x10`: anchor set / override word (first override value).
    pub f_10: u32,
    /// `+0x14..+0x20`: the anchor (`0x00EA9E60`) or the remaining four
    /// override words (`0x00EAA7B0`).
    pub w_14: [u32; 4],
    /// `+0x68`: flags (bit `0x80` cleared by `0x00EA9FC0`).
    pub f_68: u32,
    /// `+0xB0`.
    pub v_b0: Vec4,
    /// `+0xC0`.
    pub v_c0: Vec4,
}

impl EspControlerState {
    /// Sets the anchor: `+0x10` = 1, `+0x14..+0x1C` = `p`.
    /// Original: 0x00EA9E60
    pub fn set_anchor(&mut self, p: Vec3) {
        self.f_10 = 1;
        self.w_14[0] = p.x.to_bits();
        self.w_14[1] = p.y.to_bits();
        self.w_14[2] = p.z.to_bits();
    }

    /// The anchor as stored (`+0x14..+0x1C`).
    pub fn anchor(&self) -> Vec3 {
        Vec3::new(f32::from_bits(self.w_14[0]), f32::from_bits(self.w_14[1]), f32::from_bits(self.w_14[2]))
    }

    /// Clears the anchor: bit `0x80` of `+0x68` off, `+0xB0` / `+0xC0`
    /// zeroed, `+0x10` = 0.
    /// Original: 0x00EA9FC0
    pub fn clear_anchor(&mut self) {
        self.f_68 &= !0x80;
        self.v_b0 = Vec4::ZERO;
        self.v_c0 = Vec4::ZERO;
        self.f_10 = 0;
    }
}

/// The rest of a `cEspControler` the constructor, the object list and the
/// beam / tint readers touch.
///
/// DEVIATION: the live port keys effects by owner (`fx::Effects`,
/// `controller::controller_of`) instead of linking objects into this list;
/// these are the exe's controller semantics as pure ports.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EspControler {
    pub state: EspControlerState,
    /// `+0x30..+0x3C`: the colour tint the beam colour reads with bit 8 of
    /// `+0x68` (`0x00EFFA20`).
    pub tint_30: Vec4,
    /// `+0x98`: the linked objects, head first (objects link through their
    /// `+0x1C` previous / `+0x20` next).
    pub list: Vec<u32>,
    /// `+0xA4`: the link count (only ever incremented here).
    pub count_a4: u32,
    /// `+0x9C`: the lock word.
    pub magic: u32,
}

impl EspControler {
    /// The constructor: every word it writes zero (`+0x10..+0x6C`, `+0x70`,
    /// `+0x74`, `+0x90`, `+0x98..+0xA4`, the u16 `+0x28`), the lock word
    /// `0xDEEDBEEF` then at once `0xABCDABCD` before the lock is created
    /// (`0x00DD7240`; on success `+0x68` = 0 again).
    /// Original: 0x00EAA060
    pub fn new() -> Self {
        EspControler { magic: MAGIC_LIVE, ..Default::default() }
    }

    /// Links effect object `obj` at the head of the list under the lock and
    /// counts it; a missing controller does nothing.
    /// Original: 0x00EAA260
    pub fn link(ctl: Option<&mut EspControler>, host: &mut impl EspControlerHost, obj: u32) {
        let Some(c) = ctl else { return };
        host.lock();
        c.list.insert(0, obj);
        c.count_a4 += 1;
        host.unlock();
    }

    /// The first point `+0xB0`, valid with bit 7 of `+0x68`.
    /// Original: 0x00EA9EC0
    pub fn point_b0(&self) -> Option<Vec4> {
        (self.state.f_68 & 0x80 != 0).then_some(self.state.v_b0)
    }

    /// The second point `+0xC0`, valid with bit 7 of `+0x68`.
    /// Original: 0x00EA9F00
    pub fn point_c0(&self) -> Option<Vec4> {
        (self.state.f_68 & 0x80 != 0).then_some(self.state.v_c0)
    }

    /// The tint `0x00EFFA20` multiplies a beam's colour by (bit 8 of
    /// `+0x68`).
    pub fn tint(&self) -> Option<Vec4> {
        (self.state.f_68 & 8 != 0).then_some(self.tint_30)
    }
}

/// One effect object as `0x00ED4CA0` sees it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OverrideObject {
    /// Object flags.
    pub flags: u32,
    /// `+0x384..+0x394`.
    pub over: [u32; 5],
}

impl OverrideObject {
    /// Takes the override: flag `0x40000`, `+0x384..+0x394` = `v`.
    /// Original: 0x00ED4CA0
    pub fn take_override(&mut self, v: [u32; 5]) {
        self.flags |= OBJECT_OVERRIDE_FLAG;
        self.over = v;
    }
}

/// The engine side of the controller.
pub trait EspControlerHost {
    /// Enter / leave the controller lock.
    fn lock(&mut self);
    fn unlock(&mut self);
    /// The live object list of the controller.
    fn objects(&mut self) -> &mut [OverrideObject];
    /// The lock word.
    fn magic(&self) -> u32;
    fn set_magic(&mut self, m: u32);
    /// Whether the object list pointer is non-null.
    fn has_list(&self) -> bool;
    /// `kill_all(0)` (`0x00EAA0F0` path) of the base destructor.
    fn kill_all(&mut self);
    /// Detach every object from the list.
    fn detach_all(&mut self);
    /// Free the list block.
    fn free_list(&mut self);
    /// Free both lock objects.
    fn free_locks(&mut self);
    /// `0x00DD5650` warning.
    fn warn(&mut self, msg: &str);
    /// Set the HitStrip vtable (only meaningful for the exe layout).
    fn set_hitstrip_vtable(&mut self) {}
    /// `0x00DD4920` on the controller itself.
    fn free_self(&mut self);
}

/// Stores the colour override on the controller and every live object.
/// Original: 0x00EAA7B0
pub fn set_override(state: &mut EspControlerState, host: &mut impl EspControlerHost, v: [u32; 5]) {
    host.lock();
    state.f_10 = v[0];
    state.w_14.copy_from_slice(&v[1..]);
    for o in host.objects().iter_mut() {
        if o.flags & OBJECT_DEAD_MASK == 0 {
            o.take_override(v);
        }
    }
    host.unlock();
}

/// The base destructor, branching on the lock word.
/// Original: 0x00EAA9B0
pub fn base_dtor(host: &mut impl EspControlerHost) {
    match host.magic() {
        MAGIC_DEAD => {}
        MAGIC_LIVE => {
            if host.has_list() {
                host.kill_all();
                host.detach_all();
                host.free_list();
                host.set_magic(MAGIC_DEAD);
            }
        }
        _ => host.warn("cEspControler: bad lock word"),
    }
    host.free_locks();
}

/// HitStrip controller destructor: vtable store, then the base.
/// Original: 0x00EAAB00
pub fn hitstrip_dtor(host: &mut impl EspControlerHost) {
    host.set_hitstrip_vtable();
    base_dtor(host);
}

/// Deleting destructor: `0x00EAAB00`, then `free` when bit 0 of `flags`.
/// Original: 0x00EAAD60
pub fn hitstrip_delete(host: &mut impl EspControlerHost, flags: u32) {
    hitstrip_dtor(host);
    if flags & 1 != 0 {
        host.free_self();
    }
}

/// The 16 colour multipliers at `+0x480` with their guard (`+0x5A8`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColourMultipliers {
    /// `+0x5A8`: the table is in use.
    pub active: bool,
    /// `+0x480`: 16 RGBA multipliers.
    pub mul: [Vec4; 16],
}

impl ColourMultipliers {
    /// Resets every multiplier to 1 (under the critical section at
    /// `+0x590`, which the caller holds here) when the table is active.
    /// Original: 0x00EACEB0
    pub fn reset(&mut self) {
        if self.active {
            self.mul = [Vec4::ONE; 16];
        }
    }
}

/// Clips a polygon against the plane `normal·v + d > 0`
/// (Sutherland–Hodgman over 4 components; `w` is interpolated too).
/// Returns the output, and warns through `warn` when it has more than
/// `n + 1` vertices.
/// Original: 0x00EAF160
pub fn clip_polygon(input: &[Vec4], normal: Vec3, d: f32, mut warn: impl FnMut()) -> Vec<Vec4> {
    let n = input.len();
    let mut out = Vec::with_capacity(n + 1);
    if n == 0 {
        return out;
    }
    let dist = |v: Vec4| normal.dot(v.truncate()) + d;
    let mut prev = input[0];
    let mut d_prev = dist(prev);
    if d_prev > 0.0 {
        out.push(prev);
    }
    for i in 1..=n {
        let j = i % n;
        let cur = input[j];
        let d_cur = dist(cur);
        if (d_prev > 0.0) != (d_cur > 0.0) {
            let t = d_prev.abs() / (d_cur.abs() + d_prev.abs());
            out.push(prev + (cur - prev) * t);
        }
        if d_cur > 0.0 && j != 0 {
            out.push(cur);
        }
        prev = cur;
        d_prev = d_cur;
    }
    if out.len() > n + 1 {
        warn();
    }
    out
}

/// One of the 8 area lists `0x00EB1C20` walks.
#[derive(Debug, Clone, Default)]
pub struct AreaList<S> {
    /// List id (`-1` = unused).
    pub id: i32,
    /// Enabled word.
    pub enabled: u32,
    /// The 0x60-byte entries' shapes.
    pub shapes: Vec<S>,
}

/// Returns the first shape (lists in order, entries in order) that
/// contains `p` (`0x00D900C0` is `contains`).
/// Original: 0x00EB1C20
pub fn area_at<'a, S>(lists: &'a [AreaList<S>], p: Vec3, contains: impl Fn(&S, Vec3) -> bool) -> Option<&'a S> {
    lists
        .iter()
        .take(8)
        .filter(|l| l.id != -1 && l.enabled != 0)
        .flat_map(|l| l.shapes.iter())
        .find(|s| contains(s, p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Host {
        magic: u32,
        list: bool,
        objs: Vec<OverrideObject>,
        log: Vec<&'static str>,
    }

    impl EspControlerHost for Host {
        fn lock(&mut self) {
            self.log.push("lock");
        }
        fn unlock(&mut self) {
            self.log.push("unlock");
        }
        fn objects(&mut self) -> &mut [OverrideObject] {
            &mut self.objs
        }
        fn magic(&self) -> u32 {
            self.magic
        }
        fn set_magic(&mut self, m: u32) {
            self.magic = m;
        }
        fn has_list(&self) -> bool {
            self.list
        }
        fn kill_all(&mut self) {
            self.log.push("kill");
        }
        fn detach_all(&mut self) {
            self.log.push("detach");
        }
        fn free_list(&mut self) {
            self.log.push("free_list");
        }
        fn free_locks(&mut self) {
            self.log.push("free_locks");
        }
        fn warn(&mut self, _: &str) {
            self.log.push("warn");
        }
        fn set_hitstrip_vtable(&mut self) {
            self.log.push("vtbl");
        }
        fn free_self(&mut self) {
            self.log.push("free");
        }
    }

    #[test]
    fn controler_ctor_link_and_points() {
        let mut c = EspControler::new();
        assert_eq!((c.magic, c.count_a4, c.list.len()), (MAGIC_LIVE, 0, 0));
        let mut h = Host::default();
        EspControler::link(Some(&mut c), &mut h, 7);
        EspControler::link(Some(&mut c), &mut h, 9);
        EspControler::link(None, &mut h, 11);
        assert_eq!((c.list.clone(), c.count_a4), (vec![9, 7], 2));
        assert_eq!(h.log, ["lock", "unlock", "lock", "unlock"]);
        c.state.v_b0 = Vec4::X;
        c.state.v_c0 = Vec4::Y;
        c.tint_30 = Vec4::splat(0.5);
        assert_eq!((c.point_b0(), c.point_c0(), c.tint()), (None, None, None));
        c.state.f_68 = 0x88;
        assert_eq!((c.point_b0(), c.point_c0(), c.tint()), (Some(Vec4::X), Some(Vec4::Y), Some(Vec4::splat(0.5))));
    }

    #[test]
    fn bullet_delete_runs_the_hitstrip_dtor() {
        let mut h = Host { magic: MAGIC_LIVE, list: true, ..Default::default() };
        crate::fx::frame::bullet_delete(&mut h, 1);
        assert_eq!(h.log, ["vtbl", "kill", "detach", "free_list", "free_locks", "free"]);
        assert_eq!(h.magic, MAGIC_DEAD);
    }

    #[test]
    fn anchor_set_and_clear() {
        let mut s = EspControlerState { f_68: 0x81, v_b0: Vec4::ONE, ..Default::default() };
        s.set_anchor(Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(s.f_10, 1);
        assert_eq!(s.anchor(), Vec3::new(1.0, 2.0, 3.0));
        s.clear_anchor();
        assert_eq!((s.f_10, s.f_68, s.v_b0), (0, 1, Vec4::ZERO));
    }

    #[test]
    fn override_skips_dead_objects() {
        let mut h = Host { objs: vec![OverrideObject::default(), OverrideObject { flags: 0x8000_0000, ..Default::default() }], ..Default::default() };
        let mut s = EspControlerState::default();
        set_override(&mut s, &mut h, [1, 2, 3, 4, 5]);
        assert_eq!((s.f_10, s.w_14), (1, [2, 3, 4, 5]));
        assert_eq!(h.objs[0].flags, OBJECT_OVERRIDE_FLAG);
        assert_eq!(h.objs[0].over, [1, 2, 3, 4, 5]);
        assert_eq!(h.objs[1].over, [0; 5]);
        assert_eq!(h.log, ["lock", "unlock"]);
    }

    #[test]
    fn dtor_paths() {
        let mut h = Host { magic: MAGIC_LIVE, list: true, ..Default::default() };
        hitstrip_delete(&mut h, 1);
        assert_eq!(h.log, ["vtbl", "kill", "detach", "free_list", "free_locks", "free"]);
        assert_eq!(h.magic, MAGIC_DEAD);
        let mut h = Host { magic: 7, ..Default::default() };
        hitstrip_delete(&mut h, 0);
        assert_eq!(h.log, ["vtbl", "warn", "free_locks"]);
        let mut h = Host { magic: MAGIC_DEAD, ..Default::default() };
        base_dtor(&mut h);
        assert_eq!(h.log, ["free_locks"]);
    }

    #[test]
    fn multipliers_reset_only_when_active() {
        let mut m = ColourMultipliers { active: false, mul: [Vec4::ZERO; 16] };
        m.reset();
        assert_eq!(m.mul[0], Vec4::ZERO);
        m.active = true;
        m.reset();
        assert!(m.mul.iter().all(|v| *v == Vec4::ONE));
    }

    #[test]
    fn clip_square_halfway() {
        let sq = [Vec4::new(-1.0, -1.0, 0.0, 1.0), Vec4::new(1.0, -1.0, 0.0, 1.0), Vec4::new(1.0, 1.0, 0.0, 1.0), Vec4::new(-1.0, 1.0, 0.0, 1.0)];
        let mut warned = false;
        let out = clip_polygon(&sq, Vec3::X, 0.0, || warned = true);
        assert!(!warned);
        assert_eq!(out, vec![Vec4::new(0.0, -1.0, 0.0, 1.0), Vec4::new(1.0, -1.0, 0.0, 1.0), Vec4::new(1.0, 1.0, 0.0, 1.0), Vec4::new(0.0, 1.0, 0.0, 1.0)]);
        assert!(clip_polygon(&sq, Vec3::X, -5.0, || ()).is_empty());
        assert_eq!(clip_polygon(&sq, Vec3::X, 5.0, || ()).len(), 4);
    }

    #[test]
    fn area_lookup_order_and_filters() {
        let lists = vec![
            AreaList { id: -1, enabled: 1, shapes: vec![1] },
            AreaList { id: 0, enabled: 0, shapes: vec![2] },
            AreaList { id: 1, enabled: 1, shapes: vec![3, 4] },
        ];
        assert_eq!(area_at(&lists, Vec3::ZERO, |s, _| *s >= 1), Some(&3));
        assert_eq!(area_at(&lists, Vec3::ZERO, |s, _| *s == 4), Some(&4));
        assert_eq!(area_at(&lists, Vec3::ZERO, |s, _| *s == 2), None);
    }
}
