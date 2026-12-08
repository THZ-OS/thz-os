# THZ-BSD Standards Compliance Matrix

THZ-BSD aligns its architecture, interfaces, and documentation with international ISO/IEC standards and open-source community specifications:

| Standard / Specification | Scope in THZ-BSD | Implementation Reference |
|---|---|---|
| **ISO/IEC 9945 (POSIX.1-2017)** | Shell (`sh`), pipelines, redirections, `Errno`, file modes, `stat`, `mkdir`, `ps`, `kill`, `$PATH` | `crates/thz-abi`, `crates/thz-userland` |
| **ISO/IEC 9660 + El Torito** | Bootable `.iso` image generation (`CD001`, PVD, Boot Catalog Platform `0xEF`) | `crates/thz-mkimage/src/iso9660.rs` |
| **UEFI Specification 2.10** | `efi_main`, `BootServices`, `RuntimeServices`, `GOP`, `SimplePointer`, GPT Protective MBR + CRC32 | `crates/thz-uefi`, `crates/thz-mkimage/src/gpt.rs` |
| **ISO/IEC/IEEE 42010** | Architecture Decision Records (ADRs) capturing context, decisions, and consequences | `docs/adr/0001..0004` |
| **ISO/IEC 25010** | Software quality model: Portability (`no_std` + `wasm32` + `uefi`), Reliability (CRC32), Usability (`loader(8)` + Wayland) | Workspace-wide |
| **ISO/IEC 27001 / 27002** | Integrity verification (IEEE CRC32 on `.thzpkg` & GPT headers), bounds-checked decompression, least-privilege `sysctl` RO/RW split | `crates/thz-pkg`, `crates/thz-kernel/src/sysctl.rs` |
| **BSD `hier(7)`** | Standard directory hierarchy (`/boot`, `/dev`, `/etc`, `/home`, `/proc`, `/sbin`, `/usr/local`, `/var/db`) | `crates/thz-kernel/src/vfs.rs` |
| **Wayland & XDG Base** | `wl_display`, `wl_compositor`, `wl_shm`, `wl_shm_pool`, `wl_surface`, `xdg_toplevel`, `wl_seat` | `crates/thz-wayland` |
| **SemVer 2.0.0 & SPDX** | Package versioning (`1.0.0`) and `BSD-2-Clause` SPDX licensing | `Cargo.toml`, `crates/thz-pkg` |
| **Conventional Commits 1.0** | Atomic feature branches (`feat/...`, `fix/...`) and structured commit messages | Git history |
