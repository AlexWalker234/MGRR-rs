//! The radar's map: a flat mesh from `ui/ui<phase>0.dat` drawn through the radar camera.
//!
//! Original: 0x00C2E6A0 (map load), 0x00C46690 (per frame), 0x00C2FD40 (matrix),
//! 0x00C1CFF0 (camera), 0x00DA8390 (camera defaults).
//!
//! From the exe: the file is `ui/ui<phase hex>0.dat` (R-00: `uia100`, mesh
//! `uia100_0000`); the matrix is `v * RotY(yaw) * BaseRot * Scale` with
//! BaseRot = RotZ(pi/2) * RotY(pi/2) (world X to view up, world Z to view
//! right, world Y toward the camera) and a translation of the player's
//! (-x, 0, -z) through the same linear part plus the near-plane point of the
//! UI point (1094, 144) of the radar camera (eye (0,0,10), target the origin,
//! up +Y, `Hw::CameraProj` defaults of `0x00DA8390`: vertical FOV 0.87266463,
//! near 0.1, far 10000, aspect = screen), moved 0.0001 farther along the
//! normalised point. Scale 0.00015 x zoom (`ZoomState`: 2.0 at the start, 1.0 while Raiden runs).
//!
//! *Inferred*: that the radar camera (cCameraGame + 0x1020, constructed by
//! `0x00C12690`) keeps the `0x00DA8390` defaults (no other writer of its FOV /
//! near / far exists); the constant (pi/2, 0, pi/2) of `0x00C2FD40` is treated
//! as a dead initial value; the 180 x 180 `Mask` (node id 3 of `hud0512`) is
//! centred on the map's UI point; the vertex colour is drawn as is (the
//! shader `cnm20_SxvXX` is not read); painter's order by height.
//! DEVIATION: the projection is done on the CPU into the 1280x720 UI space
//! (16:9), the clip against the mask rectangle too.

use bevy::math::Vec3;
use mgrr_render::ui::{UiBlend, UiDrawList, UiQuad, UiTexMode, UiTexture};

/// The map's screen anchor in the layout (`hud0512` root locator).
pub const ANCHOR: [f32; 2] = [1094.0, 144.0];
/// `Mask` (id 3): 180 x 180.
const MASK_HALF: f32 = 90.0;
/// `+0xAC` as the manager's ctor `0x00C54210` sets it, and while the player object exists but the
/// run state never came (`0x00C46690` only ever raises it up to 1.8, so 2.0 holds).
pub const ZOOM_START: f32 = 2.0;
/// `+0xAC` after a run state ends: it rises by 0.1 a frame to this.
pub const ZOOM_REST: f32 = 1.8;
/// `+0xAC` floor while the run state holds (`+0xA8`).
pub const ZOOM_RUN: f32 = 1.0;
const SCALE: f32 = 0.000_15;
const FOV_Y: f32 = 0.872_664_63;
const NEAR: f32 = 0.1;
const EYE_Z: f32 = 10.0;

/// `0x00C46690` / `0x00C2E6A0`: the base yaw `+0xB8` by phase (listed phases only).
pub fn base_yaw(phase: u32) -> f32 {
    use std::f32::consts::{FRAC_PI_2, PI};
    match phase {
        0xA10 | 0xA15 | 0x710 | 0x510 => FRAC_PI_2,
        0x220 | 0x2D0 | 0x310 => -FRAC_PI_2,
        0xD30..=0xD60 => PI,
        _ => 0.0,
    }
}

/// `0x00C46690`: the map yaw that follows the game camera, from its viewing direction
/// (`DAT_01BEA630..648`: eye and target).
pub fn camera_yaw(dir_x: f32, dir_z: f32) -> f32 {
    -(dir_x.atan2(dir_z) - std::f32::consts::FRAC_PI_2)
}

pub struct RadarMap {
    verts: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    uvs: Vec<[f32; 2]>,
    /// The material's texture (a DDS file), until registered with the UI pass.
    pub dds: Option<Vec<u8>>,
    pub texture: UiTexture,
    tris: Vec<[u32; 3]>,
    pub base_yaw: f32,
}

