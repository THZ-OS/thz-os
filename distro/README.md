# THZ-BSD Native (`distro/`) — Pipeline Multi-Estágio

Pipeline modular, idempotente e auditável para construir, verificar, depurar e exportar a distribuição **THZ-BSD Native** (FreeBSD 15.1-RELEASE + Linuxulator + MATE/Fluxbox + LightDM).

## Arquitetura dos 7 Estágios

Cada estágio gera seu próprio checkpoint em `distro/build/` (usando *QCOW2 backing files* para economia de disco e re-execução rápida) e registra saída detalhada em `distro/logs/<estagio>.log`.

```text
01-fetch ──▶ 02-base ──▶ 03-core ──▶ 04-desktop ──▶ 05-verify ──┬──▶ 06-export-vm (.qcow2, .vdi, .vmdk, .vhdx)
                                                                └──▶ 07-export-iso (-live.iso UEFI+BIOS)
```

| Estágio | Script | Descrição | Saída Principal |
| :--- | :--- | :--- | :--- |
| `01-fetch` | `stages/01-fetch.ps1` | Baixa imagem base oficial FreeBSD `amd64` CloudInit | `distro/cache/FreeBSD-*.qcow2.xz` |
| `02-base` | `stages/02-base.ps1` | Descompacta via WSL `xz` e redimensiona disco base | `distro/build/02-base.qcow2` |
| `03-core` | `stages/03-core.ps1` | Aplica overlay, cria usuário `thz`, instala `packages/core.txt` e Linuxulator | `distro/build/03-core.qcow2` |
| `04-desktop` | `stages/04-desktop.ps1` | Instala `packages/desktop.txt` (Xorg, Wayland, LightDM, MATE, Fluxbox, LibreOffice) | `distro/build/04-desktop.qcow2` |
| `05-verify` | `stages/05-verify.ps1` | Boot de validação verificando `dbus`, `seatd`, `lightdm`, `Xorg`, `greeter` | `distro/logs/05-verify-guest.log` |
| `06-export-vm` | `stages/06-export-vm.ps1` | Consolida imagem final e exporta QCOW2, VDI, VMDK e VHDX | `dist/thz-bsd-native-amd64.*` |
| `07-export-iso` | `stages/07-export-iso.ps1` | Gera Live ISO híbrida (UEFI+BIOS) via VM FreeBSD (`makefs`) | `dist/thz-bsd-native-amd64-live.iso` |

## Uso Rápido (`thz-distro.ps1`)

```powershell
# 1. Verificar dependências do host (QEMU, WSL, Cargo, VirtualBox, etc.)
.\distro\thz-distro.ps1 doctor

# 2. Ver status atual de cada estágio
.\distro\thz-distro.ps1 status

# 3. Executar o pipeline completo (01-fetch até 07-export-iso)
.\distro\thz-distro.ps1 build

# 4. Re-executar apenas a partir de um estágio (ex.: desktop -> export)
.\distro\thz-distro.ps1 build -From 04-desktop -Force

# 5. Executar um único estágio isolado
.\distro\thz-distro.ps1 stage 05-verify -Force

# 6. Rodar a distro gerada (QEMU, VirtualBox ou Live ISO)
.\distro\thz-distro.ps1 run qemu
.\distro\thz-distro.ps1 run vbox
.\distro\thz-distro.ps1 run iso

# 7. Modo debug (console serial + log detalhado)
.\distro\thz-distro.ps1 run qemu -DebugMode

# 8. Limpar checkpoints intermediários ou tudo
.\distro\thz-distro.ps1 clean -Stage 04-desktop
.\distro\thz-distro.ps1 clean -All
```

## Wrappers de Compatibilidade

Os scripts anteriores continuam funcionando como atalhos para o novo pipeline:
- `.\distro\build-native.ps1` -> executa `thz-distro.ps1 build`
- `.\distro\run-native-qemu.ps1` -> executa `thz-distro.ps1 run qemu`
- `.\distro\run-native-vbox.ps1` -> executa `thz-distro.ps1 run vbox`

## Debug e Diagnóstico

- Logs de cada estágio no host: `distro/logs/<estagio>.log`
- Relatório de verificação do guest (`05-verify`): `distro/logs/05-verify-serial.log` (procure por `THZ_VERIFY_PASS` ou `THZ_VERIFY_FAIL`).
- Auto-detecção gráfica no boot: `distro/overlay/usr/local/etc/rc.d/thz_gfx` gera `/usr/local/etc/X11/xorg.conf.d/10-thz-video.conf` automaticamente conforme `machdep.bootmethod` (`UEFI` -> `scfb`, BIOS -> `vesa`).
- Atualização automática no VirtualBox: `run vbox` desanexa e limpa o registro de UUID antigo do `.vdi` (`VBoxManage closemedium disk`) antes de reanexar o disco recém-exportado (desde que a VM esteja desligada).
- Proteção UFS contra *single-user mode*: `distro/overlay/etc/rc.conf.thz` habilita `fsck_y_enable="YES"` e `background_fsck="NO"`, e os estágios executam `sync && sync` antes de `shutdown -p now`.

Para o manual completo de operação e troubleshooting, consulte [THZ-BSD-DISTRO-MANUAL.md](../docs/manuals/THZ-BSD-DISTRO-MANUAL.md).
