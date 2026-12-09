# ADR 0015 — Branches Dedicadas por Edição do THZ-OS

- **Status:** Aceito
- **Data:** 2026-12-09
- **Contexto Relacionado:** [ADR 0012](0012-split-wasm-micro-os-from-thz-bsd-native.md), [ADR 0013](0013-chimera-linux-base-derivation.md), [ADR 0014](0014-slackel-edition-and-native-comparison.md)

## Contexto

Com a evolução paralela de três edições desktop nativas (`chimera/`, `slackel/`, `distro/`) além do Micro-OS WebAssembly (`WASM-Main`), manter todos os pipelines misturados na mesma branch dificultava a governança, aumentava o ruído de diffs e misturava responsabilidades de build.

## Decisão

Adotar uma **branch dedicada por edição oficial do THZ-OS**, preservando apenas a infraestrutura compartilhada (`.agents/`, `.github/`, `.gitignore`, `Cargo.toml`, `crates/`, `docs/`):

| Branch | Edição | Diretório Principal | Base Técnica |
|---|---|---|---|
| `edition/chimera` | **THZ-OS Chimera Edition** (Principal) | `chimera/` | Linux `linux-lts` + Userland FreeBSD + `musl` + `dinit` + `apk` v3 + XFCE4 |
| `edition/slackel` | **THZ-OS Slackel Edition** (Secundária) | `slackel/` + `benchmarks/` | Slackware Current + `glibc` + SysV/BSD-style init + `slapt-get` + Openbox |
| `edition/freebsd-15.1` | **THZ-BSD FreeBSD 15.1 Native** | `distro/` | FreeBSD 15.1-RELEASE + ZFS/UFS + `pkg(8)` + Linuxulator + XFCE4 |
| `WASM-Main` | **THZ-WASM Micro-OS** | `THZ-OS/thz-wasm` | Bare-metal UEFI + Rust + WebAssembly |

## Consequências

- Cada edição tem histórico limpo, `README.md` focado e zero interferência de arquivos de outras edições.
- Artefatos locais (`*/cache/`, `*/build/`, `*/logs/`, `dist/`, `benchmarks/tmp/`) são ignorados globalmente pelo `.gitignore` em todas as branches.
