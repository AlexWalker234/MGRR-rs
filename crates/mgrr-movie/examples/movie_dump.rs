//! Decodes a movie of the install and reports what came out.
//!
//!     cargo run --release -p mgrr-movie --example movie_dump -- movie/ev0000.usm [--yuv out.yuv N] [--wav out_dir] [--png out.png FRAME]
//!
//! `--yuv` writes the first N frames as raw yuv420p (compare with
//! `ffmpeg -f mpegvideo`), `--wav` the audio channels as 16-bit WAVs
//! (`ch<n>.wav`) plus the stereo mix, `--png` one frame. Outputs are game
//! content: keep them under re/.

use anyhow::{Context, Result};
use mgrr_movie::MovieStream;
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

fn wav(path: &PathBuf, ch: u16, rate: u32, s: &[i16]) -> Result<()> {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let data = (s.len() * 2) as u32;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&ch.to_le_bytes())?;
    f.write_all(&rate.to_le_bytes())?;
    f.write_all(&(rate * ch as u32 * 2).to_le_bytes())?;
    f.write_all(&(ch * 2).to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&data.to_le_bytes())?;
    for v in s {
        f.write_all(&v.to_le_bytes())?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rel = args.first().context("usage: movie_dump <movie/evXXXX.usm> [...]")?;
    let root = mgrr_vfs::find_game_dir().context("install not found")?;
    let path = root.join("GameData").join(rel);
    let mut yuv: Option<(std::fs::File, u32)> = None;
    let mut wav_dir: Option<PathBuf> = None;
    let mut png: Option<(PathBuf, u32)> = None;
    let mut audio_only = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--yuv" => {
                yuv = Some((std::fs::File::create(&args[i + 1])?, args[i + 2].parse()?));
                i += 3;
            }
            "--audio-only" => {
                audio_only = true;
                i += 1;
            }
            "--wav" => {
                wav_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--png" => {
                png = Some((PathBuf::from(&args[i + 1]), args[i + 2].parse()?));
                i += 3;
            }
            a => anyhow::bail!("unknown argument {a}"),
        }
    }
    let t0 = Instant::now();
    let mut m = MovieStream::open(&path)?;
    println!("{rel}: {:?}", m.info);
    if audio_only {
        m.decode_video = false;
        while m.pump()? {}
    }
    let mut n = 0u32;
    let mut audio: Vec<Vec<i16>> = vec![Vec::new(); m.info.audio.len()];
    while let Some(f) = m.next_frame()? {
        if let Some((file, max)) = yuv.as_mut() {
            if f.index < *max {
                file.write_all(&f.picture.yuv420p())?;
            }
        }
        if let Some((p, at)) = &png {
            if f.index == *at {
                let mut rgba = Vec::new();
                if f.alpha.is_some() {
                    mgrr_movie::alpha::merge(&f.picture, f.alpha.as_ref(), [0, 0, f.picture.width, f.picture.height], &mut rgba);
                } else {
                    f.picture.to_rgba(&mut rgba);
                }
                write_png(p, f.picture.width, f.picture.height, &rgba)?;
                if wav_dir.is_none() && yuv.is_none() {
                    break;
                }
            }
        }
        n += 1;
        for (c, q) in m.pcm.iter_mut().enumerate() {
            audio[c].extend(q.drain(..));
        }
        if yuv.as_ref().is_some_and(|(_, max)| n >= *max) && wav_dir.is_none() && png.is_none() {
            break;
        }
    }
    for (c, q) in m.pcm.iter_mut().enumerate() {
        audio[c].extend(q.drain(..));
    }
    let dt = t0.elapsed().as_secs_f64();
    println!(
        "frames {n} (header {}), pictures decoded {}, {:.1} fps, {:.1} s",
        m.info.frames,
        m.pictures_decoded(),
        n as f64 / dt,
        dt
    );
    for (c, a) in audio.iter().enumerate() {
        let (chn, rate, total) = m.info.audio[c];
        println!("audio {c}: {} samples/ch (header {total}), {chn} ch @ {rate}", a.len() / chn.max(1) as usize);
    }
    if let Some(dir) = wav_dir {
        std::fs::create_dir_all(&dir)?;
        for (c, a) in audio.iter().enumerate() {
            let (chn, rate, _) = m.info.audio[c];
            wav(&dir.join(format!("ch{c}.wav")), chn as u16, rate, a)?;
        }
        if audio.len() >= 2 {
            let ch = m.info.audio[0].0 as usize;
            let frames = audio[0].len() / ch;
            let mut mix = Vec::new();
            mgrr_movie::mix::mix_stereo(&audio[0], ch, &audio[1], frames, &mut mix);
            let s: Vec<i16> = mix.iter().map(|v| (v * 32767.0).clamp(-32768.0, 32767.0) as i16).collect();
            wav(&dir.join("mix.wav"), 2, 48000, &s)?;
        }
    }
    Ok(())
}

fn write_png(path: &PathBuf, w: u32, h: u32, rgba: &[u8]) -> Result<()> {
    // Minimal uncompressed-deflate PNG writer (stored blocks) to avoid deps.
    fn crc(data: &[u8]) -> u32 {
        let mut c = !0u32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut c = kind.to_vec();
        c.extend_from_slice(data);
        out.extend_from_slice(&c);
        out.extend_from_slice(&crc(&c).to_be_bytes());
    }
    let mut raw = Vec::with_capacity((w * 4 + 1) as usize * h as usize);
    for row in rgba.chunks(w as usize * 4) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut z = vec![0x78, 0x01];
    for (i, block) in raw.chunks(65535).enumerate() {
        let last = (i + 1) * 65535 >= raw.len();
        z.push(last as u8);
        z.extend_from_slice(&(block.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    std::fs::write(path, out)?;
    Ok(())
}
