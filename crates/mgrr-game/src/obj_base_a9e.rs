//! Object base members in 0x00A98F50..0x00A9C0B0 (`Blade engine: Object
//! base`): the `BehaviorBgBase` collision, update, show, effect-attr volume,
//! proxy bodies, cut piece classes and the `BehaviorWeapon` init /
//! physics / show / drop, plus two record helpers.
//!
//! Fields keep their exe offsets ([`Fields`]); engine calls go through the
//! host traits, one method per exe callee.
#![allow(dead_code)]

use crate::obj_base_a9b::{Fields, Handle};

/// Collision-proxy calls of 0x00A98F50 / 0x00A999C0 / 0x00A99CA0.
pub trait ProxyHost {
    /// `0x00DE3850` + `0x00DE3CF0` (or `0x00DE4550`): the `_col.hkx` file.
    fn col_file(&mut self) -> Handle;
    /// `0x00DD3500(0x3C)` + `0x008F4670`: a new proxy (0 = no memory).
    fn proxy_new(&mut self) -> Handle;
    /// `0x008F6410(model, file, size)`: load the shapes.
    fn proxy_load(&mut self, model: u32, file: Handle);
    /// `0x008F2EA0`: static; `0x008F03A0(0x200000, 1)` + `0x008F01E0(1.0)`:
    /// keyframed fixed object.
    fn proxy_static(&mut self);
    fn proxy_fixed(&mut self);
    /// Proxy vfunc +0x1C (has a body) and +0xD8 (its mass).
    fn proxy_has_body(&mut self) -> bool;
    fn proxy_mass(&mut self) -> f32;
    /// `0x008F2CD0(1)`, vfunc +0xDC(on), `0x008F1600(layer)` (layer off).
    fn proxy_dynamic(&mut self);
    fn proxy_dc(&mut self, on: u32);
    fn layer_off(&mut self, layer: u32);
}

/// Original: 0x00A98F50 (`BehaviorBgBase` collision): with a `_col.hkx`
/// the proxy +0x7B0 is built, static unless flag 0x2000000 of +0x364 makes
/// it a keyframed fixed object; the body's mass goes to +0x7C0. Always true.
pub fn bg_collision(f: &mut Fields, h: &mut dyn ProxyHost) -> bool {
    let file = h.col_file();
    if file == 0 {
        return true;
    }
    let p = h.proxy_new();
    f.set(0x7B0, p);
    if p != 0 {
        h.proxy_load(f.get(0x4F0), file);
        if f.get(0x364) & 0x200_0000 == 0 {
            h.proxy_static();
        } else {
            h.proxy_fixed();
        }
        if h.proxy_has_body() {
            f.setf(0x7C0, h.proxy_mass());
        }
    }
    true
}

/// Original: 0x00A99040 (`BehaviorBgBase` +0x4C update) after vfunc +0x218:
/// the hit-stop count +0x730 drops while +0x734 < 1; the sound work +0x7D0
/// updates (`0x00D82990`) when +0x7CC is set; the delete countdown +0x8B4
/// (when +0x8B0) deletes the object (`0x009FDDE0`) once below 0
/// (true); shown objects (bit 0 of +0x4C0) with +0x9F4 set +0x818 = 1.
pub fn bg_update(f: &mut Fields, mut sound: impl FnMut(u32)) -> bool {
    if (f.get(0x734) as i32) < 1 && (f.get(0x730) as i32) > 0 {
        f.seti(0x730, f.get(0x730) as i32 - 1);
    }
    if f.get(0x7CC) != 0 && f.get(0x7D0) != 0 {
        sound(f.get(0x7D0));
    }
    let mut delete = false;
    if f.get(0x8B0) != 0 {
        let v = f.get(0x8B4) as i32 as f32 - 1.0;
        f.seti(0x8B4, v as i32);
        // The exe's test `(0 < v) == (v == 0)` holds only below 0.
        if !(v > 0.0) && v != 0.0 {
            delete = true;
        }
    }
    if f.get(0x4C0) & 1 != 0 && f.get(0x9F4) != 0 {
        f.set(0x818, 1);
    }
    delete
}

/// Original: 0x00A990D0 (`BehaviorBgBase` +0x30 show): the motion work on
/// (as 0x00A982F0), then with a player whose object is not busy (RTTI
/// `0x01BE9DB8` and `0x00B8C050`) the radar marker (`0x00C206D0` vfunc
/// +4(5, model, &+0x40)). Returns whether the marker is set.
pub fn bg_show_marker(player: bool, player_busy: bool) -> bool {
    player && !player_busy
}

/// Original: 0x00A99270 (`BehaviorBgBase` +0x168): +0x8A4 = 1, then the ride
/// (`0x00A96C90`, the caller's).
pub fn bg_ride_flag(f: &mut Fields) {
    f.set(0x8A4, 1);
}

