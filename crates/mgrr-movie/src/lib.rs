//! Movies of METAL GEAR RISING: REVENGEANCE: CRI Sofdec2 `.usm` files
//! (`GameData/movie/ev*.usm` cutscenes, `movie_ui/Title_Alpha*.usm` title
//! logo) decoded in pure Rust (`docs/movies.md`, `docs/formats/usm.md`,
//! `docs/formats/adx.md`).
//!
//! * [`mpeg1`]: MPEG-1 video (the `@SFV` colour and `@ALP` alpha streams);
//! * [`adx`]: CRI ADX 4-bit ADPCM audio (the `@SFA` channels);
//! * [`stream`]: chunk-by-chunk demux + decode from disk;
//! * [`mix`]: the movie's audio channels to stereo;
//! * [`alpha`]: colour + alpha pictures merged to RGBA (the title logo).
//!
//! The original plays them with CRI Mana 1.57d (statically linked,
//! `0x012DF280`..); no game data or decoder output lives in this crate.

pub mod adx;
pub mod alpha;
pub mod bits;
pub mod mix;
pub mod mpeg1;
pub mod stream;
mod vlc;

pub use mpeg1::{Decoder, Picture};
pub use stream::{MovieError, MovieInfo, MovieStream, VideoFrame};
