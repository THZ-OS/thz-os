# THZ-OS Slackel Edition (`slackel/`)

Edição desktop ultraleve do **THZ-OS** baseada no **Slackel 8.0 Openbox (x86_64)** — **Slackware Current + `glibc` + SysV/BSD-style init + `slapt-get` + Openbox**, com identidade **THZ-OS Cyber Dark**.

## Uso Rápido

```powershell
# 1. Verificar dependências do host Windows + WSL2
.\slackel\thz-slackel.ps1 doctor

# 2. Construir todos os estágios (01-fetch -> 06-export-iso)
.\slackel\thz-slackel.ps1 build

# 3. Ver status dos estágios e artefatos em dist/
.\slackel\thz-slackel.ps1 status

# 4. Executar no QEMU, Live ISO ou VirtualBox
.\slackel\thz-slackel.ps1 run qemu
.\slackel\thz-slackel.ps1 run iso
.\slackel\thz-slackel.ps1 run vbox
```

## Credenciais Padrão
- **Usuário:** `thz` / senha `thzbsd`
- **Root:** `root` / senha `thzbsd`

## Estágios do Pipeline
1. `01-fetch`: Baixa e valida MD5 da ISO oficial `slackellive64-openbox-8.0.iso`.
2. `02-rootfs`: Extrai os módulos squashfs da ISO em `/var/tmp/thz_slackel_rootfs`, aplica o overlay Cyber Dark e gera `02-rootfs.tar`.
3. `03-disk-image`: Gera imagem GPT híbrida (BIOS + UEFI ESP + ext4 + GRUB2) e converte para `03-disk.qcow2`.
4. `04-verify`: Valida boot headless em QEMU via console serial (`ttyS0`).
5. `05-export-vm`: Exporta `thz-os-slackel-amd64.{qcow2,vdi,vmdk,vhdx}` para `dist/`.
6. `06-export-iso`: Gera `dist/thz-os-slackel-amd64-live.iso` híbrida (BIOS + UEFI) com `mksquashfs -comp zstd` e `grub-mkrescue -iso-level 3`.
