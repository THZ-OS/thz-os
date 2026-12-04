//! Multi-format binary parser (`ELF32/64`, `PE32/PE32+`, `WASM`, `XEX2`, `Raw`).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use thz_win32::{parse_pe, PeMachine};

use crate::entropy::{is_packed_suspect, shannon_entropy};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryFormat {
    Elf64,
    Elf32,
    Pe32,
    Pe64,
    Wasm,
    Xex2,
    Raw,
}

impl BinaryFormat {
    pub fn name(self) -> &'static str {
        match self {
            Self::Elf64 => "ELF64",
            Self::Elf32 => "ELF32",
            Self::Pe32 => "PE32",
            Self::Pe64 => "PE32+",
            Self::Wasm => "WASM",
            Self::Xex2 => "XEX2",
            Self::Raw => "RAW",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SectionInfo {
    pub name: String,
    pub vaddr: u64,
    pub file_offset: usize,
    pub size: usize,
    pub flags: String,
    pub entropy: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SymbolInfo {
    pub name: String,
    pub addr: u64,
    pub kind: &'static str,
}

#[derive(Clone, Debug)]
pub struct BinaryReport {
    pub format: BinaryFormat,
    pub arch: &'static str,
    pub bits: u8,
    pub endian: &'static str,
    pub entry_point: u64,
    pub sections: Vec<SectionInfo>,
    pub imports: Vec<String>,
    pub exports: Vec<SymbolInfo>,
    pub code_offset: usize,
    pub code_size: usize,
    pub overall_entropy: f64,
    pub packed_suspect: bool,
}

fn r16(d: &[u8], o: usize, le: bool) -> u16 {
    if o + 2 > d.len() {
        return 0;
    }
    let b = [d[o], d[o + 1]];
    if le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) }
}

fn r32(d: &[u8], o: usize, le: bool) -> u32 {
    if o + 4 > d.len() {
        return 0;
    }
    let b = [d[o], d[o + 1], d[o + 2], d[o + 3]];
    if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) }
}

fn r64(d: &[u8], o: usize, le: bool) -> u64 {
    if o + 8 > d.len() {
        return 0;
    }
    let b = [d[o], d[o + 1], d[o + 2], d[o + 3], d[o + 4], d[o + 5], d[o + 6], d[o + 7]];
    if le { u64::from_le_bytes(b) } else { u64::from_be_bytes(b) }
}

fn read_cstr(d: &[u8], off: usize) -> String {
    if off >= d.len() {
        return String::new();
    }
    let end = d[off..].iter().position(|&b| b == 0).unwrap_or(d.len() - off);
    String::from_utf8_lossy(&d[off..off + end]).to_string()
}

fn read_leb_u32(d: &[u8], pos: &mut usize) -> Option<u32> {
    let mut res = 0u32;
    let mut shift = 0u32;
    while *pos < d.len() && shift < 35 {
        let b = d[*pos];
        *pos += 1;
        res |= ((b & 0x7F) as u32) << shift;
        if (b & 0x80) == 0 {
            return Some(res);
        }
        shift += 7;
    }
    None
}

pub fn analyze_binary(data: &[u8]) -> BinaryReport {
    let overall_entropy = shannon_entropy(data);
    let packed_suspect = is_packed_suspect(overall_entropy);

    if data.starts_with(b"\x7FELF") && data.len() >= 52 {
        return parse_elf(data, overall_entropy, packed_suspect);
    }
    if data.starts_with(b"MZ") && data.len() >= 64 {
        let lfanew = r32(data, 0x3C, true) as usize;
        if lfanew + 24 <= data.len() && &data[lfanew..lfanew + 4] == b"PE\0\0" {
            return parse_pe_report(data, lfanew, overall_entropy, packed_suspect);
        }
    }
    if data.starts_with(b"\0asm\x01\0\0\0") {
        return parse_wasm_report(data, overall_entropy, packed_suspect);
    }
    if data.starts_with(b"XEX2") && data.len() >= 24 {
        return parse_xex2_report(data, overall_entropy, packed_suspect);
    }

    BinaryReport {
        format: BinaryFormat::Raw,
        arch: "unknown",
        bits: 64,
        endian: "little",
        entry_point: 0,
        sections: vec![SectionInfo {
            name: "raw".into(),
            vaddr: 0,
            file_offset: 0,
            size: data.len(),
            flags: "R".into(),
            entropy: overall_entropy,
        }],
        imports: Vec::new(),
        exports: Vec::new(),
        code_offset: 0,
        code_size: data.len(),
        overall_entropy,
        packed_suspect,
    }
}