impl RadarMap {
    /// `ui/ui<phase>0.dat`'s first mesh.
    pub fn load(vfs: &mgrr_vfs::Vfs, phase: u32) -> Option<RadarMap> {
        if phase & 0xFF0 == 0 {
            return None;
        }
        let path = format!("ui/ui{:03x}0.dat", phase);
        let files = mgrr_vfs::object::ObjectFiles::load(vfs, &path).ok()?;
        let (wmb, tex) = files.model().ok()?;
        let mut m = RadarMap { verts: vec![], colors: vec![], uvs: vec![], dds: None, texture: UiTexture::WHITE, tris: vec![], base_yaw: base_yaw(phase) };
        for b in &wmb.batches {
            let (Some(v), Some(i)) = (wmb.batch_vertices(b), wmb.batch_indices(b)) else { continue };
            let base = m.verts.len() as u32;
            for x in v {
                m.verts.push(x.position);
                m.uvs.push(x.uv);
                let c = x.color;
                m.colors.push([c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, c[3] as f32 / 255.0]);
            }
            for t in i.chunks_exact(3) {
                m.tris.push([base + t[0], base + t[1], base + t[2]]);
            }
        }
        // Material 0's albedo (slot 0): the shader multiplies it by the vertex colour.
        let id = wmb.materials.first().and_then(|mt| mt.textures.iter().find(|t| t.slot == 0)).and_then(|t| wmb.textures.get(t.texture as usize)).map(|t| t.id);
        // Flag 0x63 refs live in `core.dtt`'s `pre_texture.wtb` (shared textures).
        let shared = crate::stage::SharedTextures::load(vfs).ok();
        let shared_set = shared.as_ref().and_then(|s| mgrr_formats::wta::TextureSet::from_wtb(&s.0).ok());
        m.dds = id.and_then(|id| tex.get(id).or_else(|| shared_set.as_ref().and_then(|s| s.get(id)))).map(|t| t.dds.to_vec());
        (!m.tris.is_empty()).then_some(m)
    }

    /// Draws the map into the UI list: `player` is Raiden's position (`DAT_01DC1490`
    /// +0x40 / +0x48), `yaw` the map's yaw (`+0xB8`, or the game camera's heading while
    /// the rotate flag `+0xC0` holds), `zoom` `+0xAC`. Returns the triangles drawn.
    pub fn draw(&self, list: &mut UiDrawList, player: Vec3, yaw: f32, zoom: f32) -> usize {
        let pr = Projector::new(player, yaw, zoom);
        let mut order: Vec<usize> = (0..self.tris.len()).collect();
        let height = |k: usize| self.tris[k].iter().map(|&i| self.verts[i as usize][1]).fold(f32::MAX, f32::min);
        order.sort_by(|&a, &b| height(a).total_cmp(&height(b)));
        let rect = [ANCHOR[0] - MASK_HALF, ANCHOR[1] - MASK_HALF, ANCHOR[0] + MASK_HALF, ANCHOR[1] + MASK_HALF];
        let mut n = 0;
        for k in order {
            let tri = self.tris[k];
            let poly: Vec<[f32; 8]> = tri
                .iter()
                .map(|&i| {
                    let (p, c, uv) = (pr.screen(Vec3::from(self.verts[i as usize])).unwrap_or([0.0; 2]), self.colors[i as usize], self.uvs[i as usize]);
                    [p[0], p[1], c[0], c[1], c[2], c[3], uv[0], uv[1]]
                })
                .collect();
            let poly = clip_rect(poly, rect);
            for j in 1..poly.len().saturating_sub(1) {
                let (a, b, cc) = (poly[0], poly[j], poly[j + 1]);
                let col = |v: [f32; 8]| [v[2], v[3], v[4], v[5]];
                let q = UiQuad { corners: [[a[0], a[1]], [b[0], b[1]], [cc[0], cc[1]], [cc[0], cc[1]]], uvs: [[a[6], a[7]], [b[6], b[7]], [cc[6], cc[7]], [cc[6], cc[7]]], colors: [col(a), col(b), col(cc), col(cc)] };
                list.push(self.texture, UiBlend::Alpha, UiTexMode::Rgba, &q);
                n += 1;
            }
        }
        n
    }
}

