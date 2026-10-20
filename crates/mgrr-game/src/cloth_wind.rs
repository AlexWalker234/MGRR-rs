//! Cloth work: triangle collision, wind sources, node reset and the node /
//! sphere arrays (`Engine: Object base`, 0x009FB210..0x00A01300). Works on
//! the raw [`ClothWork`] words; wind sources are 0x24-word records (data
//! sources at word 0xC + i*0x24, the global one at 0x250, two local ones at
//! 0x274). Record words: 0 type (1 = directional), 1 bone id (0xFFF none),
//! 0xC radius, 0x14..0x17 position, 0x18..0x1B direction, 0x1D power.
#![allow(dead_code)]

use crate::cloth_work::{ClothWork, Sphere};

/// Word index of data wind source `i`.
pub const fn data_source(i: usize) -> usize {
    0xC + i * 0x24
}
pub const GLOBAL_SOURCE: usize = 0x250;
pub const LOCAL_SOURCES: [usize; 2] = [0x274, 0x274 + 0x24];

/// One 0x100-byte cloth node (only the members these functions touch).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Node {
    /// +0x0: bone id.
    pub bone: u16,
    /// +0x2: link bone id (0xFFF = none).
    pub link_bone: u16,
    /// +0x20: rest offset (w used as the +0x4C value).
    pub offset: [f32; 4],
    /// +0x40.
    pub v40: [f32; 4],
    /// +0x50: position.
    pub pos: [f32; 4],
    /// +0xB0: a link target is attached.
    pub has_link: bool,
}

/// D3D row-major bone matrix (the 4x4 at bone +0x10; row 3 = translation).
pub type BoneMatrix = [[f32; 4]; 4];

pub(crate) fn transform_normal(v: [f32; 3], m: &BoneMatrix) -> [f32; 3] {
    let mut o = [0.0; 3];
    for (k, out) in o.iter_mut().enumerate() {
        *out = v[0] * m[0][k] + v[1] * m[1][k] + v[2] * m[2][k];
    }
    o
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 0.0 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        v
    }
}

impl ClothWork {
    fn f(&self, i: usize) -> f32 {
        f32::from_bits(self.w[i])
    }

    fn source_disabled(&self, i: usize) -> bool {
        self.w[0x2EA + (i >> 5)] & (0x8000_0000u32 >> (i & 31)) != 0
    }

