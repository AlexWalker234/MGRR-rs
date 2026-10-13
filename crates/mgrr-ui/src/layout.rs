//! A running UID layout: per-node animation clocks driven by the layout's
//! states, code-side overrides (texts, gauges, visibility) and the
//! sub-layouts its locator nodes instantiate.
//!
//! Every node has its own clock (the game keeps one per node in its
//! 0x400-byte runtime record, ticked by `0x00CE4B50`). Playing a state sets
//! the clocks of the nodes the state lists (by node id) to the state's
//! start and runs them to its end, looping when the state loops. A node's
//! curves are sampled at its clock (`0x00CC83E0`); colours multiply down the
//! tree, transforms compose as `parent · T · Rz·Ry·Rx · S`.

use crate::package::UiLibrary;
use crate::strip::{StripParams, StripState, UiRng};
use anyhow::{anyhow, Result};
use glam::{EulerRot, Mat4, Quat, Vec3};
use mgrr_formats::uid::{Uid, UidDraw};
use std::collections::BTreeMap;

/// Where a message node takes its text from when code overrides it.
#[derive(Debug, Clone, PartialEq)]
pub enum MessageSource {
    /// A message of a UI package's MCD by event id.
    Event { package: String, event: u32 },
    /// A message of a UI package's MCD by sequence number.
    Seq { package: String, seq: u32 },
    /// A line of a loaded message bank (`ckmsg_pa10`) by sequence number.
    Bank { bank: String, seq: u32 },
    /// A line of a loaded message bank by event id (`crc32` of the radio
    /// line id, `cCkMsgDisp` `0x00CE2DB0`).
    BankEvent { bank: String, event: u32 },
}

/// Code-side changes to one node (what the game's `cHud*` / `cTitle*`
/// classes do through the node ids).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NodeOverride {
    pub visible: Option<bool>,
    /// Text of a `cUIDrawString` node (numbers).
    pub text: Option<String>,
    pub message: Option<MessageSource>,
    /// Replaces scale x / y (gauges stretch their bar locator).
    pub scale: [Option<f32>; 2],
    /// Replaces position x / y (code places numbers and segments).
    pub position: [Option<f32>; 2],
    /// Multiplies the node colour (and colour 2).
    pub tint: Option<[f32; 4]>,
    /// The texture an image node draws instead of its atlas entry (the
    /// `cUIEx0500` model nodes: a 3D model rendered into a texture, e.g. the
    /// radio face in `hud0016`).
    pub texture: Option<mgrr_render::ui::UiTexture>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NodeClock {
    pub time: f32,
    /// Window being played: (start, end, looped).
    pub window: Option<(f32, f32, bool)>,
}

/// What a layout's root nodes hang under.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Root {
    pub world: Mat4,
    pub color: [f32; 4],
    pub visible: bool,
}

impl Default for Root {
    fn default() -> Self {
        Root { world: Mat4::IDENTITY, color: [1.0; 4], visible: true }
    }
}

/// The evaluated state of a node for one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodeEval {
    pub world: Mat4,
    pub color: [f32; 4],
    pub color2: [f32; 4],
    pub visible: bool,
    /// Channels 16–18 (message letter spacing, ...), when animated.
    pub params: [Option<f32>; 3],
}

pub struct LayoutInstance {
    pub package: String,
    pub layout: u32,
    pub clocks: Vec<NodeClock>,
    pub overrides: Vec<NodeOverride>,
    /// Sub-layouts of locator nodes, by node index.
    pub children: BTreeMap<usize, LayoutInstance>,
    /// Multiplies every node colour (fades).
    pub tint: [f32; 4],
    /// Placement of the layout's coordinate space in the 1280x720 screen.
    pub transform: Mat4,
    /// `cUIEx0003` / `cUIEx0501` strip states, by node index.
    pub strips: Vec<Option<StripState>>,
    /// Channel noise (`0x00CAB9F0`): (channel, frames-to-next timer, offset)
    /// of each node's active noise channels.
    pub noise: Vec<Vec<NoiseChannel>>,
    rng: UiRng,
}

/// One channel's random flicker (`UidNoise`): a new offset in
/// `[-amplitude, amplitude]` every `duration / steps` seconds (*inferred*:
/// the setup `0x00CAB9F0` stores the step and four random values; the
/// stepping is not traced).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseChannel {
    pub channel: u32,
    pub interval: f32,
    pub amplitude: f32,
    pub timer: f32,
    pub value: f32,
}

fn mul4(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2], a[3] * b[3]]
}

