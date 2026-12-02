# THZ-BSD (THZ-TinyOS)

A BSD-inspired operating system written in pure Rust and compiled directly to WebAssembly (`wasm32-unknown-unknown`), featuring a stage-2 `loader(8)` bootloader, monolithic-style kernel, `hier(7)` VFS, `sysctl` MIB, `vt(4)` virtual terminals, POSIX shell & BSD utilities, and a software Wayland compositor with native `wl_shm` graphical applications running at 60 FPS in your browser.

## Architecture

- **`crates/thz-abi`** — Shared OS ABI (`BootInfo`, `KeyEvent`, `MouseEvent`, `Errno`, `Syscall`, `Telemetry`)
- **`crates/thz-kernel`** — Framebuffer (`fb0`), 8x16 VGA font, VFS (`ufs-mem`, `devfs`, `procfs`), `sysctl`, `ProcessTable`, `vt(4)` ANSI/VT100 consoles, `dmesg` & UART0
- **`crates/thz-boot`** — Interactive BSD `loader(8)` with autoboot countdown and `OK` prompt
- **`crates/thz-userland`** — `/sbin/init`, `/etc/rc` boot runner, POSIX `sh` (pipes, redirections, variables), and 30+ BSD utilities + `man` pages
- **`crates/thz-wayland`** — Wayland protocol server (`wl_compositor`, `wl_shm`, `xdg_toplevel`, `wl_seat`), compositor/WM, and 5 native `wl_shm` clients (`thz-term`, `thz-files`, `thz-edit`, `thz-sysmon`, `thz-shm-demo`)
- **`crates/thz-wasm`** — WebAssembly VMM entry point (`cdylib`)
- **`web/`** — Vite + TypeScript browser VMM host (Canvas `fb0` blitter, input bridge, UART0 serial drawer, IndexedDB VFS snapshot persistence)

## Technical Transparency

- **Real compiled WASM OS:** Bootloader, kernel, VFS, process table, sysctl, VT100 consoles, POSIX shell, BSD utilities, Wayland compositor, and all `wl_shm` GUI clients run as compiled Rust/WASM in linear memory.
- **Browser VMM virtualization:** Hardware is virtualized at the WASM boundary (`fb0` -> `<canvas>`, keyboard/mouse -> DOM events, UART0 -> VMM serial drawer, storage -> IndexedDB snapshots, clock -> host timestamps).

## Building & Running

```powershell
# 1. Run all Rust unit & integration tests
cargo test --workspace

# 2. Build the WASM OS image (outputs web/public/thz_wasm.wasm)
.\scripts\build-wasm.ps1

# 3. Install frontend dependencies and start the browser VMM
cd web
pnpm install
pnpm dev
```

Open the URL printed by Vite (default `http://localhost:5173`).

## License

BSD-2-Clause
