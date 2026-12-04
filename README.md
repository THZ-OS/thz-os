# THZ-BSD (THZ-TinyOS)

A BSD-inspired operating system written in pure Rust (`no_std` + `alloc`), running natively both in the **browser via WebAssembly** (`wasm32-unknown-unknown`) and on **bare-metal x86_64 UEFI hardware / QEMU / VirtualBox** (`x86_64-unknown-uefi`).

## Architecture

- **`crates/thz-abi`** — Shared OS ABI (`BootInfo`, `KeyEvent`, `MouseEvent`, `Errno`, `Syscall`, `Telemetry`)
- **`crates/thz-arch`** — Multi-architecture hardware abstraction (`i386`, `i486`, `i586`, `i686`, `amd64`, `arm32`, `arm64`, `wasm32`)
- **`crates/thz-kernel`** — Framebuffer (`fb0`), 8x16 VGA + ABNT2 font, PS/2 Set-1 `pt-br` ABNT2/`us` decoder, `hier(7)` VFS (`ufs-mem`, `devfs`, `procfs`), `sysctl`, `ProcessTable`, `vt(4)` ANSI/VT100 consoles, `dmesg` & UART
- **`crates/thz-boot`** — Interactive BSD `loader(8)` with autoboot countdown and `OK` prompt
- **`crates/thz-pkg`** — Native compressed, CRC32-verified `.thzpkg` package manager with explicit `.deb`, `.rpm`, and Slackware `.tar`/`.tar.xz` compatibility
- **`crates/thz-win32`** — DOS MZ + PE32/PE32+ loader and `/home/root/.wine` compatibility prefix (`wine`, `winecfg`)
- **`crates/thz-userland`** — `/sbin/init`, `/etc/rc` boot runner, POSIX `sh` (`$PATH` execution, pipes, redirections, variables), `startx`, `kbdmap`, `thz-wm`, `thzpkg`, and 30+ BSD utilities + `man` pages
- **`crates/thz-wayland`** — Wayland protocol server (`wl_compositor`, `wl_shm`, `xdg_toplevel`, `wl_seat`), switchable lightweight WM profiles (`Openbox`, `i3`, `Fluxbox`), desktop icons, and 5 native `wl_shm` clients (`thz-term`, `thz-files`, `thz-edit`, `thz-sysmon`, `thz-shm-demo`)
- **`crates/thz-wasm`** — WebAssembly VMM entry point (`cdylib`)
- **`crates/thz-uefi`** — Bare-metal UEFI OS entry point (`BOOTX64.EFI`, `ExitBootServices`, 32 MiB coalescing heap, GOP framebuffer, `COM1` serial, i8042 PS/2 ABNT2 keyboard & mouse)
- **`crates/thz-mkimage`** — Pure-Rust FAT16 ESP, ISO-9660 El Torito (`thz-bsd-1.0-amd64.iso`), and GPT USB (`thz-bsd-1.0-amd64-usb.img`) builder
- **`crates/thz-pkgbuild`** — Host CLI (`pack`, `convert`, `inspect`, `verify`) for `.thzpkg` and foreign packages
- **`web/`** — Vite + TypeScript browser VMM host (Canvas `fb0` blitter, input bridge, UART0 serial drawer, `.thzpkg`/`.deb`/`.rpm`/`.exe` upload, IndexedDB VFS snapshot persistence)

## Running THZ-BSD

### 1. All-in-One Automated QEMU + UEFI (Physical/VM Emulation)

```powershell
# Automatically builds ISO + installs QEMU/OVMF if missing + boots THZ-BSD in UEFI
.\scripts\run-qemu.ps1
```

- Default keyboard layout in bare-metal UEFI/QEMU is **`pt-br` ABNT2** (`kbdmap br-abnt2` / `kbdmap us` to switch).
- Desktop launches on `VT4` (`ttyv3`), or run `startx` from `VT1`/`VT2` (`F1`–`F4` switch VTs).
- Switch lightweight WMs live with `thz-wm openbox`, `thz-wm i3`, or `thz-wm fluxbox` (or click `WM:` in the panel).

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

## `.thzpkg`, `.deb`, `.rpm`, Slackware & Wine Usage

```sh
thzpkg avail                         # List built-in .thzpkg, .deb, .rpm, and Slackware .tar packages
thzpkg install sysaudit              # Installs sysaudit + auto-resolves bsd-fetch
thzpkg install hello-deb             # Installs Debian .deb sample directly
thzpkg convert app.rpm app.thzpkg    # Converts .deb/.rpm/.tar to native .thzpkg
wine /home/root/.wine/drive_c/windows/system32/hello.exe
```

## Documentation & Standards

- Architecture Decision Records (ISO/IEC/IEEE 42010): [docs/adr/](docs/adr/)
- Standards Compliance Matrix: [STANDARDS_COMPLIANCE.md](docs/standards/STANDARDS_COMPLIANCE.md)
- Lightweight WM Selection Guide: [WM_SELECTION_GUIDE.md](docs/standards/WM_SELECTION_GUIDE.md)
- Hardware Compatibility Matrix: [HARDWARE_COMPATIBILITY.md](docs/standards/HARDWARE_COMPATIBILITY.md)
