# ADR 0012: Separação do Sistema WASM/Micro-OS (`THZ-OS/thz-wasm`) da Linha Nativa (`THZ-OS/thz-os`)

- **Status:** Aceito
- **Data:** 2026-12-08
- **Relacionado:** [ADR 0008](./0008-thz-bsd-native-freebsd-linuxulator-split.md), [ADR 0011](./0011-pkg-mirror-update-server-and-openzfs-installer.md)

## Contexto

O repositório original concentrava duas arquiteturas distintas:
1. O **Micro-OS Rust `no_std`** (kernel próprio, Wayland `wl_shm`, VMM WebAssembly em `web/`, target bare-metal `thz-uefi`, `.thzpkg`, `thz-re`, `thz-lang`, `thz-forensics`, `thz-escpos`, etc.).
2. A distribuição **THZ-BSD Native** baseada em FreeBSD 15.1-RELEASE (`distro/` + `crates/thz-mkimage`).

Manter ambas na mesma branch principal gerava ruído no CI, no `Cargo.toml` e na organização da equipe/releases.

## Decisão Arquitetural

1. **Preservação em Branch `WASM-Main`:**
   - Criada a branch `WASM-Main` em `THZ-OS/thz-os` preservando o histórico completo do Micro-OS WASM/UEFI.
2. **Repositório Dedicado `THZ-OS/thz-wasm` (Privado):**
   - Criado o repositório privado [`THZ-OS/thz-wasm`](https://github.com/THZ-OS/thz-wasm) tendo `WASM-Main` como branch principal com todo o histórico intacto.
3. **Foco Exclusivo da Linha Nativa em `THZ-OS/thz-os`:**
   - A linha nativa mantém apenas `distro/`, `crates/thz-mkimage` (necessário para gerar a seed ISO `cidata` em Rust puro), `docs/` e CI focado em `thz-mkimage`.

## Consequências

- Ciclos de CI, PRs e releases do **THZ-BSD Native** ficam isolados, limpos e mais rápidos.
- O desenvolvimento do **THZ-BSD Micro-OS (WASM/UEFI)** segue de forma independente em `THZ-OS/thz-wasm` (`WASM-Main`) sem perda de histórico.