fn parse_elf(d: &[u8], overall_entropy: f64, packed_suspect: bool) -> BinaryReport {
    let is_64 = d[4] == 2;
    let le = d[5] != 2;
    let mach = r16(d, 18, le);
    let arch = match mach {
        0x03 => "i386",
        0x3E => "x86_64",
        0x28 => "arm",
        0xB7 => "aarch64",
        0x14 | 0x15 => "powerpc",
        _ => "unknown",
    };
    let (entry, shoff, shentsize, shnum, shstrndx) = if is_64 && d.len() >= 64 {
        (
            r64(d, 24, le),
            r64(d, 40, le) as usize,
            r16(d, 58, le) as usize,
            r16(d, 60, le) as usize,
            r16(d, 62, le) as usize,
        )
    } else {
        (
            r32(d, 24, le) as u64,
            r32(d, 32, le) as usize,
            r16(d, 46, le) as usize,
            r16(d, 48, le) as usize,
            r16(d, 50, le) as usize,
        )
    };

    let mut shstr_off = 0usize;
    if shoff > 0 && shentsize >= 40 && shstrndx < shnum {
        let s = shoff + shstrndx * shentsize;
        if s + shentsize <= d.len() {
            shstr_off = if is_64 {
                r64(d, s + 24, le) as usize
            } else {
                r32(d, s + 16, le) as usize
            };
        }
    }

    let mut sections = Vec::new();
    let mut code_offset = 0usize;
    let mut code_size = 0usize;

    if shoff > 0 && shentsize >= 40 {
        for i in 0..shnum.min(64) {
            let s = shoff + i * shentsize;
            if s + shentsize > d.len() {
                break;
            }
            let name_idx = r32(d, s, le) as usize;
            let (flags_val, vaddr, foff, size) = if is_64 {
                (
                    r64(d, s + 8, le),
                    r64(d, s + 16, le),
                    r64(d, s + 24, le) as usize,
                    r64(d, s + 32, le) as usize,
                )
            } else {
                (
                    r32(d, s + 8, le) as u64,
                    r32(d, s + 12, le) as u64,
                    r32(d, s + 16, le) as usize,
                    r32(d, s + 20, le) as usize,
                )
            };
            let name = if shstr_off > 0 && shstr_off + name_idx < d.len() {
                read_cstr(d, shstr_off + name_idx)
            } else {
                format!("sec_{}", i)
            };
            if name.is_empty() && size == 0 {
                continue;
            }
            let end = foff.saturating_add(size).min(d.len());
            let ent = if foff < end { shannon_entropy(&d[foff..end]) } else { 0.0 };
            let mut f = String::from("R");
            if (flags_val & 1) != 0 { f.push('W'); }
            if (flags_val & 4) != 0 { f.push('X'); }
            if name == ".text" || (code_size == 0 && (flags_val & 4) != 0) {
                code_offset = foff;
                code_size = end.saturating_sub(foff);
            }
            sections.push(SectionInfo {
                name,
                vaddr,
                file_offset: foff,
                size,
                flags: f,
                entropy: ent,
            });
        }
    }

    BinaryReport {
        format: if is_64 { BinaryFormat::Elf64 } else { BinaryFormat::Elf32 },
        arch,
        bits: if is_64 { 64 } else { 32 },
        endian: if le { "little" } else { "big" },
        entry_point: entry,
        sections,
        imports: Vec::new(),
        exports: Vec::new(),
        code_offset,
        code_size,
        overall_entropy,
        packed_suspect,
    }
}

fn parse_pe_report(
    d: &[u8],
    lfanew: usize,
    overall_entropy: f64,
    packed_suspect: bool,
) -> BinaryReport {
    let pe_opt = parse_pe(d).ok();
    let num_sec = r16(d, lfanew + 6, true) as usize;
    let opt_sz = r16(d, lfanew + 20, true) as usize;
    let opt_off = lfanew + 24;
    let magic = r16(d, opt_off, true);
    let is_64 = magic == 0x020B;
    let image_base = if is_64 {
        r64(d, opt_off + 24, true)
    } else {
        r32(d, opt_off + 28, true) as u64
    };
    let entry_rva = r32(d, opt_off + 16, true) as u64;

    let sec_off = opt_off + opt_sz;
    let mut sections = Vec::new();
    let mut code_offset = 0usize;
    let mut code_size = 0usize;
    for i in 0..num_sec.min(32) {
        let s = sec_off + i * 40;
        if s + 40 > d.len() {
            break;
        }
        let raw_name = &d[s..s + 8];
        let end_n = raw_name.iter().position(|&b| b == 0).unwrap_or(8);
        let name = String::from_utf8_lossy(&raw_name[..end_n]).to_string();
        let vsize = r32(d, s + 8, true) as usize;
        let vaddr = image_base + r32(d, s + 12, true) as u64;
        let raw_sz = r32(d, s + 16, true) as usize;
        let raw_ptr = r32(d, s + 20, true) as usize;
        let chars = r32(d, s + 36, true);
        let end = raw_ptr.saturating_add(raw_sz).min(d.len());
        let ent = if raw_ptr < end { shannon_entropy(&d[raw_ptr..end]) } else { 0.0 };
        let mut f = String::new();
        if (chars & 0x4000_0000) != 0 { f.push('R'); }
        if (chars & 0x8000_0000) != 0 { f.push('W'); }
        if (chars & 0x2000_0000) != 0 { f.push('X'); }
        if name == ".text" || (code_size == 0 && (chars & 0x2000_0000) != 0) {
            code_offset = raw_ptr;
            code_size = end.saturating_sub(raw_ptr);
        }
        sections.push(SectionInfo {
            name,
            vaddr,
            file_offset: raw_ptr,
            size: raw_sz.max(vsize),
            flags: if f.is_empty() { "R".into() } else { f },
            entropy: ent,
        });
    }

    let imports = pe_opt.as_ref().map(|p| p.imported_dlls.clone()).unwrap_or_default();
    let arch = pe_opt
        .as_ref()
        .map(|p| match p.machine {
            PeMachine::I386 => "i386",
            PeMachine::Amd64 => "x86_64",
            _ => "x86",
        })
        .unwrap_or("x86");
    BinaryReport {
        format: if is_64 { BinaryFormat::Pe64 } else { BinaryFormat::Pe32 },
        arch,
        bits: if is_64 { 64 } else { 32 },
        endian: "little",
        entry_point: image_base + entry_rva,
        sections,
        imports,
        exports: Vec::new(),
        code_offset,
        code_size,
        overall_entropy,
        packed_suspect,
    }
}

