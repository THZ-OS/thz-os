# ADR-0007: Ecosystem Suite (`thz-re`, `thz-lang`, Forensics v2, `CpuGuardian` + `thz-clean`, `thz-escpos`)

- **Status:** Accepted
- **Date:** 2026-12-04
- **Branch:** `feat/thz-ecosystem-suite`

## Context
THZ-BSD already provides a pure-Rust `no_std` + `alloc` kernel, VFS, `.thzpkg` package manager (`.thzbuild` source-first + binary fallback), Win32 PE32 parser, and software Wayland compositor (`wl_shm`). To align the OS with reverse engineering, domain-driven systems scripting, digital forensics, kernel resource protection, and thermal serial hardware workflows, five native subsystems were designed without `std` dependencies so they run identically on both `wasm32-unknown-unknown` and bare-metal `x86_64-unknown-uefi`.

## Decisions

1. **Reverse Engineering & Binary Inspector (`crates/thz-re`):**
   - Multi-format parser supporting `ELF32/64`, `PE32/PE32+`, `WASM`, and big-endian `XEX2` (Xbox 360 Xenon).
   - Pure `no_std` IEEE-754 `fast_log2` Shannon entropy analyzer per section and whole binary.
   - Clean-room `x86`/`x86_64` disassembler (`disassemble_x86`) and static recompilation Rust stub generator (`generate_recomp_stub`).
   - Exposed via `thz-re` CLI and `ReClient` Wayland GUI (`+RE` button, `RE` desktop icon).

2. **Native `THZ-LANG` Compiler & Bytecode VM (`crates/thz-lang`):**
   - Case-insensitive lexer, recursive-descent parser, and stack-machine bytecode VM supporting `PROGRAMA`, `METADADOS_ARQUITETURA`, `ESTRUTURA`, `REGRA_NEGOCIO`, `CONTRATO_ENTRADA`/`EXIGE`, `CONTRATO_SAIDA`/`GARANTE`, `OPERACAO`, `CRIAR`, `USAR_BLOCO_MEMORIA`, loops, and step-budgeted execution.
   - `ThzHost` trait bridges `THZIO`, `THZSECURITY`, and `THZCONFIG` directly to kernel VFS, SHA-256, and `sysctl`.
   - Integrated into `thz` CLI (`run`, `check`, `disasm`, `eval`) and `thz-edit` (`[Run .thz]` / `Ctrl+R` + token syntax highlighting).

3. **Digital Forensics v2 (`crates/thz-forensics`):**
   - `carve`: magic-byte file carver for `PNG`, `JPEG`, `PDF`, `ZIP`, `SQLite3`, `PE32`, and `ELF`.
   - `disk`: strict read-only `MBR`, `GPT`, `FAT16/32` (including `0xE5` deleted directory entries), and `NTFS` boot/MFT inspector.
   - `custody`: deterministic binary SHA-256 Merkle-tree Chain-of-Custody Markdown generator and tamper detector.

4. **`CpuGuardian` & `thz-clean` (`crates/thz-kernel`, `crates/thz-userland`):**
   - `Signal::SIGSTOP` / `Signal::SIGCONT` support in `ProcessTable`.
   - `CpuGuardian` tracks frame latency delta, memory pressure, and exposes `engage_brake` / `release_brake` (via `cpuguardian` CLI, `Alt+B`, or `[CG:OK]`/`[CG:BRK]` panel pill) plus dynamic `thz-lang` VM step throttling.
   - `thz-clean` scans and cleans `/tmp`, `*-built.thzpkg` caches, `.old`/`.bak` logs, and reports untracked `/usr/local/bin` binaries.

5. **Serial / ESC-POS Toolkit (`crates/thz-escpos`):**
   - `no_std` ESC/POS command builder (styles, alignments, Code128 barcodes, 1-bit `GS v 0` raster bitmaps, cut), stream parser, and opcode disassembler.
   - `EscPosClient` Wayland thermal paper roll simulator (`POS` desktop icon) + `--uart` UART0/COM1 streaming.

## Consequences
- All five crates compile under `no_std` + `alloc` for `wasm32-unknown-unknown` and `x86_64-unknown-uefi`.
- `thz-wayland` desktop icons use a 2-column grid to keep all 7 native apps accessible at `800x500` and above.
