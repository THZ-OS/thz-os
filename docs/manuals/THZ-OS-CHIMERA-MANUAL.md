# Manual Operacional — THZ-OS Chimera Edition (`chimera/`)

Guia completo para construir, verificar, executar e depurar o **THZ-OS** baseado em **Chimera Linux** (**Kernel Linux `linux-lts` + Userland FreeBSD + LLVM/Clang + `musl` + `dinit` + `apk` v3**).

---

## 1. Arquitetura dos 6 Estágios

```text
01-fetch (ROOTFS-full + sha256) ──▶ 02-rootfs (WSL2 chroot + apk + dinit + Cyber Dark)
    ──▶ 03-disk-image (GPT + GRUB2 BIOS/UEFI) ──▶ 04-verify (Boot QEMU + SDDM/Xorg)
    ├──▶ 05-export-vm (.qcow2, .vdi, .vmdk, .vhdx)
    └──▶ 06-export-iso (Live ISO híbrida squashfs + grub-mkrescue)
```

## 2. Pré-requisitos do Host (Windows + WSL2)

```powershell
.\chimera\thz-chimera.ps1 doctor
```

- **Windows:** `qemu-system-x86_64`, `qemu-img`, `wsl`, `tar.exe`, `VBoxManage` (opcional).
- **WSL2 (Ubuntu/Debian):** `tar`, `e2fsprogs` (`mkfs.ext4`), `dosfstools` (`mkfs.fat`), `parted`, `grub-pc-bin`, `grub-efi-amd64-bin`, `xorriso`, `squashfs-tools` (`mksquashfs`), `mtools`.

## 3. Comandos da CLI (`thz-chimera.ps1`)

```powershell
# Diagnóstico do ambiente e ferramentas
.\chimera\thz-chimera.ps1 doctor

# Status dos 6 estágios e arquivos em dist/
.\chimera\thz-chimera.ps1 status

# Executar pipeline completo (01-fetch até 06-export-iso)
.\chimera\thz-chimera.ps1 build

# Executar um estágio isolado
.\chimera\thz-chimera.ps1 stage 01-fetch
.\chimera\thz-chimera.ps1 stage 02-rootfs -Force

# Executar a distro gerada (padrão: VirtualBox)
.\chimera\thz-chimera.ps1 run
.\chimera\thz-chimera.ps1 run qemu
.\chimera\thz-chimera.ps1 run iso

# Limpar checkpoints ou logs
.\chimera\thz-chimera.ps1 clean -Stage 02-rootfs
.\chimera\thz-chimera.ps1 clean -All
```

## 4. Credenciais e Ferramentas Dentro do Sistema

- **Usuário padrão:** `thz` | **Senha:** `thzbsd` (configurado com `doas` via `/etc/doas.conf`)
- **Root:** `root` | **Senha:** `thzbsd`
- **Banner do sistema:** `thz-fetch` (executado automaticamente em shells interativos)
- **Atualização (`apk`):** `doas thz-update status|check|upgrade`
- **Instalador embutido:**
  - GUI (GTK3): `thz-installer-gui` (atalho no menu *System -> Install THZ-OS*)
  - CLI/TUI (`dialog`): `doas thz-installer`
  - Motor compartilhado: `thz-install-core`

### Troubleshooting — SDDM pisca e volta ao login (sem erro na tela)

Se o autologin não entra e o login manual com `thz`/`thzbsd` só pisca a tela e volta ao greeter **sem mensagem de erro**, a sessão está morrendo ao iniciar (a autenticação passou — login no console tty funciona). Diagnóstico dentro do guest (console tty ou serial):

```sh
cat ~/.local/share/sddm/xorg-session.log   # log efetivo da sessão SDDM/X11
ps aux | grep -E 'sddm|elogind|dbus-daemon'
od -c ~/.profile | head                    # \r\n = CRLF (proibido no guest)
```

Causa conhecida (corrigida em 2026-12-10): arquivos do overlay com **CRLF** (checkout Windows). O `/bin/sh` da Chimera aborta ao executar `. "$HOME/.shrc"\r` dentro de `~/.profile`, matando o `Xsession` antes do `exec startxfce4`. A correção está em três camadas: `.gitattributes` forçando LF em `chimera/overlay|provision|packages`, remoção de `\r` no stage `02-rootfs` (com assert que falha o build) e `~/.profile` mínimo (só `export ENV`). O stage `04-verify` agora exige sessão XFCE real via autologin — prompt serial sozinho não aprova mais o build.

## 5. Referências

- [ADR 0013 — Derivação sobre Chimera Linux](../adr/0013-chimera-linux-base-derivation.md)
- [chimera/README.md](../../chimera/README.md)