    /// Original: 0x009FB210 (push a triangle out of the collision spheres).
    /// `r` is scaled by +0xB14; `closest` is 0x00D90BF0 (closest point on the
    /// triangle a,b,c to a sphere centre). Each hit scales the running normal
    /// by the penetration times `k` and adds it to all three corners.
    pub fn push_triangle(
        &self,
        tri: [&mut [f32; 4]; 3],
        spheres: &[Sphere],
        r: f32,
        k: f32,
        closest: impl Fn([f32; 4], [f32; 4], [f32; 4], [f32; 4]) -> [f32; 3],
    ) {
        let [a, b, c] = tri;
        let r = r * self.f(0x2C5);
        let mut cen = [0.0f32; 3];
        for i in 0..3 {
            cen[i] = (a[i] + b[i] + c[i]) * 0.333_333_34;
        }
        let d2 = |p: &[f32; 4], q: &[f32; 3]| {
            (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)
        };
        let maxd2 = d2(a, &cen).max(d2(b, &cen)).max(d2(c, &cen));
        let (e1, e2) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        let raw = [
            e2[2] * e1[1] - e2[1] * e1[2],
            e1[2] * e2[0] - e2[2] * e1[0],
            e2[1] * e1[0] - e1[1] * e2[0],
        ];
        // DEVIATION: the exe leaves the normal's w uninitialised; it is 0 here.
        let mut n = if raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2] <= 0.0 {
            [0.0, 1.0, 0.0, 0.0]
        } else {
            let u = normalize3(raw);
            [u[0], u[1], u[2], 0.0]
        };
        let reach_tri = maxd2.sqrt();
        for s in spheres {
            let sc = [s.centre[0], s.centre[1], s.centre[2]];
            let lim = reach_tri + s.radius + r;
            if d2(&[cen[0], cen[1], cen[2], 0.0], &sc) > lim * lim {
                continue;
            }
            let q = closest(s.centre, *a, *b, *c);
            let dq = d2(&[q[0], q[1], q[2], 0.0], &sc);
            let reach = r + s.radius;
            if dq > reach * reach {
                continue;
            }
            let push = (reach - dq.sqrt()) * k;
            for v in n.iter_mut() {
                *v *= push;
            }
            for p in [&mut *a, &mut *b, &mut *c] {
                for i in 0..4 {
                    p[i] += n[i];
                }
            }
        }
    }

    /// Original: 0x009FB580 (apply the wind source at word `src` to one node
    /// position over `dt`). Type 1 adds direction*dt; otherwise a radial push
    /// inside the radius, only on the side the direction faces.
    pub fn apply_wind(&self, pos: &mut [f32; 4], src: usize, dt: f32) {
        let power = self.f(src + 0x1D);
        if power <= 0.0 {
            return;
        }
        let dir = [
            self.f(src + 0x18),
            self.f(src + 0x19),
            self.f(src + 0x1A),
            self.f(src + 0x1B),
        ];
        if self.w[src] == 1 {
            for i in 0..4 {
                pos[i] += dir[i] * dt;
            }
            return;
        }
        let mut d = [0.0f32; 4];
        for (i, v) in d.iter_mut().enumerate() {
            *v = pos[i] - self.f(src + 0x14 + i);
        }
        let dist2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        let radius = self.f(src + 0xC);
        if radius * radius < dist2 || dist2 == 0.0 {
            return;
        }
        let u = normalize3([d[0], d[1], d[2]]);
        if dir[0] * u[0] + dir[1] * u[1] + dir[2] * u[2] >= 0.0 {
            let f = (radius - dist2.sqrt()) * power * dt * self.f(0x2E2);
            let v = [u[0], u[1], u[2], d[3]];
            for i in 0..4 {
                pos[i] += f * v[i];
            }
        }
    }

    /// Original: 0x009FB780 (the two local wind sources on one node; needs
    /// words 4 and 0x2E9). The exe inlines 0x009FB580 here.
    pub fn apply_local_winds(&self, pos: &mut [f32; 4], dt: f32) {
        if self.w[4] != 0 && self.w[0x2E9] != 0 {
            for s in LOCAL_SOURCES {
                self.apply_wind(pos, s, dt);
            }
        }
    }

    /// Original: 0x009FB990 (put every node back on its bone). Needs words 0
    /// and 6 and a model (`model_scale` = model +0x74). `bone` is 0x00A12210;
    /// `link` receives the bone translation for nodes with a +0xB0 target
    /// whose link bone is set. A missing node bone stops the walk with word
    /// 0x2F5 left as it was.
    pub fn reset_nodes(
        &mut self,
        nodes: &mut [Node],
        model_scale: Option<f32>,
        bone: impl Fn(u32) -> Option<BoneMatrix>,
        mut link: impl FnMut(usize, [f32; 4]),
    ) {
        let Some(ms) = model_scale else { return };
        if self.w[0] == 0 || self.w[6] == 0 {
            return;
        }
        self.setf_pub(0x2C5, ms);
        if let Some(m) = bone(self.w[0x2E6]) {
            let y = transform_normal([0.0, 1.0, 0.0], &m);
            self.setf_pub(0x2C5, (y[0] * y[0] + y[1] * y[1] + y[2] * y[2]).sqrt());
        }
        let count = (self.w[6] as usize).min(nodes.len());
        for (i, n) in nodes.iter_mut().take(count).enumerate() {
            let Some(m) = bone(n.bone as u32) else { return };
            let s = self.f(0x2C5);
            let o = n.offset;
            let p = transform_normal([o[0] * s, o[1] * s, o[2] * s], &m);
            n.pos[0] = p[0] + m[3][0];
            n.pos[1] = p[1] + m[3][1];
            n.pos[2] = p[2] + m[3][2];
            if n.has_link && n.link_bone != 0xFFF {
                link(i, m[3]);
            }
            n.v40 = [0.0, 0.0, 0.0, s * o[3]];
        }
        self.w[0x2F5] = 0;
    }

    fn setf_pub(&mut self, i: usize, v: f32) {
        self.w[i] = v.to_bits();
    }

    /// Original: 0x009FBB20 (load the data wind sources from 0x44-byte
    /// records). Returns 0 for a null record pointer (`ptr` = 0).
    pub fn setup_data_winds(&mut self, owner: u32, ptr: u32, recs: &[[u32; 17]]) -> u32 {
        if ptr == 0 {
            return 0;
        }
        self.w[0xB] = recs.len() as u32;
        let one = 1.0f32.to_bits();
        for (i, r) in recs.iter().enumerate() {
            let b = data_source(i);
            let s = &mut self.w[b..b + 0x24];
            s[0] = r[0];
            s[1] = r[1];
            s[4..7].copy_from_slice(&r[2..5]);
            s[7] = one;
            s[8..11].copy_from_slice(&r[5..8]);
            s[11] = one;
            s[12..18].copy_from_slice(&r[8..14]);
            s[0x1F] = r[14];
            s[0x20] = r[15];
            s[0x22] = r[16];
            // DEVIATION: words 0x17 / 0x1B take an uninitialised local in the
            // exe; they are written as 0 here.
            for z in [0x21, 0x12, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1E] {
                s[z] = 0;
            }
        }
        self.w[0x24C] = recs.len() as u32;
        self.w[0x2C0] = owner;
        self.w[0x24D] = ptr;
        1
    }

    /// Original: 0x009FF550 (every bound data wind source on one node; needs
    /// words 0x2E9, 2, 0xB and the owner 0x2C0).
    pub fn apply_data_winds(&self, pos: &mut [f32; 4], dt: f32) {
        if self.w[0x2E9] == 0 || self.w[2] == 0 || self.w[0xB] == 0 || self.w[0x2C0] == 0 {
            return;
        }
        for i in 0..self.w[0xB] as usize {
            let s = data_source(i);
            if self.w[s + 1] != 0xFFF {
                self.apply_wind(pos, s, dt);
            }
        }
    }

    /// Original: 0x009FF5B0 (update the data wind sources). A disabled source
    /// gets power 0; a bound one is driven by `drive` (0x009FBDD0) with its
    /// bone (the owner for a negative id, else `bone_of` = 0x00A12210). A
    /// null bone returns with word 2 still 0; otherwise word 2 ends as 1.
    pub fn step_data_winds(
        &mut self,
        dt: f32,
        bone_of: impl Fn(i32) -> u32,
        mut drive: impl FnMut(&mut ClothWork, usize, u32, f32),
    ) {
        if self.w[0x2E9] == 0 {
            return;
        }
        self.w[2] = 0;
        if self.w[0xB] == 0 || self.w[0x2C0] == 0 {
            return;
        }
        for i in 0..self.w[0xB] as usize {
            let s = data_source(i);
            if self.source_disabled(i) {
                self.w[s + 0x1D] = 0;
                continue;
            }
            let id = self.w[s + 1] as i32;
            if id == 0xFFF {
                continue;
            }
            let b = if id < 0 { self.w[0x2C0] } else { bone_of(id) };
            if b == 0 {
                return;
            }
            drive(self, s, b, dt);
        }
        self.w[2] = 1;
    }

    /// Original: 0x009FF660 (drive the global wind source when word 3 is set).
    pub fn step_global_wind(&mut self, dt: f32, mut drive: impl FnMut(&mut ClothWork, usize, u32, f32)) {
        if self.w[3] != 0 {
            drive(self, GLOBAL_SOURCE, 0, dt);
        }
    }
}

