//! The cutter object `Pl001c` (Raiden's work `+0x38C` / `+0x390`): its
//! reach, its cut matrix and the place-and-play calls the Zangeki states
//! make, and its hit callback. The cut itself is made from
//! [`crate::player::blade::cut_command_line`] with the same reach and frame.

use bevy::math::Mat4;

/// The angle the cut matrix is turned by about Y (`DAT_0163B744`, π/2).
pub const CUT_MATRIX_TURN: f32 = 1.5707964;

/// The signal a `0x100` hit on a body with a Zandatsu target sends.
pub const SIGNAL_DATSU_HIT: u32 = 0x14;
/// The signal the cutter's first `0x100` hit sends.
pub const SIGNAL_FIRST_HIT: u32 = 0x13;
/// The hit flag `0x005EFA10` tests for both signals (a cutting hit).
pub const HIT_FLAG_CUT: u32 = 0x100;

/// The parts of `Pl001c` these calls touch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutterObject {
    /// `+0x10`: the world matrix.
    pub world: Mat4,
    /// `+0x880`: the cut matrix.
    pub cut_matrix: Mat4,
    /// `+0x980`: the cut request's radius.
    pub reach: f32,
    /// `+0x784`: the motion rate (`0x00A8E720`).
    pub motion_rate: f32,
    /// `+0x618`: the action (`0x00A8CAF0`, step / sub-step / extra 0).
    pub action: u32,
    /// `+0x8D0`: a hit has been seen.
    pub hit: bool,
    /// The cut request's set (`0x005EE330`): `+0x8C0` reach, `+0x8C4`
    /// power, `+0x8C8` / `+0x8CC` the line-middle offsets, `+0x8D8` the
    /// line angle, `+0x8E0` (1), `+0x984` the request is pending.
    pub req_reach: f32,
    pub req_power: u32,
    pub req_offset: (f32, f32),
    pub req_angle: f32,
    pub req_scale: f32,
    pub requested: bool,
}

impl CutterObject {
    /// Set the reach; the motion rate follows as reach / 3. Below 3 m
    /// nothing changes. (The rate's `<= 0` fallback to 1 cannot be reached
    /// from a reach of at least 3.)
    ///
    /// Original: 0x005EDC60 (blade object: set reach)
    pub fn set_reach(&mut self, reach: f32) {
        if 3.0 <= reach {
            self.reach = reach;
            let mut rate = reach * 0.33333334;
            if rate <= 0.0 {
                rate = 1.0;
            }
            self.motion_rate = rate;
        }
    }

    /// Place the object at its cut matrix and start action `unit` (1..6).
    ///
    /// Original: 0x005EE210 (unit 1), 0x005EE240 (2), 0x005EE270 (3),
    /// 0x005EE2A0 (4), 0x005EE2D0 (5), 0x005EE300 (6)
    pub fn place_and_play(&mut self, unit: u32) {
        self.world = self.cut_matrix;
        self.action = unit;
    }

    /// The cut matrix: `m` turned a quarter turn about its own Y.
    ///
    /// Original: 0x005EE3D0 (blade object: set cut matrix)
    pub fn set_cut_matrix(&mut self, m: Mat4) {
        self.cut_matrix = m * Mat4::from_rotation_y(CUT_MATRIX_TURN);
    }

    /// The slash set-up's cut request: the cut matrix (`frame` turned a
    /// quarter turn about its own Y, as [`Self::set_cut_matrix`]), the
    /// reach, power, line angle and offsets kept, `+0x8DC` / `+0x8D0` /
    /// `+0x8D4` = 0 (the hit seen cleared), `+0x8E0` = 1, `+0x984` = 1.
    /// The aim pitch the caller passes (`param_4`) is not used.
    ///
    /// Original: 0x005EE330 (blade object: cut request)
    pub fn cut_request(&mut self, frame: Mat4, reach: f32, angle: f32, power: u32, offset: (f32, f32)) {
        self.set_cut_matrix(frame);
        self.req_reach = reach;
        self.req_angle = angle;
        self.req_power = power;
        self.req_offset = offset;
        self.req_scale = 1.0;
        self.hit = false;
        self.requested = true;
    }

    /// The hit callback (`+0x1A4`): the signals the hit sends, in order.
    /// `flags`: the hit's flags; `has_parts`: the body has hit parts (its
    /// `+0xE8` count); `datsu_target`: it has a Zandatsu target
    /// (`0x00C5F540`). The exe first tells the player (when the player
    /// object exists and its check passes, `0x00B8C3C0`); that call is the
    /// caller's.
    ///
    /// Original: 0x005EFA10 (Pl001c hit callback)
    pub fn on_hit(&mut self, flags: u32, has_parts: bool, datsu_target: bool) -> Vec<u32> {
        let mut out = Vec::new();
        if flags & 0x100 != 0 && has_parts && datsu_target {
            out.push(SIGNAL_DATSU_HIT);
        }
        if !self.hit {
            self.hit = true;
            if flags & 0x100 != 0 {
                out.push(SIGNAL_FIRST_HIT);
            }
        }
        out
    }
}

impl Default for CutterObject {
    fn default() -> Self {
        CutterObject {
            world: Mat4::IDENTITY,
            cut_matrix: Mat4::IDENTITY,
            reach: 0.0,
            motion_rate: 1.0,
            action: 0,
            hit: false,
            req_reach: 0.0,
            req_power: 0,
            req_offset: (0.0, 0.0),
            req_angle: 0.0,
            req_scale: 0.0,
            requested: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::Vec3;

    #[test]
    fn reach_sets_rate_from_three() {
        let mut c = CutterObject::default();
        c.set_reach(2.9);
        assert_eq!((c.reach, c.motion_rate), (0.0, 1.0));
        c.set_reach(5.0);
        assert_eq!(c.reach, 5.0);
        assert!((c.motion_rate - 5.0 / 3.0).abs() < 1e-6);
    }

    #[test]
    fn cut_matrix_turns_and_places() {
        let mut c = CutterObject::default();
        c.set_cut_matrix(Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0)));
        // The local X axis becomes -Z, the origin stays.
        assert!(c.cut_matrix.transform_vector3(Vec3::X).abs_diff_eq(-Vec3::Z, 1e-6));
        assert_eq!(c.cut_matrix.w_axis.truncate(), Vec3::new(1.0, 2.0, 3.0));
        c.place_and_play(3);
        assert_eq!((c.world, c.action), (c.cut_matrix, 3));
        c.hit = true;
        c.cut_request(Mat4::IDENTITY, 100.0, 0.5, 3, (0.1, 0.2));
        assert!(c.requested && !c.hit);
        assert_eq!((c.req_reach, c.req_angle, c.req_power, c.req_scale), (100.0, 0.5, 3, 1.0));
        assert!(c.cut_matrix.transform_vector3(Vec3::X).abs_diff_eq(-Vec3::Z, 1e-6));
    }

    #[test]
    fn hit_signals() {
        let mut c = CutterObject::default();
        assert_eq!(c.on_hit(0, true, true), Vec::<u32>::new());
        assert!(c.hit);
        assert_eq!(c.on_hit(0x100, true, true), vec![SIGNAL_DATSU_HIT]);
        let mut d = CutterObject::default();
        assert_eq!(d.on_hit(0x100, true, true), vec![SIGNAL_DATSU_HIT, SIGNAL_FIRST_HIT]);
        let mut e = CutterObject::default();
        assert_eq!(e.on_hit(0x100, false, true), vec![SIGNAL_FIRST_HIT]);
    }
}