/// The effect-attr descriptor 0x00A99280 writes at +0x8F0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttrDesc {
    pub id_8f0: u32,
    pub w8f4: u32,
    pub w8f8: u32,
    pub w8fc: u32,
    pub b900: u8,
    pub flags_901: u8,
}

/// Original: 0x00A99280, the descriptor: id 0x18A, 50, flags 7. With the
/// proxy's first body (vfunc +0x12C(&, 0)) a volume is created from it
/// (`0x00D73BD0`, `0x00D7E080`; logged on failure), id +0x380 = 0x18A,
/// +0x38C = 1, owned by the model (`0x00D77C50`, +0x3F0), surface
/// attribute, time, the effect attr `0x00A8C370(+0x760)`, enabled, then
/// `0x009277E0` (the caller's host).
pub const BG_ATTR: AttrDesc = AttrDesc { id_8f0: 0x18A, w8f4: 0x32, w8f8: 0, w8fc: 0, b900: 0, flags_901: 7 };

/// Original: 0x00A993C0 (proxy bodies): per body, keyframed
/// (`0x008F3030`) when its filter (`0x00917CD0`) has 0x60000, else dynamic
/// (`0x008F2A60`) when +0x658 is set. `Some(true)` = keyframed,
/// `Some(false)` = dynamic, `None` = untouched.
pub fn body_mode(filter: u32, w658: bool) -> Option<bool> {
    if filter & 0x6_0000 != 0 {
        Some(true)
    } else if w658 {
        Some(false)
    } else {
        None
    }
}

/// Class info of `BehaviorBgBase`'s source test (0x00A99500).
pub const BG_SOURCE_CLASS: u32 = 0x01BE_9C34;

/// Original: 0x00A99500 (the handle's object when it is of class
/// 0x01BE9C34, else 0). `resolve` = `0x00A81330` + `0x00A7C8A0`.
pub fn source_of_class(obj: Handle, is_class: impl FnOnce(Handle) -> bool) -> Handle {
    if obj != 0 && is_class(obj) {
        obj
    } else {
        0
    }
}

/// Original: 0x00A99600 (`BehaviorBgBase` +0x30C): the parent handle
/// (`0x00A7C7F0` → `0x00A7C960`) and room (`0x009F8B40` → `0x009F8AE0`) of
/// the source, as a pair.
pub fn copy_handle_room(src_handle: u32, src_room: u32) -> (u32, u32) {
    (src_handle, src_room)
}

/// A 0x24-byte piece record of 0x00A99640.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PieceRec {
    pub w0: u32,
    pub w4: u32,
    /// +0x08 the bits the piece lost, +0x10 the source's DRInfo bits.
    pub lost_08: [u32; 2],
    pub bits_10: [u32; 2],
    /// +0x18 owner id, +0x1C index, +0x20 score (-1).
    pub owner_18: i32,
    pub index_1c: i32,
    pub score_20: i32,
}

impl PieceRec {
    pub fn new(index: i32) -> Self {
        PieceRec { w0: 0, w4: 0, lost_08: [0; 2], bits_10: [0; 2], owner_18: -1, index_1c: index, score_20: -1 }
    }

    /// The DRInfo bits 2..=65 set in +0x10 but not in +0x08.
    pub fn kept_bits(&self) -> i32 {
        (2u32..66)
            .filter(|&b| {
                let w = (b >> 5) as usize;
                let m = 0x8000_0000u32 >> (b & 31);
                w < 2 && self.bits_10[w] & m != 0 && self.lost_08[w] & m == 0
            })
            .count() as i32
    }
}

/// Original: 0x00A99640, the choice: among the object's own pieces
/// (+0x18 == id +0x4B4) the one keeping the most bits (later ones win ties)
/// is the main piece; a piece whose score +0x20 is below -1 overrides it.
/// -1 when none (the object is then deleted, `0x009FDDE0`).
pub fn main_piece(recs: &[PieceRec], own_id: i32) -> i32 {
    let mut best = -1;
    let mut best_n = -1;
    let mut over = -1;
    for r in recs.iter().filter(|r| r.owner_18 == own_id) {
        let n = r.kept_bits();
        if best_n <= n {
            best = r.index_1c;
            best_n = n;
        }
        if r.score_20 < over {
            over = r.index_1c;
        }
    }
    if over != -1 {
        over
    } else {
        best
    }
}

