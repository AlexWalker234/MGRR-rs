//! The legless soldier's knock-backs and launches (`0x6000B..0x60012`), the
//! stun's hit counter, and the give-up test of the limbless thinks
//! (`0x00B34F30` -> `0xB000A`, the fade-out `0x00B2F940`).
//!
//! Exe sources: `0x6000B` `0x00B49AA0`, `0x6000C` `0x00B49D70`, `0x6000D`
//! `0x00B49F30`, `0x6000E` `0x00B4A050`, `0x6000F` `0x00B4A160`, `0x60010`
//! `0x00B4A1B0`, `0x60011` `0x00B32700`, `0x60012` `0x00B4A2E0`; the requests
//! are the legless block of `Em0010_onHit` (`0x00B4DDD0`).
//!
//! Not ported (*not found* / render side): the launches' hang time at the
//! top (`+0xA20` / `+0xA24` read by `0x00AC41B0`: gravity x 0.05 for
//! parameter `0x4B` / `0x47` frames), the model scale reset of `0x6000B`,
//! the cut-kind reactions `0x00B3B110` (cut kind 0x10 only), the HUD call
//! `0x00AC48E0` before the give-up, the fade's mesh alpha (kept in
//! `Soldier::alpha`, not drawn yet), `+0x1B24` = 1 of the fade.
//! The armoured variants (`+0x4B0` 0x20170: units `0x576` / `0x577`,
//! `0x1001A`, `0x00B4F530`) belong to the armoured soldiers, not to R-00's
//! family (`0x20010 / 0x20140 / 0x20142 / 0x20144`).

use super::*;

/// Original: 0x00B34F30 (the notice timer / give-up test)
///
/// `timer` = `+0xBD0`, `limit` = `+0x1B1C` (parameter `0x9F` x 60 frames),
/// `range` = `+0x1B20` (parameter `0xA0`, metres), `dist2` = `+0xA8C`.
/// True: the limbless soldier gives up (`0xB000A`). The event bits of the
/// global set (`DAT_01BEA060` 0x2000000 / 0x40000000 / 0x8000000: always
/// true there) are taken as clear outside scripted events; `busy` is
/// `0x00AC82F0` (Raiden in Blade Mode, *inferred*). The timer counts while
/// the soldier is off screen (`0x00B2E440`) or out of the target's sight
/// (`+0x18F0`) and restarts otherwise.
#[allow(clippy::too_many_arguments)]
pub fn notice_gives_up(timer: &mut f32, dt: f32, busy: bool, on_screen: bool, visible: bool, dist2: f32, limit: f32, range: f32) -> bool {
    if busy {
        return false;
    }
    let mut gave = false;
    if !on_screen || !visible {
        *timer += dt;
        if limit <= *timer {
            gave = true;
        }
    } else {
        *timer = 0.0;
    }
    if range * range < dist2 {
        gave = true;
    }
    gave
}

/// The stun counter of the hit handler: `+0x15C4` hits within the window
/// `+0x15C8` (180 frames), the effect `+0x15CC` (200, 201 for the counted
/// kind `0x54`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StunCount {
    pub hits: i32,
    pub window: f32,
    pub effect: u32,
}

impl Default for StunCount {
    fn default() -> Self {
        StunCount { hits: 0, window: 0.0, effect: 200 }
    }
}

impl StunCount {
    /// The pre-update `0x00B50E00` counts the window down and clears the
    /// hits when it ends (*inferred*: the order of the exe's compares).
    pub fn tick(&mut self, dt: f32) {
        if self.window > 0.0 {
            self.window -= dt;
            if self.window <= 0.0 {
                self.hits = 0;
            }
        }
    }
}

/// The parts of a blow the legless block reads.
#[derive(Debug, Clone, Copy)]
pub struct LeglessHit {
    pub kind: u32,
    /// Record `+0x8C` / `+0x90`.
    pub f8c: u32,
    pub f90: u32,
    /// Open to the Zandatsu (vt+0x1D8).
    pub datsu: bool,
    /// The current action.
    pub cur: u32,
    /// Motion flag 6 (`0x00A8C760(6)`): the stun starts at its step 6.
    pub flag6: bool,
}

