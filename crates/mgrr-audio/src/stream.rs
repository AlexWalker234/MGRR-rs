//! PCM streams pushed by the game (movie audio): stereo 48 kHz frames queued
//! by the caller and mixed into a bus after the voices.
//!
//! The original plays its movies' sound through CRI Mana's own CRI Atom
//! voices (`CriManaSoundAtomVoice`, `0x012EB5D0`), outside Wwise: no Wwise
//! bus exists for it (`Wwise_IDs.h` lists none). DEVIATION: we mix the
//! stream into `MASTER_AUDIO_BUS` (or the bus the caller names), so it goes
//! through the same mixer, bus gains and limiter as everything else.

use std::collections::VecDeque;

#[derive(Debug, Default)]
pub struct PcmStream {
    pub id: u32,
    pub bus: u32,
    pub gain: f32,
    /// Interleaved stereo frames waiting to be mixed.
    queue: VecDeque<[f32; 2]>,
    /// Frames mixed so far (the stream's clock).
    pub consumed: u64,
    pub paused: bool,
}

impl PcmStream {
    pub fn new(id: u32, bus: u32) -> Self {
        PcmStream { id, bus, gain: 1.0, ..Default::default() }
    }

    pub fn push(&mut self, interleaved: &[f32]) {
        self.queue.extend(interleaved.as_chunks::<2>().0.iter().copied());
    }

    pub fn queued(&self) -> usize {
        self.queue.len()
    }

    pub fn clear(&mut self) {
        self.queue.clear();
    }

    /// Adds up to `out.len() / 2` frames into `out` with a gain ramp
    /// `g0 → g1`; returns whether anything was mixed.
    pub(crate) fn mix(&mut self, out: &mut [f32], g0: f32, g1: f32) -> bool {
        if self.paused {
            return false;
        }
        let frames = out.len() / 2;
        let n = frames.min(self.queue.len());
        let step = (g1 - g0) / frames.max(1) as f32;
        for (i, o) in out.as_chunks_mut::<2>().0.iter_mut().take(n).enumerate() {
            let s = self.queue.pop_front().unwrap();
            let g = self.gain * (g0 + step * i as f32);
            o[0] += s[0] * g;
            o[1] += s[1] * g;
        }
        self.consumed += n as u64;
        n > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixes_queued_frames_and_counts_them() {
        let mut s = PcmStream::new(1, 0);
        s.push(&[0.5, -0.5, 0.25, 0.25]);
        let mut out = vec![0.0; 6];
        assert!(s.mix(&mut out, 1.0, 1.0));
        assert_eq!(out, vec![0.5, -0.5, 0.25, 0.25, 0.0, 0.0]);
        assert_eq!(s.consumed, 2);
        assert!(!s.mix(&mut out, 1.0, 1.0));
    }
}
