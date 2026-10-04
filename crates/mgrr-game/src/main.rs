//! `mgrr`: METAL GEAR RISING: REVENGEANCE as a Bevy app (see `docs/game.md`).

fn main() -> std::process::ExitCode {
    match mgrr_game::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            std::process::ExitCode::FAILURE
        }
    }
}