/// What the legless block asks for.
#[derive(Debug, Default, PartialEq)]
pub struct LeglessReply {
    /// (action, start step) in the exe's order; the last one wins.
    pub requests: Vec<(u32, u32)>,
    /// `+0x13A4` = 1 (the dead launch falls at -0.3).
    pub dead_launch: bool,
    /// `+0x174C` = 30.
    pub stagger: bool,
}

/// Original: 0x00B4DDD0 (Em0010_onHit, the `+0x1744` = 1 block)
///
/// Knock-down `+0x90` 0x2000000 -> `0x6000B`; `+0x8C` 0x20000, or five
/// kind-`0x54` hits within 180 frames, -> the stun `0x60012`; `+0x90`
/// 0x800000 -> the launch `0x6000C`; `+0x90` 0x1000000 -> `0x6000E`; open to
/// the Zandatsu -> `0x6000D` and the same kinds again.
pub fn legless_hit(h: &LeglessHit, st: &mut StunCount) -> LeglessReply {
    let mut r = LeglessReply::default();
    let step = if h.flag6 { 6 } else { 0 };
    if h.f90 & 0x200_0000 != 0 {
        r.requests.push((action::LEGLESS_KNOCK, 0));
    }
    if h.f8c & 0x2_0000 != 0 {
        st.effect = 200;
        r.requests.push((action::LEGLESS_STUN, step));
    }
    if h.kind == 0x54 && h.cur != action::LEGLESS_STUN {
        st.hits += 1;
        st.window = 180.0;
        st.effect = 201;
        if st.hits > 4 {
            r.requests.push((action::LEGLESS_STUN, step));
        }
    }
    if h.f90 & 0x80_0000 != 0 {
        r.requests.push((action::LEGLESS_LAUNCH, 0));
    }
    if h.f90 & 0x100_0000 != 0 {
        r.stagger = true;
        r.requests.push((action::LEGLESS_DEAD_AIR, 0));
    }
    if h.datsu {
        r.requests.push((action::LEGLESS_DEAD_LAUNCH, 0));
        if h.f90 & 0x200_0000 != 0 {
            r.requests.push((action::LEGLESS_KNOCK, 0));
        }
        if h.f90 & 0x4000_0000 != 0 {
            r.requests.push((action::HIT_A0018, 0));
        }
        if h.f90 & 0x2000_0000 != 0 {
            r.requests.push((action::BLOWN, 0));
        }
        if h.f90 & 0x8000_0000 != 0 {
            r.requests.push((action::HIT_A0017, 0));
        }
        if h.f90 & 0x100_0000 != 0 {
            r.dead_launch = true;
            r.requests.push((action::LEGLESS_DEAD_AIR, 0));
        }
    }
    r
}

/// Original: 0x00B3B400 (Em0010 get up)
///
/// What a reaction's end does: a dying soldier holds; `+0xDD4` 0x20000
/// (the leg-kind 8 / 9 flag) is cleared and `0xA001D` follows; else `0xA0011`
/// unless legless (then `0xA001D`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GetUp {
    Hold,
    Request(u32),
}

pub fn get_up_choice(dying: bool, leg89: &mut bool, mode: u8) -> GetUp {
    if dying {
        return GetUp::Hold;
    }
    if *leg89 {
        *leg89 = false;
    } else if mode != 1 {
        return GetUp::Request(action::GET_UP);
    }
    GetUp::Request(action::LEGLESS_CUT)
}

impl Soldier {
    /// `0x00B30B70` (release the held item): the burst state and the guard
    /// count reset, as the legless hit does; the gun's effect (`+0xFD0`,
    /// fade 10) and the stun effect (`+0x15D0`, fade 1) stopped.
    ///
    /// The full effect list is `b29_vtable::release_b30b70`; the item
    /// handle (`+0x654` = -1 and its release) has no Rust field here.
    ///
    /// Original: 0x00B30B70 (release the held item)
    pub(super) fn release_item(&mut self) {
        self.fire_state = 0;
        self.guards = 0;
        self.ctl_stops.push((ctl::GUN, 10.0));
        self.ctl_stops.push((ctl::STUN, 1.0));
    }

