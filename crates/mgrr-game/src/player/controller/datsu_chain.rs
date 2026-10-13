//! What both Zandatsu states (`ZangekiDatsuShortStatePl0010` execute
//! `0x00BF0530`, `ZangekiDatsuJumpStatePl0010` execute `0x00BEF4C0` phase 2)
//! do every frame besides their motions:
//!
//! * `Flag0` bit 22 with the gut still held: the gut's effect by its kind
//!   (`0x00AE24F0` on the gut: kind `+0x870` 0 → EST `0xAE`, 3 → `0xAF`,
//!   started through `0x004039A0` / `0x00E021C0` / `0x00A8C930`; R-00's guts
//!   are kind 0). The port starts Raiden's pack's EST `0xAE` at the gut, the
//!   pack `combat.rs` already uses for the same id.
//! * The crush's slow (`Flag0` bit 11): the short one stops the slow
//!   (`0x00B7AA80`) and starts (180, 1, 1) with the timer held (`+0x341C` = 1,
//!   `0x00B85350`, `0x00BBC2A0`); the jump one only stops it.
//! * **The chain Zandatsu** (`Flag1` bit 0, `0x00A8C760(0x20)`): once, when
//!   another gut waits within 5 m (`0x00BD5D10`, radius 5, all around; a gut
//!   lower than Raiden by more than 3 m does not count), the window opens
//!   (short `+0x84`, jump `+0xD8`): its timer `+0x40A4` = `+0x40A8` (100),
//!   `+0x341C` = 1 and the slow (180, 0.01, 0.01) with the timer held. Then
//!   every frame: timer ≤ 0 → timer −1, `+0x341C` = 1 and the slow (180, 1,
//!   0.01) held (the short one also clears `DAT_01DC08BC` and stops looking,
//!   `+0x88`); else a running slow's timer is set to 5 (`0x00B7AB30`; the
//!   hold puts it back at the frame's end). While the slow's player rate
//!   `+0x3424` is at most `+0x40A0` (0.01) the timer counts down by one; with
//!   it inside (100 − 99, 100 − 10) the Zandatsu request `0x00BE6620` runs:
//!   B pressed (`+0xCFC & 0x20`) with a gut in reach starts the next
//!   Zandatsu (state 0x32 / 0x33; without the press only the B prompt). On
//!   success: `DAT_018B56B4` = 1 (*reader not traced*), timer −1, the slow
//!   (180, 1, 0.01) held, the chain count `+0x370` + 1; the short one also
//!   starts Raiden's EST `0x99` and pays / releases a gut still held.
//!   `+0x370` is cleared when a Datsu state ends on its own (short: its
//!   unit's end, `0x00BF0530`; jump: phase 4, `0x00BEF4C0`).
//! * The chain count changes the next state's blends: short `Datsu_Blend`
//!   1/6 → 1/3 s, camera 20 → 40 frames (`0x00BB2F50`); jump `8580` blend
//!   0 → 1/6 s, camera 0 → 10 frames (`0x00BEF4C0`).
//! * Every frame at the end: the slow timer held (`0x00BBC310`: when it is
//!   above 0 it is set back to the value `0x00BBC2A0` kept).

use super::*;

/// `0x00BD5D10`'s radius in the chain check (`vtable +0x84(2π, 5)`).
pub const CHAIN_RADIUS: f32 = 5.0;
/// `0x00BD5D10`: a gut lower than Raiden counts within this height.
pub const CHAIN_BELOW: f32 = 3.0;
/// `+0x40A8` (`0x00AC2180`, `DAT_0163B764`).
pub const CHAIN_FRAMES: f32 = 100.0;
/// `+0x40AC` (`DAT_0163B618`): the window opens this many frames in.
const CHAIN_OPEN_AFTER: f32 = 10.0;
/// `+0x40B0` (`DAT_01649790`): the window closes this many frames in.
const CHAIN_CLOSE_AFTER: f32 = 99.0;
/// `+0x40A0` (`DAT_0163CCE0`): the counting player rate.
const CHAIN_SLOW_RATE: f32 = 0.01;
/// `Flag1` bit 0 (`0x00A8C760(0x20)`).
const CHAIN_FLAG1: u32 = 1;
/// `Flag0` bit 22 (`0x00A8C760(0x16)`).
const GUT_FX_FLAG0: u32 = 1 << 22;
/// `0x00AE24F0` for gut kind 0.
const GUT_FX_EST: u32 = 0xAE;
/// The short state's chain effect at Raiden (`0x004039A0(0x99)`, kind `0x10010`).
const CHAIN_FX_EST: u32 = 0x99;
/// The short Zandatsu's grab frame (`0x00A952E0(.., +0x33C)`: `+0x33C` =
/// 36, `DAT_0163DB4C`, set by the Blade Mode enter `0x00BF1BA0`).
const SHORT_GRAB_FRAME: f32 = 36.0;

/// The chain window's work.
#[derive(Debug, Clone, Copy, Default)]
pub struct Chain {
    /// Short `+0x84` / jump `+0xD8`.
    pub open: bool,
    /// Short `+0x88`: the window ran out.
    pub closed: bool,
    /// `+0x40A4`.
    pub timer: f32,
}

impl Controller {
    /// `0x00B85350` after `+0x341C` = 1, then `0x00BBC2A0`.
    fn datsu_slow(&mut self, player: f32, world: f32) {
        self.slow.timer = 1.0;
        self.slow.start(180.0, player, world, false, 0.1);
        self.datsu_slow_hold = self.slow.timer;
    }

    /// The Datsu states' slow at their start (`0x00BCD870` / `0x00BCD390`
    /// start (180, 1, 0.01); `0x00BBC2A0` keeps its timer).
    pub(super) fn datsu_hold_slow(&mut self) {
        self.datsu_slow_hold = self.slow.timer;
    }

