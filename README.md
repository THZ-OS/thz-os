<p align="center">
  <img src="docs/assets/thz-os-logo.svg" width="140" alt="THZ-OS Logo" />
</p>

# THZ-OS Chimera Edition (`edition/chimera`)

Edição principal do **THZ-OS**, que une **Kernel Linux (`linux-lts`) + Userland FreeBSD + LLVM/Clang + `musl` + `dinit` + `apk` v3** com identidade visual **THZ-BSD Cyber Dark** ([Manual Chimera](docs/manuals/THZ-OS-CHIMERA-MANUAL.md)).

## Branches Dedicadas do Ecossistema `THZ-OS`

- **Chimera Linux Edition (`edition/chimera`):** Esta branch (`chimera/`).
- **Slackel Openbox Edition (`edition/slackel`):** Slackware Current + `glibc` + SysV/BSD-style init + Openbox (`slackel/`).
- **FreeBSD 15.1 Native (`edition/freebsd-15.1`):** FreeBSD 15.1-RELEASE + ZFS/UFS + Linuxulator (`distro/`).
- **Micro-OS WebAssembly & Bare-Metal UEFI (`WASM-Main`):** [`THZ-OS/thz-wasm`](https://github.com/THZ-OS/thz-wasm).
- **Ports & Mirror `pkg(8)`:** [`THZ-OS/thz-bsd-ports`](https://github.com/THZ-OS/thz-bsd-ports).

## Uso Rápido — THZ-OS Chimera Edition (`chimera/`)

```powershell
# 1. Verificar dependências do host Windows + WSL2
.\chimera\thz-chimera.ps1 doctor

# 2. Construir todos os estágios (QCOW2, VDI, VMDK, VHDX + Live ISO)
.\chimera\thz-chimera.ps1 build

# 3. Executar no VirtualBox (padrão UEFI + VBoxVGA), QEMU ou Live ISO
.\chimera\thz-chimera.ps1 run
.\chimera\thz-chimera.ps1 run qemu
.\chimera\thz-chimera.ps1 run iso
```

## Documentação

- **Decisões Arquiteturais (ADRs):** [`docs/adr/`](docs/adr/) ([ADR 0013 — Chimera Linux](docs/adr/0013-chimera-linux-base-derivation.md) | [ADR 0015 — Branches Dedicadas por Edição](docs/adr/0015-dedicated-branch-per-edition.md))
- **Manuais:** [`THZ-OS-CHIMERA-MANUAL.md`](docs/manuals/THZ-OS-CHIMERA-MANUAL.md)
