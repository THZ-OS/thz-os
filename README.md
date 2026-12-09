<p align="center">
  <img src="docs/assets/thz-os-logo.svg" width="140" alt="THZ-OS Logo" />
</p>

# THZ-BSD FreeBSD 15.1 Native (`edition/freebsd-15.1`)

Edição nativa do **THZ-OS** baseada em **FreeBSD 15.1-RELEASE + ZFS/UFS + `pkg(8)` + Linuxulator + XFCE4 Cyber Dark** ([Manual FreeBSD Native](docs/manuals/THZ-BSD-DISTRO-MANUAL.md)).

## Branches Dedicadas do Ecossistema `THZ-OS`

- **FreeBSD 15.1 Native (`edition/freebsd-15.1`):** Esta branch (`distro/`).
- **Chimera Linux Edition (`edition/chimera`):** Kernel Linux + Userland FreeBSD + `musl` + `dinit` + `apk` v3 (`chimera/`).
- **Slackel Openbox Edition (`edition/slackel`):** Slackware Current + `glibc` + SysV/BSD-style init + Openbox (`slackel/`).
- **Micro-OS WebAssembly & Bare-Metal UEFI (`WASM-Main`):** [`THZ-OS/thz-wasm`](https://github.com/THZ-OS/thz-wasm).
- **Ports & Mirror `pkg(8)`:** [`THZ-OS/thz-bsd-ports`](https://github.com/THZ-OS/thz-bsd-ports).

## Uso Rápido — FreeBSD 15.1 Native (`distro/`)

```powershell
# 1. Verificar dependências do host Windows + WSL2
.\distro\thz-distro.ps1 doctor

# 2. Construir todos os estágios
.\distro\thz-distro.ps1 build

# 3. Ver status dos estágios e artefatos em dist/
.\distro\thz-distro.ps1 status

# 4. Executar no VirtualBox ou QEMU
.\distro\thz-distro.ps1 run
.\distro\thz-distro.ps1 run qemu
```

## Documentação

- **Decisões Arquiteturais (ADRs):** [`docs/adr/`](docs/adr/) (destaque para [ADR 0008](docs/adr/0008-thz-bsd-native-freebsd-linuxulator-split.md) e [ADR 0009](docs/adr/0009-distro-multistage-pipeline-and-live-iso.md))
- **Manuais:** [`THZ-BSD-DISTRO-MANUAL.md`](docs/manuals/THZ-BSD-DISTRO-MANUAL.md)
