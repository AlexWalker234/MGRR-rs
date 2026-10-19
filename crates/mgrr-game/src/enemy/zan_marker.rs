//! The weak-point marker position by enemy kind (0x00C52BB0), used by the
//! Zan list's marker update (0x00C5B080).
//!
//! The engine calls (owner lookup 0x00A81330 / 0x00A7C8A0, the phase groups
//! 0x00D466F0 / 0x00D46780 / 0x00D467A0, `0x009F93B0`, the plane test
//! 0x00C44940, the view rays 0x00C2DE50 / 0x00C2DFF0 and Raiden's lookup)
//! come in through [`MarkerHost`].

use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

use crate::obj_id::{id_to_name, name_to_id};

/// The plane test's placement: widths `a` / `b`, the local offset and the
/// Euler angles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaneTest {
    pub a: f32,
    pub b: f32,
    pub offset: Vec3,
    pub angles: Vec3,
}

const fn pt(a: f32, b: f32, y: f32, z: f32, ax: f32, ay: f32) -> PlaneTest {
    PlaneTest { a, b, offset: Vec3::new(0.0, y, z), angles: Vec3::new(ax, ay, 0.0) }
}

/// The engine side of [`marker_pos`].
pub trait MarkerHost {
    /// `DAT_01bea090 & 0x40`.
    fn markers_off(&self) -> bool;
    /// The record owner's enemy id (`+0x4B4`); `None` when the owner does not
    /// resolve or has no object.
    fn owner_id(&mut self) -> Option<u32>;
    /// `0x00D466F0`.
    fn group_c_or_d(&self) -> bool;
    /// `0x00D46780`.
    fn group_c(&self) -> bool;
    /// `0x00D467A0`.
    fn group_d(&self) -> bool;
    /// `0x009F93B0(id)`.
    fn id_known(&self, id: u32) -> bool;
    /// `0x00C44940(out, record, a, b, offset, angles)`.
    fn plane_test(&mut self, t: &PlaneTest) -> Option<Vec4>;
    /// `0x00C2DE50(out, record)`.
    fn view_ray(&mut self) -> Option<Vec4>;
    /// `0x00C2DFF0(out, record, push)`.
    fn view_ray_push(&mut self, push: f32) -> Option<Vec4>;
    /// Raiden's position (`+0x40`) when he exists with an object.
    fn raiden_pos(&mut self) -> Option<Vec4>;
}

/// The DLC copy of an id mapped back to the base one (`0x009F8EA0` without
/// the underscore form, then `0x009FDE60`): in group C the name's third char
/// `c` / `d` becomes `0` / `1`, in group D `8` / `9` becomes `0` / `1`; the
/// sixth char becomes `0` in both.
pub fn base_id(id: u32, group_c: bool, group_d: bool) -> Option<u32> {
    if !group_c && !group_d {
        return None;
    }
    let (name, ok) = id_to_name(id, false);
    if !ok {
        return None;
    }
    let mut b = name.into_bytes();
    if b.len() < 6 {
        return None;
    }
    let (lo, hi) = if group_c { (b'c', b'd') } else { (b'8', b'9') };
    if b[2] == lo {
        b[2] = b'0';
    } else if b[2] == hi {
        b[2] = b'1';
    }
    b[5] = b'0';
    Some(name_to_id(std::str::from_utf8(&b).ok()?) as u32)
}

/// The plane test per enemy id.
pub fn plane_for(id: u32) -> Option<PlaneTest> {
    Some(match id {
        0x20120 => pt(0.5, 0.1, 0.0, -0.1, FRAC_PI_2, 0.0),
        0x20070 => pt(1.25, 0.2, 0.1, 0.1, -0.3, 0.0),
        0x20100 => pt(1.2, 0.3, 0.2, -0.2, FRAC_PI_2, 0.0),
        0x20140 | 0x20160 => pt(0.5, 0.15, -0.05, 0.0, -0.5, 0.0),
        0x20150 => pt(0.5, 0.15, 0.0, 0.0, 0.0, 0.0),
        0x20170 => pt(0.8, 0.2, -0.05, 0.0, -0.3, 0.0),
        0x20220 => pt(0.8, 0.15, -0.1, 0.0, FRAC_PI_2, 0.0),
        _ => return None,
    })
}

