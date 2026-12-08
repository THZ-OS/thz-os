# ADR 0002: Bare-Metal x86_64 UEFI, Bootable ISO/USB Images, and Automated QEMU/VirtualBox Runner

- **Status:** Accepted
- **Date:** 2026-12-02
- **Project:** THZ-BSD (`THZ-TinyOS`)

## Context

THZ-BSD already runs its bootloader (`loader(8)`), kernel, `hier(7)` VFS, `sysctl` MIB, `vt(4)` consoles, POSIX `sh`, and Wayland compositor (`wl_shm`) natively in the browser via `wasm32-unknown-unknown`. The next goal is to run the exact same operating system on **physical x86_64 hardware, VirtualBox (EFI), VMware, and QEMU (OVMF)** with a single automated command, generating a bootable `.iso` and raw GPT USB disk image without requiring the user to manually install or configure external ISO/VM tools.

## Architectural Decision

1. **Dual-Target `no_std` + `alloc` Core:**
   - All core OS crates (`thz-abi`, `thz-kernel`, `thz-boot`, `thz-userland`, `thz-wayland`) use `#![cfg_attr(not(test), no_std)]` with `extern crate alloc;`.
   - `BootInfo` carries `arch` (`"wasm32"` vs `"amd64"`) and `platform` (`"WASM-VMM"` vs `"UEFI-BareMetal"`), which propagate into `sysctl` (`hw.machine`, `hw.model`, `kern.version`) and `dmesg`.
   - Floating-point trig in `thz-shm-demo` uses a pure-Rust `no_std` polynomial approximation (`fast_sin`/`fast_cos`).

2. **Bare-Metal UEFI Entry Point (`crates/thz-uefi`):**
   - Compiled for `x86_64-unknown-uefi` (`#![no_std]`, `#![no_main]`, `extern "efiapi"`), excluded from host `cargo test --workspace` to avoid `panic_handler` collisions.
   - Uses `BootServices->AllocatePool`/`FreePool` as the Rust `#[global_allocator]`.
   - Uses UEFI Graphics Output Protocol (`GOP`) for direct linear framebuffer blitting (RGBA32 -> BGRX/RGBX), `ConIn` for keyboard, `SimplePointerProtocol` for mouse, `RuntimeServices->GetTime` for epoch, `Stall(16_000)` for ~60 FPS pacing, and direct x86_64 `COM1` (`0x3F8`) I/O ports for serial kernel logs (`-serial stdio`).

3. **Pure-Rust Bootable Image Builder (`crates/thz-mkimage`):**
   - Zero external dependencies (`xorriso` or `mkisofs` not required).
   - Builds an 8 MiB FAT16 EFI System Partition (`16384` sectors x `512` B, `1` sec/cluster) containing `/EFI/BOOT/BOOTX64.EFI`.
   - Wraps the ESP into:
     - `dist/thz-bsd-1.0-amd64.iso`: Standards-compliant ISO-9660 + El Torito UEFI Bootable ISO (Platform ID `0xEF`, No-Emulation boot).
     - `dist/thz-bsd-1.0-amd64-usb.img`: GPT-partitioned raw USB/disk image with Protective MBR (`0xEE`), IEEE CRC32 Primary/Backup GPT headers, and EFI System Partition GUID.

4. **All-in-One Automated QEMU & VirtualBox Tooling:**
   - `scripts/build-all.ps1`: Portable (`$PSScriptRoot`) build for WASM + UEFI + ISO + USB image.
   - `scripts/run-qemu.ps1`: Auto-builds ISO if missing, auto-installs QEMU via `scoop` (or `winget` fallback) if missing, auto-locates OVMF/EDK2 UEFI firmware, and boots THZ-BSD with `-serial stdio`.
   - `scripts/create-vbox-vm.ps1`: Automates VirtualBox EFI VM creation (`VBoxManage`).

5. **Phase 2 `.thzpkg` Foundation:**
   - Seed `/var/db/thzpkg` and `/etc/thzpkg.conf` in the kernel VFS (`thz-kernel/src/vfs.rs`) so Phase 2 can implement `.thzpkg` package installation cleanly.

## Technical Transparency

- On **bare-metal UEFI**, the CPU executes native x86_64 machine code directly on hardware/OVMF, writing directly to physical GOP VRAM and `COM1` (`0x3F8`) UART ports.
- On **browser WASM**, the exact same Rust OS crates compile to `wasm32-unknown-unknown` and render via the Vite/Canvas VMM.
