# ADR 0009: Pipeline Multi-Estágio do THZ-BSD Native e Geração de Live ISO

- **Status:** Aceito
- **Data:** 2026-12-06
- **Relacionado:** [ADR 0008](./0008-thz-bsd-native-freebsd-linuxulator-split.md)

## Contexto

O builder anterior (`distro/build-native.ps1` + `distro/provision.sh`) executava todo o ciclo em um único bloco monolítico: download, descompressão, instalação de todos os pacotes, configuração de sistema e exportação. Qualquer falha no ambiente gráfico ou ajuste de configuração exigia re-executar o provisionamento completo, além de não gerar todos os formatos de VM esperados (`.qcow2`, `.vdi`, `.vmdk`, `.vhdx`) nem uma `.iso` Live bootável diretamente no LightDM.

## Decisões Arquiteturais

1. **Formatos Finais de Saída:**
   - Imagens de VM em `dist/`: `thz-bsd-native-amd64.qcow2`, `.vdi`, `.vmdk` e `.vhdx`.
   - Live ISO híbrida (UEFI + BIOS): `dist/thz-bsd-native-amd64-live.iso`, bootando diretamente no **LightDM** (com `tmpfs` para áreas graváveis no modo Live).

2. **Pipeline Modular em 7 Estágios com Checkpoints QCOW2 (Backing Files):**
   - `01-fetch`: download e verificação da imagem base oficial FreeBSD 15.1-RELEASE.
   - `02-base`: descompressão (`freebsd-15.1-RELEASE-ufs-base.qcow2`), resize e bootstrap inicial de overlay/sysrc.
   - `03-core`: overlay QCOW2 (`backing_file` -> `02-base`), pacotes de desenvolvimento, forense e Linuxulator (`distro/packages/core.txt`).
   - `04-desktop`: overlay QCOW2 (`backing_file` -> `03-core`), stack gráfico Xorg/Wayland, LightDM, MATE, Fluxbox, LibreOffice e fontes (`distro/packages/desktop.txt`).
   - `05-verify`: boot automatizado de validação (com overlay descartável/verificação) checando `dbus`, `seatd`, `lightdm`, `Xorg` e `lightdm-gtk-greeter`, exportando logs e marcador `THZ_VERIFY_PASS`/`THZ_VERIFY_FAIL`.
   - `06-export-vm`: flatten/consolidação para `dist/thz-bsd-native-amd64.qcow2` e conversão para `.vdi`, `.vmdk` e `.vhdx`.
   - `07-export-iso`: construção nativa da Live ISO híbrida dentro de uma VM FreeBSD usando `makefs` + El Torito (BIOS `cdboot` + UEFI `efiboot.img`).

3. **Auto-Detecção Gráfica no Boot (`rc.d/thz_gfx`):**
   - Serviço `rc.d` executado antes do `lightdm` (`# BEFORE: lightdm`) que inspeciona `sysctl -n machdep.bootmethod` (`UEFI` -> `scfb`, BIOS -> `vesa`) e gera `/usr/local/etc/X11/xorg.conf.d/10-thz-video.conf`, garantindo boot gráfico consistente em QEMU, VirtualBox, VMware, Hyper-V e ISO.

4. **CLI Unificada e Wrappers de Compatibilidade:**
   - CLI principal: `distro/thz-distro.ps1` com subcomandos `doctor`, `status`, `build`, `stage`, `run` e `clean`.
   - Wrappers legados (`build-native.ps1`, `run-native-qemu.ps1`, `run-native-vbox.ps1`) preservados delegando para `thz-distro.ps1`.

## Consequências

- Re-executar apenas o estágio `04-desktop` ou `05-verify` leva segundos/poucos minutos sem refazer download ou `03-core`.
- Cada estágio possui estado em `distro/build/<stage>.json` e log dedicado em `distro/logs/<stage>.log`, facilitando diagnóstico e manutenção.
