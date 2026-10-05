//! The cutscenes' audio to stereo: `@SFA` channel 0 is a 5.1 mix
//! (`:evXXXX.L.wav`, music + effects), channel 1 the English voice
//! (`evXXXX_EN.wav`, mono). CRI Mana plays channel 1 as its "sub audio"
//! (`AttachSubAudioInterface`, `0x012E9B50`) on top of the main track.
//!
//! 5.1 order (CRI's): L, R, Ls, Rs, C, LFE — measured on ev0020: channel 5
//! is 99 % below 120 Hz (LFE), channel 4 carries the most speech-band energy
//! (centre), 2 / 3 correlate with each other (0.76) and with 0 / 1 (0.47 /
//! 0.48) (surrounds).
//! Stereo fold-down (inferred: CRI Atom's output on a stereo device is not
//! traced): L' = L + C/√2 + Ls/√2, R' = R + C/√2 + Rs/√2, LFE dropped; the
//! voice at −3 dB in both channels (a centred mono voice, as `mgrr-audio`
//! plays 2D mono).

pub const SQRT_HALF: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Adds `frames` stereo frames of the main track (`ch` interleaved channels)
/// and the voice (mono, may be shorter) into `out` (interleaved stereo, f32
/// full scale = 1.0).
pub fn mix_stereo(main: &[i16], ch: usize, voice: &[i16], frames: usize, out: &mut Vec<f32>) {
    const S: f32 = 1.0 / 32768.0;
    out.reserve(frames * 2);
    for i in 0..frames {
        let (mut l, mut r) = (0.0f32, 0.0f32);
        if let Some(f) = main.get(i * ch..i * ch + ch) {
            match ch {
                1 => {
                    l = f[0] as f32 * SQRT_HALF;
                    r = l;
                }
                2 => {
                    l = f[0] as f32;
                    r = f[1] as f32;
                }
                6 => {
                    let c = f[4] as f32 * SQRT_HALF;
                    l = f[0] as f32 + c + f[2] as f32 * SQRT_HALF;
                    r = f[1] as f32 + c + f[3] as f32 * SQRT_HALF;
                }
                _ => {
                    l = f[0] as f32;
                    r = f.get(1).copied().unwrap_or(f[0]) as f32;
                }
            }
        }
        if let Some(&v) = voice.get(i) {
            let v = v as f32 * SQRT_HALF;
            l += v;
            r += v;
        }
        out.push(l * S);
        out.push(r * S);
    }
}
