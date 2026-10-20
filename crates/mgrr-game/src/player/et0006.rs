//! `Et0006` (object id `0x40006`, class info `0x01B35260`, vtable
//! `0x0167060C`): Raiden's Blade Mode effect object ("zangekiEffect…",
//! made by `0x00BF1BA0`, held in his `+0x4BC`). It owns an effect
//! controller (`+0x900`) and starts one **core** EST by its mode; every
//! frame of Blade Mode Raiden refreshes its placement (`0x00BBB050`), and
//! ten frames without a refresh stop its effects.
//!
//! The pack: `0x005CA350` starts modes 0..2 through `0x00A8C930` with pack
//! argument 0, which the effect manager names `"CORE"` (`0x00F4A7A0`: ids
//! 0..3 are `CORE` / `DEBU…` / `EDIT…`; `0x00E00260` maps `0x7C0000` to 0):
//! `core` ESTs 240 (`0xF0`), 249 (`0xF9`), 241 (`0xF1`), 239 (`0xEF`), not
//! an `et0006` pack (which has no `.eff`). Mode 3 starts EST `0x5F` of the
//! player's own pack (`0x00A8C8B0` with `0x00E00260(+0x4B0)`) on the player
//! object `0x00C13920` returns.
//!
//! The effects' request (`0x004039A0` + `0x00E020F0(+0x4F0)`) names
//! `Et0006` as the parent: they follow its pose (position + angles set by
//! `vtable +0x7C`), with no offset (request `+0x120` / `+0x130` zero) and the
//! uniform scale `+0x8DC` (1: only the init writes it).

use bevy::math::{Mat4, Quat, Vec3, Vec4};

/// `DAT_016420F8`: the height above Raiden's root.
pub const HEIGHT: f32 = 1.35;
/// `DAT_0163B75C`: how far ahead the look-at point is.
const AHEAD: f32 = 3.0;
/// `0x00BBB050`: the refresh keeps the object on for this many updates.
pub const REFRESH_FRAMES: i32 = 10;
/// `0x005CA1A0` / the stop of step 3: `0x00EAA6E0(1, 0)`.
pub const STOP_FADE: f32 = 1.0;

/// The ESTs by mode (`0x005CA350` step 1).
pub const EST_MODE0: u32 = 0xF0;
pub const EST_MODE0_ALT: u32 = 0xF9;
pub const EST_MODE1: u32 = 0xF1;
pub const EST_MODE2: u32 = 0xEF;
pub const EST_MODE3: u32 = 0x5F;

/// Mode 0's EST choice (`0x005CA350` step 1): `0xF9` when the costume word
/// `DAT_01BEA024` is 14 (the prologue's Standard Body) or 7, or the phase
/// (`DAT_018B9174 & 0xF00`) is 0xC00 / 0xD00; else `0xF0`. R-00 runs
/// costume 14, so its mode 0 is `0xF9`.
///
/// Original: 0x005CA350 (mode 0 EST)
pub fn mode0_alt(costume: u32, phase: u32) -> bool {
    matches!(costume, 14 | 7) || matches!(phase & 0xF00, 0xC00 | 0xD00)
}

/// What the object asks of the effect world this update.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Et0006Op {
    /// Start `est` attached to the object (`core` pack; `player`: EST of
    /// Raiden's pack on Raiden, mode 3), uniform scale `scale`.
    Start { est: u32, player: bool, scale: f32 },
    /// The object's pose this update (its effects follow it).
    Pose(Mat4),
    /// Stop every effect of its controller (`0x00EAA6E0(fade, 0)`).
    Stop { fade: f32 },
    /// The controller's per-axis size scale (`0x005CA330`).
    Size(f32),
}