    /// `0x00B3B400` at the end of a reaction: hold when dying, else the
    /// next action by `get_up_choice`.
    fn legless_get_up(&mut self) {
        match get_up_choice(self.dying, &mut self.limb.leg89, self.limb.mode) {
            GetUp::Hold => self.step = HOLD,
            GetUp::Request(a) => self.request(a),
        }
    }

    /// The blend of a start: 2 frames while Raiden is busy (`0x00AC82F0`).
    fn busy_blend(&self) -> f32 {
        if self.busy {
            2.0 / 60.0
        } else {
            0.0
        }
    }

    /// The legless hit block of the intake: requests and counters.
    pub(super) fn legless_hit_block(&mut self, kind: u32, f8c: u32, f90: u32, datsu: bool, cur: u32) {
        let mut st = StunCount { hits: self.stun_hits, window: self.stun_window, effect: self.stun_effect };
        let h = LeglessHit { kind, f8c, f90, datsu, cur, flag6: self.flag(6) };
        let r = legless_hit(&h, &mut st);
        self.stun_hits = st.hits;
        self.stun_window = st.window;
        self.stun_effect = st.effect;
        if r.dead_launch {
            self.dead_launch = true;
        }
        if r.stagger {
            self.stagger = crate::combat::STAGGER;
        }
        for (a, step) in r.requests {
            self.request_step(a, step);
        }
    }

    /// The give-up test of the limbless thinks (`0x00B49270`, `0x00B49500`,
    /// `0x00B4A4B0`, `0x00B4A7A0`): `0xB000A`. Without the two parameters
    /// (`0x9F`, `0xA0`) the test is off (*inferred*).
    pub(super) fn limbless_gives_up(&mut self, input: &TickIn) -> bool {
        let (Some(limit), Some(range)) = (self.params.get(0x9F), self.params.get(0xA0)) else { return false };
        let (limit, range) = (limit.floats[0] * 60.0, range.floats[0]);
        let visible = self.visible();
        let gave = notice_gives_up(&mut self.notice_time, input.time, input.blade_mode, input.on_screen, visible, input.target.dist2, limit, range);
        if gave {
            // `0x00AC48E0` first: the game work's counter.
            self.retreat_pending = true;
            self.request(action::GIVE_UP);
        }
        gave
    }

