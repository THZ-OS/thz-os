<p align="center">
  <img src="docs/assets/thz-os-logo.svg" width="140" alt="THZ-OS Logo" />
</p>

# THZ-OS

Sistema operacional desktop e workstation que une **Kernel Linux (`linux-lts`) + Userland FreeBSD + LLVM/Clang + `musl` + `dinit` + `apk` v3**, derivado do **Chimera Linux** com identidade visual **THZ-BSD Cyber Dark**.

## Ecossistema `THZ-OS`

- **Edição Principal — Chimera Linux Base (`chimera/`):** Kernel Linux + Userland FreeBSD, `dinit`, `apk` v3, SDDM + XFCE4 Cyber Dark, `thz-fetch`, `thz-update` e instalador embutido GUI/CLI ([Manual Chimera](docs/manuals/THZ-OS-CHIMERA-MANUAL.md)).
- **Edição Secundária — Slackel Openbox (`slackel/`):** Slackware Current + `glibc`, SysV/BSD-style init, `slapt-get` + Openbox Cyber Dark ([Manual Slackel](docs/manuals/THZ-OS-SLACKEL-MANUAL.md)).
- **Linha FreeBSD 15.1 Native (`distro/`):** Edição baseada em FreeBSD 15.1-RELEASE + Linuxulator (`v0.1.0-alpha`, [Manual FreeBSD Native](docs/manuals/THZ-BSD-DISTRO-MANUAL.md)).
- **Micro-OS WebAssembly & Bare-Metal UEFI:** [`THZ-OS/thz-wasm`](https://github.com/THZ-OS/thz-wasm) (branch `WASM-Main`, também preservada em `THZ-OS/thz-os`).
- **Ports & Mirror `pkg(8)`:** [`THZ-OS/thz-bsd-ports`](https://github.com/THZ-OS/thz-bsd-ports).

## Uso Rápido — THZ-OS (Chimera Edition)

```powershell
# 1. Verificar dependências do host Windows + WSL2
.\chimera\thz-chimera.ps1 doctor

# 2. Construir todos os estágios (QCOW2, VDI, VMDK, VHDX + Live ISO)
.\chimera\thz-chimera.ps1 build

# 3. Executar no VirtualBox (padrão), QEMU ou Live ISO
.\chimera\thz-chimera.ps1 run
.\chimera\thz-chimera.ps1 run qemu
.\chimera\thz-chimera.ps1 run iso
```

## Documentação

- **Decisões Arquiteturais (ADRs):** [`docs/adr/`](docs/adr/) (destaque para [ADR 0013 — Chimera Linux](docs/adr/0013-chimera-linux-base-derivation.md) e [ADR 0014 — Slackel & Comparativo Nativo](docs/adr/0014-slackel-edition-and-native-comparison.md))
- **Comparativo Empírico (FreeBSD vs Chimera vs Slackel):** [`NATIVE-EDITIONS-BENCHMARK.md`](docs/comparisons/NATIVE-EDITIONS-BENCHMARK.md)
- **Marcos Cronológicos:** [`docs/milestones/`](docs/milestones/)
- **Manuais:** [`THZ-OS-CHIMERA-MANUAL.md`](docs/manuals/THZ-OS-CHIMERA-MANUAL.md) | [`THZ-OS-SLACKEL-MANUAL.md`](docs/manuals/THZ-OS-SLACKEL-MANUAL.md) | [`THZ-BSD-DISTRO-MANUAL.md`](docs/manuals/THZ-BSD-DISTRO-MANUAL.md)
