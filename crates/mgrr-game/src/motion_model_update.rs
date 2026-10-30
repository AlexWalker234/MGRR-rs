//! The model motion update (`0x00E3F050`, `cModel` motion part): the order
//! of the motion passes and the root-motion mode switch. The passes
//! themselves are ported in their own modules (`motion_pose`,
//! `motion_owner`, `motion_runtime_ops`, `motion_cam`, ...); this module
//! only runs them in the exe's order through [`ModelMotion`].
//!
//! Not wired live: the port's models are driven by `mgrr-anim`'s player,
//! which has no `cModel +0x90..+0x334` block. Callers in the exe: the
//! `Behavior` motion bookkeeping `0x00AA36F0` (R-00 objects) and ~15 object
//! updates outside R-00.

/// The model words the update tests.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ModelMotionFlags {
    /// `+0x90`: bit 1 no root motion, bit 4 pose only while the owner runs.
    pub flags90: u8,
    /// `+0x94`: bit 1 enabled, bit 4 bone expressions, bit 8 post-control
    /// constraints.
    pub flags94: u8,
    /// `+0x9C != 0`: a motion is bound.
    pub bound: bool,
    /// `+0xA0` (the owner) and its `+0x470` byte: `Some(true)` when the
    /// owner's `+0x470` is set.
    pub owner_470: Option<bool>,
    /// `+0x334`: root-motion mode.
    pub root_mode: u32,
}

/// The passes the update runs (`this` = the model, owner = `+0xA0`).
pub trait ModelMotion {
    /// `0x00E418A0` for each control node of the list `+0x32C` (next `+8`).
    fn control_nodes(&mut self);
    /// `0x00E3EF70`: the pose.
    fn pose(&mut self);
    /// `0x00E35750`: bone expressions.
    fn expressions(&mut self);
    /// `0x00E3C3B0`: post-control constraints.
    fn constraints(&mut self);
    /// `0x00E332B0`: the layer's current root (translation, rotation).
    fn layer_root(&mut self) -> [f32; 8];
    /// `0x00E2CE30`: the root delta (current − previous).
    fn root_delta(&mut self) -> [f32; 8];
    /// `0x00E36D20`: the root pose (position, rotation, scale).
    fn root_pose(&mut self) -> [f32; 12];
    /// `0x00E26D90` (`scale` true) / `0x00E26DF0`: the pose written into
    /// the root.
    fn write_root(&mut self, pose: &[f32; 12], scale: bool);
    /// `0x00E30220`: the delta applied to the owner.
    fn apply_root(&mut self, d: [f32; 8]);
    /// `0x00E3A2C0` on `+0x98`: the motion camera tracks.
    fn camera(&mut self);
}

/// Original: 0x00E3F050 (model motion update). Nothing unless enabled and
/// bound. The passes (control nodes, pose, expressions when `+0x94` bit 4,
/// constraints when bit 8) run unless `+0x90` bit 4 is set and the owner is
/// missing or has its `+0x470` set. Then, unless `+0x90` bit 1, the root by
/// `+0x334`: 1 the delta applied; 2 / 3 the root pose written with / without
/// scale; 4 the layer root read only; any other the layer root applied as the
/// delta. The camera step runs only when the passes ran. Returns whether
/// they ran.
pub fn update(m: &mut impl ModelMotion, f: &ModelMotionFlags) -> bool {
    if f.flags94 & 1 == 0 || !f.bound {
        return false;
    }
    let passes = f.flags90 & 4 == 0 || f.owner_470 == Some(false);
    if passes {
        m.control_nodes();
        m.pose();
        if f.flags94 & 4 != 0 {
            m.expressions();
        }
        if f.flags94 & 8 != 0 {
            m.constraints();
        }
    }
    if f.flags90 & 1 == 0 {
        match f.root_mode {
            1 => {
                let d = m.root_delta();
                m.apply_root(d);
            }
            2 | 3 => {
                let p = m.root_pose();
                m.write_root(&p, f.root_mode == 2);
            }
            4 => {
                m.layer_root();
            }
            _ => {
                let d = m.layer_root();
                m.apply_root(d);
            }
        }
    }
    if passes {
        m.camera();
    }
    passes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Log(Vec<&'static str>);

    impl ModelMotion for Log {
        fn control_nodes(&mut self) {
            self.0.push("ctl");
        }
        fn pose(&mut self) {
            self.0.push("pose");
        }
        fn expressions(&mut self) {
            self.0.push("expr");
        }
        fn constraints(&mut self) {
            self.0.push("post");
        }
        fn layer_root(&mut self) -> [f32; 8] {
            self.0.push("layer");
            [1.0; 8]
        }
        fn root_delta(&mut self) -> [f32; 8] {
            self.0.push("delta");
            [2.0; 8]
        }
        fn root_pose(&mut self) -> [f32; 12] {
            self.0.push("rootpose");
            [0.0; 12]
        }
        fn write_root(&mut self, _: &[f32; 12], scale: bool) {
            self.0.push(if scale { "write" } else { "write_noscale" });
        }
        fn apply_root(&mut self, _: [f32; 8]) {
            self.0.push("apply");
        }
        fn camera(&mut self) {
            self.0.push("cam");
        }
    }

    fn run(f: ModelMotionFlags) -> Vec<&'static str> {
        let mut l = Log::default();
        update(&mut l, &f);
        l.0
    }

    #[test]
    fn order_and_modes() {
        let base = ModelMotionFlags { flags94: 1 | 4 | 8, bound: true, ..Default::default() };
        assert_eq!(run(base), ["ctl", "pose", "expr", "post", "layer", "apply", "cam"]);
        assert_eq!(run(ModelMotionFlags { root_mode: 1, flags94: 1, ..base }), ["ctl", "pose", "delta", "apply", "cam"]);
        assert_eq!(run(ModelMotionFlags { root_mode: 3, flags94: 1, ..base }), ["ctl", "pose", "rootpose", "write_noscale", "cam"]);
        assert_eq!(run(ModelMotionFlags { root_mode: 4, flags94: 1, flags90: 0, ..base }), ["ctl", "pose", "layer", "cam"]);
        assert!(run(ModelMotionFlags { bound: false, ..base }).is_empty());
    }

    #[test]
    fn owner_gate_skips_passes_and_camera() {
        let f = ModelMotionFlags { flags90: 4, flags94: 1, bound: true, owner_470: None, root_mode: 2, ..Default::default() };
        assert_eq!(run(f), ["rootpose", "write"]);
        assert_eq!(run(ModelMotionFlags { owner_470: Some(false), ..f }), ["ctl", "pose", "rootpose", "write", "cam"]);
        assert!(run(ModelMotionFlags { flags90: 4 | 1, owner_470: Some(true), ..f }).is_empty());
    }
}
