//! File formats used by METAL GEAR RISING: REVENGEANCE (PC, Steam build).
//!
//! Every parser here works on byte slices and never touches the filesystem;
//! mounting the Steam install is `mgrr-vfs`'s job.

pub mod battle_param;
pub mod bnk;
pub mod bxm;
pub mod cpk;
pub mod crilayla;
pub mod dat;
pub mod dat_query;
pub mod dds;
pub mod eff;
pub mod est;
pub mod evn;
pub mod hkx;
pub mod ly2;
pub mod mcd;
pub mod mot;
pub mod rad;
pub mod scr;
pub mod sfs;
pub mod shadersign;
pub mod trg;
pub mod uid;
pub mod usm;
pub mod utf;
pub mod uvd;
pub mod wai;
pub mod wem;
pub mod wmb;
pub mod wta;

mod error;

pub use error::{Error, Result};