    /// The knock-back, launch and stun actions of the legless mode, and the
    /// give-up fade; false for any other action.
    pub(super) fn execute_knockback(&mut self, input: &TickIn, out: &mut TickOut) -> bool {
        let dt = input.time;
        match self.action {
            action::LEGLESS_KNOCK => self.legless_knock(input),
            action::LEGLESS_LAUNCH => {
                // 0x00B49D70: the launch (parameters 0x48 up, 0x47 hang),
                // the air loop, the landing.
                let (up, _) = limbless::leg_unit(self.leg_kind(), 0x4A7, 0x4A7, 0x4A7, true);
                let mirror = self.leg_kind() == 8;
                match self.step {
                    0 => {
                        self.play_flags(up, self.busy_blend(), 1.0, mirror);
                        self.launch(0x48, 0x47);
                        self.release_item();
                        self.invuln = 8.0;
                        self.step = 1;
                    }
                    1 => {
                        if self.loop_done() {
                            self.step = 2;
                        }
                    }
                    2 | 3 => {
                        // Step 2 starts the air loop and falls through into
                        // step 3's landing check in the same frame.
                        if self.step == 2 {
                            self.play_flags(0x4A8, 0.1, 1.0, mirror);
                            self.step = 3;
                        }
                        if self.landed() {
                            self.request(action::LEGLESS_LANDING);
                        }
                    }
                    _ => {}
                }
                self.root_scale(1.0);
            }
            action::LEGLESS_DEAD_LAUNCH | action::LEGLESS_DEAD_AIR => {
                // 0x00B49F30 (unit 0x1E3 / 0x1E4 at random) / 0x00B4A050
                // (0x4A8): speeds from parameters 0x4C up, 0x4B hang; -0.3
                // when `+0x13A4`; the motion's end -> 0x6000F.
                if self.step == 0 {
                    if self.action == action::LEGLESS_DEAD_LAUNCH {
                        let id = [0x1E3, 0x1E4][(self.rng.int(1, 1000) & 1) as usize];
                        self.play(id, self.busy_blend(), 1.0);
                    } else {
                        self.play_flags(0x4A8, self.busy_blend(), 1.0, self.leg_kind() == 8);
                    }
                    self.step = 1;
                    self.launch(0x4C, 0x4B);
                    if self.dead_launch {
                        self.body.vel_y = -0.3 * 60.0;
                    }
                    self.release_item();
                }
                if self.step == 1 {
                    if self.loop_done() {
                        self.request(action::LEGLESS_DEAD_FALL);
                    }
                    self.root_scale(1.0);
                }
            }
            action::LEGLESS_DEAD_FALL => {
                // 0x00B4A160: falls until it lands.
                if self.step == 0 {
                    self.step = 1;
                    self.release_item();
                }
                if self.step == 1 && self.landed() {
                    self.request(action::LEGLESS_LANDING);
                }
            }
            action::LEGLESS_LANDING => {
                // 0x00B4A1B0: `0x4A9`, then the attack timer and the get up.
                match self.step {
                    0 => {
                        self.play_flags(0x4A9, 1.0 / 60.0, 1.0, self.leg_kind() == 8);
                        self.step = 1;
                        self.release_item();
                    }
                    1 => {
                        self.root_scale(1.0);
                        if self.loop_done() {
                            self.arm_attack_cooldown();
                            self.legless_get_up();
                        }
                    }
                    _ => {}
                }
            }
            action::LEGLESS_RECOVER => {
                // 0x00B32700: `0x4AB`, then the attack timer and SetWait.
                if self.step == 0 {
                    self.play_flags(0x4AB, 10.0 / 60.0, 1.0, self.leg_kind() == 8);
                    self.step = 1;
                }
                if self.step == 1 && self.loop_done() {
                    self.arm_attack_cooldown();
                    self.set_wait();
                }
                self.root_scale(1.0);
            }
            action::LEGLESS_STUN => {
                // 0x00B4A2E0: `0x1C3` (`0x1C4` for leg kinds 8 / 9) with the
                // stun effect for 300 frames, then SetWait; started at
                // step 6: `0x1C2` for 300 frames, then the get up.
                match self.step {
                    0 | 6 => {
                        let first = self.step == 0;
                        let (id, m) = if first { limbless::leg_unit(self.leg_kind(), 0x1C3, 0x1C4, 0x1C4, true) } else { (0x1C2, false) };
                        self.play_flags(id, 5.0 / 60.0, 1.0, m);
                        self.timer = 300.0;
                        out.ctl_fx.push(CtlFx::new(self.stun_effect, ctl::STUN));
                        self.step += 1;
                    }
                    1 | 7 => {}
                    _ => return true,
                }
                if matches!(self.step, 1 | 7) {
                    self.root_scale(1.0);
                    let before = self.timer;
                    self.timer -= dt;
                    if before - dt < 0.0 {
                        // 0x00EAA6E0(1.0, 0) on the stun controller.
                        out.ctl_stops.push((ctl::STUN, 1.0));
                        if self.step == 1 {
                            self.set_wait();
                        } else {
                            self.legless_get_up();
                        }
                    }
                }
            }
            action::GIVE_UP => {
                // 0x00B2F940: invincible, the effect `0x1CC`, the mesh alpha
                // falling 0.01 a frame for 150 frames, then removed.
                self.invuln = 10.0;
                if self.step == 0 {
                    self.timer = 150.0;
                    out.ctl_fx.push(CtlFx::new(0x1CC, 0));
                    self.step = 1;
                }
                if self.step == 1 {
                    self.root_scale(1.0);
                    self.alpha = (self.alpha - dt * 0.01).clamp(0.0, 1.0);
                    let before = self.timer;
                    self.timer -= dt;
                    if before - dt < 0.0 {
                        out.remove = true;
                    }
                }
            }
            _ => return false,
        }
        true
    }

