# THZ-BSD Hardware & Multi-Architecture Compatibility Matrix

THZ-BSD is designed with a `no_std` + `alloc` kernel core (`crates/thz-arch`) so it can target legacy 32-bit x86 hardware first, modern 64-bit PCs, ARM devices, and WebAssembly:

| Tier | Architecture | Target Triple | Word Size | Min RAM | Boot Path | Status |
|---|---|---|---|---|---|---|
| **Legacy x86** | `i386` / `i486` | `i386/i486-unknown-none` | 32-bit | 8 MB (text) / 16 MB (GUI) | Legacy BIOS / Multiboot | Arch abstraction ready (`crates/thz-arch`) |
| **Legacy x86** | `i586` / `i686` (Pentium–P4) | `i686-unknown-uefi` / BIOS | 32-bit | 16–32 MB | BIOS or 32-bit UEFI | Arch abstraction + `thz-uefi` `#[cfg]` ready |
| **Modern x86_64** | `amd64` | `x86_64-unknown-uefi` | 64-bit | 64 MB | UEFI 2.x + ISO/GPT USB | **Implemented & Verified (QEMU/OVMF)** |
| **ARM 32-bit** | `arm32` (ARMv7) | `armv7a-none-eabi` | 32-bit | 32 MB | U-Boot / EFI | Arch abstraction ready (Phase 3) |
| **ARM 64-bit** | `arm64` (AArch64) | `aarch64-unknown-uefi` | 64-bit | 64 MB | UEFI 2.x | Arch abstraction + `thz-uefi` `#[cfg]` ready |
| **Browser Sandbox** | `wasm32` | `wasm32-unknown-unknown` | 32-bit | 64 MB | Vite + TypeScript VMM | **Implemented & Verified** |
