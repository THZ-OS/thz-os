# THZ-BSD (THZ-TinyOS)

A BSD-inspired operating system written in pure Rust (`no_std` + `alloc`), running natively both in the **browser via WebAssembly** (`wasm32-unknown-unknown`) and on **bare-metal x86_64 UEFI hardware / QEMU / VirtualBox** (`x86_64-unknown-uefi`).

## Architecture

- **`crates/thz-abi`** — Shared OS ABI (`BootInfo`, `KeyEvent`, `MouseEvent`, `Errno`, `Syscall`, `Telemetry`)
- **`crates/thz-kernel`** — Framebuffer (`fb0`), 8x16 VGA font, `hier(7)` VFS (`ufs-mem`, `devfs`, `procfs`), `sysctl`, `ProcessTable`, `vt(4)` ANSI/VT100 consoles, `dmesg` & UART
- **`crates/thz-boot`** — Interactive BSD `loader(8)` with autoboot countdown and `OK` prompt
- **`crates/thz-userland`** — `/sbin/init`, `/etc/rc` boot runner, POSIX `sh` (pipes, redirections, variables), and 30+ BSD utilities + `man` pages
- **`crates/thz-wayland`** — Wayland protocol server (`wl_compositor`, `wl_shm`, `xdg_toplevel`, `wl_seat`), compositor/WM, and 5 native `wl_shm` clients (`thz-term`, `thz-files`, `thz-edit`, `thz-sysmon`, `thz-shm-demo`)
- **`crates/thz-wasm`** — WebAssembly VMM entry point (`cdylib`)
- **`crates/thz-uefi`** — Bare-metal UEFI OS entry point (`BOOTX64.EFI`, GOP framebuffer, `COM1` serial, `ConIn`/`SimplePointer`)
- **`crates/thz-mkimage`** — Pure-Rust FAT16 ESP, ISO-9660 El Torito (`thz-bsd-1.0-amd64.iso`), and GPT USB (`thz-bsd-1.0-amd64-usb.img`) builder
- **`web/`** — Vite + TypeScript browser VMM host (Canvas `fb0` blitter, input bridge, UART0 serial drawer, IndexedDB VFS snapshot persistence)

## Running THZ-BSD

### 1. All-in-One Automated QEMU + UEFI (Physical/VM Emulation)

```powershell
# Automatically builds ISO + installs QEMU/OVMF if missing + boots THZ-BSD in UEFI
.\scripts\run-qemu.ps1
```

### 2. VirtualBox (EFI) & Physical Hardware

```powershell
# Build dist/thz-bsd-1.0-amd64.iso and dist/thz-bsd-1.0-amd64-usb.img
.\scripts\build-all.ps1

# Optional: auto-create VirtualBox EFI VM
.\scripts\create-vbox-vm.ps1 -Start
```

- **Physical PC:** Flash `dist/thz-bsd-1.0-amd64-usb.img` to a USB drive (e.g. Rufus / `dd`) and boot in UEFI mode (Secure Boot off).

### 3. Browser (WebAssembly VMM)

```powershell
.\scripts\build-wasm.ps1
cd web
pnpm install
pnpm dev
```

## Roadmap — Phase 2: `.thzpkg` Package Manager

The VFS already seeds `/var/db/thzpkg` and `/etc/thzpkg.conf` for Phase 2, which will introduce signed/checksummed `.thzpkg` archives (`thzpkg add`, `thzpkg remove`, `thzpkg info`).

## License

BSD-2-Clause
