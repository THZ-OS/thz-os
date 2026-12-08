# Manual Operacional do THZ-BSD Native (`distro/`)

Guia completo de ponta a ponta para construir, verificar, executar, depurar e manter a distribuição **THZ-BSD Native** (baseada em **FreeBSD 15.1-RELEASE amd64** + **Linuxulator** + **MATE / Fluxbox** + **LightDM**).

---

## 1. Visão Geral e Arquitetura

O pipeline em `distro/` adota uma arquitetura **multi-estágio em 7 etapas** com **QCOW2 backing files** (overlays incrementais). Isso permite re-executar rapidamente apenas o estágio desejado (por exemplo, `04-desktop` ou `05-verify`) sem refazer o download ou a instalação do sistema base.

```text
01-fetch ──▶ 02-base ──▶ 03-core ──▶ 04-desktop ──▶ 05-verify ──┬──▶ 06-export-vm (.qcow2, .vdi, .vmdk, .vhdx)
                                                                └──▶ 07-export-iso (-live.iso UEFI+BIOS)
```

### Artefatos Finais Gerados em `dist/`
- `dist/thz-bsd-native-amd64.qcow2` — QEMU / KVM
- `dist/thz-bsd-native-amd64.vdi` — Oracle VirtualBox
- `dist/thz-bsd-native-amd64.vmdk` — VMware
- `dist/thz-bsd-native-amd64.vhdx` — Microsoft Hyper-V
- `dist/thz-bsd-native-amd64-live.iso` — Live ISO híbrida (UEFI + BIOS), bootando diretamente no **LightDM**

---

## 2. Pré-requisitos do Host (Windows)

Antes de iniciar qualquer build, valide as dependências do host com:

```powershell
.\distro\thz-distro.ps1 doctor
```

| Ferramenta | Obrigatória | Uso no Pipeline |
| :--- | :---: | :--- |
| `qemu-system-x86_64` | Sim | Provisionamento dos estágios `03`–`05`, `07` e execução via `run qemu`/`run iso` |
| `qemu-img` | Sim | Redimensionamento, *backing files* QCOW2 e conversão para VDI/VMDK/VHDX |
| `wsl` | Sim | Descompressão `.qcow2.xz` via `xz -dc` no estágio `02-base` |
| `cargo` | Sim | Compilação e execução do `thz-mkimage` para gerar seed ISOs (`cidata`) em Rust puro |
| `tar.exe` | Sim | Empacotamento do diretório `distro/overlay/` em `overlay.tar` |
| `VBoxManage` | Opcional | Execução e gerenciamento da VM no VirtualBox (`run vbox`) |

> [!NOTE]
> A descoberta de ferramentas em `distro/lib/common.ps1` usa variáveis dinâmicas (`$PSScriptRoot`, `${env:ProgramFiles}` e `PATH`), sem caminhos estáticos de usuário.

---

## 3. Estrutura de Arquivos em `distro/`

| Caminho | Função |
| :--- | :--- |
| `distro/thz-distro.ps1` | CLI unificada (`doctor`, `status`, `build`, `stage`, `run`, `clean`) |
| `distro/lib/common.ps1` | Biblioteca compartilhada: logging, estado JSON, QCOW2 overlays, `thz-mkimage` e QEMU |
| `distro/stages/01-fetch.ps1` .. `07-export-iso.ps1` | Scripts PowerShell idempotentes de cada estágio |
| `distro/provision/03-core.sh`, `04-desktop.sh`, `05-verify.sh`, `07-build-iso.sh` | Provisionadores POSIX (`/bin/sh`) executados dentro da VM FreeBSD |
| `distro/packages/core.txt` | Pacotes de dev, engenharia reversa, forense e Linuxulator (`debootstrap`, `linux_base-rl9`) |
| `distro/packages/desktop.txt` | Stack gráfico (`xorg-minimal`, `vesa`/`scfb`, `xwayland`, `labwc`, `wayfire`, `seatd`, `dbus`, `lightdm`, `mate`, `fluxbox`, `libreoffice`, fontes) |
| `distro/overlay/` | Configurações aplicadas no `/` do sistema (inclui `/etc/rc.conf.thz`, `rc.d/thz_gfx`, `thz-linux`, `thz-bootstrap-linux`, `xorg.conf.d`) |
| `distro/cache/`, `distro/build/`, `distro/logs/` | Diretórios de trabalho gerados em tempo de execução (ignorados no `.gitignore`) |
| `distro/build-native.ps1`, `run-native-qemu.ps1`, `run-native-vbox.ps1` | Wrappers de compatibilidade que delegam para `thz-distro.ps1` |

