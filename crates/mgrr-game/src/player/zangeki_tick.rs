//! The Zangeki context's per-frame and Zandatsu helpers the slash states
//! call: the Zandatsu start (`0x0085C270`), the Zandatsu slow
//! (`0x00BBBEF0`), the hit-stop park / restore on the context
//! (`0x00B8BCD0` / `0x00B8BD70` through Raiden's `+0x7D0`, which is the
//! context itself), and the context counters of the root's execute
//! (`0x00BD2570`). See `docs/blademode.md` "The slash states' context
//! fields".

use super::blade_states::ZangekiCtx;
use super::controller::blade_work::{park_hit_stop, restore_hit_stop, HitStopRegs};
use crate::blade::slow::Slow;

/// The sound `0x0085C270` plays.
pub const DATSU_IN_SOUND: &str = "core_se_btl_char_datsu_in";

/// Original: 0x0085C270 (Zandatsu start): `DAT_01DC08BC` = 1,
/// `DAT_01DC08C0` = 0 (not kept), `core_se_btl_char_datsu_in`. Returns
/// the sound.
pub fn datsu_in(ctx: &mut ZangekiCtx) -> &'static str {
    ctx.datsu_on = true;
    DATSU_IN_SOUND
}

/// Raiden's slow registers as the work's parked set: `+0x341C` frames,
/// `+0x3424` / `+0x3420` target player / world, `+0x342C` / `+0x3428`
/// current player / world.
fn regs(slow: &Slow) -> HitStopRegs {
    HitStopRegs { frames: slow.timer, r3424: slow.target_player, r3420: slow.target_world, r342c: slow.player, r3428: slow.world }
}

fn put(slow: &mut Slow, r: HitStopRegs) {
    slow.timer = r.frames;
    slow.target_player = r.r3424;
    slow.target_world = r.r3420;
    slow.player = r.r342c;
    slow.world = r.r3428;
}

/// Original: 0x00B8BCD0 (park hit stop) on the context's work: Raiden's
/// slow registers saved (`+0x3C8` = 1, `+0x3CC..+0x3DC`), then 5 frames
/// at rates 1.
pub fn park(ctx: &mut ZangekiCtx, slow: &mut Slow) {
    let mut r = regs(slow);
    park_hit_stop(&mut ctx.work, &mut r);
    put(slow, r);
}

/// Original: 0x00B8BD70 (restore hit stop) on the context's work: the
/// parked registers back, only when parked (`+0x3C8`).
pub fn restore(ctx: &mut ZangekiCtx, slow: &mut Slow) {
    let mut r = regs(slow);
    restore_hit_stop(&mut ctx.work, &mut r);
    put(slow, r);
}

/// Original: 0x00BBBEF0 (Zandatsu slow; the slashes pass `fast` = 0): the
/// hit stop parked (`0x00B8BCD0`), `+0x341C` = 1 so the start replaces
/// it, then `0x00B85350(frames, rate, world, 0, 1, 0.3)` with 60 frames
/// at 0.01 (50 at 0.025 with `fast`); the world rate is the context's
/// `+0x5D0` (0.3) unless the event's `+0xE0` (`e0`), the air flag `+0x188`
/// or event kind `+0x330` = 0x13. The current rates `+0x3428` / `+0x342C`
/// drop to 0 and the context's `+0x5CC` takes the frames. The 斬 display
/// argument (1) does not show: the timer is 1, not out, at the start.
pub fn zandatsu_slow(ctx: &mut ZangekiCtx, slow: &mut Slow, fast: bool, e0: bool, air: bool) {
    let (frames, rate) = if fast { (50.0, 0.025) } else { (60.0, 0.01) };
    park(ctx, slow);
    let world = if !e0 && !air && ctx.f330 != 0x13 { ctx.f5d0 } else { rate };
    slow.timer = 1.0;
    slow.start(frames, rate, world, false, 0.3);
    slow.world = 0.0;
    slow.player = 0.0;
    ctx.f5cc = frames;
}

/// The `DAT_01BEA090` bit the root's execute clears every frame.
pub const BEA090_CLEAR: u32 = 0x40;

/// Original: 0x00BD2570 (Zangeki root execute, the context counters):
/// `+0x5CC` counts down by 1 while above 0 (−1 once at or below 0),
/// `+0x5D8` by 1 (not below 0). The caller clears `DAT_01BEA090` bit 0x40
/// ([`BEA090_CLEAR`]). Not kept: `+0x304` (decremented, then 0), `+0x30C` /
/// `+0x314` (the chain counters; `Blade::next_yoko` / `next_tate` keep
/// their own), `+0x504` / `+0x508` (no writer of `+0x504` ported) and
/// Raiden's `+0x40C4` timer (no writer ported).
pub fn ctx_tick(ctx: &mut ZangekiCtx) {
    if ctx.f5cc > 0.0 {
        ctx.f5cc -= 1.0;
        if ctx.f5cc <= 0.0 {
            ctx.f5cc = -1.0;
        }
    }
    super::zangeki_writers::root_304(ctx);
    ctx.f5d8 = (ctx.f5d8 - 1.0).max(0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zandatsu_slow_and_park() {
        let mut c = ZangekiCtx::new();
        let mut s = Slow::default();
        s.start(100.0, 0.5, 0.2, false, 0.1);
        let before = s;
        zandatsu_slow(&mut c, &mut s, false, false, false);
        assert!(c.work.parked);
        assert_eq!((s.timer, s.target_player, s.target_world, s.world, s.player), (60.0, 0.01, 0.3, 0.0, 0.0));
        assert_eq!(s.ease, 0.3);
        assert_eq!(c.f5cc, 60.0);
        // In the air the world rate is the player's.
        let mut s2 = Slow::default();
        zandatsu_slow(&mut c, &mut s2, true, false, true);
        assert_eq!((s2.timer, s2.target_world), (50.0, 0.025));
        restore(&mut c, &mut s);
        assert!(!c.work.parked);
        // The second park overwrote the saved set with `s2`'s (idle) one.
        assert_eq!(s.timer, 0.0);
        let _ = before;
        for _ in 0..50 {
            ctx_tick(&mut c);
        }
        assert_eq!(c.f5cc, -1.0);
        c.f5d8 = 10.0;
        ctx_tick(&mut c);
        assert_eq!(c.f5d8, 9.0);
        assert_eq!(datsu_in(&mut c), DATSU_IN_SOUND);
        assert!(c.datsu_on);
    }
}
