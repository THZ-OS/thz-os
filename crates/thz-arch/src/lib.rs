#![cfg_attr(not(test), no_std)]

//! Hardware & CPU Architecture Abstraction for THZ-BSD:
//! Legacy 32-bit x86 (`i386`, `i486`, `i586`, `i686`), `amd64`, `arm32`, `arm64`, `wasm32`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuArch {
    I386,
    I486,
    I586,
    I686,
    Amd64,
    Arm32,
    Arm64,
    Wasm32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArchCapabilities {
    pub name: &'static str,
    pub word_bits: u8,
    pub min_ram_kb: u32,
    pub legacy_32bit: bool,
    pub bios_capable: bool,
    pub uefi_capable: bool,
}

impl CpuArch {
    pub fn from_name(name: &str) -> Self {
        if name.eq_ignore_ascii_case("i386") {
            Self::I386
        } else if name.eq_ignore_ascii_case("i486") {
            Self::I486
        } else if name.eq_ignore_ascii_case("i586") {
            Self::I586
        } else if name.eq_ignore_ascii_case("i686") {
            Self::I686
        } else if name.eq_ignore_ascii_case("amd64") || name.eq_ignore_ascii_case("x86_64") {
            Self::Amd64
        } else if name.eq_ignore_ascii_case("arm32") || name.eq_ignore_ascii_case("armv7") {
            Self::Arm32
        } else if name.eq_ignore_ascii_case("arm64") || name.eq_ignore_ascii_case("aarch64") {
            Self::Arm64
        } else {
            Self::Wasm32
        }
    }

    pub fn capabilities(self) -> ArchCapabilities {
        match self {
            Self::I386 => ArchCapabilities {
                name: "i386",
                word_bits: 32,
                min_ram_kb: 8192,
                legacy_32bit: true,
                bios_capable: true,
                uefi_capable: false,
            },
            Self::I486 => ArchCapabilities {
                name: "i486",
                word_bits: 32,
                min_ram_kb: 8192,
                legacy_32bit: true,
                bios_capable: true,
                uefi_capable: false,
            },
            Self::I586 => ArchCapabilities {
                name: "i586",
                word_bits: 32,
                min_ram_kb: 16384,
                legacy_32bit: true,
                bios_capable: true,
                uefi_capable: false,
            },
            Self::I686 => ArchCapabilities {
                name: "i686",
                word_bits: 32,
                min_ram_kb: 32768,
                legacy_32bit: true,
                bios_capable: true,
                uefi_capable: true,
            },
            Self::Amd64 => ArchCapabilities {
                name: "amd64",
                word_bits: 64,
                min_ram_kb: 65536,
                legacy_32bit: false,
                bios_capable: true,
                uefi_capable: true,
            },
            Self::Arm32 => ArchCapabilities {
                name: "arm32",
                word_bits: 32,
                min_ram_kb: 32768,
                legacy_32bit: true,
                bios_capable: false,
                uefi_capable: true,
            },
            Self::Arm64 => ArchCapabilities {
                name: "arm64",
                word_bits: 64,
                min_ram_kb: 65536,
                legacy_32bit: false,
                bios_capable: false,
                uefi_capable: true,
            },
            Self::Wasm32 => ArchCapabilities {
                name: "wasm32",
                word_bits: 32,
                min_ram_kb: 65536,
                legacy_32bit: false,
                bios_capable: false,
                uefi_capable: false,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_32bit_and_multiarch_tiers() {
        for name in ["i386", "i486", "i586", "i686"] {
            let caps = CpuArch::from_name(name).capabilities();
            assert_eq!(caps.word_bits, 32);
            assert!(caps.legacy_32bit);
            assert!(caps.bios_capable);
        }
        assert_eq!(CpuArch::from_name("arm64").capabilities().word_bits, 64);
        assert_eq!(CpuArch::from_name("arm32").capabilities().word_bits, 32);
    }
}