---

## 4. Referência da CLI (`thz-distro.ps1`)

```powershell
# Diagnóstico do ambiente
.\distro\thz-distro.ps1 doctor

# Ver estado dos 7 estágios e tamanhos dos artefatos em dist/
.\distro\thz-distro.ps1 status

# Build completo (01-fetch até 07-export-iso)
.\distro\thz-distro.ps1 build

# Build parcial a partir de um estágio (forçando re-execução)
.\distro\thz-distro.ps1 build -From 03-core -Force

# Executar apenas um estágio isolado
.\distro\thz-distro.ps1 stage 05-verify -Force

# Executar a distro gerada
.\distro\thz-distro.ps1 run qemu
.\distro\thz-distro.ps1 run vbox
.\distro\thz-distro.ps1 run iso

# Executar em modo debug (serial stdio no QEMU)
.\distro\thz-distro.ps1 run qemu -DebugMode
.\distro\thz-distro.ps1 run iso -DebugMode

# Limpar um estágio específico ou todos os diretórios build/ e logs/
.\distro\thz-distro.ps1 clean -Stage 04-desktop
.\distro\thz-distro.ps1 clean -All
```

### Parâmetros Opcionais
- `-Release` (padrão `15.1-RELEASE`), `-Fs` (`ufs` ou `zfs`, padrão `ufs`), `-ImageSize` (padrão `20G`)
- `-MemoryMb` (padrão `4096`), `-Cpus` (padrão `2`)
- `-VmName` (padrão `THZ-BSD-Native`), `-VboxType` (`gui`, `headless`, `separate`)
- `-Force` (ignora checkpoints concluídos e força reconstrução)

---

## 5. Detalhamento dos 7 Estágios

1. **`01-fetch`**: Baixa a imagem oficial CloudInit `FreeBSD-15.1-RELEASE-amd64-BASIC-CLOUDINIT-ufs.qcow2.xz` para `distro/cache/`.
2. **`02-base`**: Descompacta via WSL `xz -dc` para `distro/build/02-base.qcow2` e redimensiona para `20G`.
3. **`03-core`**: Cria overlay `03-core.qcow2` sobre `02-base.qcow2`, aplica `distro/overlay/`, configura `rc.conf.thz` e `loader.conf` (`vidconsole` primário), instala `packages/core.txt`, cria usuário `thz` (senha `thzbsd`) e inicializa o **Linuxulator**.
4. **`04-desktop`**: Cria overlay `04-desktop.qcow2` sobre `03-core.qcow2`, instala `packages/desktop.txt`, configura **LightDM** (`lightdm-gtk-greeter` + sessão `mate`), grava `~/.xinitrc` com layout ABNT2 e limpa cache do `pkg`.
5. **`05-verify`**: Cria overlay descartável `05-verify.qcow2` sobre `04-desktop.qcow2`, sobe a VM com `-vga std` e serial log (`distro/logs/05-verify-serial.log`), aguarda até 45s pelos processos `dbus-daemon`, `seatd`, `lightdm`, `Xorg` e `lightdm-gtk-greeter`, registrando `THZ_VERIFY_PASS` ou `THZ_VERIFY_FAIL`.
6. **`06-export-vm`**: Consolida `04-desktop.qcow2` para `dist/thz-bsd-native-amd64.qcow2`, `.vdi`, `.vmdk` e `.vhdx`.
7. **`07-export-iso`**: Sobe uma VM temporária FreeBSD anexando o disco consolidado (somente leitura) e um disco raw de saída, monta o root UFS, configura `/etc/fstab` Live (`cd9660` ro + `tmpfs` para `/tmp`, `/var/run`, `/var/log`, `/var/tmp`), gera imagem EFI (`efiboot.img`) e cria a ISO híbrida UEFI+BIOS com `makefs`.