/// The object's state (`0x005CA030` init).
#[derive(Debug, Clone)]
pub struct Et0006 {
    /// `+0x618`: the update's step (0 idle, 1 start, 2 follow, 3 stop).
    pub step: u8,
    /// `+0x8D0`: refreshed (on).
    pub on: bool,
    /// `+0x8D4`: updates left before it stops.
    pub countdown: i32,
    /// `+0x8D8`: the mode (EST choice).
    pub mode: u32,
    /// `+0x8DC`: the started effects' uniform scale.
    pub scale: f32,
    /// `+0x870`: the frame (Raiden's world matrix at the refresh).
    pub frame: Mat4,
    /// `+0x8B0`: the offset (used only without a player object).
    pub offset: Vec4,
    /// `+0x8C0` / `+0x8C8`: the pitch about the frame's x axis and the
    /// roll about the look direction (radians).
    pub pitch: f32,
    pub roll: f32,
    /// `+0x8E0` (`0x005CA1F0`): `.y` is added to the 1.35 m height.
    pub extra: Vec4,
    /// `+0x8F0` (`0x005CA220`): `.x` is added to the pitch.
    pub add: Vec4,
    /// The pose of the last follow step (`vtable +0x7C`).
    pub pose: Option<Mat4>,
    /// `DAT_01D618B4` / `DAT_01D618B8`: the last slash set-up's clipped
    /// line middle / 900 (`0x00BB9F50`, [`crate::player::blade::setup_offset`]).
    /// Not cleared by `ZangekiCut`'s exit (`0x00BB2BC0` resets the block
    /// round them); read by the refresh after a stroke (`stroke`).
    pub slash_offset: (f32, f32),
    /// Ops of this frame, drained by `update`'s caller.
    pending: Vec<Et0006Op>,
}

impl Default for Et0006 {
    /// Original: 0x005CA030
    fn default() -> Self {
        Et0006 {
            step: 0,
            on: false,
            countdown: 0,
            mode: 1,
            scale: 1.0,
            frame: Mat4::IDENTITY,
            offset: Vec4::ZERO,
            pitch: 0.0,
            roll: 0.0,
            extra: Vec4::ZERO,
            add: Vec4::ZERO,
            pose: None,
            slash_offset: (0.0, 0.0),
            pending: Vec::new(),
        }
    }
}

/// `0x00DB5FE0` / `0x00DB61D0`: `normalize(a × b)`; the fallbacks for
/// parallel vectors (a warning and a cross with ±y / the up of
/// `DAT_01BEA920`) are not reached by a look-at with a perpendicular up.
fn cross_n(a: Vec3, b: Vec3) -> Vec3 {
    a.cross(b).normalize_or(Vec3::Y)
}

/// Original: 0x00DB6410
///
/// The look-at frame: z = `normalize(to − from)`, x = `normalize(up × z)`,
/// y = `normalize(z × x)`, at `from` (rows of the exe's matrix = columns
/// here).
pub fn look_at(from: Vec3, to: Vec3, up: Vec3) -> Mat4 {
    let z = (to - from).normalize_or(Vec3::Y);
    let x = cross_n(up, z);
    let y = cross_n(z, x);
    Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), from.extend(1.0))
}

impl Et0006 {
    /// Original: 0x005CA1A0
    ///
    /// The mode, except 2 (refused: the slashes' `0x005CA1A0(2)` calls do
    /// nothing); a change stops the effects (fade 1) and starts again.
    pub fn set_mode(&mut self, mode: u32) {
        if mode != 2 && self.mode != mode {
            self.pending.push(Et0006Op::Stop { fade: STOP_FADE });
            self.mode = mode;
            self.step = 1;
        }
    }

    /// Original: 0x005CA330
    ///
    /// The effects' size scale (controller `+0x5C..+0x64`, flag `0x10`).
    pub fn set_size_scale(&mut self, s: f32) {
        self.pending.push(Et0006Op::Size(s));
    }

    /// Set the `+0x8E0` vector (its `.y` is added to the 1.35 m height).
    ///
    /// Original: 0x005CA1F0 (Et0006: set extra offset)
    pub fn set_extra(&mut self, v: Vec4) {
        self.extra = v;
    }

    /// Set the `+0x8F0` vector (its `.x` is added to the pitch).
    ///
    /// Original: 0x005CA220 (Et0006: set pitch add)
    pub fn set_add(&mut self, v: Vec4) {
        self.add = v;
    }

