# Marcos do Projeto THZ-OS (`THZ-TinyOS`)

Resumo cronológico do que foi construído até o momento no repositório, organizado por data dos commits e marcos arquiteturais.

## Visão Geral do Estado Atual

- **Organização GitHub:** [`THZ-OS`](https://github.com/THZ-OS) (`thz-os`, `thz-bsd-ports`, `thz-wasm`)
- **Marcos concluídos:** 14 marcos principais (2026-12-02 a 2026-12-10)
- **Decisões Arquiteturais (ADRs):** 14 registros em [`docs/adr/`](../adr/) (0001–0013, 0015)
- **Arquitetura Atual:**
  1. **THZ-OS Chimera Edition (`chimera/`):** Nova base oficial unindo **Kernel Linux (`linux-lts`) + Userland FreeBSD + LLVM/Clang + `musl` + `dinit` + `apk` v3**, com visual Cyber Dark (`SDDM` + `XFCE4` + `THZ Kinetic Slash`), `thz-fetch`, `thz-update` e instalador duplo GUI/CLI.
  2. **THZ-BSD FreeBSD Native (`distro/`):** Linha FreeBSD 15.1-RELEASE + Linuxulator (`v0.1.0-alpha`).
  3. **THZ-BSD Micro-OS (`THZ-OS/thz-wasm`):** Kernel Rust `no_std`, Wayland e WASM/UEFI preservados na branch `WASM-Main`.

---

## Índice por Data

| Data | Arquivo | Marcos Cobertos |
| :--- | :--- | :--- |
| `2026-12-02` | [2026-12-02.md](./2026-12-02.md) | Marcos 1 a 4 (Fundação, Kernel/Wayland/WASM, UEFI/mkimage, `.thzpkg`/normas, driver PS/2 ABNT2) |
| `2026-12-04` | [2026-12-04.md](./2026-12-04.md) | Marcos 5 a 9 (CI/CD, Desktop MATE + Forense, `thz-bench`, Suíte `thz-re`/`thz-lang`, THZ-BSD Native FreeBSD 15.1) |
| `2026-12-08` | [2026-12-08.md](./2026-12-08.md) | Marcos 10 a 13 (Pipeline 7 estágios `v0.1.0-alpha`, Cyber Dark + Logo Oficial, Org `THZ-OS`, Derivação **Chimera Linux**) |
| `2026-12-10` | [2026-12-10.md](./2026-12-10.md) | Marco 14 (Isolamento das Edições por branch `edition/*` + correção do login gráfico SDDM — CRLF no overlay matava a sessão XFCE) |