impl LayoutInstance {
    /// Instantiates layout `id` of `package` (and, recursively, the layouts
    /// its locator nodes reference; their packages must be loaded).
    pub fn new(lib: &UiLibrary, package: &str, id: u32) -> Result<LayoutInstance> {
        Self::build(lib, package, id, 0)
    }

    fn build(lib: &UiLibrary, package: &str, id: u32, depth: usize) -> Result<LayoutInstance> {
        let pkg = lib.package(package).ok_or_else(|| anyhow!("UI package {package} not loaded"))?;
        let uid = pkg.layout(id).ok_or_else(|| anyhow!("{package}{id:04x}.uid not in {}", pkg.source))?;
        let mut children = BTreeMap::new();
        if depth < 4 {
            for (i, n) in uid.nodes.iter().enumerate() {
                if let UidDraw::Locator(l) = &n.draw {
                    match Self::build(lib, &l.layout, l.uid, depth + 1) {
                        Ok(c) => {
                            children.insert(i, c);
                        }
                        Err(e) => log::warn!("{package}{id:04x} node {i}: {e}"),
                    }
                }
            }
        }
        // Deterministic per layout (captures repeat exactly).
        let mut rng = UiRng(0x5EED_0000 ^ id ^ (depth as u32) << 12);
        let strips = uid.nodes.iter().map(|n| StripParams::of(n).map(|p| StripState::new(p, &mut rng))).collect();
        let noise = uid
            .nodes
            .iter()
            .map(|n| {
                n.noise
                    .iter()
                    .enumerate()
                    .filter(|(_, z)| z.is_active())
                    .map(|(c, z)| NoiseChannel {
                        channel: c as u32,
                        interval: z.duration / z.steps as f32,
                        amplitude: z.amplitude,
                        timer: 0.0,
                        value: (1.0 - 2.0 * rng.next_unit()) * z.amplitude,
                    })
                    .collect()
            })
            .collect();
        Ok(LayoutInstance {
            package: package.to_string(),
            layout: id,
            clocks: vec![NodeClock::default(); uid.nodes.len()],
            overrides: vec![NodeOverride::default(); uid.nodes.len()],
            children,
            tint: [1.0; 4],
            transform: Mat4::IDENTITY,
            strips,
            noise,
            rng,
        })
    }