    /// Original: 0x00BBB050
    ///
    /// Raiden's refresh (Blade Mode's executes unless context `+0x2F4`):
    /// the frame = his world matrix (`0x00A12210(−1)`), the offset (0, his
    /// y + 1.35 × his up's y, 0) — with a stroke (context `+0x568`) the
    /// slash set-up's `DAT_01D618B4` / `B8` instead (`stroke`) —, the pitch =
    /// the aim pitch `+0x374`, the roll = `wrap(rad(+0x3F8 + 90))`; on for
    /// 10 updates; mode 1 when no slow mode (`+0x528` = 0).
    pub fn refresh(&mut self, root: Mat4, aim_pitch: f32, angle_deg: f32, slow_mode: bool, stroke: Option<(f32, f32)>) {
        let up = root.y_axis.truncate();
        let pos = root.w_axis;
        self.frame = root;
        self.offset = match stroke {
            Some((a, b)) => Vec4::new(a, b, 0.0, 0.0),
            None => Vec4::new(0.0, pos.y + HEIGHT * up.y, 0.0, 0.0),
        };
        self.pitch = aim_pitch;
        self.roll = crate::boss::lookat::wrap((angle_deg + 90.0).to_radians());
        self.on = true;
        self.countdown = REFRESH_FRAMES;
        if !slow_mode {
            self.set_mode(1);
        }
    }

    /// Original: 0x005CA350
    ///
    /// One update. `player`: the player's world matrix (`0x00C13920` →
    /// `vtable +0x28(0)`; `None` without one); `alt_est`: mode 0's `0xF9`
    /// (`DAT_01BEA024` 0xE / 7 or the phase `& 0xF00` 0xC00 / 0xD00);
    /// `stroke_cut`: `DAT_01D618D4` (set by `ZangekiCut`'s enter
    /// `0x00BE1500`, cleared by its exit `0x00BB2BC0`) with the player's
    /// context `+0x568` (`0x00B8BC70`); `phase_d00`: the phase `& 0xF00` is
    /// 0xD00 (`0x00D467A0`: the stop the same update).
    pub fn update(&mut self, player: Option<Mat4>, alt_est: bool, stroke_cut: bool, phase_d00: bool) -> Vec<Et0006Op> {
        if self.countdown > 0 {
            self.countdown -= 1;
        }
        let mut stop_now = false;
        match self.step {
            0 => {
                if self.on {
                    self.step = 1;
                }
                return std::mem::take(&mut self.pending);
            }
            1 => {
                let est = match self.mode {
                    0 if alt_est => Some((EST_MODE0_ALT, false)),
                    0 => Some((EST_MODE0, false)),
                    1 => Some((EST_MODE1, false)),
                    2 => Some((EST_MODE2, false)),
                    3 => player.map(|_| (EST_MODE3, true)),
                    _ => None,
                };
                if let Some((est, player)) = est {
                    self.pending.push(Et0006Op::Start { est, player, scale: self.scale });
                }
                self.step += 1;
                self.follow(player, stroke_cut);
            }
            2 => self.follow(player, stroke_cut),
            3 => stop_now = true,
            _ => return std::mem::take(&mut self.pending),
        }
        if !stop_now && (!self.on || self.countdown == 0) {
            self.step += 1;
            stop_now = phase_d00;
        }
        if stop_now {
            self.pending.push(Et0006Op::Stop { fade: STOP_FADE });
            self.on = false;
            self.step = 0;
        }
        std::mem::take(&mut self.pending)
    }