    /// The crush's slow (see the module docs).
    /// Original: 0x00BF0530 (crush), 0x00BEF4C0 (crush)
    pub(super) fn datsu_crush_slow(&mut self, out: &mut TickOut) {
        if self.slow.end() {
            out.sounds.push((0.0, "core_se_btl_slow_out".into()));
        }
        if self.zandatsu_short {
            self.datsu_slow(1.0, 1.0);
        }
    }

    /// The chain window is open and counting (the B prompt).
    pub fn chain_window(&self) -> bool {
        self.act == Act::Zandatsu && self.chain.open && !self.chain.closed && self.chain.timer > 0.0
    }

    /// The gut is on Raiden's hand bone (`0x00AE4660` has run): jump from
    /// `8581` frame 52 on, short from frame 36.
    pub fn gut_in_hand(&self) -> bool {
        if self.zandatsu_short {
            self.player.frame() >= SHORT_GRAB_FRAME
        } else {
            self.datsu_jump.grabbed || self.datsu_jump.phase >= 2
        }
    }

    /// One frame of the module's work after the crush test. Returns the gut
    /// a chain Zandatsu starts on.
    /// Original: 0x00BF0530, 0x00BEF4C0 (bit 22, chain window), 0x00BBC310, 0x00AE24F0
    pub(super) fn datsu_states_tick(&mut self, pad: &PadState, out: &mut TickOut) -> Option<Vec3> {
        let (f0, f1) = self.player.flags();
        let mut next = None;
        if f0 & GUT_FX_FLAG0 != 0 && !self.zandatsu_done {
            if let Some(gut) = self.combat.zandatsu {
                self.fx.push(FxEvent { est: GUT_FX_EST, at: FxAt::Point(gut), ctl: None });
            }
        }
        let chain_phase = self.zandatsu_short || self.datsu_jump.phase == 2;
        if chain_phase && f1 & CHAIN_FLAG1 != 0 && !self.chain.open && self.combat.chain.is_some() {
            self.chain.open = true;
            self.chain.timer = CHAIN_FRAMES;
            self.datsu_slow(CHAIN_SLOW_RATE, CHAIN_SLOW_RATE);
        }
        if self.chain.open && !self.chain.closed {
            if self.chain.timer <= 0.0 {
                self.chain.timer = -1.0;
                self.datsu_slow(1.0, 0.01);
                if self.zandatsu_short {
                    self.chain.closed = true;
                }
            } else if self.slow.timer > 0.0 {
                // `0x00B7AB30(5)`.
                self.slow.timer = 5.0;
            }
            if self.slow.target_player <= CHAIN_SLOW_RATE {
                self.chain.timer -= 1.0;
                let t = self.chain.timer;
                if t < CHAIN_FRAMES - CHAIN_OPEN_AFTER && t > CHAIN_FRAMES - CHAIN_CLOSE_AFTER && pad.pressed(action::INTERACT) {
                    // `0x00BE6620`: a gut in reach (10 m).
                    if let Some(at) = self.combat.zandatsu {
                        out.zandatsu = true;
                        if self.zandatsu_short {
                            self.fx.push(FxEvent { est: CHAIN_FX_EST, at: FxAt::Root, ctl: None });
                        }
                        self.chain.timer = -1.0;
                        self.datsu_slow(1.0, 0.01);
                        self.datsu_chain += 1;
                        next = Some(at);
                    }
                }
            }
        }
        // `0x00BBC310`.
        if self.slow.timer > 0.0 {
            self.slow.timer = self.datsu_slow_hold;
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn controller() -> Controller {
        let vfs = mgrr_vfs::Vfs::open_default().unwrap();
        let (wmb, _) = mgrr_vfs::object::ObjectFiles::load(&vfs, "pl/pl0100.dat").unwrap().model().unwrap();
        let lib = MotionLib::load(vfs.read("pl/pl0010.dat").unwrap(), "pl0010", mgrr_anim::Skeleton::from_wmb(&wmb)).unwrap();
        Controller::new(lib, Vec3::ZERO, 0.0)
    }

    /// A second gut within 5 m opens the chain window at `8582`'s `Flag1`
    /// bit 0; B inside it starts the next Zandatsu with the count at 1.
    #[test]
    #[ignore]
    fn jump_zandatsu_chains_on_b_in_the_window() {
        let mut c = controller();
        let gut = Vec3::new(0.0, 4.0, 2.0);
        c.combat.zandatsu = Some(gut);
        let mut out = TickOut::default();
        c.enter_zandatsu(gut, &mut out);
        assert_eq!(c.cam_req.state_blend, Some(0.0));
        let world = CollisionWorld::default();
        let mut pad = PadState::default();
        let mut opened = false;
        let mut chained = false;
        for _ in 0..3000 {
            if c.act != Act::Zandatsu {
                break;
            }
            // The second gut beside the landing spot.
            c.combat.chain = Some(c.body.pos + Vec3::new(2.0, 0.0, 0.0));
            c.combat.zandatsu = c.combat.chain;
            pad = if c.chain.open && c.chain.timer < 80.0 && c.chain.timer > 0.0 { PadState { pressed: action::INTERACT, ..Default::default() } } else { PadState::default() };
            let before = c.datsu_chain;
            c.tick(&pad, 0.0, &world);
            opened |= c.chain.open;
            if c.datsu_chain > before {
                chained = true;
                break;
            }
        }
        let _ = pad;
        assert!(opened, "window opened");
        assert!(chained, "chained");
        assert_eq!(c.act, Act::Zandatsu);
        assert_eq!(c.datsu_chain, 1);
        // The chained jump's blend: 10 frames.
        assert_eq!(c.cam_req.state_blend, Some(10.0));
    }
}
