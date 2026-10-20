//! The live side of the body states of `player::raiden_body_states`: the motion
//! queries by map id (`0x00A9F760` / `0x00A9F7D0` on the base layer's unit) and the
//! engine adapter that lets the controller run `IdleStatePl0010_execute`
//! (`0x00BCA750`) and `LandingStatePl0010_execute` (`0x00BDF1A0`) in the exe's form.

use super::*;
use crate::player::freerun::{self, RADIUS};
use crate::player::raiden_body_states::{self as bs, BodyEngine, BodyIn};

/// `0x008E28A0`: `+0x5C` (`m_keepDistance`: `m_position` at `+0x10`, `m_shapePhantom`
/// `+0x58`) of a default-constructed `hkpCharacterProxyCinfo` (`0x01269700`), Havok's
/// default 0.05: the reach term of the Idle /
/// Run height requests (twice it plus the radius `+0xFC`). Not the live proxy's own
/// keep distance (0.02, set by `0x008E8420` in the same slot, `freerun::KEEP_DISTANCE`).
pub const PROXY_CINFO_5C: f32 = 0.05;

impl Controller {
    /// The Dash / Idle hip test: the activity's `+0x4254` with `+0x4250` within the
    /// proxy's radius `+0xFC` (`0x00BDD4E0`, `0x00BCA750`, `0x00BDF1A0`).
    pub(super) fn ledge_hip(&self) -> bool {
        self.analysis.edge.is_some_and(|d| d <= RADIUS)
    }
}

/// The requests an Idle / Landing execute made this frame (`0x00D82510` and the
/// free-run request helpers).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BodyRequests {
    /// `0x00D82510(id, prio)` calls in order.
    pub states: Vec<(u32, u32)>,
    /// `0x00BB8AE0` (parkour kind), `0x00BB8D00` (dash or idle), `0x00BB8DD0` (turn).
    pub parkour: bool,
    pub dash_or_idle: bool,
    pub turn: bool,
}

impl BodyRequests {
    /// The highest-priority state request (a later one of equal priority replaces
    /// an earlier one, `0x00D82510`).
    pub fn top(&self) -> Option<(u32, u32)> {
        self.states.iter().copied().fold(None, |best, (id, p)| match best {
            Some((_, bp)) if bp > p => best,
            _ => Some((id, p)),
        })
    }
}

/// [`BodyEngine`] over the live controller.
struct CtlBody<'a> {
    c: &'a mut Controller,
    out: BodyRequests,
}

impl BodyEngine for CtlBody<'_> {
    fn request(&mut self, id: u32, prio: u32) {
        self.out.states.push((id, prio));
    }
    fn unit_finished(&mut self, id: u32) -> bool {
        self.c.unit_id == Some(id) && self.c.player.finished()
    }
    fn unit_present(&mut self, id: u32) -> bool {
        self.c.unit_id == Some(id)
    }
    fn layer_playing(&mut self, n: u32) -> bool {
        self.c.unit_plays(n)
    }
    fn layer_window(&mut self, n: u32) -> bool {
        self.c.unit_window(n)
    }
    fn frame_passed(&mut self, n: u32, frame: u32) -> bool {
        self.c.unit_id == Some(n) && self.c.player.frame() >= frame as f32
    }
    fn proxy_ground(&mut self) -> bool {
        self.c.body.grounded
    }
    fn proxy_radius(&mut self) -> f32 {
        PROXY_CINFO_5C
    }
    /// `0x00A96070(handle, 0x80, 1)`: the unit's root flag 0x80 (`Controller::root_off`)
    /// on the base layer's unit; handle 0 is layer 0's (the Landing's).
    fn stop(&mut self, handle: i32, flags: u32) {
        if flags & 0x80 != 0 && (handle == 0 || (handle > 0 && self.c.unit_id == Some(handle as u32))) {
            self.c.root_off = true;
        }
    }
    fn parkour_request(&mut self, _prio: u32) {
        self.out.parkour = true;
    }
    fn dash_or_idle(&mut self, _prio: u32) {
        self.out.dash_or_idle = true;
    }
    fn turn_request(&mut self, _prio: u32) {
        self.out.turn = true;
    }
    /// `0x00AA9280(0x36)`: the dash's start unit (3-frame blend, the map's own when
    /// set).
    fn play(&mut self, id: u32) -> i32 {
        if id == anim::NINJA_START {
            self.c.dash_loop = false;
        }
        if self.c.play_id(id, 3.0) {
            id as i32
        } else {
            -1
        }
    }
    /// `0x00BA9ED0(state, 0x00BA9E10(state, gear), blend)`: the gear's loop by the
    /// foot phase with its lean node (`Controller::play_dash_loop`).
    fn gear_change(&mut self, _unit: u32, blend: f32) {
        self.c.play_dash_loop(blend);
    }
    /// The start's EST 9 (`0x004039A0(9)` → `0x00A8C930`).
    fn dash_start_layers(&mut self) {
        self.c.fx.push(FxEvent { est: 9, at: FxAt::Root, ctl: None });
    }
    /// `0x00A9E120(3, 0x711, 0)`: the prologue's sheath back on the hip.
    fn sheath_711(&mut self) {
        self.c.sheath_in_hand = false;
    }
    /// `0x00BA9990`: inferred as a sheathe already running.
    fn sheathe_veto(&mut self) -> bool {
        self.c.dash_sheathing
    }
    /// `0x00BA9BF0(state, 1)`.
    fn sheathe(&mut self) {
        self.c.start_dash_sheathe(true);
    }
}

