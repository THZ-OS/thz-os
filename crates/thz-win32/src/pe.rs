//! Real DOS MZ + PE32/PE32+ (`PE\0\0`) executable parser and sample builder.

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeMachine {
    I386,
    Amd64,
    Arm64,
    Unknown(u16),
}

impl PeMachine {
    pub fn from_u16(v: u16) -> Self {
        match v {
            0x014C => Self::I386,
            0x8664 => Self::Amd64,
            0xAA64 => Self::Arm64,
            other => Self::Unknown(other),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::I386 => "i386 (32-bit)",
            Self::Amd64 => "AMD64 (64-bit)",
            Self::Arm64 => "ARM64",
            Self::Unknown(_) => "Unknown",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeSection {
    pub name: String,
    pub virtual_size: u32,
    pub virtual_address: u32,
    pub raw_size: u32,
    pub raw_offset: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeImage {
    pub machine: PeMachine,
    pub is_pe64: bool,
    pub subsystem: u16,
    pub entry_point_rva: u32,
    pub image_base: u64,
    pub sections: Vec<PeSection>,
    pub imported_dlls: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PeError {
    NotDosMz,
    BadPeOffset,
    NotPeSignature,
    Truncated,
}

impl fmt::Display for PeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotDosMz => write!(f, "not a DOS MZ executable"),
            Self::BadPeOffset => write!(f, "invalid e_lfanew PE header offset"),
            Self::NotPeSignature => write!(f, "missing PE\\0\\0 signature"),
            Self::Truncated => write!(f, "truncated PE executable"),
        }
    }
}

pub fn parse_pe(bytes: &[u8]) -> Result<PeImage, PeError> {
    if bytes.len() < 64 || &bytes[0..2] != b"MZ" {
        return Err(PeError::NotDosMz);
    }
    let pe_off = u32::from_le_bytes([bytes[60], bytes[61], bytes[62], bytes[63]]) as usize;
    if pe_off + 24 > bytes.len() {
        return Err(PeError::BadPeOffset);
    }
    if &bytes[pe_off..pe_off + 4] != b"PE\0\0" {
        return Err(PeError::NotPeSignature);
    }

    let coff = &bytes[pe_off + 4..pe_off + 24];
    let machine = PeMachine::from_u16(u16::from_le_bytes([coff[0], coff[1]]));
    let num_sections = u16::from_le_bytes([coff[2], coff[3]]) as usize;
    let opt_size = u16::from_le_bytes([coff[16], coff[17]]) as usize;

    let opt_off = pe_off + 24;
    if opt_off + opt_size > bytes.len() || opt_size < 70 {
        return Err(PeError::Truncated);
    }
    let opt = &bytes[opt_off..opt_off + opt_size];
    let magic = u16::from_le_bytes([opt[0], opt[1]]);
    let is_pe64 = magic == 0x20B;
    let entry_point_rva = u32::from_le_bytes([opt[16], opt[17], opt[18], opt[19]]);

    let image_base = if is_pe64 {
        u64::from_le_bytes([
            opt[24], opt[25], opt[26], opt[27], opt[28], opt[29], opt[30], opt[31],
        ])
    } else {
        u32::from_le_bytes([opt[28], opt[29], opt[30], opt[31]]) as u64
    };
    let subsystem = u16::from_le_bytes([opt[68], opt[69]]);

    // DataDirectory[1] = Import Directory
    let dd_off = if is_pe64 { 112 } else { 96 };
    let import_rva = if opt.len() >= dd_off + 16 {
        u32::from_le_bytes([opt[dd_off + 8], opt[dd_off + 9], opt[dd_off + 10], opt[dd_off + 11]])
    } else {
        0
    };

    let sec_off = opt_off + opt_size;
    let mut sections = Vec::with_capacity(num_sections);
    for i in 0..num_sections {
        let s_start = sec_off + i * 40;
        if s_start + 40 > bytes.len() {
            break;
        }
        let s = &bytes[s_start..s_start + 40];
        let name_end = s[0..8].iter().position(|&b| b == 0).unwrap_or(8);
        let name = core::str::from_utf8(&s[0..name_end]).unwrap_or("").to_string();
        sections.push(PeSection {
            name,
            virtual_size: u32::from_le_bytes([s[8], s[9], s[10], s[11]]),
            virtual_address: u32::from_le_bytes([s[12], s[13], s[14], s[15]]),
            raw_size: u32::from_le_bytes([s[16], s[17], s[18], s[19]]),
            raw_offset: u32::from_le_bytes([s[20], s[21], s[22], s[23]]),
        });
    }

    let mut imported_dlls = Vec::new();
    if import_rva != 0 {
        if let Some(mut imp_off) = rva_to_offset(&sections, import_rva) {
            while imp_off + 20 <= bytes.len() {
                let name_rva = u32::from_le_bytes([
                    bytes[imp_off + 12],
                    bytes[imp_off + 13],
                    bytes[imp_off + 14],
                    bytes[imp_off + 15],
                ]);
                if name_rva == 0 {
                    break;
                }
                if let Some(n_off) = rva_to_offset(&sections, name_rva) {
                    if n_off < bytes.len() {
                        let end = bytes[n_off..]
                            .iter()
                            .position(|&b| b == 0)
                            .unwrap_or(0)
                            .min(64);
                        if let Ok(dll) = core::str::from_utf8(&bytes[n_off..n_off + end]) {
                            if !dll.is_empty() {
                                imported_dlls.push(dll.to_string());
                            }
                        }
                    }
                }
                imp_off += 20;
            }
        }
    }

    Ok(PeImage {
        machine,
        is_pe64,
        subsystem,
        entry_point_rva,
        image_base,
        sections,
        imported_dlls,
    })
}

fn rva_to_offset(sections: &[PeSection], rva: u32) -> Option<usize> {
    for s in sections {
        let span = s.virtual_size.max(s.raw_size);
        if rva >= s.virtual_address && rva < s.virtual_address + span {
            return Some((s.raw_offset + (rva - s.virtual_address)) as usize);
        }
    }
    None
}

/// Builds a valid minimal PE32 (`i386`, Console subsystem) executable with `.text` and `.idata`
/// importing `KERNEL32.dll`, placed in `/home/root/.wine/drive_c/windows/system32/hello.exe`.
pub fn build_sample_pe32_hello() -> Vec<u8> {
    let mut img = vec![0u8; 1024];
    // DOS header
    img[0] = b'M';
    img[1] = b'Z';
    img[60..64].copy_from_slice(&0x80u32.to_le_bytes()); // e_lfanew = 0x80

    // PE signature at 0x80
    img[0x80..0x84].copy_from_slice(b"PE\0\0");
    // COFF header (20 bytes at 0x84)
    img[0x84..0x86].copy_from_slice(&0x014Cu16.to_le_bytes()); // IMAGE_FILE_MACHINE_I386
    img[0x86..0x88].copy_from_slice(&2u16.to_le_bytes()); // 2 sections
    img[0x94..0x96].copy_from_slice(&224u16.to_le_bytes()); // Optional header size

    // Optional header PE32 (at 0x98)
    let opt = 0x98usize;
    img[opt..opt + 2].copy_from_slice(&0x010Bu16.to_le_bytes()); // PE32
    img[opt + 16..opt + 20].copy_from_slice(&0x1000u32.to_le_bytes()); // EntryPoint RVA
    img[opt + 28..opt + 32].copy_from_slice(&0x0040_0000u32.to_le_bytes()); // ImageBase
    img[opt + 68..opt + 70].copy_from_slice(&3u16.to_le_bytes()); // IMAGE_SUBSYSTEM_WINDOWS_CUI (Console)
    // DataDirectory[1] Import Table at opt + 96 + 8 = opt + 104
    img[opt + 104..opt + 108].copy_from_slice(&0x2000u32.to_le_bytes()); // RVA 0x2000
    img[opt + 108..opt + 112].copy_from_slice(&40u32.to_le_bytes());

    // Section headers at 0x98 + 224 = 0x178
    let sec0 = 0x178usize;
    img[sec0..sec0 + 5].copy_from_slice(b".text");
    img[sec0 + 8..sec0 + 12].copy_from_slice(&0x100u32.to_le_bytes());
    img[sec0 + 12..sec0 + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    img[sec0 + 16..sec0 + 20].copy_from_slice(&0x100u32.to_le_bytes());
    img[sec0 + 20..sec0 + 24].copy_from_slice(&0x200u32.to_le_bytes());

    let sec1 = sec0 + 40;
    img[sec1..sec1 + 6].copy_from_slice(b".idata");
    img[sec1 + 8..sec1 + 12].copy_from_slice(&0x100u32.to_le_bytes());
    img[sec1 + 12..sec1 + 16].copy_from_slice(&0x2000u32.to_le_bytes());
    img[sec1 + 16..sec1 + 20].copy_from_slice(&0x100u32.to_le_bytes());
    img[sec1 + 20..sec1 + 24].copy_from_slice(&0x300u32.to_le_bytes());

    // .text at 0x200: x86 ret
    img[0x200] = 0xC3;

    // .idata at 0x300 (RVA 0x2000): Import Descriptor pointing to "KERNEL32.dll" at RVA 0x2030 (offset 0x330)
    img[0x300 + 12..0x300 + 16].copy_from_slice(&0x2030u32.to_le_bytes());
    let dll = b"KERNEL32.dll\0";
    img[0x330..0x330 + dll.len()].copy_from_slice(dll);

    img
}