    /// `0x005CA350` step 2 (while on): the position, then a look-at 3 m
    /// along the frame's z turned by the pitch about its x, the up turned
    /// likewise and rolled about the look direction.
    fn follow(&mut self, player: Option<Mat4>, stroke_cut: bool) {
        if !self.on {
            return;
        }
        let m = self.frame;
        let (x, y, z) = (m.x_axis.truncate(), m.y_axis.truncate(), m.z_axis.truncate());
        let mut p = m.w_axis.truncate();
        match player {
            Some(pm) => {
                // Both vectors the exe takes here are the player's y axis.
                let up = pm.y_axis.truncate();
                let h = self.extra.y + HEIGHT;
                if stroke_cut {
                    p += up * (h - self.offset.y - self.offset.x);
                } else {
                    p += up * h;
                }
            }
            None => {
                // y replaced, not added (exe quirk).
                p.x += self.offset.x;
                p.z += self.offset.z;
                p.y = self.offset.y;
            }
        }
        let q1 = Quat::from_axis_angle(x.normalize_or(Vec3::X), self.add.x + self.pitch);
        let to = p + q1 * z * AHEAD;
        let dir = (to - p).normalize_or(Vec3::Y);
        let q2 = Quat::from_axis_angle(dir, self.roll);
        let up = q2 * (q1 * y);
        let pose = look_at(p, to, up);
        self.pose = Some(pose);
        self.pending.push(Et0006Op::Pose(pose));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode0_alt_by_costume_and_phase() {
        assert!(mode0_alt(14, 0xA00));
        assert!(mode0_alt(7, 0x100));
        assert!(mode0_alt(0, 0xC10) && mode0_alt(0, 0xD00));
        assert!(!mode0_alt(0, 0xA00) && !mode0_alt(13, 0xB00));
    }

    fn starts(ops: &[Et0006Op]) -> Vec<u32> {
        ops.iter().filter_map(|o| if let Et0006Op::Start { est, .. } = o { Some(*est) } else { None }).collect()
    }

    #[test]
    fn refresh_start_follow_stop() {
        let mut e = Et0006::default();
        let root = Mat4::from_rotation_translation(Quat::from_rotation_y(0.5), Vec3::new(1.0, 2.0, 3.0));
        e.refresh(root, 0.0, 90.0, true, None);
        // Step 0 → 1 the first update, the EST at the second.
        assert!(starts(&e.update(Some(root), false, false, false)).is_empty());
        let ops = e.update(Some(root), false, false, false);
        assert_eq!(starts(&ops), vec![EST_MODE1]);
        let pose = e.pose.unwrap();
        // 1.35 m up, looking along Raiden's forward.
        assert!((pose.w_axis.truncate() - Vec3::new(1.0, 3.35, 3.0)).length() < 1e-5);
        assert!((pose.z_axis.truncate() - root.z_axis.truncate()).length() < 1e-5);
        // Roll = angle 90 + 90 = π: the up is upside down.
        assert!((pose.y_axis.y + 1.0).abs() < 1e-5);
        // Without refreshes it stops: countdown 10 → 0, then step 3 stops.
        let mut stopped = None;
        for i in 0..20 {
            if e.update(Some(root), false, false, false).iter().any(|o| matches!(o, Et0006Op::Stop { .. })) {
                stopped = Some(i);
                break;
            }
        }
        assert_eq!(stopped, Some(8));
        assert!(!e.on && e.step == 0);
    }

    #[test]
    fn modes() {
        let mut e = Et0006::default();
        e.set_mode(2);
        assert_eq!(e.mode, 1, "mode 2 refused");
        e.set_mode(0);
        assert_eq!(e.mode, 0);
        let root = Mat4::IDENTITY;
        e.refresh(root, 0.0, 90.0, true, None);
        // The change put the step at 1: the EST starts at once.
        assert_eq!(starts(&e.update(Some(root), true, false, false)), vec![EST_MODE0_ALT]);
        // No slow: back to mode 1 (stop, restart).
        e.refresh(root, 0.0, 90.0, false, None);
        assert_eq!(e.mode, 1);
        let ops = e.update(Some(root), false, false, false);
        assert!(matches!(ops[0], Et0006Op::Stop { .. }));
        assert_eq!(starts(&ops), vec![EST_MODE1]);
    }

    #[test]
    fn pitch_turns_the_look() {
        let mut e = Et0006::default();
        e.refresh(Mat4::IDENTITY, 0.3, 270.0, true, None);
        e.update(None, false, false, false);
        e.update(None, false, false, false);
        let pose = e.pose.unwrap();
        // About +x by 0.3: z (0,0,1) → (0, −sin, cos).
        assert!((pose.z_axis.truncate() - Vec3::new(0.0, -0.3f32.sin(), 0.3f32.cos())).length() < 1e-5);
        // No player: y = the offset's (0 + 1.35).
        assert!((pose.w_axis.y - 1.35).abs() < 1e-5);
    }
}
