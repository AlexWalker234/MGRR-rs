//! File formats used by METAL GEAR RISING: REVENGEANCE (PC, Steam build).
//!
//! Every parser here works on byte slices and never touches the filesystem;
//! mounting the Steam install is `mgrr-vfs`'s job.

pub mod bnk;
pub mod bxm;
pub mod cpk;
pub mod crilayla;
pub mod dat;
pub mod dds;
pub mod eff;
pub mod est;
pub mod ly2;
pub mod mot;
pub mod scr;
pub mod sfs;
pub mod utf;
pub mod wai;
pub mod wem;
pub mod wmb;
pub mod wta;

mod error;

pub use error::{Error, Result};
