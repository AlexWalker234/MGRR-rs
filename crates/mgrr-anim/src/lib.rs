//! Skeletal animation for MGR:R models: skeletons built from WMB4 bones,
//! MOT motion sampling, cross-fade blending, and skinning matrices for the
//! renderer. Pure CPU logic (no GPU, no I/O). Overview: `docs/anim.md`.
//!
//! Conventions (checked against pl0100 + pl0010 motions, see docs):
//! * a bone's local transform is `T * R * S` relative to its parent, with
//!   `T` the bind offset from the WMB unless the motion animates it;
//! * rotations are euler angles in radians applied X first, then Y, then Z
//!   (`R = Rz * Ry * Rx`, column vectors);
//! * the bind pose is translation-only (WMB4 stores no bind rotations), so
//!   the inverse bind matrix of a bone is a translation by `-bind_world`.

pub mod attach;
pub mod motion;
pub mod pose;
pub mod skeleton;

pub use attach::{AttachedPart, BoneLink};
pub use motion::{channel_bits, AnimPlayer, Motion, FRAMES_PER_SECOND};
pub use pose::{euler_to_quat, BoneTransform, Pose};
pub use skeleton::{Skeleton, SkeletonBone};
