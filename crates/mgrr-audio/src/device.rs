//! Real-time output through cpal (WASAPI on Windows). The engine lives
//! behind a mutex; the audio callback renders it in 48 kHz blocks and, if the
//! device runs at another rate, resamples linearly.
//!
//! DEVIATION: Wwise drives the platform's audio API itself with its own
//! buffering; here the mixer is pulled by the device callback.

use crate::engine::SoundEngine;
use crate::{AudioError, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex};

pub struct AudioOutput {
    _stream: cpal::Stream,
    pub sample_rate: u32,
    pub channels: u16,
}

fn err(e: impl std::fmt::Display) -> AudioError {
    AudioError::Unsupported(format!("audio device: {e}"))
}

impl AudioOutput {
    /// Opens the default output device and starts pulling `engine`.
    pub fn start(engine: Arc<Mutex<SoundEngine>>) -> Result<Self> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or_else(|| err("no default output device"))?;
        let def = device.default_output_config().map_err(err)?;
        let channels = def.channels().max(1);
        let rate = def.sample_rate();
        let config = cpal::StreamConfig { channels, sample_rate: rate, buffer_size: cpal::BufferSize::Default };
        let mut scratch: Vec<f32> = Vec::new();
        let mut frac = 0.0f64;
        let mut prev = [0.0f32; 2];
        let step = crate::engine::OUTPUT_RATE as f64 / rate as f64;
        let callback = move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
            let ch = channels as usize;
            let frames = out.len() / ch;
            // buf[0] = last frame of the previous call, then `need` new frames.
            let total = frac + frames as f64 * step;
            let need = total.floor() as usize;
            scratch.resize((need + 1) * 2, 0.0);
            scratch[0] = prev[0];
            scratch[1] = prev[1];
            match engine.lock() {
                Ok(mut e) => e.render(&mut scratch[2..]),
                Err(_) => scratch[2..].fill(0.0),
            }
            for i in 0..frames {
                let p = frac + i as f64 * step;
                let k = (p.floor() as usize).min(need.saturating_sub(1));
                let t = (p - k as f64).clamp(0.0, 1.0) as f32;
                let s = |j: usize, c: usize| scratch[j.min(need) * 2 + c];
                let l = s(k, 0) + (s(k + 1, 0) - s(k, 0)) * t;
                let r = s(k, 1) + (s(k + 1, 1) - s(k, 1)) * t;
                let o = &mut out[i * ch..(i + 1) * ch];
                if ch == 1 {
                    o[0] = 0.5 * (l + r);
                } else {
                    o.fill(0.0);
                    o[0] = l;
                    o[1] = r;
                }
            }
            frac = total - need as f64;
            prev = [scratch[need * 2], scratch[need * 2 + 1]];
        };
        let stream = device
            .build_output_stream::<f32, _, _>(config, callback, |e| log::warn!("audio stream error: {e}"), None)
            .map_err(err)?;
        stream.play().map_err(err)?;
        log::info!("audio output: {rate} Hz, {channels} channels");
        Ok(AudioOutput { _stream: stream, sample_rate: rate, channels })
    }
}