/// The node (word 7, count word 6) and sphere (word 0xA, count word 9)
/// arrays. DEVIATION: the exe keeps raw pointers in words 7 / 0xA and can
/// fail an allocation; here they are owned vectors and allocation aborts.
#[derive(Clone, Debug, Default)]
pub struct ClothArrays {
    pub nodes: Option<Vec<Node>>,
    pub spheres: Option<Vec<[f32; 16]>>,
}

impl ClothArrays {
    /// Original: 0x009FC5E0 (free the nodes; count word 6 = 0).
    pub fn free_nodes(&mut self, cw: &mut ClothWork) {
        if self.nodes.take().is_some() {
            cw.w[6] = 0;
        }
    }

    /// Original: 0x009FF9B0 (free spheres then nodes); 0x00A01300 is an
    /// identical copy.
    pub fn free_all(&mut self, cw: &mut ClothWork) {
        if self.spheres.take().is_some() {
            cw.w[9] = 0;
        }
        self.free_nodes(cw);
    }

    /// Original: 0x009FFA00 (reallocate `count` zeroed nodes).
    pub fn alloc_nodes(&mut self, cw: &mut ClothWork, count: u32) -> u32 {
        self.free_nodes(cw);
        self.nodes = Some(vec![Node::default(); count as usize]);
        cw.w[6] = count;
        1
    }

