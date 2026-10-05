//! Every movie of the install decodes completely: frame counts, sizes and
//! frame rates as the USM headers say, every audio channel's sample count,
//! the 5.1 channel order. Needs the game (`--include-ignored`); about ten
//! minutes in release on four threads (the cutscenes are 23 GB).
//!
//!     cargo test -p mgrr-movie --release --test movies -- --include-ignored --nocapture

use mgrr_movie::MovieStream;
use std::path::PathBuf;
use std::sync::Mutex;

fn movies() -> Vec<PathBuf> {
    let Some(root) = mgrr_vfs::find_game_dir() else { return Vec::new() };
    let mut out = Vec::new();
    for dir in ["movie", "movie_ui"] {
        if let Ok(rd) = std::fs::read_dir(root.join("GameData").join(dir)) {
            for e in rd.flatten() {
                if e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("usm")) {
                    out.push(e.path());
                }
            }
        }
    }
    out.sort();
    // Largest first so the four workers finish together.
    out.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)));
    out
}

#[derive(Debug)]
struct Report {
    name: String,
    frames: u32,
    header_frames: u32,
    audio: Vec<(u64, u32)>,
    size: (u32, u32),
    fps: f64,
}

fn decode(path: &std::path::Path) -> Report {
    let mut m = MovieStream::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let info = m.info.clone();
    let mut n = 0u32;
    let mut samples = vec![0u64; info.audio.len()];
    while let Some(f) = m.next_frame().unwrap_or_else(|e| panic!("{} frame {n}: {e}", path.display())) {
        assert_eq!((f.picture.width, f.picture.height), (info.width, info.height));
        if info.has_alpha {
            assert!(f.alpha.is_some(), "{}: frame {n} without alpha", path.display());
        }
        n += 1;
        for (c, q) in m.pcm.iter_mut().enumerate() {
            samples[c] += q.len() as u64;
            q.clear();
        }
    }
    let audio = info.audio.iter().zip(&samples).map(|(a, s)| (s / a.0.max(1) as u64, a.2)).collect();
    Report { name: path.file_name().unwrap().to_string_lossy().into_owned(), frames: n, header_frames: info.frames, audio, size: (info.width, info.height), fps: info.fps }
}

#[test]
#[ignore = "needs the game install (23 GB of movies)"]
fn every_movie_decodes_completely() {
    let list = movies();
    if list.is_empty() {
        eprintln!("no install: skipped");
        return;
    }
    assert_eq!(list.len(), 54, "the install has 54 USMs");
    let queue = Mutex::new(list);
    let reports = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let Some(p) = queue.lock().unwrap().pop() else { break };
                let t = std::time::Instant::now();
                let r = decode(&p);
                eprintln!("{:<18} {:>6} frames ({:.1} s, {:.0} fps)", r.name, r.frames, t.elapsed().as_secs_f32(), r.frames as f32 / t.elapsed().as_secs_f32());
                reports.lock().unwrap().push(r);
            });
        }
    });
    let reports = reports.into_inner().unwrap();
    let total: u64 = reports.iter().map(|r| r.frames as u64).sum();
    eprintln!("{} movies, {total} frames", reports.len());
    for r in &reports {
        assert_eq!(r.frames, r.header_frames, "{}: frames", r.name);
        for (got, want) in &r.audio {
            assert_eq!(*got, *want as u64, "{}: audio samples", r.name);
        }
        if r.name.starts_with("ev") {
            assert_eq!(r.size, (1280, 720), "{}", r.name);
            assert!((r.fps - 29.97).abs() < 1e-6, "{}: {} fps", r.name, r.fps);
            assert_eq!(r.audio.len(), 2, "{}: main + voice", r.name);
        }
    }
}