    pub fn uid<'a>(&self, lib: &'a UiLibrary) -> &'a Uid {
        lib.package(&self.package).and_then(|p| p.layout(self.layout)).expect("layout of a live instance")
    }

    /// Node index of node id `id` (id table, then a scan for unlisted ids).
    pub fn node(&self, lib: &UiLibrary, id: u32) -> Option<usize> {
        let uid = self.uid(lib);
        uid.node_by_id(id).or_else(|| uid.nodes.iter().position(|n| n.id == id && id != 0))
    }

    /// Plays state `index` (no-op when the layout has no such state);
    /// sub-layouts play it too.
    pub fn play_state(&mut self, lib: &UiLibrary, index: u32) -> bool {
        self.play_state_where(lib, index, &|_| true)
    }

    /// Plays state `index` on the nodes it lists whose id passes `filter`
    /// (e.g. one menu item's nodes).
    pub fn play_state_where(&mut self, lib: &UiLibrary, index: u32, filter: &dyn Fn(u32) -> bool) -> bool {
        let mut found = false;
        if let Some(s) = self.uid(lib).state(index).cloned() {
            found = true;
            for id in s.nodes.iter().map(|&id| id as u32).filter(|&id| filter(id)) {
                if let Some(i) = self.node(lib, id) {
                    self.clocks[i] = NodeClock { time: s.start, window: Some((s.start, s.end, s.looped)) };
                }
            }
        }
        for c in self.children.values_mut() {
            found |= c.play_state_where(lib, index, filter);
        }
        found
    }

    /// Plays state `index` on the node with id `id` only (`0x00CDED00`,
    /// the exe's per-node state call `0x00CE4CE0`).
    pub fn play_state_on(&mut self, lib: &UiLibrary, id: u32, index: u32) -> bool {
        self.play_state_where(lib, index, &|n| n == id)
    }

    /// Puts the nodes state `index` lists (passing `filter`) at the state's
    /// **end** pose (`0x00CDEE20` / `0x00CDEF90`: clock = end, window held).
    pub fn set_state_end_where(&mut self, lib: &UiLibrary, index: u32, filter: &dyn Fn(u32) -> bool) -> bool {
        let Some(s) = self.uid(lib).state(index).cloned() else { return false };
        for id in s.nodes.iter().map(|&id| id as u32).filter(|&id| filter(id)) {
            if let Some(i) = self.node(lib, id) {
                self.clocks[i] = NodeClock { time: s.end, window: Some((s.start, s.end, s.looped)) };
            }
        }
        true
    }

    /// Puts the nodes state `index` lists at the state's **start** pose and
    /// holds them there (`0x00CDEEC0(n)` then `0x00CDF240(n, 1)`: the nodes'
    /// "finished" flag `+0x3ED`, which the clock `0x00CCDAE0` sets at a
    /// state's end, so they no longer advance -- *inferred*).
    pub fn hold_state_start(&mut self, lib: &UiLibrary, index: u32) -> bool {
        let Some(s) = self.uid(lib).state(index).cloned() else { return false };
        for id in s.nodes.iter().map(|&id| id as u32) {
            if let Some(i) = self.node(lib, id) {
                self.clocks[i] = NodeClock { time: s.start, window: Some((s.start, s.start, false)) };
            }
        }
        true
    }

    /// Whether every node state `index` lists has played it to the end
    /// (`0x00CDF400`; a looping or missing state counts as done).
    pub fn state_done(&self, lib: &UiLibrary, index: u32) -> bool {
        let Some(s) = self.uid(lib).state(index) else { return true };
        if s.looped {
            return true;
        }
        s.nodes.iter().filter_map(|&id| self.node(lib, id as u32)).all(|i| {
            let c = &self.clocks[i];
            !matches!(c.window, Some((a, b, false)) if a == s.start && b == s.end && c.time < b)
        })
    }

    /// Sets every node's clock to `t` (previewing a layout's timeline).
    pub fn seek_all(&mut self, t: f32) {
        self.clocks.fill(NodeClock { time: t, window: None });
        for c in self.children.values_mut() {
            c.seek_all(t);
        }
    }

    /// Advances the clocks of nodes inside a played window by `dt` seconds
    /// (and the strip effects).
    pub fn update(&mut self, dt: f32) {
        for s in self.strips.iter_mut().flatten() {
            s.update(dt, &mut self.rng);
        }
        for n in self.noise.iter_mut().flatten() {
            n.timer += dt;
            if n.interval > 0.0 && n.timer >= n.interval {
                n.timer %= n.interval;
                n.value = (1.0 - 2.0 * self.rng.next_unit()) * n.amplitude;
            }
        }
        for c in &mut self.clocks {
            if let Some((start, end, looped)) = c.window {
                c.time += dt;
                if c.time > end {
                    c.time = if looped && end > start { start + (c.time - start).rem_euclid(end - start) } else { end };
                }
            }
        }
        for c in self.children.values_mut() {
            c.update(dt);
        }
    }

    /// Whether any played (non-looping) window is still running.
    pub fn is_animating(&self) -> bool {
        self.clocks.iter().any(|c| matches!(c.window, Some((_, end, false)) if c.time < end))
            || self.children.values().any(|c| c.is_animating())
    }

    pub fn override_mut(&mut self, lib: &UiLibrary, id: u32) -> Option<&mut NodeOverride> {
        let i = self.node(lib, id)?;
        self.overrides.get_mut(i)
    }

    /// Evaluates every node for this frame (root = `transform` / `tint`).
    pub fn evaluate(&self, lib: &UiLibrary) -> Vec<NodeEval> {
        self.evaluate_under(lib, &Root::default())
    }

    /// Evaluates every node with the layout placed under `root` (a locator
    /// node of the parent layout); `transform` / `tint` apply on top.
    pub fn evaluate_under(&self, lib: &UiLibrary, root: &Root) -> Vec<NodeEval> {
        let uid = self.uid(lib);
        let root = Root { world: root.world * self.transform, color: mul4(root.color, self.tint), visible: root.visible };
        let mut out: Vec<Option<NodeEval>> = vec![None; uid.nodes.len()];
        for i in 0..uid.nodes.len() {
            self.eval_node(uid, i, &mut out, 0, &root);
        }
        out.into_iter().map(|e| e.expect("evaluated")).collect()
    }

    fn eval_node(&self, uid: &Uid, i: usize, out: &mut [Option<NodeEval>], depth: usize, root: &Root) -> NodeEval {
        if let Some(e) = out[i] {
            return e;
        }
        let n = &uid.nodes[i];
        let o = &self.overrides[i];
        let t = self.clocks[i].time;
        let mut pos = n.position;
        let mut rot = n.rotation;
        let mut scale = n.scale;
        let mut c1 = n.color;
        let mut c2 = n.color2;
        let mut params = [None; 3];
        for c in &n.curves {
            if !n.channel_enabled(c.channel) {
                continue;
            }
            let Some(v) = c.sample(t) else { continue };
            match c.channel {
                0..=2 => pos[c.channel as usize] = v,
                3..=5 => rot[c.channel as usize - 3] = v,
                6..=7 => scale[c.channel as usize - 6] = v,
                8..=11 => c1[c.channel as usize - 8] = v,
                12..=15 => c2[c.channel as usize - 12] = v,
                16..=18 => params[c.channel as usize - 16] = Some(v),
                _ => {}
            }
        }
        for z in self.noise.get(i).into_iter().flatten() {
            let v = z.value;
            match z.channel {
                0..=2 => pos[z.channel as usize] += v,
                3..=5 => rot[z.channel as usize - 3] += v,
                6..=7 => scale[z.channel as usize - 6] += v,
                8..=11 => c1[z.channel as usize - 8] += v,
                12..=15 => c2[z.channel as usize - 12] += v,
                _ => {}
            }
        }
        if let Some(x) = o.position[0] {
            pos[0] = x;
        }
        if let Some(y) = o.position[1] {
            pos[1] = y;
        }
        if let Some(sx) = o.scale[0] {
            scale[0] = sx;
        }
        if let Some(sy) = o.scale[1] {
            scale[1] = sy;
        }
        if let Some(tint) = o.tint {
            c1 = mul4(c1, tint);
            c2 = mul4(c2, tint);
        }
        let local = Mat4::from_scale_rotation_translation(
            Vec3::from(scale),
            Quat::from_euler(EulerRot::ZYX, rot[2], rot[1], rot[0]),
            Vec3::from(pos),
        );
        let visible = o.visible.unwrap_or(n.visible);
        let (parent_world, parent_color, parent_visible) = if n.parent >= 0 && (n.parent as usize) < out.len() && depth < 64 {
            let p = self.eval_node(uid, n.parent as usize, out, depth + 1, root);
            (p.world, p.color, p.visible)
        } else {
            (root.world, root.color, root.visible)
        };
        let e = NodeEval {
            world: parent_world * local,
            color: mul4(c1, parent_color),
            color2: mul4(c2, parent_color),
            visible: visible && parent_visible,
            params,
        };
        out[i] = Some(e);
        e
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mgrr_formats::uid::{UidCurve, UidNode, UidNoise, UidState};

    fn node(parent: i32, id: u32) -> UidNode {
        UidNode {
            position: [10.0, 20.0, 0.0],
            rotation: [0.0; 3],
            scale: [1.0; 3],
            color: [1.0; 4],
            color2: [1.0; 4],
            parent,
            id,
            visible: true,
            depth: 0,
            unknown_54: 0,
            gradient: 0,
            gradient_mix: 0.0,
            channel_groups: [[0, 1, 0]; 4],
            noise: [UidNoise::default(); 16],
            draw_type: 0,
            layer: 0,
            extension: 0,
            extension_offset: 0,
            extension_data: [0; 8],
            draw: UidDraw::None,
            curves: Vec::new(),
            step_curve: None,
        }
    }

    fn library(uid: Uid) -> UiLibrary {
        let mut pkg = crate::package::UiPackage { name: "t".into(), ..Default::default() };
        pkg.layouts.insert(1, uid);
        let mut lib = UiLibrary::empty();
        lib.packages.insert("t".into(), pkg);
        lib
    }

    #[test]
    fn hierarchy_states_and_curves() {
        let mut child = node(0, 5);
        child.curves.push(UidCurve { channel: 11, base: 0.0, step: 1.0, start: 0.0, end: 1.0, looped: false, keys: vec![(0.0, 1), (1.0, 0)] });
        let uid = Uid {
            frame_time: 1.0 / 60.0,
            nodes: vec![node(-1, 4), child],
            ids: vec![(4, 0), (5, 1)],
            states: vec![UidState { index: 2, start: 0.0, end: 1.0, looped: false, nodes: vec![5] }],
            extra: vec![],
        };
        let lib = library(uid);
        let mut inst = LayoutInstance::new(&lib, "t", 1).unwrap();
        let e = inst.evaluate(&lib);
        assert_eq!(e[1].world.w_axis.x, 20.0); // 10 + 10
        assert_eq!(e[1].color[3], 1.0);
        assert!(inst.play_state(&lib, 2));
        inst.update(0.5);
        let e = inst.evaluate(&lib);
        assert!((e[1].color[3] - 0.5).abs() < 1e-5);
        inst.update(5.0);
        assert!(!inst.is_animating());
        let e = inst.evaluate(&lib);
        assert!(e[1].color[3].abs() < 1e-5);
        inst.override_mut(&lib, 4).unwrap().visible = Some(false);
        assert!(!inst.evaluate(&lib)[1].visible);
    }
}