impl Controller {
    /// Original: 0x00A9F760 -- the motion of map unit `n` is among the playing ones.
    /// The port tracks the base layer's unit (`Controller::unit_id`); a looping unit
    /// plays until replaced, a one-shot until its last frame (inferred: the engine's
    /// active list `0x00A9F6B0` drops a finished one-shot).
    pub(super) fn unit_plays(&self, n: u32) -> bool {
        self.unit_id == Some(n) && self.player.cur.is_some() && !self.player.finished()
    }

    /// Original: 0x00A9F7D0 -- the cancel window of map unit `n` (`cancelStartFrame`,
    /// `cancelValidFrame`): no window when the start is negative; without a length the
    /// frame past the start (`0x00A95140`), else within start..start+length
    /// (`0x00A94F00`). Read on the base layer's unit.
    pub(super) fn unit_window(&self, n: u32) -> bool {
        if self.unit_id != Some(n) {
            return false;
        }
        let (Some(u), Some(t)) = (self.lib.map.get(n), self.player.cur.as_ref()) else { return false };
        cancel_window(u.cancel_start, u.cancel_valid, t.frame)
    }

    /// The `Pl0000` / analyzer words of `BodyIn` this frame.
    pub(super) fn body_in(&self, pad: &PadState) -> BodyIn {
        let a = &self.analysis;
        BodyIn {
            stick2: pad.stick_len2(),
            walk_limit: self.lib.constants.lower_limit_of_walk,
            run_held: pad.held(action::NINJA_RUN),
            b74: !self.drawn,
            // `FreeRunActivity` (`Pl0000 +0x4250`) `+0x4` / `+0x0`: the ledge edge
            // ahead and its signed distance, written by `0x00D87F90` (cleared at its
            // start); `freerun::Analysis::edge`.
            f4254: a.edge.is_some(),
            f4250: a.edge.unwrap_or(0.0),
            proxy_fc: RADIUS,
            rec_384: a.middle_cat.valid,
            rec_388: a.middle_cat.dist,
            rec_234: a.low.valid,
            rec_238: a.low.dist,
        }
    }

    /// Runs `IdleStatePl0010_execute` (`0x00BCA750`) on the live controller.
    pub(super) fn body_idle_execute(&mut self, pad: &PadState) -> BodyRequests {
        let b = self.body_in(pad);
        let mut w = std::mem::take(&mut self.idle_w);
        w.time = self.act_time * FRAMES_PER_SECOND;
        let mut f5080 = 0;
        let mut e = CtlBody { c: self, out: BodyRequests::default() };
        bs::idle_execute(&mut w, &b, &mut f5080, &mut e);
        let out = e.out;
        self.idle_w = w;
        if f5080 != 0 {
            self.idle_5080 = 1;
        }
        out
    }

