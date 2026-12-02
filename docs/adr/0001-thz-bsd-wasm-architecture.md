# ADR 0001: THZ-BSD WebAssembly Operating System Architecture

- **Status:** Accepted
- **Date:** 2026-12-02
- **Project:** THZ-BSD (`THZ-TinyOS`)

## Context

The goal is to build a BSD-inspired operating system with all core components expected of a full desktop OS—stage-2 bootloader, kernel, virtual filesystem, process table, `sysctl` MIB, virtual terminals (`vt(4)`), POSIX shell + BSD userland, and a Wayland compositor with native `wl_shm` graphical clients—executing natively inside a browser via WebAssembly (`wasm32-unknown-unknown`) at 60 FPS without relying on a heavy x86/RISC-V full-system emulator.

## Architectural Decision

We implement **THZ-BSD** as a pure-Rust (`no` external crate dependencies) modular workspace compiled directly to `wasm32-unknown-unknown` (`cdylib`), hosted inside a thin Vite + TypeScript Virtual Machine Monitor (VMM) in the browser:

1. **`thz-abi`**: Shared ABI types (`BootInfo`, `KeyEvent`, `MouseEvent`, `Errno`, `Syscall`, `Telemetry`) shared across bootloader, kernel, userland, Wayland, and the WASM host boundary.
2. **`thz-kernel`**:
   - **Framebuffer (`fb0`)**: RGBA32 software framebuffer (`Vec<u8>`) with 8x16 VGA bitmap font and 2D drawing primitives.
   - **VFS (`hier(7)`)**: In-memory BSD filesystem (`/boot`, `/etc`, `/dev` devfs, `/proc` procfs, `/home`, `/usr`, `/var`) with permissions, timestamps, symlinks, and deterministic snapshot export/import for IndexedDB persistence.
   - **Sysctl MIB**: Hierarchical `kern.*`, `hw.*`, `vm.*`, `net.*`, `machdep.*` tree.
   - **Process Table**: `PID 0 [kernel]`, `PID 1 /sbin/init`, daemons, shells, and Wayland clients with states and signals.
   - **Virtual Terminals (`vt(4)`)**: 4 VT100/ANSI terminals (`ttyv0`..`ttyv3`) with scrollback and SGR 16-color rendering.
   - **Clock & UART0**: Pure monotonic/epoch clock driven by host `now_ms: f64` (never `std::time` which panics on `wasm32-unknown-unknown`).
3. **`thz-boot`**: Interactive FreeBSD-inspired stage-2 `loader(8)` with 5-second autoboot countdown, single-user/verbose toggles, and interactive `OK ` prompt.
4. **`thz-userland`**: `/sbin/init` executing `/etc/rc`, POSIX/BSD shell (`sh`) with pipes, redirections, quoting, variable expansion, and 30+ BSD utilities + manpages.
5. **`thz-wayland`**: Software Wayland protocol server (`WlDisplay`, `WlRegistry`, `WlCompositor`, `WlShm`, `WlShmPool`, `WlBuffer`, `WlSurface`, `XdgToplevel`, `WlSeat`), server-side window manager (4 workspaces, panel, drag/resize, close/max/min, software cursor), and 5 native `wl_shm` clients (`thz-term`, `thz-files`, `thz-edit`, `thz-sysmon`, `thz-shm-demo`).
6. **`thz-wasm`**: `cdylib` exposing the C-ABI VM interface (`vm_init`, `vm_tick`, `vm_key_event`, `vm_mouse_event`, `vm_fb_ptr`, `vm_serial_read`, `vm_snapshot_*`, etc.).
7. **Browser VMM (`web/`)**: Thin TypeScript host managing `<canvas>` `ImageData` blitting (handling `wasmMemory.buffer` detachment on `memory.grow`), input capture, UART0 serial drawer, VT switching, and IndexedDB VFS snapshot persistence.

## Technical Transparency & Sandbox Boundaries

- **What runs natively in compiled WASM:** The entire bootloader, kernel, VFS, sysctl, process table, VT100 emulator, POSIX shell, BSD utilities, Wayland compositor, and all 5 `wl_shm` Wayland clients execute as compiled WebAssembly instructions in linear memory.
- **Browser sandbox boundaries:** WebAssembly in a browser cannot access raw x86 hardware, PCI devices, or raw TCP/IP sockets directly. Hardware devices are virtualized at the VMM boundary (`fb0` -> HTML5 Canvas, PS/2-style keyboard/mouse -> DOM events, UART0 -> VMM serial drawer, persistent storage -> IndexedDB VFS snapshots, clock -> `performance.now()` / `Date.now()`).

## Consequences

- Zero external Rust crates means ultra-fast, reproducible offline-capable builds and tiny WASM binary size.
- Direct WASM execution of the OS framebuffer and Wayland compositor achieves smooth 60 FPS desktop rendering without x86 emulation overhead.
- All scripts and configs use relative paths or environment variables (`$PSScriptRoot`, `$env:USERPROFILE`) for full portability.