    /// Original: 0x009FFA70 (reallocate `count` zeroed 0x40-byte spheres).
    pub fn alloc_spheres(&mut self, cw: &mut ClothWork, count: u32) -> u32 {
        if self.spheres.take().is_some() {
            cw.w[9] = 0;
        }
        self.spheres = Some(vec![[0.0; 16]; count as usize]);
        cw.w[9] = count;
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(cw: &mut ClothWork, s: usize, ty: u32, pos: [f32; 3], dir: [f32; 3], radius: f32, power: f32) {
        cw.w[s] = ty;
        for i in 0..3 {
            cw.w[s + 0x14 + i] = pos[i].to_bits();
            cw.w[s + 0x18 + i] = dir[i].to_bits();
        }
        cw.w[s + 0xC] = radius.to_bits();
        cw.w[s + 0x1D] = power.to_bits();
    }

    #[test]
    fn wind_kinds() {
        let mut cw = ClothWork::default();
        cw.w[0x2E2] = 1.0f32.to_bits();
        src(&mut cw, 0xC, 1, [0.0; 3], [2.0, 0.0, 0.0], 0.0, 1.0);
        let mut p = [0.0, 0.0, 0.0, 1.0];
        cw.apply_wind(&mut p, 0xC, 0.5);
        assert_eq!(p, [1.0, 0.0, 0.0, 1.0]);
        // Radial: node 1 unit away along +x, radius 3, power 2, dt 1.
        src(&mut cw, 0x30, 0, [0.0; 3], [1.0, 0.0, 0.0], 3.0, 2.0);
        let mut q = [1.0, 0.0, 0.0, 0.0];
        cw.apply_wind(&mut q, 0x30, 1.0);
        assert_eq!(q, [5.0, 0.0, 0.0, 0.0]);
        // Behind the direction: untouched.
        let mut b = [-1.0, 0.0, 0.0, 0.0];
        cw.apply_wind(&mut b, 0x30, 1.0);
        assert_eq!(b[0], -1.0);
        // Local winds need words 4 and 0x2E9.
        src(&mut cw, LOCAL_SOURCES[0], 1, [0.0; 3], [0.0, 1.0, 0.0], 0.0, 1.0);
        let mut l = [0.0; 4];
        cw.apply_local_winds(&mut l, 1.0);
        assert_eq!(l[1], 0.0);
        cw.w[4] = 1;
        cw.w[0x2E9] = 1;
        cw.apply_local_winds(&mut l, 1.0);
        assert_eq!(l[1], 1.0);
    }

    #[test]
    fn data_winds() {
        let mut cw = ClothWork::default();
        let mut r = [0u32; 17];
        r[0] = 1;
        r[1] = 0xFFF;
        r[2] = 3.0f32.to_bits();
        r[16] = 7;
        assert_eq!(cw.setup_data_winds(5, 0, &[r]), 0);
        assert_eq!(cw.setup_data_winds(5, 0x1000, &[r, r]), 1);
        assert_eq!((cw.w[0xB], cw.w[0x24C], cw.w[0x2C0]), (2, 2, 5));
        let s1 = data_source(1);
        assert_eq!((cw.w[s1], cw.w[s1 + 4], cw.w[s1 + 0x22]), (1, 3.0f32.to_bits(), 7));
        assert_eq!(f32::from_bits(cw.w[s1 + 7]), 1.0);
        // Step: source 0 disabled (power cleared), source 1 has no bone.
        cw.w[0x2E9] = 1;
        cw.w[0xC + 0x1D] = 1.0f32.to_bits();
        cw.w[0x2EA] = 0x8000_0000;
        let mut calls = 0;
        cw.step_data_winds(1.0, |_| 0, |_, _, _, _| calls += 1);
        assert_eq!((calls, cw.w[0xC + 0x1D], cw.w[2]), (0, 0, 1));
        // A bound source with a null bone leaves word 2 at 0.
        cw.w[0x2EA] = 0;
        cw.w[0xC + 1] = 4;
        cw.step_data_winds(1.0, |_| 0, |_, _, _, _| calls += 1);
        assert_eq!((calls, cw.w[2]), (0, 0));
        cw.step_data_winds(1.0, |_| 9, |_, s, b, _| { assert_eq!((s, b), (0xC, 9)); calls += 1 });
        assert_eq!((calls, cw.w[2]), (1, 1));
    }

    #[test]
    fn nodes_and_arrays() {
        let mut cw = ClothWork::default();
        let mut a = ClothArrays::default();
        assert_eq!(a.alloc_nodes(&mut cw, 2), 1);
        assert_eq!(a.alloc_spheres(&mut cw, 3), 1);
        assert_eq!((cw.w[6], cw.w[9]), (2, 3));
        let mut nodes = a.nodes.clone().unwrap();
        nodes[0].offset = [1.0, 0.0, 0.0, 2.0];
        nodes[1].has_link = true;
        nodes[1].link_bone = 1;
        cw.w[0] = 1;
        cw.w[0x2F5] = 1;
        let mut m = [[0.0; 4]; 4];
        m[0][0] = 1.0;
        m[1][1] = 2.0;
        m[2][2] = 1.0;
        m[3] = [10.0, 0.0, 0.0, 1.0];
        let mut linked = vec![];
        cw.reset_nodes(&mut nodes, Some(1.0), |_| Some(m), |i, t| linked.push((i, t)));
        // Scale = |(0,1,0) through the bone| = 2.
        assert_eq!(f32::from_bits(cw.w[0x2C5]), 2.0);
        assert_eq!(&nodes[0].pos[..3], &[12.0, 0.0, 0.0]);
        assert_eq!(nodes[0].v40, [0.0, 0.0, 0.0, 4.0]);
        assert_eq!(linked, vec![(1, [10.0, 0.0, 0.0, 1.0])]);
        assert_eq!(cw.w[0x2F5], 0);
        a.free_all(&mut cw);
        assert_eq!((cw.w[6], cw.w[9], a.nodes.is_none()), (0, 0, true));
    }

    #[test]
    fn triangle_push() {
        let mut cw = ClothWork::default();
        cw.w[0x2C5] = 1.0f32.to_bits();
        let (mut a, mut b, mut c) = ([0.0, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]);
        // The exe operand order gives normal -y for this winding; push is 0.5 along it.
        let s = [Sphere { centre: [0.2, -0.5, 0.2, 0.0], radius: 1.0 }];
        cw.push_triangle([&mut a, &mut b, &mut c], &s, 0.0, 1.0, |_, _, _, _| [0.2, 0.0, 0.2]);
        assert!((a[1] + 0.5).abs() < 1e-6 && (b[1] + 0.5).abs() < 1e-6);
    }
}