fn parse_wasm_report(d: &[u8], overall_entropy: f64, packed_suspect: bool) -> BinaryReport {
    let mut pos = 8usize;
    let mut sections = Vec::new();
    let mut exports = Vec::new();
    let mut code_offset = 0usize;
    let mut code_size = 0usize;

    while pos < d.len() {
        let id = d[pos];
        pos += 1;
        let Some(sz) = read_leb_u32(d, &mut pos) else { break };
        let sz = sz as usize;
        let end = pos.saturating_add(sz).min(d.len());
        let name = match id {
            0 => "custom",
            1 => "type",
            2 => "import",
            3 => "function",
            4 => "table",
            5 => "memory",
            6 => "global",
            7 => "export",
            10 => "code",
            11 => "data",
            _ => "other",
        };
        if id == 10 {
            code_offset = pos;
            code_size = end - pos;
        }
        if id == 7 {
            let mut ep = pos;
            if let Some(count) = read_leb_u32(d, &mut ep) {
                for _ in 0..count.min(64) {
                    let Some(nlen) = read_leb_u32(d, &mut ep) else { break };
                    let nend = ep.saturating_add(nlen as usize).min(end);
                    let ename = String::from_utf8_lossy(&d[ep..nend]).to_string();
                    ep = nend;
                    let kind_b = *d.get(ep).unwrap_or(&0);
                    ep += 1;
                    let idx = read_leb_u32(d, &mut ep).unwrap_or(0);
                    exports.push(SymbolInfo {
                        name: ename,
                        addr: idx as u64,
                        kind: if kind_b == 0 { "func" } else { "mem/glob" },
                    });
                }
            }
        }
        sections.push(SectionInfo {
            name: name.into(),
            vaddr: pos as u64,
            file_offset: pos,
            size: end - pos,
            flags: if id == 10 { "RX".into() } else { "R".into() },
            entropy: shannon_entropy(&d[pos..end]),
        });
        pos = end;
    }

    BinaryReport {
        format: BinaryFormat::Wasm,
        arch: "wasm32",
        bits: 32,
        endian: "little",
        entry_point: 0,
        sections,
        imports: Vec::new(),
        exports,
        code_offset,
        code_size,
        overall_entropy,
        packed_suspect,
    }
}

fn parse_xex2_report(d: &[u8], overall_entropy: f64, packed_suspect: bool) -> BinaryReport {
    let pe_off = r32(d, 8, false) as usize;
    let opt_count = r32(d, 20, false) as usize;
    let mut entry_point = 0x8200_0000u64;
    for i in 0..opt_count.min(32) {
        let o = 24 + i * 8;
        if o + 8 > d.len() {
            break;
        }
        let key = r32(d, o, false);
        let val = r32(d, o + 4, false);
        if key == 0x0001_0100 {
            entry_point = val as u64;
        }
    }
    let pe_off_clamped = pe_off.min(d.len());
    let payload_sz = d.len().saturating_sub(pe_off_clamped);
    let ent = if payload_sz > 0 { shannon_entropy(&d[pe_off_clamped..]) } else { 0.0 };

    BinaryReport {
        format: BinaryFormat::Xex2,
        arch: "powerpc64 (Xenon)",
        bits: 64,
        endian: "big",
        entry_point,
        sections: vec![
            SectionInfo {
                name: "xex2_hdr".into(),
                vaddr: 0,
                file_offset: 0,
                size: pe_off_clamped,
                flags: "R".into(),
                entropy: shannon_entropy(&d[..pe_off_clamped]),
            },
            SectionInfo {
                name: "xex2_pe".into(),
                vaddr: entry_point,
                file_offset: pe_off_clamped,
                size: payload_sz,
                flags: "RX".into(),
                entropy: ent,
            },
        ],
        imports: Vec::new(),
        exports: Vec::new(),
        code_offset: pe_off_clamped,
        code_size: payload_sz,
        overall_entropy,
        packed_suspect,
    }
}