/// Original: 0x00C52BB0
///
/// Writes the marker position of a record of kind 2 / 4 / 8 into `out`
/// (reset to (0,0,0,1) once the owner resolves); `out` keeps that when
/// nothing hits.
pub fn marker_pos(out: &mut Vec4, kind: u32, host: &mut dyn MarkerHost) {
    if host.markers_off() {
        return;
    }
    let Some(mut id) = host.owner_id() else { return };
    *out = Vec4::W;
    if !matches!(kind, 2 | 4 | 8) {
        return;
    }
    if host.group_c_or_d() && host.id_known(id) {
        if let Some(b) = base_id(id, host.group_c(), host.group_d()) {
            id = b;
        }
    }
    match id {
        0x20030 => {
            if let Some(p) = host.view_ray() {
                *out = p;
            }
        }
        0x20080 => {
            // The exe only queries 0x00D467A0 here and returns.
            host.group_d();
        }
        0x20060 => {
            if host.group_c_or_d() {
                if let Some(p) = host.view_ray_push(0.7) {
                    *out = p;
                    return;
                }
            }
            let Some(raiden) = host.raiden_pos() else { return };
            let a = host.plane_test(&pt(1.75, 0.3, 0.0, 0.0, 1.396_263_4, 0.0));
            let b = host.plane_test(&pt(1.6, 0.3, -0.2, 0.0, FRAC_PI_2, FRAC_PI_2));
            if let Some(a) = a {
                *out = a;
            }
            let Some(b) = b else { return };
            let far_a = a.map_or(0.0, |a| (a.truncate() - raiden.truncate()).length());
            if far_a > (b.truncate() - raiden.truncate()).length() {
                *out = b;
            }
        }
        _ => {
            if let Some(t) = plane_for(id) {
                if let Some(p) = host.plane_test(&t) {
                    *out = p;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct H {
        id: u32,
        raiden: Vec4,
        tests: Vec<PlaneTest>,
        hits: Vec<Option<Vec4>>,
    }

    impl MarkerHost for H {
        fn markers_off(&self) -> bool {
            false
        }
        fn owner_id(&mut self) -> Option<u32> {
            Some(self.id)
        }
        fn group_c_or_d(&self) -> bool {
            false
        }
        fn group_c(&self) -> bool {
            false
        }
        fn group_d(&self) -> bool {
            false
        }
        fn id_known(&self, _: u32) -> bool {
            true
        }
        fn plane_test(&mut self, t: &PlaneTest) -> Option<Vec4> {
            self.tests.push(*t);
            self.hits.remove(0)
        }
        fn view_ray(&mut self) -> Option<Vec4> {
            Some(Vec4::ONE)
        }
        fn view_ray_push(&mut self, _: f32) -> Option<Vec4> {
            None
        }
        fn raiden_pos(&mut self) -> Option<Vec4> {
            Some(self.raiden)
        }
    }

    #[test]
    fn table_picks_widths_by_id() {
        let mut h = H { id: 0x20070, hits: vec![Some(Vec4::X)], ..Default::default() };
        let mut out = Vec4::ZERO;
        marker_pos(&mut out, 4, &mut h);
        assert_eq!(out, Vec4::X);
        assert_eq!((h.tests[0].a, h.tests[0].b, h.tests[0].offset), (1.25, 0.2, Vec3::new(0.0, 0.1, 0.1)));
        let mut h = H { id: 0x20070, ..Default::default() };
        marker_pos(&mut out, 3, &mut h);
        assert_eq!(out, Vec4::W);
        assert!(h.tests.is_empty());
        let mut h = H { id: 0x20030, ..Default::default() };
        marker_pos(&mut out, 2, &mut h);
        assert_eq!(out, Vec4::ONE);
    }

    #[test]
    fn mastiff_takes_closer_plane() {
        let a = Vec4::new(5.0, 0.0, 0.0, 1.0);
        let b = Vec4::new(1.0, 0.0, 0.0, 1.0);
        let mut h = H { id: 0x20060, hits: vec![Some(a), Some(b)], ..Default::default() };
        let mut out = Vec4::ZERO;
        marker_pos(&mut out, 8, &mut h);
        assert_eq!(out, b);
        let mut h = H { id: 0x20060, raiden: Vec4::new(6.0, 0.0, 0.0, 0.0), hits: vec![Some(a), Some(b)], ..Default::default() };
        marker_pos(&mut out, 8, &mut h);
        assert_eq!(out, a);
        assert_eq!(h.tests[1].angles, Vec3::new(FRAC_PI_2, FRAC_PI_2, 0.0));
    }

    #[test]
    fn no_group_keeps_id() {
        assert_eq!(base_id(0x20070, false, false), None);
    }
}
