# ADR 0003: `.thzpkg` Native Package Manager & Archive Format

- **Status:** Accepted
- **Date:** 2026-12-02
- **Project:** THZ-BSD (`THZ-TinyOS`)

## Context

To evolve THZ-BSD into a complete, self-contained operating system across both WebAssembly and Bare-Metal UEFI, it needs a native package format (`.thzpkg`) and package manager (`thzpkg`) analogous to `.deb`/`.rpm`/Slackware `.txz` — without relying on external C compression libraries (`zlib`/`xz`) that would break `no_std` or bloat the WASM/UEFI binaries.

## Architectural Decision

1. **Binary Archive Format (`.thzpkg`):**
   - **Header (16 bytes):**
     - `0..8`: Magic `b"THZPKG\x01\x00"` (version 1)
     - `8..12`: `uncompressed_size` (`u32` LE)
     - `12..16`: `crc32` (`u32` LE IEEE CRC32 over the uncompressed payload)
   - **Compressed Payload:** Pure-Rust `no_std` LZSS/byte-stream compressor (`thz-pkg::codec`) with strict bounds checks on decompression.
   - **Uncompressed Payload:**
     - Manifest (`name`, `version`, `arch`, `description`, `maintainer`, `license`, `depends` list).
     - File entries (`path`, `mode`, `data`).

2. **Package Database & Repository Layout:**
   - `/var/db/thzpkg/<name>.meta`: Installed package metadata + list of owned VFS file paths.
   - `/var/cache/thzpkg/*.thzpkg`: Local package cache & built-in repository seeded at `/sbin/init` with 5 ready-to-install packages (`bsd-fetch`, `fortune-bsd`, `thz-bench`, `sysaudit` depending on `bsd-fetch`, and `hello-dev`).

3. **Dependency & Reverse-Dependency Governance:**
   - `thzpkg install <name>` recursively resolves and installs missing dependencies from `/var/cache/thzpkg/` with cycle detection.
   - `thzpkg remove <name>` blocks removal if another installed package depends on `<name>` (unless `--force` is passed) and cleanly deletes all owned files + `.meta`.

4. **Shell `$PATH` Execution & Host Tooling:**
   - `/bin/sh` resolves non-builtin commands across `$PATH` (`/usr/local/bin`, `/bin`, etc.) in the VFS and executes installed `.thzpkg` scripts directly.
   - Host CLI `crates/thz-pkgbuild` (`pack`, `inspect`, `verify`) builds `.thzpkg` archives on Windows/Linux/macOS, and the Browser VMM includes an `Upload .thzpkg` button to inject local `.thzpkg` files into `/var/cache/thzpkg/`.
