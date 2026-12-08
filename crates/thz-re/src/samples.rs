//! Built-in minimal valid ELF64 (`x86_64`) and XEX2 (`Xenon`) sample binaries.

use alloc::vec;
use alloc::vec::Vec;

/// Build a valid minimal 64-bit x86_64 ELF executable with `.text`, `.rodata`, `.shstrtab`.
pub fn build_sample_elf64() -> Vec<u8> {
    // Machine code for `.text`:
    //   endbr64 (F3 0F 1E FA)
    //   push rbp (55)
    //   mov rbp, rsp (48 89 E5)
    //   call +7 (E8 07 00 00 00) -> sub_401013
    //   mov eax, 60 (B8 3C 00 00 00)
    //   xor edi, edi (31 FF)
    //   syscall (0F 05)
    // sub_401013:
    //   mov rax, 0x1337 (48 B8 37 13 00 00 00 00 00 00)
    //   pop rbp (5D)
    //   ret (C3)
    let text: &[u8] = &[
        0xF3, 0x0F, 0x1E, 0xFA,
        0x55,
        0x48, 0x89, 0xE5,
        0xE8, 0x09, 0x00, 0x00, 0x00,
        0xB8, 0x3C, 0x00, 0x00, 0x00,
        0x31, 0xFF,
        0x0F, 0x05,
        0x48, 0xB8, 0x37, 0x13, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x5D,
        0xC3,
    ];
    let rodata: &[u8] = b"THZ-BSD ELF64 sample\0";
    let shstrtab: &[u8] = b"\0.text\0.rodata\0.shstrtab\0";

    let text_off = 64usize;
    let rodata_off = text_off + text.len();
    let shstr_off = rodata_off + rodata.len();
    let shdr_off = shstr_off + shstrtab.len();
    let total = shdr_off + 4 * 64;

    let mut out = vec![0u8; total];
    // ELF64 Header (64 bytes)
    out[0..4].copy_from_slice(b"\x7FELF");
    out[4] = 2; // ELFCLASS64
    out[5] = 1; // ELFDATA2LSB
    out[6] = 1; // EV_CURRENT
    out[16..18].copy_from_slice(&2u16.to_le_bytes()); // ET_EXEC
    out[18..20].copy_from_slice(&0x3Eu16.to_le_bytes()); // EM_X86_64
    out[20..24].copy_from_slice(&1u32.to_le_bytes()); // EV_CURRENT
    out[24..32].copy_from_slice(&0x0040_1000u64.to_le_bytes()); // e_entry
    out[40..48].copy_from_slice(&(shdr_off as u64).to_le_bytes()); // e_shoff
    out[52..54].copy_from_slice(&64u16.to_le_bytes()); // e_ehsize
    out[58..60].copy_from_slice(&64u16.to_le_bytes()); // e_shentsize
    out[60..62].copy_from_slice(&4u16.to_le_bytes()); // e_shnum
    out[62..64].copy_from_slice(&3u16.to_le_bytes()); // e_shstrndx

    out[text_off..rodata_off].copy_from_slice(text);
    out[rodata_off..shstr_off].copy_from_slice(rodata);
    out[shstr_off..shdr_off].copy_from_slice(shstrtab);

    let write_shdr = |buf: &mut [u8], idx: usize, name: u32, ty: u32, flags: u64, addr: u64, off: u64, size: u64| {
        let b = shdr_off + idx * 64;
        buf[b..b + 4].copy_from_slice(&name.to_le_bytes());
        buf[b + 4..b + 8].copy_from_slice(&ty.to_le_bytes());
        buf[b + 8..b + 16].copy_from_slice(&flags.to_le_bytes());
        buf[b + 16..b + 24].copy_from_slice(&addr.to_le_bytes());
        buf[b + 24..b + 32].copy_from_slice(&off.to_le_bytes());
        buf[b + 32..b + 40].copy_from_slice(&size.to_le_bytes());
    };
    // 0: NULL, 1: .text (name=1), 2: .rodata (name=7), 3: .shstrtab (name=15)
    write_shdr(&mut out, 1, 1, 1, 0x6, 0x0040_1000, text_off as u64, text.len() as u64);
    write_shdr(&mut out, 2, 7, 1, 0x2, 0x0040_2000, rodata_off as u64, rodata.len() as u64);
    write_shdr(&mut out, 3, 15, 3, 0x0, 0, shstr_off as u64, shstrtab.len() as u64);
    out
}

/// Build a valid minimal `XEX2` big-endian Xbox 360 executable header sample.
pub fn build_sample_xex2() -> Vec<u8> {
    let mut out = vec![0u8; 256];
    out[0..4].copy_from_slice(b"XEX2");
    out[4..8].copy_from_slice(&0x0000_0001u32.to_be_bytes()); // Module flags
    out[8..12].copy_from_slice(&0x0000_0080u32.to_be_bytes()); // PE data offset
    out[12..16].copy_from_slice(&0u32.to_be_bytes());
    out[16..20].copy_from_slice(&0x0000_0040u32.to_be_bytes()); // Security info offset
    out[20..24].copy_from_slice(&1u32.to_be_bytes()); // Optional header count = 1
    // Optional header entry: key=0x00010100 (EntryPoint), value=0x82010000
    out[24..28].copy_from_slice(&0x0001_0100u32.to_be_bytes());
    out[28..32].copy_from_slice(&0x8201_0000u32.to_be_bytes());
    // Payload marker at PE data offset 0x80
    out[0x80..0x98].copy_from_slice(b"THZ-BSD XEX2 Xenon Demo\0");
    out
}
