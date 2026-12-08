<p align="center">
  <img src="docs/assets/thz-os-logo.svg" width="140" alt="THZ-OS Logo" />
</p>

# THZ-OS (`THZ-BSD Native`)

Distribuição desktop e workstation baseada em **FreeBSD 15.1-RELEASE (`amd64`)** + **Linuxulator**, com identidade visual **THZ-BSD Cyber Dark**, boot rápido com aceleração WHPX, instalador embutido **OpenZFS / UFS (GUI GTK3 + CLI `bsddialog`)**, servidor de atualização (`thz-update`) e pipeline modular em 7 estágios (`distro/`).

## Ecossistema `THZ-OS`

- **Distribuição Nativa (este repositório):** [`THZ-OS/thz-os`](https://github.com/THZ-OS/thz-os)
- **Micro-OS WebAssembly & Bare-Metal UEFI:** [`THZ-OS/thz-wasm`](https://github.com/THZ-OS/thz-wasm) (branch `WASM-Main`, também preservada em `THZ-OS/thz-os` na branch `WASM-Main`)
- **Ports & Mirror `pkg(8)`:** [`THZ-OS/thz-bsd-ports`](https://github.com/THZ-OS/thz-bsd-ports) (`https://thz-os.github.io/thz-bsd-ports/`)

## Estrutura do Repositório

- **`distro/`** — Pipeline multi-estágio (`thz-distro.ps1`), provisionadores POSIX (`provision/`), listas de pacotes (`packages/`), serviço gráfico `rc.d/thz_gfx`, bootloader Lua `loader(8)`, tema Cyber Dark, `thz-update` e instalador OpenZFS (`thz-install-core`, `thz-installer`, `thz-installer-gui`).
- **`crates/thz-mkimage`** — Construtor em Rust puro de imagens FAT16, GPT e ISO 9660 (`--cidata` para seed ISO `nuageinit`).
- **`docs/`** — Decisões arquiteturais ([`docs/adr/`](docs/adr/)), marcos ([`docs/milestones/`](docs/milestones/)), normas ([`docs/standards/`](docs/standards/)) e [Manual Operacional da Distro](docs/manuals/THZ-BSD-DISTRO-MANUAL.md).

## Uso Rápido

```powershell
# 1. Verificar dependências do host Windows
.\distro\thz-distro.ps1 doctor

# 2. Construir todos os estágios (QCOW2, VDI, VMDK, VHDX + Live ISO)
.\distro\thz-distro.ps1 build

# 3. Executar no VirtualBox, QEMU ou Live ISO
.\distro\thz-distro.ps1 run vbox
.\distro\thz-distro.ps1 run qemu
.\distro\thz-distro.ps1 run iso
```
