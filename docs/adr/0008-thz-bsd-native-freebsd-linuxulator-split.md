# ADR-0008: THZ-BSD Native (FreeBSD 15.1 + Linuxulator) & Edge (WASM) Split

- **Status:** Accepted
- **Date:** 2026-12-04
- **Branch:** `feat/thz-ecosystem-suite`

## Context
Running full desktop applications such as LibreOffice, GTK3/GTK4, X11/XWayland, and Linux-only reverse engineering tools requires a complete POSIX kernel with MMU virtual memory, dynamic ELF linking, shared C/C++ libraries, and persistent block storage. Meanwhile, the pure-Rust `no_std` + `alloc` kernel (`crates/`) remains ideal as a lightweight browser/edge runtime (`wasm32-unknown-unknown`).

## Decision
Split **THZ-BSD** into two distinct, complementary targets:
1. **THZ-BSD Native (`distro/`):**
   - Built on **FreeBSD 14.2-RELEASE (`amd64`)** (aligned with GhostBSD and BSD `ports`/source-first heritage).
   - Provides native `pkg` installation of **Labwc/Wayfire (Wayland)**, **XWayland**, **MATE**, **Fluxbox**, **LibreOffice**, **GTK3/4**, **radare2**, **sleuthkit**, **nmap**, **tcpdump**, and **gdb**.
   - Enables **FreeBSD Linuxulator** (`linux_enable="YES"`, `linux64`) with a **Debian bookworm (`amd64` `glibc`)** userland in `/compat/debian` (`thz-bootstrap-linux` + `thz-linux` wrapper) sharing `/home`, `/tmp/.X11-unix`, and `WAYLAND_DISPLAY` so Linux binaries run seamlessly alongside FreeBSD apps.
   - Provisioned reproducibly via `distro/build-native.ps1` (`qcow2` for QEMU and `vdi` for VirtualBox).
2. **THZ-BSD Edge (`crates/` + `web/`):**
   - Keeps the pure-Rust `no_std` kernel, `thz-lang`, `thz-re`, `thz-forensics`, `thz-escpos`, and `thz-wayland` targeting `wasm32-unknown-unknown` and minimal UEFI images.

## Consequences
- No mocks are used to simulate LibreOffice or GTK inside the `no_std` kernel.
- Both variants share the **THZ-BSD** identity and tooling roadmap while respecting each target's real OS boundaries.