const UI_W: f32 = 1280.0;
const UI_H: f32 = 720.0;

/// `0x00C2FD40` matrix plus the radar camera's projection (`0x00D9FA80`): world point to the
/// 1280x720 UI space. Shared by the map vertices and the enemy markers (`radar_icons.rs`).
pub struct Projector {
    yaw_cs: (f32, f32),
    s: f32,
    t: Vec3,
    cot: f32,
    aspect: f32,
}

impl Projector {
    pub fn new(player: Vec3, yaw: f32, zoom: f32) -> Projector {
        let mut pr = Projector { yaw_cs: (yaw.cos(), yaw.sin()), s: SCALE * zoom, t: Vec3::ZERO, cot: 0.0, aspect: UI_W / UI_H };
        let th = (FOV_Y * 0.5).tan();
        // The UI point's near-plane point of the radar camera (`0x00D9FAB0`).
        let nx = 2.0 * ANCHOR[0] / UI_W - 1.0;
        let ny = 1.0 - 2.0 * ANCHOR[1] / UI_H;
        let p = Vec3::new(nx * NEAR * pr.aspect * th, ny * NEAR * th, EYE_Z - NEAR);
        pr.t = pr.lin(Vec3::new(-player.x, 0.0, -player.z)) + p + p.normalize() * -0.000_1;
        pr.cot = 1.0 / th;
        pr
    }

    /// v * RotY(yaw) * BaseRot * Scale: BaseRot maps (x, y, z) to (z, x, y).
    fn lin(&self, v: Vec3) -> Vec3 {
        let (c, sn) = self.yaw_cs;
        let x1 = v.x * c + v.z * sn;
        let z1 = -v.x * sn + v.z * c;
        Vec3::new(z1, x1, v.y) * self.s
    }

    /// The UI point of a world position; `None` behind the camera.
    pub fn screen(&self, world: Vec3) -> Option<[f32; 2]> {
        let v = self.lin(world) + self.t;
        let zc = EYE_Z - v.z; // distance in front of the eye
        if zc <= 0.0 {
            return None;
        }
        let ndc_x = v.x * self.cot / self.aspect / zc;
        let ndc_y = v.y * self.cot / zc;
        Some([(ndc_x + 1.0) * 0.5 * UI_W, (1.0 - ndc_y) * 0.5 * UI_H])
    }
}

/// Original: 0x00C46690 (zoom part). The manager's zoom `+0xAC` with its run counter `+0xA4`, flag `+0xA8` and the
/// "triggered last frame" latch `+0xBC` (`0x00C46690`).
///
/// The trigger is about Raiden (`DAT_01DC14C8`, `Pl0000`), not the alert level: his vtable
/// `+0x330` (action `0x47`, free run), `+0x334` (action `0x7A`) and `+0x364` (a stub, 0), or,
/// when the latch is set, `+0x2664` (set by the jump `4` / fall `0xB` executes) and `+0x350`
/// (action `0x5E` with step < 4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoomState {
    pub zoom: f32,
    counter: i32,
    run: bool,
    latch: bool,
}

impl Default for ZoomState {
    fn default() -> Self {
        ZoomState { zoom: ZOOM_START, counter: 0, run: false, latch: false }
    }
}

impl ZoomState {
    /// One frame. `lead`: `+0x330 || +0x334 || +0x364`; `sustain`: `+0x2664 || +0x350`.
    pub fn step(&mut self, player: bool, lead: bool, sustain: bool) {
        if !player {
            self.zoom = ZOOM_START;
            return;
        }
        if lead || (sustain && self.latch) {
            self.counter += 1;
            if self.counter > 30 {
                self.run = true;
            }
            self.latch = true;
        } else if !self.latch {
            if self.counter > 29 {
                self.counter = 30;
            }
            self.counter -= 1;
            if self.counter < 0 {
                self.run = false;
                self.counter = 0;
            }
        } else {
            self.latch = false;
        }
        if self.run {
            if self.zoom > ZOOM_RUN {
                self.zoom = (self.zoom - 0.1).max(ZOOM_RUN);
            }
        } else if self.zoom < ZOOM_REST {
            self.zoom = (self.zoom + 0.1).min(ZOOM_REST);
        }
    }
}

