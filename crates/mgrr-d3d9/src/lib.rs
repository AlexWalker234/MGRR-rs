//! Direct3D 9 shader bytecode: parser, constant table, disassembler and a
//! translator to WGSL.
//!
//! MGR:R ships its shaders compiled (`GameData/shader.dat`, `shader2.dat`,
//! `shadereff.dat`: DATs of `vs_3_0` `.vso` / `ps_3_0` `.pso` members). The
//! game crate translates them at load time from the user's install; nothing
//! generated from them is stored in the repository. Pure Rust, no I/O.
//! See `docs/shaders.md`.

pub mod bytecode;
pub mod ctab;
pub mod disasm;
pub mod wgsl;

pub use bytecode::{Instruction, Opcode, Shader, Stage};
pub use ctab::ConstantTable;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("shader truncated at token {0}")]
    Truncated(usize),
    #[error("not a D3D9 shader version token: {0:#010x}")]
    BadVersion(u32),
    #[error("unknown opcode {0} at token {1}")]
    UnknownOpcode(u16, usize),
    #[error("instruction at token {at}: length field {expected}, parsed {got} tokens")]
    LengthMismatch { at: usize, expected: usize, got: usize },
    #[error("bad CTAB constant table")]
    BadCtab,
    #[error("unsupported: {0}")]
    Unsupported(String),
}

pub type Result<T> = std::result::Result<T, Error>;