    /// Runs `DashStatePl0010` init (`0x00B90D00`) and enter (`0x00BC9C70`) on the live
    /// controller. The context's `+0x38` / `+0x3C` are 0 and `+0x40` the gear
    /// (`GlobalStatePl0010` enter `0x00BAAAD0`; the dash exit's write-back is not
    /// traced, the gear is kept); `+0x2C` is 0x25 out of the short cliff.
    pub(super) fn body_dash_enter(&mut self, prev: Act) {
        let Some(mut w) = bs::dash_init(true, 0.0, 0.0, self.gear as i32) else { return };
        w.f2c = if prev == (Act::Cliff { long: false }) { 0x25 } else { -1 };
        let mut pl = bs::DashEnterPl { b74: !self.drawn, ..Default::default() };
        let mut ctx1c = 0;
        let moving = self.moving_ctx as u32;
        let f090 = if self.prologue { 0x8000_0000 } else { 0 };
        let mut e = CtlBody { c: self, out: BodyRequests::default() };
        bs::dash_enter(&mut w, &mut pl, &mut ctx1c, moving, f090, &mut e);
        self.dash_w = w;
    }

    /// Runs `DashStatePl0010` update (`0x00BAA0F0`): the start / gear-up unit ended →
    /// the gear's loop (blend 5), `+0x50` set. `DAT_01BEA090` bit 22's proxy push is
    /// not live (its object `+0x550` / `+0x548` not traced).
    pub(super) fn body_dash_update(&mut self) {
        let mut w = std::mem::take(&mut self.dash_w);
        let mut e = CtlBody { c: self, out: BodyRequests::default() };
        bs::dash_update(&mut w, 0, 0.0, 0.0, &mut e);
        self.dash_w = w;
    }

    /// Runs `LandingStatePl0010_execute` (`0x00BDF1A0`)'s requests on the live
    /// controller (the foot effects are the controller's `foot_effects`).
    pub(super) fn body_landing_requests(&mut self, pad: &PadState) -> BodyRequests {
        let b = self.body_in(pad);
        let unit = self.land_unit.map_or(-1, |u| u as i32);
        let mut e = CtlBody { c: self, out: BodyRequests::default() };
        bs::landing_execute(unit, &b, &mut e);
        BodyRequests { states: e.out.states, ..Default::default() }
    }
}

/// `0x00A9F7D0`'s window test on a frame.
pub fn cancel_window(start: i32, valid: i32, frame: f32) -> bool {
    if start < 0 {
        return false;
    }
    let s = start as f32;
    if valid < 0 {
        frame >= s
    } else {
        frame >= s && frame <= s + valid as f32
    }
}

/// The parkour kind the Idle's height request `id` asks for (0x16 MiddleCatLeap,
/// 0x15 LowOverJump).
pub fn height_kind(id: u32) -> Option<u32> {
    match id {
        bs::state::MIDDLE_CAT_LEAP => Some(freerun::kind::MIDDLE_CAT_LEAP),
        bs::state::LOW_OVER_JUMP => Some(freerun::kind::LOW_OVER_JUMP),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_by_start_and_length() {
        assert!(!cancel_window(-1, 10, 50.0));
        assert!(cancel_window(10, -1, 10.0));
        assert!(!cancel_window(10, -1, 9.0));
        assert!(cancel_window(10, 5, 15.0));
        assert!(!cancel_window(10, 5, 15.5));
    }

    #[test]
    fn top_request_by_priority() {
        let r = BodyRequests { states: vec![(0x11, 0x32), (0x16, 100), (0x15, 100), (10, 0x32)], ..Default::default() };
        assert_eq!(r.top(), Some((0x15, 100)));
        assert_eq!(BodyRequests::default().top(), None);
        assert_eq!(height_kind(0x16), Some(freerun::kind::MIDDLE_CAT_LEAP));
        assert_eq!(height_kind(0x15), Some(freerun::kind::LOW_OVER_JUMP));
    }
}