/// Sutherland-Hodgman clip of a polygon (x, y, rgba, uv) against `[x0, y0, x1, y1]`.
fn clip_rect(mut poly: Vec<[f32; 8]>, r: [f32; 4]) -> Vec<[f32; 8]> {
    for edge in 0..4 {
        let (axis, lim, keep_greater) = match edge {
            0 => (0, r[0], true),
            1 => (0, r[2], false),
            2 => (1, r[1], true),
            _ => (1, r[3], false),
        };
        let inside = |p: &[f32; 8]| if keep_greater { p[axis] >= lim } else { p[axis] <= lim };
        let at = |a: &[f32; 8], b: &[f32; 8]| {
            let f = (lim - a[axis]) / (b[axis] - a[axis]);
            let mut o = [0.0; 8];
            for i in 0..8 {
                o[i] = a[i] + (b[i] - a[i]) * f;
            }
            o[axis] = lim;
            o
        };
        let input = std::mem::take(&mut poly);
        for i in 0..input.len() {
            let (cur, prev) = (&input[i], &input[(i + input.len() - 1) % input.len()]);
            match (inside(cur), inside(prev)) {
                (true, true) => poly.push(*cur),
                (true, false) => {
                    poly.push(at(prev, cur));
                    poly.push(*cur);
                }
                (false, true) => poly.push(at(prev, cur)),
                _ => {}
            }
        }
        if poly.is_empty() {
            break;
        }
    }
    poly
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_follows_the_run_state() {
        let mut z = ZoomState::default();
        assert_eq!(z.zoom, 2.0);
        // At rest the zoom stays 2.0 (it only ever rises to 1.8).
        for _ in 0..10 {
            z.step(true, false, false);
        }
        assert_eq!(z.zoom, 2.0);
        // 30 frames of running change nothing yet; the 31st sets the flag.
        for _ in 0..30 {
            z.step(true, true, false);
        }
        assert_eq!(z.zoom, 2.0);
        z.step(true, true, false);
        assert!((z.zoom - 1.9).abs() < 1e-6);
        for _ in 0..20 {
            z.step(true, true, false);
        }
        assert_eq!(z.zoom, 1.0);
        // Released: the first frame only clears the latch, then 31 frames of counting down.
        for _ in 0..40 {
            z.step(true, false, false);
        }
        assert!(z.zoom > 1.0 && z.zoom <= 1.8);
        for _ in 0..20 {
            z.step(true, false, false);
        }
        assert_eq!(z.zoom, 1.8);
    }

    #[test]
    #[ignore]
    fn dump_map() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("install");
        let m = RadarMap::load(&vfs, 0xA10).expect("map");
        println!("verts {} tris {}", m.verts.len(), m.tris.len());
        let files = mgrr_vfs::object::ObjectFiles::load(&vfs, "ui/uia100.dat").unwrap();
        let (wmb, _t) = files.model().unwrap();
        println!("wmb textures {:?} set {:?} mat0 tex {:?}", wmb.textures, _t.textures.iter().map(|t| (t.id, t.flags)).collect::<Vec<_>>(), wmb.materials[0].textures);
        for mt in &wmb.materials {
            println!("material {} tex {} params {:?}", mt.shader_name, mt.textures.len(), mt.parameters);
        }
        println!("dds {:?} uv range {:?}", m.dds.as_ref().map(|d| d.len()), m.uvs.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, u| [a[0].min(u[0]), a[1].min(u[1]), a[2].max(u[0]), a[3].max(u[1])]));
        let mut seen = std::collections::BTreeMap::new();
        for (v, c) in m.verts.iter().zip(&m.colors) {
            *seen.entry(format!("{:?} y={}", c, v[1])).or_insert(0) += 1;
        }
        for (k, n) in seen {
            println!("{n} x {k}");
        }
    }
}
