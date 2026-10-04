//! Hand-assembled token streams (no game data): parsing, disassembly and
//! WGSL validation of the translation.

use mgrr_d3d9::bytecode::{Opcode, RegType, Stage};
use mgrr_d3d9::wgsl::translate_standalone;
use mgrr_d3d9::Shader;

const PS_3_0: u32 = 0xFFFF_0300;
const VS_3_0: u32 = 0xFFFE_0300;
const END: u32 = 0x0000_FFFF;

fn ins(op: u32, len: u32) -> u32 {
    op | (len << 24)
}

/// Destination token: register type, number, write mask.
fn dst(kind: u32, num: u32, mask: u32) -> u32 {
    0x8000_0000 | ((kind & 7) << 28) | ((kind & 0x18) << 8) | (mask << 16) | num
}

/// Source token with identity swizzle.
fn src(kind: u32, num: u32) -> u32 {
    0x8000_0000 | ((kind & 7) << 28) | ((kind & 0x18) << 8) | (0xE4 << 16) | num
}

fn src_mod(kind: u32, num: u32, swizzle: u32, modifier: u32) -> u32 {
    0x8000_0000 | ((kind & 7) << 28) | ((kind & 0x18) << 8) | (swizzle << 16) | (modifier << 24) | num
}

fn bytes(tokens: &[u32]) -> Vec<u8> {
    tokens.iter().flat_map(|t| t.to_le_bytes()).collect()
}

fn validate(src: &str) {
    let module = naga::front::wgsl::parse_str(src).unwrap_or_else(|e| panic!("{}\n{src}", e.emit_to_string(src)));
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}\n{src}", e.emit_to_string(src)));
}

#[test]
fn pixel_shader_roundtrip() {
    // ps_3_0
    // def c0, 0.5, 1, 0, -1
    // dcl_texcoord v0.xy
    // dcl_2d s0
    // texld r0, v0, s0
    // rcp r1.x, -c0.x
    // cmp r0.w, r0.w, c0.y, c0.z
    // mul_sat oC0, r0, r1.x
    let tokens = [
        PS_3_0,
        ins(81, 5),
        dst(2, 0, 0xF),
        0.5f32.to_bits(),
        1.0f32.to_bits(),
        0,
        (-1.0f32).to_bits(),
        ins(31, 2),
        0x8000_0005,
        dst(1, 0, 0x3),
        ins(31, 2),
        0x9000_0000,
        dst(10, 0, 0xF),
        ins(66, 3),
        dst(0, 0, 0xF),
        src(1, 0),
        src(10, 0),
        ins(6, 2),
        dst(0, 1, 0x1),
        src_mod(2, 0, 0x00, 1),
        ins(88, 4),
        dst(0, 0, 0x8),
        src_mod(2 - 2, 0, 0xFF, 0),
        src_mod(2, 0, 0x55, 0),
        src_mod(2, 0, 0xAA, 0),
        ins(5, 3),
        dst(8, 0, 0xF) | (1 << 20),
        src(0, 0),
        src_mod(0, 1, 0x00, 0),
        END,
    ];
    let sh = Shader::parse(&bytes(&tokens)).unwrap();
    assert_eq!(sh.stage, Stage::Pixel);
    assert_eq!(sh.instructions.len(), 7);
    assert_eq!(sh.instructions[3].opcode, Opcode::Tex);
    assert_eq!(sh.instructions[6].dst.unwrap().reg.kind, RegType::ColorOut);
    assert!(sh.instructions[6].dst.unwrap().saturate);
    let text = mgrr_d3d9::disasm::disassemble(&sh);
    assert!(text.contains("rcp r1.x, -c0.x"), "{text}");
    assert!(text.contains("mul_sat oC0, r0, r1.x"), "{text}");
    let wgsl = translate_standalone(&sh).unwrap();
    assert!(wgsl.contains("d3d_rcp"));
    validate(&wgsl);
}

#[test]
fn vertex_shader_relative_addressing() {
    // vs_3_0
    // dcl_position v0
    // dcl_blendindices v1
    // dcl_position o0
    // mova a0.x, v1.x
    // dp4 o0.x, v0, c[a0.x + 40]
    // mov o0.yzw, v0
    let rel_src = 0x8000_0000 | (2 << 28) | (1 << 13) | (0xE4 << 16) | 40;
    let addr_tok = 0x8000_0000 | (3 << 28); // a0.x
    let tokens = [
        VS_3_0,
        ins(31, 2),
        0x8000_0000,
        dst(1, 0, 0xF),
        ins(31, 2),
        0x8000_0002,
        dst(1, 1, 0xF),
        ins(31, 2),
        0x8000_0000,
        dst(6, 0, 0xF),
        ins(46, 2),
        dst(3, 0, 0x1),
        src_mod(1, 1, 0x00, 0),
        ins(9, 4),
        dst(6, 0, 0x1),
        src(1, 0),
        rel_src,
        addr_tok,
        ins(1, 2),
        dst(6, 0, 0xE),
        src(1, 0),
        END,
    ];
    let sh = Shader::parse(&bytes(&tokens)).unwrap();
    assert_eq!(sh.stage, Stage::Vertex);
    let dp4 = &sh.instructions[4];
    assert_eq!(dp4.opcode, Opcode::Dp4);
    assert!(dp4.src[1].rel.is_some());
    let text = mgrr_d3d9::disasm::disassemble(&sh);
    assert!(text.contains("c[a0.x + 40]"), "{text}");
    let wgsl = translate_standalone(&sh).unwrap();
    assert!(wgsl.contains("vs_crel"));
    validate(&wgsl);
}

#[test]
fn rejects_garbage() {
    assert!(Shader::parse(&[1, 2, 3]).is_err());
    assert!(Shader::parse(&bytes(&[0x1234_5678, END])).is_err());
    // Truncated instruction.
    assert!(Shader::parse(&bytes(&[PS_3_0, ins(2, 3), dst(0, 0, 0xF)])).is_err());
}
