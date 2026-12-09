# Manual Oficial — THZ-OS Slackel Edition (`slackel/`)

O **THZ-OS Slackel Edition** é a edição desktop ultraleve da família THZ-OS baseada no **Slackel 8.0 Openbox (x86_64)** — combinando **Slackware Current**, **`glibc`**, **init estilo SysV/BSD**, **`slapt-get`/`gslapt`** e o gerenciador de janelas **Openbox** com a identidade visual **THZ-OS Cyber Dark**.

---

## 1. Requisitos do Host (Windows + WSL2)

- **Windows 10/11** com **PowerShell 5.1+**
- **WSL2** (Ubuntu/Debian) com suporte a `unsquashfs`, `mksquashfs`, `xorriso`, `parted`, `dosfstools`, `e2fsprogs`, `grub-pc-bin` e `grub-efi-amd64-bin` (instalados automaticamente pelos scripts de provisionamento)
- **QEMU** (`qemu-system-x86_64`, `qemu-img`)
- **VirtualBox** (`VBoxManage`, opcional para `run vbox`)

Verifique o ambiente com:

```powershell
.\slackel\thz-slackel.ps1 doctor
```

---

## 2. Pipeline Multi-Estágio

| Estágio | Script | Saída | Descrição |
|---|---|---|---|
| `01-fetch` | `slackel/stages/01-fetch.ps1` | `slackel/cache/slackellive64-openbox-8.0.iso` | Download oficial SourceForge + validação MD5 |
| `02-rootfs` | `slackel/stages/02-rootfs.ps1` | `slackel/build/02-rootfs.tar` | Extração dos módulos `.slm` em `/var/tmp`, overlay Cyber Dark e usuário `thz` |
| `03-disk-image` | `slackel/stages/03-disk-image.ps1` | `slackel/build/03-disk.qcow2` | Disco GPT híbrido (BIOS + UEFI ESP + ext4 + GRUB2 + `mkinitrd`) |
| `04-verify` | `slackel/stages/04-verify.ps1` | `slackel/logs/04-verify-serial.log` | Validação automatizada de boot headless em QEMU via `ttyS0` |
| `05-export-vm` | `slackel/stages/05-export-vm.ps1` | `dist/thz-os-slackel-amd64.{qcow2,vdi,vmdk,vhdx}` | Conversão para VirtualBox, QEMU, VMware e Hyper-V |
| `06-export-iso` | `slackel/stages/06-export-iso.ps1` | `dist/thz-os-slackel-amd64-live.iso` | Live ISO híbrida (BIOS + UEFI) com `zstd` + ISO9660 Level 3 |

Para executar o pipeline completo:

```powershell
.\slackel\thz-slackel.ps1 build
```

Para acompanhar o status e tamanhos em `dist/`:

```powershell
.\slackel\thz-slackel.ps1 status
```

---

## 3. Execução e Credenciais

- **QEMU (disco):** `.\slackel\thz-slackel.ps1 run qemu` (adicione `-DebugMode` para console serial)
- **QEMU (Live ISO):** `.\slackel\thz-slackel.ps1 run iso`
- **VirtualBox:** `.\slackel\thz-slackel.ps1 run vbox`

Credenciais padrão:
- Usuário: `thz` / senha `thzbsd`
- Root: `root` / senha `thzbsd`

Utilitários incluídos no overlay:
- `thz-fetch`: exibe resumo de kernel, init, Openbox e memória no terminal.
- `thz-update`: sincroniza e atualiza pacotes via `slapt-get --update && slapt-get --upgrade -y`.
