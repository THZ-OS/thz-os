# Marcos do Projeto THZ-TinyOS (THZ-BSD)

Resumo cronológico do que foi construído até o momento no repositório, organizado por data dos commits e marcos arquiteturais.

## Visão Geral do Estado Atual

- **Commits registrados:** 28 commits (distribuídos em 2 datas: `2026-12-02` e `2026-12-04`)
- **Marcos concluídos:** 9 marcos principais
- **Decisões Arquiteturais (ADRs):** 8 registros em [`docs/adr/`](../adr/)
- **Normas e Guias:** 3 documentos em [`docs/standards/`](../standards/)
- **Arquitetura Dual-Track:**
  1. **THZ-BSD Micro-OS (Rust `no_std` / WASM VMM / UEFI Bare-Metal):** kernel próprio, `loader(8)`, VFS, compositor Wayland, desktop MATE/Fluxbox, gerenciador `.thzpkg`/`.thzbuild`, suporte multi-formato/PE, e suíte de ecossistema (`thz-bench`, `thz-re`, `thz-lang`, Forense v2, `CpuGuardian`, `thz-clean`, `thz-escpos`).
  2. **THZ-BSD Native (`distro/`):** distribuição nativa baseada em **FreeBSD 15.1-RELEASE** + **Linuxulator**, com seed ISO `cidata` gerada em Rust puro (`thz-mkimage`), provisionamento automatizado, LightDM e launchers QEMU/VirtualBox.

---

## Índice por Data de Commit

| Data | Arquivo | Commits | Marcos Cobertos |
| :--- | :--- | :---: | :--- |
| `2026-12-02` | [2026-12-02.md](./2026-12-02.md) | 10 | Marcos 1 a 4 (Fundação, Kernel/Wayland/WASM, UEFI/mkimage, `.thzpkg`/multi-formato/normas, driver PS/2 ABNT2) |
| `2026-12-04` | [2026-12-04.md](./2026-12-04.md) | 18 | Marcos 5 a 9 (CI/CD, Desktop MATE + Forense, `thz-bench`/`.thzbuild`, Suíte `thz-re`/`thz-lang`, THZ-BSD Native FreeBSD 15.1) |

---

## Referências Relacionadas

- **ADRs (`docs/adr/`):** `0001` a `0008`
- **Normas (`docs/standards/`):**
  - [HARDWARE_COMPATIBILITY.md](../standards/HARDWARE_COMPATIBILITY.md)
  - [STANDARDS_COMPLIANCE.md](../standards/STANDARDS_COMPLIANCE.md)
  - [WM_SELECTION_GUIDE.md](../standards/WM_SELECTION_GUIDE.md)
