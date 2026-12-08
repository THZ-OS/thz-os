//! Clean-room `no_std` x86 / x86_64 instruction disassembler.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisasmLine {
    pub addr: u64,
    pub bytes_hex: String,
    pub mnemonic: String,
    pub operands: String,
    pub branch_target: Option<u64>,
}

const REGS64: [&str; 16] = [
    "rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi",
    "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15",
];
const REGS32: [&str; 16] = [
    "eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi",
    "r8d", "r9d", "r10d", "r11d", "r12d", "r13d", "r14d", "r15d",
];
const REGS8: [&str; 16] = [
    "al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil",
    "r8b", "r9b", "r10b", "r11b", "r12b", "r13b", "r14b", "r15b",
];
const JCC_NAMES: [&str; 16] = [
    "jo", "jno", "jb", "jae", "je", "jne", "jbe", "ja",
    "js", "jns", "jp", "jnp", "jl", "jge", "jle", "jg",
];
const GRP1_NAMES: [&str; 8] = ["add", "or", "adc", "sbb", "and", "sub", "xor", "cmp"];

fn reg_name(idx: usize, is_64_op: bool) -> &'static str {
    let i = idx & 15;
    if is_64_op { REGS64[i] } else { REGS32[i] }
}

fn read_i32_le(code: &[u8], off: usize) -> Option<i32> {
    if off + 4 > code.len() {
        return None;
    }
    Some(i32::from_le_bytes([code[off], code[off + 1], code[off + 2], code[off + 3]]))
}

fn read_u32_le(code: &[u8], off: usize) -> Option<u32> {
    if off + 4 > code.len() {
        return None;
    }
    Some(u32::from_le_bytes([code[off], code[off + 1], code[off + 2], code[off + 3]]))
}

fn read_u64_le(code: &[u8], off: usize) -> Option<u64> {
    if off + 8 > code.len() {
        return None;
    }
    Some(u64::from_le_bytes([
        code[off], code[off + 1], code[off + 2], code[off + 3],
        code[off + 4], code[off + 5], code[off + 6], code[off + 7],
    ]))
}

fn decode_modrm_rm(
    code: &[u8],
    pos: usize,
    modrm: u8,
    rex_b: bool,
    rex_x: bool,
    is_64_addr: bool,
    op_64: bool,
) -> Option<(String, usize)> {
    let md = (modrm >> 6) & 3;
    let rm = (modrm & 7) as usize | if rex_b { 8 } else { 0 };
    if md == 3 {
        return Some((reg_name(rm, op_64).to_string(), 0));
    }

    let mut extra = 0usize;
    let base_str = if (modrm & 7) == 4 {
        let sib = *code.get(pos)?;
        extra += 1;
        let base = (sib & 7) as usize | if rex_b { 8 } else { 0 };
        let index = ((sib >> 3) & 7) as usize | if rex_x { 8 } else { 0 };
        let scale = 1u8 << ((sib >> 6) & 3);
        let base_s = if md == 0 && (sib & 7) == 5 {
            let d = read_i32_le(code, pos + extra)?;
            extra += 4;
            format!("{:#x}", d)
        } else {
            reg_name(base, is_64_addr).to_string()
        };
        if (index & 7) != 4 {
            if scale > 1 {
                format!("{}+{}*{}", base_s, reg_name(index, is_64_addr), scale)
            } else {
                format!("{}+{}", base_s, reg_name(index, is_64_addr))
            }
        } else {
            base_s
        }
    } else if md == 0 && (modrm & 7) == 5 {
        let disp = read_i32_le(code, pos)?;
        extra += 4;
        if is_64_addr {
            format!("rip{:+x}", disp)
        } else {
            format!("{:#x}", disp)
        }
    } else {
        reg_name(rm, is_64_addr).to_string()
    };

    let disp_s = match md {
        1 => {
            let d = *code.get(pos + extra)? as i8;
            extra += 1;
            if d >= 0 { format!("+{:#x}", d) } else { format!("-{:#x}", -(d as i16)) }
        }
        2 => {
            let d = read_i32_le(code, pos + extra)?;
            extra += 4;
            if d >= 0 { format!("+{:#x}", d) } else { format!("-{:#x}", -(d as i64)) }
        }
        _ => String::new(),
    };

    Some((format!("[{}{}]", base_str, disp_s), extra))
}

fn fmt_bytes(slice: &[u8]) -> String {
    let mut s = String::new();
    for (i, b) in slice.iter().take(7).enumerate() {
        if i > 0 {
            s.push(' ');
        }
        s.push_str(&format!("{:02x}", b));
    }
    if slice.len() > 7 {
        s.push_str("..");
    }
    s
}