    /// The legless launches' start: up at parameter `up` (m a frame in the
    /// exe, x 60 here), off the ground.
    fn launch(&mut self, up: u32, hang: u32) {
        self.body.vel_y = param_float(&self.params, up) * 60.0;
        self.hang.arm(param_float(&self.params, hang));
        self.body.grounded = false;
    }

    /// `vt+0x320`: the body touches the ground while not rising.
    fn landed(&self) -> bool {
        self.body.grounded && self.body.vel_y <= 0.0
    }

    /// Original: 0x00B49AA0 (Em0010 exec 0x6000B)
    ///
    /// The legless knock-back: turned to face Raiden (his yaw + pi), `0x4D3`
    /// (leg kinds 8 / 9 `0x4CF`) until it ends, `0x4C4` (`0x4D0`) until it
    /// lands, `0x4C5` (`0x4D1`), then the attack timer and the get up (a
    /// dying soldier holds). Open to the Zandatsu through the fall (steps
    /// 0..3).
    fn legless_knock(&mut self, input: &TickIn) {
        let t = input.target;
        let kind = self.leg_kind();
        match self.step {
            0 => {
                if t.present {
                    self.yaw = wrap(t.yaw + std::f32::consts::PI);
                }
                let (id, m) = limbless::leg_unit(kind, 0x4D3, 0x4CF, 0x4CF, true);
                self.play_flags(id, self.busy_blend(), 1.0, m);
                self.step = 1;
                self.release_item();
                self.root_scale(1.0);
            }
            1 => {
                self.root_scale(1.0);
                if self.loop_done() {
                    self.step = 2;
                }
            }
            2 => {
                let (id, m) = limbless::leg_unit(kind, 0x4C4, 0x4D0, 0x4D0, true);
                self.play_flags(id, 0.0, 1.0, m);
                self.step = 3;
                self.root_scale(1.0);
            }
            3 => {
                self.root_scale(1.0);
                if self.body.grounded {
                    self.step = 4;
                }
            }
            4 => {
                let (id, m) = limbless::leg_unit(kind, 0x4C5, 0x4D1, 0x4D1, true);
                self.play_flags(id, 5.0 / 60.0, 1.0, m);
                self.step = 5;
                self.root_scale(1.0);
            }
            5 => {
                self.root_scale(1.0);
                if self.loop_done() {
                    self.arm_attack_cooldown();
                    self.legless_get_up();
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(kind: u32, f8c: u32, f90: u32) -> LeglessHit {
        LeglessHit { kind, f8c, f90, datsu: false, cur: action::LEGLESS_WAIT, flag6: false }
    }

    #[test]
    fn notice_timer_counts_off_screen_or_unseen() {
        let mut t = 50.0;
        // In sight and on screen: the timer restarts.
        assert!(!notice_gives_up(&mut t, 1.0, false, true, true, 4.0, 600.0, 20.0));
        assert_eq!(t, 0.0);
        // Off screen: counts, and gives up at the limit.
        assert!(!notice_gives_up(&mut t, 599.0, false, false, true, 4.0, 600.0, 20.0));
        assert!(notice_gives_up(&mut t, 1.0, false, false, true, 4.0, 600.0, 20.0));
        // Unseen on screen counts as well.
        let mut u = 0.0;
        assert!(notice_gives_up(&mut u, 600.0, false, true, false, 4.0, 600.0, 20.0));
    }

    #[test]
    fn notice_range_and_busy() {
        let mut t = 0.0;
        // Beyond the range (squared compare): gives up at once.
        assert!(notice_gives_up(&mut t, 1.0, false, true, true, 401.0, 600.0, 20.0));
        assert!(!notice_gives_up(&mut t, 1.0, false, true, true, 400.0, 600.0, 20.0));
        // Raiden busy: neither the timer nor the range counts.
        let mut b = 10.0;
        assert!(!notice_gives_up(&mut b, 1000.0, true, false, false, 9999.0, 1.0, 1.0));
        assert_eq!(b, 10.0);
    }

    #[test]
    fn knock_down_and_launch_requests() {
        let mut st = StunCount::default();
        let r = legless_hit(&hit(0x10, 0, 0x200_0000), &mut st);
        assert_eq!(r.requests, vec![(action::LEGLESS_KNOCK, 0)]);
        let r = legless_hit(&hit(0x10, 0, 0x80_0000), &mut st);
        assert_eq!(r.requests, vec![(action::LEGLESS_LAUNCH, 0)]);
        let r = legless_hit(&hit(0x10, 0, 0x100_0000), &mut st);
        assert_eq!(r.requests, vec![(action::LEGLESS_DEAD_AIR, 0)]);
        assert!(r.stagger && !r.dead_launch);
        assert!(legless_hit(&hit(0x10, 0, 0), &mut st).requests.is_empty());
    }

    #[test]
    fn stun_by_flag_and_by_count() {
        let mut st = StunCount::default();
        let mut h = hit(0x10, 0x2_0000, 0);
        h.flag6 = true;
        assert_eq!(legless_hit(&h, &mut st).requests, vec![(action::LEGLESS_STUN, 6)]);
        assert_eq!(st.effect, 200);
        // Kind 0x54: the fifth hit within the window stuns.
        let mut st = StunCount::default();
        for i in 1..=5 {
            let r = legless_hit(&hit(0x54, 0, 0), &mut st);
            assert_eq!(r.requests.is_empty(), i < 5, "hit {i}");
        }
        assert_eq!((st.window, st.effect), (180.0, 201));
        // Not while stunned already.
        let mut st = StunCount::default();
        let mut h = hit(0x54, 0, 0);
        h.cur = action::LEGLESS_STUN;
        legless_hit(&h, &mut st);
        assert_eq!(st.hits, 0);
        // The window ends: the count restarts.
        let mut st = StunCount { hits: 3, window: 2.0, effect: 201 };
        st.tick(1.0);
        assert_eq!(st.hits, 3);
        st.tick(1.0);
        assert_eq!(st.hits, 0);
    }

    #[test]
    fn zandatsu_able_legless_reels_in_the_dead_launch() {
        let mut st = StunCount::default();
        let mut h = hit(0x10, 0, 0x200_0000 | 0x100_0000);
        h.datsu = true;
        let r = legless_hit(&h, &mut st);
        assert_eq!(
            r.requests,
            vec![
                (action::LEGLESS_KNOCK, 0),
                (action::LEGLESS_DEAD_AIR, 0),
                (action::LEGLESS_DEAD_LAUNCH, 0),
                (action::LEGLESS_KNOCK, 0),
                (action::LEGLESS_DEAD_AIR, 0)
            ]
        );
        assert!(r.dead_launch);
    }

    #[test]
    fn get_up_by_state() {
        let mut leg89 = false;
        assert_eq!(get_up_choice(true, &mut leg89, 1), GetUp::Hold);
        assert_eq!(get_up_choice(false, &mut leg89, 0), GetUp::Request(action::GET_UP));
        assert_eq!(get_up_choice(false, &mut leg89, 1), GetUp::Request(action::LEGLESS_CUT));
        // The leg-kind flag is spent by the get up.
        leg89 = true;
        assert_eq!(get_up_choice(false, &mut leg89, 0), GetUp::Request(action::LEGLESS_CUT));
        assert!(!leg89);
    }

    #[test]
    fn knock_back_units_by_leg_kind() {
        assert_eq!(limbless::leg_unit(0, 0x4D3, 0x4CF, 0x4CF, true), (0x4D3, false));
        assert_eq!(limbless::leg_unit(8, 0x4D3, 0x4CF, 0x4CF, true), (0x4CF, true));
        assert_eq!(limbless::leg_unit(9, 0x1C3, 0x1C4, 0x1C4, true), (0x1C4, false));
    }
}