/// Original: 0x00A99640, the output (12-byte records [class, id, keep]):
/// without a source every piece is 0x42000; foreign pieces take their owner;
/// the main piece takes the source's id +0x4B4 and keep 1; other own pieces
/// the source's id and this object's id +0x4B0. A missing source makes the
/// piece 0x42000 (the main one then becomes -1). Returns the main piece.
/// The per-piece source test (`0x00A99500` again) is folded into
/// `source_4b4`.
pub fn piece_classes(recs: &[PieceRec], own_id: i32, this_4b0: u32, source_4b4: Option<u32>, out: &mut [[u32; 3]]) -> i32 {
    let Some(src) = source_4b4 else {
        for o in out.iter_mut() {
            o[0] = 0x42000;
        }
        return -1;
    };
    let main = main_piece(recs, own_id);
    for (i, (r, o)) in recs.iter().zip(out.iter_mut()).enumerate() {
        if r.owner_18 != own_id {
            o[0] = r.owner_18 as u32;
        } else if main == i as i32 {
            o[0] = src;
            o[2] = 1;
        } else {
            o[1] = this_4b0;
            o[0] = src;
        }
    }
    main
}

/// Weapon SE state names of 0x00A999C0 by object id +0x4B0.
pub fn weapon_se_state(id: u32) -> Option<&'static str> {
    Some(match id {
        0x310F0 => "core_se_set_state_wep2_wp10f0",
        0x32000 => "core_se_set_state_wep2_wp2000",
        0x32010 => "core_se_set_state_wep2_wp2010",
        0x32020 => "core_se_set_state_wep2_wp2020",
        0x32030 => "core_se_set_state_wep2_wp2030",
        0x32040 => "core_se_set_state_wep2_wp2040",
        0x31010 => "core_se_set_state_wep3_wp1010",
        0x31030 => "core_se_set_state_wep3_wp1030",
        0x31040 => "core_se_set_state_wep3_wp1040",
        0x31050 => "core_se_set_state_wep3_wp1050",
        0x31000 => "core_se_set_state_wep3_wp1000",
        0x310E0 => "core_se_set_state_wep3_wp10e0",
        0x310A0 => "core_se_set_state_wep3_wp10a0",
        0x310B0 => "core_se_set_state_wep3_wp10b0",
        0x310C0 => "core_se_set_state_wep3_wp10c0",
        _ => return None,
    })
}

/// Original: 0x00A999C0 (`BehaviorWeapon` +0x40 init) after the base init
/// 0x00A91E90, time group 3 and `0x00910AC0(0)`: unless the set +0x4A0 is
/// 100, a `_col.hkx` proxy (dynamic, vfunc +0xDC(0), layers 1 / 2 / 0x20
/// off), +0x8A4 (u16) = 0 and +0x87C = 1; then the SE state by id
/// (`0x00E5E0C0(name, obj, -1, 0)`, returned).
pub fn weapon_init(f: &mut Fields, h: &mut dyn ProxyHost) -> Option<&'static str> {
    if f.get(0x4A0) != 100 {
        let file = h.col_file();
        if file != 0 {
            let p = h.proxy_new();
            f.set(0x7B0, p);
            if p != 0 {
                h.proxy_load(f.get(0x4F0), file);
                h.proxy_dynamic();
                h.proxy_dc(0);
                for l in [1, 2, 0x20] {
                    h.layer_off(l);
                }
            }
        }
        f.set(0x8A4, f.get(0x8A4) & !0xFFFF);
        f.set(0x87C, 1);
    }
    weapon_se_state(f.get(0x4B0))
}

/// Physics calls of 0x00A99CA0.
pub trait WeaponPhysics {
    /// Proxy vfunc +0xDC(on), `0x00910AC0(0)`.
    fn proxy_dc(&mut self, on: u32);
    fn world_unlock(&mut self);
    /// `0x008F3CB0(obj)` sync, `0x008F3C70` on, `0x004066F0` lock, vfunc
    /// +0x14 body → `0x00910AB0` add, then the TLS lock release
    /// (`0x00DD7320` at depth 0).
    fn proxy_sync(&mut self);
    fn proxy_on(&mut self);
    fn add_body(&mut self);
}

/// Original: 0x00A99CA0 (`BehaviorWeapon` +0xD8 physics on / off), with a
/// body +0x7B4 or proxy +0x7B0. Returns the offset of +0x8A0 (the exe
/// returns that address).
pub fn weapon_physics(f: &Fields, on: bool, h: &mut dyn WeaponPhysics) -> u32 {
    if f.get(0x7B4) != 0 || f.get(0x7B0) != 0 {
        if on {
            h.proxy_sync();
            h.proxy_dc(1);
            h.proxy_on();
            h.add_body();
        } else {
            h.proxy_dc(0);
            h.world_unlock();
        }
    }
    0x8A0
}

/// Original: 0x00A99D80 (`BehaviorWeapon` +0x20 hide: bit 0 of +0x4C0
/// cleared, vfunc +0xC8(0)) and 0x00A99DA0 (+0x1C show: set, +0xC8(1)).
/// Returns the vfunc argument.
pub fn weapon_visible(f: &mut Fields, show: bool) -> u32 {
    let w = f.get(0x4C0);
    f.set(0x4C0, if show { w | 1 } else { w & !1 });
    show as u32
}

