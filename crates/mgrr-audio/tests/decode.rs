//! Decoding tests over the retail install (`#[ignore]`d; run with
//! `cargo test -p mgrr-audio -- --include-ignored`). WAVs for listening go to
//! `re/wav/` (git-ignored).

use mgrr_audio::codebook::CodebookLibrary;
use mgrr_audio::decode::decode_wem;
use mgrr_audio::wav::write_wav;
use mgrr_formats::bnk::Bank;
use mgrr_formats::dat::Dat;
use mgrr_formats::wem::Wem;
use mgrr_vfs::Vfs;
use std::path::PathBuf;

fn setup() -> (Vfs, CodebookLibrary) {
    let vfs = Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
    let cb = CodebookLibrary::from_install(&vfs.root).expect("codebooks from exe");
    (vfs, cb)
}

fn out_dir() -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../re/wav");
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[derive(Default, Debug)]
struct Stats {
    total: usize,
    ok: usize,
    length_match: usize,
    /// Prefetch heads (truncated data chunk): length cannot match.
    prefetch: usize,
    audible: usize,
    clipped: usize,
    failures: Vec<String>,
}

impl Stats {
    fn check(&mut self, label: &str, file: &[u8], cb: &CodebookLibrary, wav: Option<PathBuf>) {
        self.total += 1;
        let w = Wem::parse(file).unwrap();
        match decode_wem(file, Some(cb)) {
            Ok(p) => {
                self.ok += 1;
                if w.truncated {
                    self.prefetch += 1;
                } else if p.frames() as u64 == w.declared_samples() {
                    self.length_match += 1;
                } else if self.failures.len() < 40 {
                    self.failures.push(format!("{label}: {} frames, header says {}", p.frames(), w.declared_samples()));
                }
                if p.rms() > 1e-4 {
                    self.audible += 1;
                }
                if p.peak() > 1.5 {
                    self.clipped += 1;
                }
                if let Some(path) = wav {
                    write_wav(&path, p.sample_rate, p.channels, &p.samples).unwrap();
                    eprintln!("{} {:.2}s rms {:.4} peak {:.3}", path.display(), p.duration_secs(), p.rms(), p.peak());
                }
            }
            Err(e) => self.failures.push(format!("{label}: {e}")),
        }
    }
}

#[test]
#[ignore = "needs the retail game install"]
fn codebooks_from_exe() {
    let (_, cb) = setup();
    assert_eq!(cb.len(), 598);
}

#[test]
#[ignore = "needs the retail game install"]
fn decode_pl0010_bank() {
    let (vfs, cb) = setup();
    let d = vfs.read("pl/pl0010.dat").unwrap();
    let dat = Dat::parse(&d).unwrap();
    let bank = Bank::parse(dat.get("pl0010.bnk").unwrap()).unwrap();
    let mut s = Stats::default();
    let out = out_dir();
    for (i, m) in bank.media.iter().enumerate() {
        let wav = (i < 6).then(|| out.join(format!("pl0010_{}.wav", m.id)));
        s.check(&format!("pl0010/{}", m.id), bank.media_entry(m).unwrap(), &cb, wav);
    }
    for f in &s.failures {
        eprintln!("FAIL {f}");
    }
    eprintln!("{s:?}");
    assert_eq!(s.ok, s.total);
    assert_eq!(s.length_match, s.total);
    assert!(s.audible * 10 >= s.total * 9);
}

/// Every wem in the install: all bank media + all streamed files.
#[test]
#[ignore = "needs the retail game install (slow: decodes ~17k files)"]
fn decode_everything() {
    let (vfs, cb) = setup();
    let mut s = Stats::default();
    let paths: Vec<String> = vfs.files().map(|f| f.0.to_string()).filter(|p| p.ends_with(".dat")).collect();
    let mut banks: Vec<(String, Vec<u8>)> = Vec::new();
    for p in &paths {
        let Ok(b) = vfs.read(p) else { continue };
        let Ok(dat) = Dat::parse(&b) else { continue };
        for e in &dat.entries {
            if e.name.ends_with(".bnk") {
                banks.push((format!("{p}/{}", e.name), dat.bytes(e).unwrap().to_vec()));
            }
        }
    }
    for f in ["Init.bnk", "InitDLC3.bnk", "bgm/BGM.bnk", "bgm/BGM_DLC2.bnk", "bgm/BGM_DLC3.bnk"] {
        banks.push((f.into(), vfs.read_any(&format!("sound/{f}")).unwrap()));
    }
    for (p, b) in &banks {
        let bank = Bank::parse(b).unwrap();
        for m in &bank.media {
            s.check(&format!("{p}/{}", m.id), bank.media_entry(m).unwrap(), &cb, None);
        }
    }
    let embedded = (s.ok, s.total);
    for c in [
        "stream.cpk",
        "streamEnglish(US).cpk",
        "stream_dlc1.cpk",
        "stream_dlc1English(US).cpk",
        "stream_dlc2.cpk",
        "stream_dlc2English(US).cpk",
        "stream_dlc3.cpk",
        "stream_dlc3English(US).cpk",
    ] {
        let cpk = vfs.open_loose_cpk(&format!("sound/{c}")).unwrap();
        for e in &cpk.cpk.entries {
            s.check(&e.path, &cpk.read_entry(e).unwrap(), &cb, None);
        }
    }
    for f in &s.failures {
        eprintln!("FAIL {f}");
    }
    eprintln!(
        "embedded {}/{}; all {}/{} decoded, {} length match + {} prefetch heads, {} audible (rms > 1e-4), {} peak > 1.5",
        embedded.0, embedded.1, s.ok, s.total, s.length_match, s.prefetch, s.audible, s.clipped
    );
    assert!(s.ok * 1000 >= s.total * 999, "{} failures", s.total - s.ok);
    assert_eq!(s.length_match + s.prefetch, s.ok);
}
