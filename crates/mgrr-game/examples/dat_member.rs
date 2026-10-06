//! Writes one member of a DAT to a file (for inspecting game data); `-` as
//! the output prints a BXM as text.
//!
//! ```text
//! cargo run --release -p mgrr-game --example dat_member -- pha/pa15.dat pa15_path00.bin out.bin
//! ```

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let vfs = mgrr_vfs::Vfs::open_default()?;
    let bytes = vfs.read(&a[1])?;
    let dat = mgrr_formats::dat::Dat::parse(&bytes)?;
    let e = dat.entries.iter().find(|e| e.name == a[2]).ok_or_else(|| anyhow::anyhow!("no member {}", a[2]))?;
    let bytes = dat.bytes(e).unwrap();
    if a.get(3).is_some_and(|o| o == "-") {
        // A BXM as text.
        print!("{}", mgrr_formats::bxm::Bxm::parse(bytes)?.to_text());
    } else {
        std::fs::write(&a[3], bytes)?;
    }
    Ok(())
}
