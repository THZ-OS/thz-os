# ADR 0013: Derivação do THZ-OS sobre Chimera Linux (Kernel Linux + Userland FreeBSD)

- **Status:** Aceito
- **Data:** 2026-12-08
- **Relacionado:** [ADR 0008](./0008-thz-bsd-native-freebsd-linuxulator-split.md), [ADR 0009](./0009-distro-multistage-pipeline-and-live-iso.md), [ADR 0010](./0010-thz-bsd-cyber-dark-branding-and-fast-boot.md)

## Contexto

O THZ-OS busca unir a **experiência e ferramentas BSD** com a **compatibilidade total de hardware, drivers e software Linux**:
- Na tentativa anterior com FreeBSD 15.1 + Linuxulator (`distro/`), o módulo `linux64.ko` falhou na imagem CloudInit (`symbol execve_block_wait undefined`) e o suporte nativo a drivers de vídeo modernos em VMs/bare-metal exigia contornos constantes.
- O **Chimera Linux** resolve exatamente essa fronteira na arquitetura: utiliza **Kernel Linux (`linux-lts`)** com **userland FreeBSD** (compilado com **LLVM/Clang** e **musl libc**), **`dinit`** como init/supervisor rápido (sem systemd) e **`apk` v3** como gerenciador de pacotes binários.

## Decisões Arquiteturais

1. **Nova Base Oficial do THZ-OS (`chimera/`):**
   - A derivação principal do **THZ-OS** passa a ser construída sobre **Chimera Linux `x86_64` (`ROOTFS-full`)**, mantendo `distro/` (FreeBSD 15.1 Native) preservado como legado/referência no repositório.
2. **Pipeline Multi-Estágio em 6 Etapas (`chimera/thz-chimera.ps1`):**
   - `01-fetch`: consulta `https://repo.chimera-linux.org/live/latest/sha256sums.txt`, resolve o tarball `chimera-linux-x86_64-ROOTFS-*-full.tar.gz` mais recente e valida o checksum SHA-256.
   - `02-rootfs`: extrai e provisiona o rootfs via WSL2 (`chimera/provision/02-provision-rootfs.sh`), instala `packages/core.txt` + `packages/desktop.txt` via `apk`, aplica o overlay **THZ-BSD Cyber Dark** (`THZ Kinetic Slash`, `SDDM`, `XFCE4`, `thz-fetch`, `thz-update`, instalador `thz-install-core`/`thz-installer`/`thz-installer-gui`) e habilita serviços no `dinit` (`dinitctl -o enable`).
   - `03-disk-image`: monta imagem de disco GPT (BIOS + UEFI ESP + ext4) e instala GRUB2 híbrido (`chimera/provision/03-build-disk.sh`).
   - `04-verify`: sobe a VM em QEMU validando boot do kernel Linux, `dinit`, `dbus`, `sddm` e `Xorg` (`THZ_VERIFY_PASS`).
   - `05-export-vm`: exporta formatos compactados/dinâmicos em `dist/thz-os-chimera-amd64.{qcow2,vdi,vmdk,vhdx}`.
   - `06-export-iso`: gera Live ISO híbrida (UEFI + BIOS) com `squashfs` + `grub-mkrescue`/`xorriso` em `dist/thz-os-chimera-amd64-live.iso`.
3. **Execução Padrão em VirtualBox (`vbox`):**
   - `.\chimera\thz-chimera.ps1 run` usa `vbox` como padrão (com atualização automática de UUID `.vdi` via `VBoxManage closemedium disk`), suportando também `qemu` e `iso`.

## Consequências

- Compatibilidade nativa de hardware e aceleração Linux (`linux-lts`, `mesa-dri`, `pipewire`, `NetworkManager`) aliada ao userland FreeBSD e ferramentas enxutas (`dinit`, `doas`, `apk`).
- Base sólida e reproduzível para futuras derivações exclusivas do THZ-OS.
