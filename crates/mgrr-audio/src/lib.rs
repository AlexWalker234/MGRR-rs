//! Sound playback for MGRR-rs: Wwise wem decoding, event → action → sound
//! resolution, randomisation, 3D attenuation/panning and a software mixer.
//!
//! The original game links the Audiokinetic Wwise 2012 runtime. This crate
//! re-implements the parts of it the game's banks use (see `docs/audio.md`):
//!
//! * `decode`: PCM, Wwise IMA ADPCM, Wwise Vorbis (packets rebuilt as
//!   ww2ogg does, decoded with lewton; codebooks read from the user's exe).
//! * `names`: FNV-1 ids and the `Debug/sound` cue lists.
//! * `engine`: banks, events, containers, voices, 60 Hz game ticks, mixer.
//! * `bgm`: the game's BGM director (phase-start events, stealth/battle status).
//! * `music`: interactive music (switches, playlists, segments, state layers).
//! * `stream`: PCM pushed by the game (movie audio) mixed into a bus.
//! * `device` (feature `device`): real-time output through cpal.

pub mod bgm;
pub mod bits;
pub mod bus;
pub mod codebook;
pub mod decode;
#[cfg(feature = "device")]
pub mod device;
pub mod engine;
pub mod music;
pub mod names;
pub mod stream;
pub mod wav;

pub use engine::{GameObject, Listener, SoundEngine, FRAMES_PER_TICK, OUTPUT_RATE};
pub use names::{fnv1_32, Names};

#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("corrupt audio data: {0}")]
    Corrupt(&'static str),
    #[error("unsupported: {0}")]
    Unsupported(String),
    #[error("Vorbis codebooks: {0}")]
    Codebooks(String),
    #[error("vorbis decode: {0}")]
    Vorbis(String),
    #[error(transparent)]
    Format(#[from] mgrr_formats::Error),
    #[error(transparent)]
    Vfs(#[from] mgrr_vfs::VfsError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, AudioError>;