/// Disassemble up to `max_insns` x86/x86_64 instructions starting at `base_addr`.
pub fn disassemble_x86(code: &[u8], base_addr: u64, is_64: bool, max_insns: usize) -> Vec<DisasmLine> {
    let mut out = Vec::new();
    let mut pos = 0usize;

    while pos < code.len() && out.len() < max_insns {
        let start = pos;
        let addr = base_addr + start as u64;

        // Fast check for endbr64: F3 0F 1E FA
        if is_64 && code[pos..].starts_with(&[0xF3, 0x0F, 0x1E, 0xFA]) {
            pos += 4;
            out.push(DisasmLine {
                addr,
                bytes_hex: fmt_bytes(&code[start..pos]),
                mnemonic: "endbr64".into(),
                operands: String::new(),
                branch_target: None,
            });
            continue;
        }

        let mut p16 = false;
        let mut rex: Option<u8> = None;
        while pos < code.len() {
            let b = code[pos];
            if b == 0x66 {
                p16 = true;
                pos += 1;
            } else if is_64 && (0x40..=0x4F).contains(&b) {
                rex = Some(b);
                pos += 1;
            } else {
                break;
            }
        }
        let _ = p16;
        if pos >= code.len() {
            out.push(DisasmLine {
                addr,
                bytes_hex: fmt_bytes(&code[start..]),
                mnemonic: ".byte".into(),
                operands: format!("{:#04x}", code[start]),
                branch_target: None,
            });
            break;
        }

        let rex_w = rex.map(|r| (r & 0x08) != 0).unwrap_or(false);
        let rex_r = rex.map(|r| (r & 0x04) != 0).unwrap_or(false);
        let rex_x = rex.map(|r| (r & 0x02) != 0).unwrap_or(false);
        let rex_b = rex.map(|r| (r & 0x01) != 0).unwrap_or(false);
        let op_64 = is_64 && rex_w;

        let op = code[pos];
        pos += 1;

        let mut mnemonic = String::new();
        let mut operands = String::new();
        let mut branch_target = None;
        let mut ok = true;

        match op {
            0x90 => mnemonic = "nop".into(),
            0xCC => mnemonic = "int3".into(),
            0xC3 => mnemonic = "ret".into(),
            0xC9 => mnemonic = "leave".into(),
            0x50..=0x57 => {
                mnemonic = "push".into();
                let r = ((op - 0x50) as usize) | if rex_b { 8 } else { 0 };
                operands = reg_name(r, is_64).into();
            }
            0x58..=0x5F => {
                mnemonic = "pop".into();
                let r = ((op - 0x58) as usize) | if rex_b { 8 } else { 0 };
                operands = reg_name(r, is_64).into();
            }
            0xB0..=0xB7 => {
                if let Some(&imm) = code.get(pos) {
                    pos += 1;
                    let r = ((op - 0xB0) as usize) | if rex_b { 8 } else { 0 };
                    mnemonic = "mov".into();
                    operands = format!("{}, {:#x}", REGS8[r & 15], imm);
                } else {
                    ok = false;
                }
            }
            0xB8..=0xBF => {
                let r = ((op - 0xB8) as usize) | if rex_b { 8 } else { 0 };
                if op_64 {
                    if let Some(imm) = read_u64_le(code, pos) {
                        pos += 8;
                        mnemonic = "mov".into();
                        operands = format!("{}, {:#x}", reg_name(r, true), imm);
                    } else {
                        ok = false;
                    }
                } else if let Some(imm) = read_u32_le(code, pos) {
                    pos += 4;
                    mnemonic = "mov".into();
                    operands = format!("{}, {:#x}", reg_name(r, false), imm);
                } else {
                    ok = false;
                }
            }
            0xE8 | 0xE9 => {
                if let Some(rel) = read_i32_le(code, pos) {
                    pos += 4;
                    let next_pc = base_addr + pos as u64;
                    let target = (next_pc as i64 + rel as i64) as u64;
                    mnemonic = if op == 0xE8 { "call" } else { "jmp" }.into();
                    operands = format!("{:#x}", target);
                    branch_target = Some(target);
                } else {
                    ok = false;
                }
            }
            0xEB => {
                if let Some(&rel) = code.get(pos) {
                    pos += 1;
                    let next_pc = base_addr + pos as u64;
                    let target = (next_pc as i64 + (rel as i8) as i64) as u64;
                    mnemonic = "jmp".into();
                    operands = format!("{:#x}", target);
                    branch_target = Some(target);
                } else {
                    ok = false;
                }
            }
            0x70..=0x7F => {
                if let Some(&rel) = code.get(pos) {
                    pos += 1;
                    let next_pc = base_addr + pos as u64;
                    let target = (next_pc as i64 + (rel as i8) as i64) as u64;
                    mnemonic = JCC_NAMES[(op & 0x0F) as usize].into();
                    operands = format!("{:#x}", target);
                    branch_target = Some(target);
                } else {
                    ok = false;
                }
            }
            0x0F => {
                if let Some(&op2) = code.get(pos) {
                    pos += 1;
                    match op2 {
                        0x05 => mnemonic = "syscall".into(),
                        0x80..=0x8F => {
                            if let Some(rel) = read_i32_le(code, pos) {
                                pos += 4;
                                let next_pc = base_addr + pos as u64;
                                let target = (next_pc as i64 + rel as i64) as u64;
                                mnemonic = JCC_NAMES[(op2 & 0x0F) as usize].into();
                                operands = format!("{:#x}", target);
                                branch_target = Some(target);
                            } else {
                                ok = false;
                            }
                        }
                        _ => ok = false,
                    }
                } else {
                    ok = false;
                }
            }
            0x81 | 0x83 => {
                if let Some(&modrm) = code.get(pos) {
                    pos += 1;
                    let grp = ((modrm >> 3) & 7) as usize;
                    if let Some((rm_s, extra)) =
                        decode_modrm_rm(code, pos, modrm, rex_b, rex_x, is_64, op_64)
                    {
                        pos += extra;
                        if op == 0x83 {
                            if let Some(&imm) = code.get(pos) {
                                pos += 1;
                                mnemonic = GRP1_NAMES[grp].into();
                                operands = format!("{}, {:#x}", rm_s, imm as i8);
                            } else {
                                ok = false;
                            }
                        } else if let Some(imm) = read_i32_le(code, pos) {
                            pos += 4;
                            mnemonic = GRP1_NAMES[grp].into();
                            operands = format!("{}, {:#x}", rm_s, imm);
                        } else {
                            ok = false;
                        }
                    } else {
                        ok = false;
                    }
                } else {
                    ok = false;
                }
            }
            0x01 | 0x03 | 0x29 | 0x2B | 0x31 | 0x33 | 0x39 | 0x3B | 0x85 | 0x89 | 0x8B | 0x8D => {
                if let Some(&modrm) = code.get(pos) {
                    pos += 1;
                    let reg = ((modrm >> 3) & 7) as usize | if rex_r { 8 } else { 0 };
                    if let Some((rm_s, extra)) =
                        decode_modrm_rm(code, pos, modrm, rex_b, rex_x, is_64, op_64)
                    {
                        pos += extra;
                        let reg_s = reg_name(reg, op_64);
                        mnemonic = match op {
                            0x01 | 0x03 => "add",
                            0x29 | 0x2B => "sub",
                            0x31 | 0x33 => "xor",
                            0x39 | 0x3B => "cmp",
                            0x85 => "test",
                            0x89 | 0x8B => "mov",
                            0x8D => "lea",
                            _ => "op",
                        }
                        .into();
                        let reg_is_dst = matches!(op, 0x03 | 0x2B | 0x33 | 0x3B | 0x8B | 0x8D);
                        operands = if reg_is_dst {
                            format!("{}, {}", reg_s, rm_s)
                        } else {
                            format!("{}, {}", rm_s, reg_s)
                        };
                    } else {
                        ok = false;
                    }
                } else {
                    ok = false;
                }
            }
            0xFF => {
                if let Some(&modrm) = code.get(pos) {
                    pos += 1;
                    let grp = (modrm >> 3) & 7;
                    if let Some((rm_s, extra)) =
                        decode_modrm_rm(code, pos, modrm, rex_b, rex_x, is_64, is_64)
                    {
                        pos += extra;
                        mnemonic = match grp {
                            2 => "call",
                            4 => "jmp",
                            6 => "push",
                            _ => "grp5",
                        }
                        .into();
                        operands = rm_s;
                    } else {
                        ok = false;
                    }
                } else {
                    ok = false;
                }
            }
            _ => ok = false,
        }

        if !ok {
            pos = start + 1;
            out.push(DisasmLine {
                addr,
                bytes_hex: format!("{:02x}", code[start]),
                mnemonic: ".byte".into(),
                operands: format!("{:#04x}", code[start]),
                branch_target: None,
            });
        } else {
            out.push(DisasmLine {
                addr,
                bytes_hex: fmt_bytes(&code[start..pos]),
                mnemonic,
                operands,
                branch_target,
            });
        }
    }

    out
}