### Credenciais Padrão da Distro
- **Usuário:** `thz` | **Senha:** `thzbsd` (grupos `wheel`, `video`, `operator`)
- **Root:** `root` | **Senha:** `thzbsd`

### Auto-Detecção Gráfica no Boot (`rc.d/thz_gfx`)
O serviço `distro/overlay/usr/local/etc/rc.d/thz_gfx` executa antes do `lightdm` (`# BEFORE: lightdm`), consulta `sysctl -n machdep.bootmethod` e gera `/usr/local/etc/X11/xorg.conf.d/10-thz-video.conf`:
- **UEFI:** seleciona `scfb` (se `scfb_drv.so` estiver presente).
- **BIOS:** seleciona `vesa`.

---

## 6. Execução e Atualização Automática no VirtualBox

Ao executar `.\distro\thz-distro.ps1 run vbox`:
- Se a VM `THZ-BSD-Native` estiver **em execução**, o comando avisa para desligá-la antes de anexar um `.vdi` novo.
- Se a VM já existir e estiver **desligada**, o comando desanexa automaticamente a porta SATA 0, remove o registro de UUID antigo via `VBoxManage closemedium disk` (sem apagar o arquivo físico) e reanexa o `dist\thz-bsd-native-amd64.vdi` mais recente antes de iniciar a VM.

---

## 7. Troubleshooting e Recuperação

### 7.1. VM cai no *single-user mode* (`UNEXPECTED SOFT UPDATE INCONSISTENCY; RUN fsck MANUALLY`)
**Causa:** Ocorre quando o sistema de arquivos UFS sofre desligamento abrupto antes do flush completo e o FreeBSD está com `fsck_y_enable="NO"`.

**Prevenção já aplicada no pipeline:**
- `distro/overlay/etc/rc.conf.thz` define `fsck_y_enable="YES"` e `background_fsck="NO"`, reparando inconsistências automaticamente no boot.
- Todos os estágios de provisionamento (`03-core`, `04-desktop`, `05-verify`, `07-export-iso`) executam `sync && sync && shutdown -p now`.

**Como recuperar uma VM que já abriu nessa tela:**
1. Pressione `Enter` para abrir `/bin/sh`.
2. Execute `fsck -y`.
3. Execute `reboot` (ou desligue e gere uma imagem limpa com `.\distro\thz-distro.ps1 build -From 03-core -Force`).

### 7.2. Falha no estágio `05-verify` (LightDM / Xorg não subiu)
- Inspecione `distro/logs/05-verify-serial.log`.
- Em caso de `THZ_VERIFY_FAIL`, o próprio script `05-verify.sh` já anexa `ps aux`, os últimos 60 registros de `/var/log/lightdm/lightdm.log` e `/var/log/Xorg.0.log`, além do conteúdo de `10-thz-video.conf`.

### 7.3. Linuxulator sem rede durante o `03-core`
- Se o espelho Debian estiver inacessível durante o provisionamento, o `03-core.sh` emite apenas um aviso (`[WARN]`) e conclui normalmente. Dentro da VM já ligada, execute:
  ```sh
  sudo thz-bootstrap-linux
  ```

---

## 8. Referências Relacionadas
- [distro/README.md](../../distro/README.md) — Resumo rápido na raiz de `distro/`
- [ADR 0008](../adr/0008-thz-bsd-native-freebsd-linuxulator-split.md) — Separação THZ-BSD Native (FreeBSD + Linuxulator)
- [ADR 0009](../adr/0009-distro-multistage-pipeline-and-live-iso.md) — Decisões arquiteturais do pipeline multi-estágio e Live ISO
