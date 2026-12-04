#![cfg_attr(not(test), no_std)]

//! `thz-re`: Pure-Rust `no_std` Reverse Engineering & Binary Inspector
//! (`ELF32/64`, `PE32/PE32+`, `WASM`, `XEX2`), x86/x86_64 disassembler,
//! Shannon entropy analyzer, and static recompilation stub generator.

extern crate alloc;

pub mod disasm;
pub mod entropy;
pub mod format;
pub mod recomp;
pub mod samples;

pub use disasm::{disassemble_x86, DisasmLine};
pub use entropy::{entropy_bar, fast_log2, is_packed_suspect, shannon_entropy};
pub use format::{analyze_binary, BinaryFormat, BinaryReport, SectionInfo, SymbolInfo};
pub use recomp::generate_recomp_stub;
pub use samples::{build_sample_elf64, build_sample_xex2};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyzes_elf64_disassembles_and_generates_recomp_stub() {
        let elf = build_sample_elf64();
        let report = analyze_binary(&elf);
        assert_eq!(report.format, BinaryFormat::Elf64);
        assert_eq!(report.arch, "x86_64");
        assert_eq!(report.entry_point, 0x0040_1000);
        assert!(report.sections.iter().any(|s| s.name == ".text"));
        assert!(report.code_size > 0);

        let code = &elf[report.code_offset..report.code_offset + report.code_size];
        let insns = disassemble_x86(code, report.entry_point, true, 32);
        assert!(insns.iter().any(|i| i.mnemonic == "endbr64"));
        assert!(insns.iter().any(|i| i.mnemonic == "call"));
        assert!(insns.iter().any(|i| i.mnemonic == "syscall"));
        assert!(insns.iter().any(|i| i.mnemonic == "ret"));

        let stub = generate_recomp_stub("probe.elf", &report, &insns);
        assert!(stub.contains("pub fn sub_401000"));
        assert!(stub.contains("pub fn sub_401016"));
    }

    #[test]
    fn analyzes_pe32_and_xex2_and_entropy_bounds() {
        let pe = thz_win32::build_sample_pe32_hello();
        let pe_rep = analyze_binary(&pe);
        assert_eq!(pe_rep.format, BinaryFormat::Pe32);
        assert!(pe_rep.imports.iter().any(|d| d == "KERNEL32.dll"));

        let xex = build_sample_xex2();
        let xex_rep = analyze_binary(&xex);
        assert_eq!(xex_rep.format, BinaryFormat::Xex2);
        assert_eq!(xex_rep.endian, "big");
        assert_eq!(xex_rep.entry_point, 0x8201_0000);

        assert_eq!(shannon_entropy(&[0xAA; 256]), 0.0);
        let uniform_all: alloc::vec::Vec<u8> = (0..=255u8).collect();
        assert!(shannon_entropy(&uniform_all) > 7.9);
    }
}
