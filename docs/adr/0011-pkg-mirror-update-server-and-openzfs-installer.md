# ADR 0011: Mirror de Pacotes (`thz-bsd-ports`), Servidor de Atualização e Instalador OpenZFS GUI/CLI

- **Status:** Aceito
- **Data:** 2026-12-08
- **Relacionado:** [ADR 0010](./0010-thz-bsd-cyber-dark-branding-and-fast-boot.md)

## Contexto

Para elevar o **THZ-BSD Native** ao nível de distribuições como FreeBSD e GhostBSD com custo zero e infraestrutura 100% open-source, eram necessários:
1. Repositório separado para código de pacotes próprios, build farm e mirror `pkg(8)` pré-compilado.
2. Servidor e ferramenta unificada de atualização do sistema (`thz-update` + notificador gráfico + `bectl` OpenZFS Boot Environments).
3. Instalador embutido na Live ISO com experiência dupla: wizard gráfico estilo GhostBSD (OpenZFS) e interface CLI/TUI em `bsddialog` semelhante ao `bsdinstall` do FreeBSD.

## Decisões Arquiteturais

1. **Modelo Overlay + Repositório Dedicado (`thz-bsd-ports`):**
   - Os 35.000+ pacotes base continuam vindo dos mirrors oficiais do FreeBSD 15.1-RELEASE.
   - Os pacotes próprios e metadados da distro ficam no repositório público [`thz-bsd-ports`](https://github.com/lucasmrthomaz/thz-bsd-ports), compilados via **GitHub Actions (`vmactions/freebsd-vm`)** e servidos via **GitHub Pages** (`https://lucasmrthomaz.github.io/thz-bsd-ports/${ABI}/stable`).
   - Configurado no cliente via `/usr/local/etc/pkg/repos/THZ-BSD.conf` (`priority: 100`).

2. **Servidor de Atualização Unificado (`thz-update` + `thz-update-notifier`):**
   - `thz-update` suporta `check`, `upgrade`, `status` e `channel <stable|rolling>`.
   - Antes de aplicar `pkg upgrade`, se a raiz estiver em OpenZFS, cria automaticamente um *Boot Environment* de segurança via `bectl create thz-pre-update-<timestamp>`.
   - `thz-update-notifier` roda no login da sessão MATE via `/etc/xdg/autostart/thz-update-notifier.desktop` e notifica via `notify-send` quando há atualizações disponíveis.

3. **Instalador Embutido OpenZFS/UFS com Motor Único (`thz-install-core`):**
   - **Motor único:** `/usr/local/sbin/thz-install-core` executa detecção de discos (`--list-disks`), particionamento GPT (ESP UEFI + `freebsd-boot` BIOS + swap + `freebsd-zfs`/`freebsd-ufs`), criação de pool OpenZFS `zroot` com compressão `lz4` e Boot Environments (`zroot/ROOT/default`, `zroot/usr/home`, `zroot/var/log`, `zroot/tmp`), clonagem do sistema, `fstab`, `loader.conf` (`zfs_load="YES"`) e criação de usuário/hostname/keymap/timezone.
   - **CLI / TUI (`thz-installer`):** interface em `bsddialog` (padrão FreeBSD `bsdinstall`).
   - **GUI (`thz-installer-gui`):** assistente em Python 3 + GTK3 (Cyber Dark) com atalho no menu do desktop Live (`thz-installer.desktop`).

## Consequências

- Infraestrutura de build e distribuição 100% gratuita, auditável e reproduzível no GitHub.
- Usuários iniciantes têm instalação guiada em OpenZFS (estilo GhostBSD) e usuários avançados têm TUI `bsddialog` (estilo FreeBSD) compartilhando o mesmo motor.
