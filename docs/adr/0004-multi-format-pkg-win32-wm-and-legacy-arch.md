# ADR 0004: Multi-Format Package Compatibility (`.deb`/`.rpm`/Slackware), Win32/Wine Layer, Switchable Lightweight WMs, and Legacy Hardware Architecture

- **Status:** Accepted
- **Date:** 2026-12-02
- **Standard Alignment:** ISO/IEC/IEEE 42010 (Architecture Description), ISO/IEC 9945 (POSIX.1), ISO/IEC 25010 (Quality Model)

## Context

THZ-BSD requires:
1. Explicit compatibility with `.deb`, `.rpm`, and Slackware `.tar`/`.tar.xz` packages in `thzpkg`.
2. A Win32/Wine compatibility layer to inspect and run Windows PE32/PE32+ executables.
3. Guidance and live runtime support for lightweight window managers (`Openbox`, `i3wm`, `Fluxbox`).
4. First-class architectural support for legacy 32-bit x86 (`i386`, `i486`, `i586`, `i686`) alongside `amd64`, `arm32`, `arm64`, and `wasm32`.
5. Rigorous engineering documentation aligned with ISO/IEC and open-source community standards.

## Architectural Decisions

1. **Multi-Format Package Ingestion (`crates/thz-pkg/src/foreign.rs`):**
   - Implement `no_std` binary parsers for Debian `ar` + `control.tar` + `data.tar` (`.deb`), RPM Lead + Header + SVR4 `cpio` (`.rpm`), and Slackware USTAR `.tar` + `install/slack-desc` (with XZ/GZIP magic detection for `.tar.xz`/`.txz`/`.tar.gz`), converting any supported package to `.thzpkg` (`thzpkg convert`).
2. **Win32/Wine Subsystem (`crates/thz-win32`):**
   - Implement a real DOS MZ + PE32/PE32+ (`PE\0\0`) loader parsing COFF Machine, Optional Header Subsystem/EntryPoint, Section Table, and Import Directory Table, plus `/home/root/.wine/drive_c/windows/system32` prefix management and `wine` / `winecfg` CLI tools.
   - **Technical Transparency:** Native x86/x64 Windows machine code execution requires a full CPU/syscall emulator (e.g., Wine + Box86/QEMU user-mode) on non-x86 or WASM targets; THZ-BSD's `wine` subsystem performs real PE32/PE32+ validation, import resolution reporting, and built-in Win32 demo execution, while documenting the boundary for arbitrary native `.exe` execution.
3. **Switchable Lightweight WM Profiles (`crates/thz-wayland`):**
   - Support three live-switchable WM layouts persisted in `/etc/thz-wm.conf`: **Openbox** (floating/stacking), **i3** (automatic tiling), and **Fluxbox** (compact retro stacking + bottom taskbar), switchable via panel button or `thz-wm [openbox|i3|fluxbox]`.
4. **Legacy 32-bit & Multi-Arch Abstraction (`crates/thz-arch`):**
   - Define `CpuArch` tiers (`I386`, `I486`, `I586`, `I686`, `Amd64`, `Arm32`, `Arm64`, `Wasm32`) exposed via `sysctl hw.arch_tier`, `hw.word_bits`, `hw.min_ram_kb`, and `hw.legacy_compat`, with `#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]` guards in `thz-uefi` for `i686-unknown-uefi` and `aarch64-unknown-uefi` readiness.
