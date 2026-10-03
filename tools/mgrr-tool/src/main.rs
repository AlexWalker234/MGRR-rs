use anyhow::Result;
use clap::{Parser, Subcommand};
use mgrr_formats::dat::Dat;
use mgrr_vfs::Vfs;
use std::path::PathBuf;

#[derive(Parser)]
#[command(about = "Inspect the retail MGR:R install. Extracted files stay on this PC.")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List every file in the mounted CPKs (optionally filtered by substring).
    Ls { filter: Option<String> },
    /// Print summary counts per extension.
    Stats,
    /// Extract a file from the VFS to a local path.
    Extract { path: String, out: PathBuf },
    /// List the members of a DAT/DTT container inside the VFS.
    Dat { path: String },
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let cli = Cli::parse();
    let vfs = Vfs::open_default()?;
    match cli.cmd {
        Cmd::Ls { filter } => {
            for (p, a, e) in vfs.files() {
                if filter.as_deref().is_none_or(|f| p.contains(f)) {
                    println!(
                        "{p}\t{}\t{}{}",
                        e.extract_size,
                        a.file_name().unwrap().to_string_lossy(),
                        if e.is_compressed() { "\tz" } else { "" }
                    );
                }
            }
        }
        Cmd::Stats => {
            let mut m = std::collections::BTreeMap::<String, (usize, u64)>::new();
            for (p, _, e) in vfs.files() {
                let ext = p.rsplit_once('.').map(|x| x.1).unwrap_or("").to_string();
                let s = m.entry(ext).or_default();
                s.0 += 1;
                s.1 += e.extract_size;
            }
            for (k, (n, sz)) in m {
                println!("{k:>8} {n:>6} files {:>10} KiB", sz / 1024);
            }
        }
        Cmd::Extract { path, out } => {
            let d = vfs.read(&path)?;
            std::fs::write(&out, &d)?;
            println!("wrote {} bytes to {}", d.len(), out.display());
        }
        Cmd::Dat { path } => {
            let d = vfs.read(&path)?;
            let dat = Dat::parse(&d)?;
            for e in &dat.entries {
                println!("{:<32} {:>10} @ {:#x}", e.name, e.size, e.offset);
            }
        }
    }
    Ok(())
}
