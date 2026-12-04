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

2. **Native `THZ-LANG` Compiler & Execution Engine (`crates/thz-lang`, Upstream Conformance v2.4 / v3.0 / v4):**
   - **Exact Fixed-Point & Domain Types:** `DecimalFixo` (`i128` scaled integer with Banker's `HALF_EVEN` rounding, zero IEEE-754 floats), `Monetario`, `DataThz`/`DataHoraThz` (Howard Hinnant `no_std` calendar), and reference-shared `ValorThz` (`Rc<RefCell<...>>` for records and slices).
   - **Triple Surface Syntax & Dual-Dialect:** Structural (`INICIO..FIM`), Curly-Brace (`{ ... }`), and THZ-LANG 4 `SintaxeEnxuta` (4-space indentation, `:`, `:=`, `->`, `f"..."` interpolation, top-level auto-encapsulation), with `lang ptbr` / `lang enus` purity checks.
   - **Contracts, DDD, Idempotency & LINQ:** `ESTRUTURA` `INVARIANTE` (on `CRIAR` and field mutation), `EXIGE`/`GARANTE` with universal `∀` quantification over `FATIA[Registro]`, `RESULTADO[T, E]` + `FALHAR_COM` + `ESCOLHA/CASO_RESULTADO`, `IDEMPOTENTE` O(1) memoization, `CONSULTAR ... ONDE ... ORDENAR_POR ... PULAR ... LIMITE`, `TENTE/CAPTURE`, `USAR_BLOCO_MEMORIA`, and embedded `BLOCO_COBOL` (`COBOL.*` with `LINKAGE` write-back).
   - **Stdlib & Tooling:** `TEXTO`, `MATEMATICA`, `DATA`, `FATIA`, `ARQUIVO`/`DIRETORIO`, `CONFIG`, `SEGURANCA` (SHA-256, SHA-512, HMAC-SHA256, ChaCha20, cofre), `ESTATISTICA`, `DADOS`, `BRASIL`, `MENSAGERIA`, `BANCO` (in-memory/VFS), plus `thz run/check/fmt/audit/doc/ir/eval/gui/version`.
   - **Explicit Platform Limitations (`ThzError::PlatformLimitation`):** `WEBVIEW.*`, external TCP database URLs (`jdbc:`/`postgres://`/`mysql://`), `thz build-aot` (LLVM/GraalVM), and `thz agent` (external LLM API) fail cleanly with `PlatformLimitation` inside bare-metal UEFI and sandboxed WASM.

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
