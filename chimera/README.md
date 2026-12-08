# THZ-OS Chimera Edition (`chimera/`)

Pipeline modular de 6 estágios para construir o **THZ-OS** sobre o **Chimera Linux** (Kernel Linux `linux-lts` + Userland FreeBSD + LLVM/Clang + `musl` + `dinit` + `apk` v3).

## Estágios

| Estágio | Script | Descrição |
| :--- | :--- | :--- |
| `01-fetch` | `stages/01-fetch.ps1` | Baixa o `chimera-linux-x86_64-ROOTFS-*-full.tar.gz` oficial e valida `sha256sums.txt` |
| `02-rootfs` | `stages/02-rootfs.ps1` | Provisiona rootfs via WSL2 chroot (`apk`, `dinit`, SDDM, XFCE4, Cyber Dark, `thz-fetch`, `thz-update`, instalador) |
| `03-disk-image` | `stages/03-disk-image.ps1` | Gera imagem GPT híbrida (BIOS + UEFI ESP + ext4) com GRUB2 |
| `04-verify` | `stages/04-verify.ps1` | Valida boot automático no QEMU verificando `dinit`, `dbus`, `sddm` e `Xorg` |
| `05-export-vm` | `stages/05-export-vm.ps1` | Exporta `.qcow2` (comprimido), `.vdi`, `.vmdk` (`streamOptimized`) e `.vhdx` (`dynamic`) em `dist/` |
| `06-export-iso` | `stages/06-export-iso.ps1` | Gera Live ISO híbrida UEFI+BIOS (`squashfs` + `grub-mkrescue`) em `dist/` |

## Uso Rápido

```powershell
.\chimera\thz-chimera.ps1 doctor
.\chimera\thz-chimera.ps1 status
.\chimera\thz-chimera.ps1 build
.\chimera\thz-chimera.ps1 run        # VirtualBox (padrão)
.\chimera\thz-chimera.ps1 run qemu   # QEMU
.\chimera\thz-chimera.ps1 run iso    # Live ISO
```

Documentação completa em [THZ-OS-CHIMERA-MANUAL.md](../docs/manuals/THZ-OS-CHIMERA-MANUAL.md).