/// The drop body of 0x00A99DC0: 0.2 m sphere at the object, layer
/// `0x009F8B40 << 16 | 0xB`; the descriptor words named by their stack
/// order (1.0, 0.4, 0.4, 0.8, 20, 120, the velocity / spin with w 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropBody {
    pub radius: f32,
    pub consts: [f32; 6],
    pub vel: [f32; 4],
    pub spin: [f32; 4],
}

/// Original: 0x00A99DC0 (weapon drop): only without a body +0x8A8 and
/// before +0x8A4 is set; +0x8AC = arg, +0x8A4 = 1, +0x8B0 = 1.0, then the
/// body (`0x00910DA0` vfunc +8, `0x00910AB0`) with layers 1 / 2 on
/// (`0x00917BD0`). `None` when it does nothing.
pub fn weapon_drop(f: &mut Fields, vel: [f32; 3], spin: [f32; 3], arg: u32) -> Option<DropBody> {
    if f.get(0x8A8) != 0 || f.get(0x8A4) & 0xFF != 0 {
        return None;
    }
    f.set(0x8AC, arg);
    f.set(0x8A4, (f.get(0x8A4) & !0xFF) | 1);
    f.setf(0x8B0, 1.0);
    Some(DropBody {
        radius: 0.2,
        consts: [1.0, 0.4, 0.4, 0.8, 20.0, 120.0],
        vel: [vel[0], vel[1], vel[2], 1.0],
        spin: [spin[0], spin[1], spin[2], 1.0],
    })
}

/// Original: 0x00A9BE00 (erase one 0x1C-byte element of an array: the
/// later ones move down, the count drops). Returns the index, or the length
/// (the end) when out of range.
pub fn erase_at<T>(v: &mut Vec<T>, i: usize) -> usize {
    if i < v.len() {
        v.remove(i);
        i
    } else {
        v.len()
    }
}

/// Original: 0x00A9C0B0 (copy a 13-word record except word 7).
pub fn copy13(dst: &mut [u32; 13], src: &[u32; 13]) {
    for i in (0..7).chain(8..13) {
        dst[i] = src[i];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bg_rules() {
        let mut f = Fields::default();
        f.set(0x730, 2);
        f.set(0x8B0, 1);
        f.set(0x8B4, 0);
        assert!(bg_update(&mut f, |_| {}));
        assert_eq!(f.get(0x730), 1);
        assert_eq!(body_mode(0x2_0000, false), Some(true));
        assert_eq!(body_mode(0, true), Some(false));
        assert_eq!(body_mode(0, false), None);
        assert_eq!(weapon_se_state(0x32010), Some("core_se_set_state_wep2_wp2010"));
        assert_eq!(weapon_se_state(0x31020), None);
    }

    #[test]
    fn pieces() {
        let mut a = PieceRec::new(0);
        a.owner_18 = 5;
        a.bits_10 = [0x3000_0000, 0];
        let mut b = PieceRec::new(1);
        b.owner_18 = 5;
        b.bits_10 = [0x3000_0000, 0];
        b.lost_08 = [0x1000_0000, 0];
        let mut c = PieceRec::new(2);
        c.owner_18 = 9;
        assert_eq!(a.kept_bits(), 2);
        assert_eq!(b.kept_bits(), 1);
        let recs = [a, b, c];
        assert_eq!(main_piece(&recs, 5), 0);
        let mut out = [[0u32; 3]; 3];
        assert_eq!(piece_classes(&recs, 5, 0x77, Some(0x55), &mut out), 0);
        assert_eq!(out[0], [0x55, 0, 1]);
        assert_eq!(out[1], [0x55, 0x77, 0]);
        assert_eq!(out[2][0], 9);
        let mut v = vec![1, 2, 3];
        assert_eq!(erase_at(&mut v, 1), 1);
        assert_eq!(v, [1, 3]);
        assert_eq!(erase_at(&mut v, 5), 2);
    }

    #[test]
    fn weapon() {
        let mut f = Fields::default();
        assert!(weapon_drop(&mut f, [0.0; 3], [0.0; 3], 3).is_some());
        assert!(weapon_drop(&mut f, [0.0; 3], [0.0; 3], 3).is_none());
        assert_eq!(f.get(0x8AC), 3);
        assert_eq!(weapon_visible(&mut f, true), 1);
        assert_eq!(f.get(0x4C0), 1);
        let mut d = [0u32; 13];
        let s = [7u32; 13];
        copy13(&mut d, &s);
        assert_eq!(d[7], 0);
        assert_eq!(d[12], 7);
    }
}
