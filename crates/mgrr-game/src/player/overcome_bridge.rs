//! The OvercomeBridge state (`StateMachineFactoryPl0010` id 0x1D) as one
//! object: its node, the bridge path it owns (node `+0x50`) and the five slots
//! in the exe's order (init, enter, execute, post, exit). The slot bodies are
//! the batch 12 / 13 ports; this module adds the path the exe builds and
//! follows (`0x00A5E090`, `0x00A581B0`, `0x00A54A60`, `0x00A5DCC0`).

use bevy::prelude::Vec3;

use super::overcome_executes::{overcome_bridge_exit, BridgeExitOut, ParkourGlobals};
use super::parkour_enters::ParkourActor;
use super::parkour_narrow::{overcome_bridge_execute, BridgeExec, BridgeIn};
use super::parkour_posts::{overcome_bridge_enter, overcome_bridge_post, BridgeEnter, BridgePost, BridgePostIn, BridgePostNode};
use crate::enemy::bezier_path::BezierPath;

type V3 = [f32; 3];

/// The state id in `0x00B91CC0`.
pub const STATE_ID: u32 = 0x1D;
/// The path step `0x00A581B0` is called with (metres per frame).
pub const PATH_STEP: f32 = 0.3;

/// The OvercomeBridge node.
#[derive(Clone, Debug, Default)]
pub struct OvercomeBridge {
    /// `+0x20` (set: the enter does nothing).
    pub node_20: u32,
    /// `+0x30` landed, `+0x34` unit, `+0x38` pad counter.
    pub node: BridgePostNode,
    /// `+0x08`: the node time, advanced by the base execute `0x00D82260`
    /// (the frame time) and read as the path parameter. `0x00A581B0`'s
    /// returned parameter is dropped by both callers (`FSTP ST0` after the
    /// calls at `0x00BAF972` / `0x00BCBC67`).
    pub t: f32,
    /// `+0x54`: the bridge path (`+0x50` its object pointer in the exe).
    pub path: Option<BezierPath>,
}

impl OvercomeBridge {
    /// Original: 0x00B81F60 (OvercomeBridge init)
    ///
    /// `+0x30` / `+0x38` = 0 and `DAT_01BEA060 |= 0x8000000` (blocks `0x00B80840`).
    pub fn init(&mut self, g: &mut ParkourGlobals) {
        self.node.landed = 0;
        self.node.counter = 0.0;
        g.g060 |= 0x0800_0000;
    }

    /// Original: 0x00BCB190 (OvercomeBridge enter) with the path set-up
    /// `0x00A5E090` over its four points; unit `+0x34` = 0xDA, `DAT_01BEA070`
    /// gets the enter's bit.
    pub fn enter(
        &mut self,
        a: &mut ParkourActor,
        pos: [f32; 4],
        bridge: V3,
        motion_frames: (f32, f32),
        g: &mut ParkourGlobals,
    ) -> Option<BridgeEnter> {
        let e = overcome_bridge_enter(self.node_20, &mut self.node.landed, a, pos, bridge, motion_frames)?;
        self.node.unit = e.unit;
        self.t = 0.0;
        self.path = Some(BezierPath::new(&e.path.map(Vec3::from)));
        g.g070 |= e.global_070_or;
        Some(e)
    }

    /// Original: 0x00A54A60 on the node's path: true with no points, else
    /// the segment part of `t` at or past the last segment.
    pub fn path_end(&self) -> bool {
        let n = self.path.as_ref().map_or(0, |p| p.points.len() as i32);
        n <= 0 || (n - 1) / 3 <= self.t as i32
    }

    /// Original: 0x00A581B0 (the point `PATH_STEP` past the node time; the
    /// returned parameter is not kept).
    fn follow(&self) -> Option<V3> {
        let p = self.path.as_ref().filter(|p| p.segments() > 0)?;
        Some(p.point_at(PATH_STEP, self.t).0.to_array())
    }

    /// Original: 0x00BAF730 (OvercomeBridge execute) with its path follow,
    /// then the base execute `0x00D82260` adds the frame time `dt` to `t`.
    pub fn execute(&mut self, a: &mut ParkourActor, yaw_to_bridge: f32, dt: f32) -> BridgeExec {
        let a54a60 = self.path_end();
        let path_point = if self.node.landed == 0 { self.follow() } else { None };
        let i = BridgeIn { node_30: self.node.landed, a54a60, path_point };
        let out = overcome_bridge_execute(a, &i, yaw_to_bridge);
        self.t += dt;
        out
    }

    /// Original: 0x00BCB5B0 (OvercomeBridge post). `i.path_end` is filled
    /// from the node's path; the landed set-up's path follow (`0x00A581B0`,
    /// 0.3 m, moved through vtable `+0x6C`) is returned as the push.
    pub fn post(&mut self, a: &mut ParkourActor, i: &BridgePostIn, ended: impl FnMut(u32) -> bool) -> (BridgePost, Option<V3>) {
        let i = BridgePostIn { path_end: self.path_end(), ..*i };
        let out = overcome_bridge_post(&mut self.node, a, &i, ended);
        let push = if out.landed_setup { self.follow() } else { None };
        (out, push)
    }

    /// Original: 0x00BDFA10 (OvercomeBridge exit); the path is released
    /// (`0x00A5DCC0(0)`, the object freed, `+0x50` = 0).
    pub fn exit(&mut self, base_ok: bool, a: &mut ParkourActor, f416c: &mut u32, g: &mut ParkourGlobals) -> Option<BridgeExitOut> {
        let out = overcome_bridge_exit(base_ok, a, f416c, g)?;
        if out.free_path {
            self.path = None;
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_follow_exit() {
        let mut s = OvercomeBridge::default();
        let mut a = ParkourActor::default();
        let mut g = ParkourGlobals::default();
        s.init(&mut g);
        assert_eq!(g.g060 & 0x0800_0000, 0x0800_0000);
        let e = s.enter(&mut a, [0.0, 0.0, 0.0, 1.0], [10.0, 0.0, 0.0], (40.0, 10.0), &mut g).unwrap();
        assert_eq!(e.unit, 0xDA);
        assert_eq!(s.node.unit, 0xDA);
        assert_eq!(g.g070 & 0x80000, 0x80000);
        assert_eq!(s.path.as_ref().unwrap().segments(), 1);
        assert!(!s.path_end());
        let dt = 1.0 / 60.0;
        let x = s.execute(&mut a, 0.0, dt);
        let p = x.push.unwrap();
        assert!(p[0] > 0.0 && p[1] > 0.0, "{p:?}");
        assert_eq!(s.t, dt);
        // The node time is the path parameter: one segment ends after 1.0.
        while s.t < 1.0 {
            assert!(!s.path_end());
            s.execute(&mut a, 0.0, dt);
        }
        assert!(s.path_end());
        assert_eq!(s.execute(&mut a, 0.0, dt).push, Some([10.0, 0.0, 0.0]));
        let mut f = 1;
        assert!(s.exit(true, &mut a, &mut f, &mut g).is_some());
        assert!(s.path.is_none());
        assert_eq!(f, 0);
        assert_eq!(g.g060 & 0x0800_0000, 0);
    }
}
