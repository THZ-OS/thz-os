# ADR 0010: Identidade Visual THZ-BSD Cyber Dark e Otimizações de Boot Rápido

- **Status:** Aceito
- **Data:** 2026-12-08
- **Relacionado:** [ADR 0009](./0009-distro-multistage-pipeline-and-live-iso.md)

## Contexto

Com o pipeline multi-estágio funcional, a imagem resultante do FreeBSD 15.1-RELEASE apresentava dois pontos críticos para a experiência final do usuário:
1. Visual padrão genérico do MATE (`TraditionalOk`, terminal bege e Greeter sem branding próprio).
2. Tempo de inicialização lento devido à espera padrão de 10s no `loader(8)`, sondas de hardware legado (`fdc0`, `ppc0`, USB wait), `sendmail`, `defaultroute_delay` e execução em QEMU via emulação `TCG` pura.

## Decisões Arquiteturais

1. **Identidade Visual Oficial — THZ-BSD Cyber Dark:**
   - **Bootloader (`loader(8)` Lua):** `boot/lua/brand-thz.lua` e `boot/lua/logo-thz.lua` com arte ASCII em ciano (`loader_brand="thz"`, `loader_logo="thz"`, `loader_color="YES"`).
   - **Wallpaper Vetorial 1080p:** `/usr/local/share/backgrounds/thz-bsd/thz-cyber-dark.svg` (gradiente `#050914` → `#071a2f`, grade ciano sutil e emblema geométrico THZ-BSD), compartilhado entre LightDM e MATE Desktop.
   - **LightDM & MATE:** Tema `Arc-Dark` + ícones `Papirus-Dark` (com fallback automático para `BlackMATE` / `mate` em `04-desktop.sh` se algum pacote estiver ausente no mirror), configurados via `lightdm-gtk-greeter.conf` e `99_thz-bsd.gschema.override`.
   - **Terminal & Shell:** Perfil Cyber Dark no `mate-terminal` (`#0d1117` fundo, `#e6edf3` texto, `#38bdf8` destaque), prompt ciano e banner `thz-fetch` automático em shells interativos.

2. **Boot Ultra-Rápido e Aceleração de Hardware:**
   - **`boot/loader.conf.thz`:** `autoboot_delay="2"`, `boot_mute="YES"`, `kern.cam.boot_delay="0"`, `hw.usb.no_boot_wait="1"`, `hint.fdc.0.disabled="1"`, `hint.ppc.0.disabled="1"`.
   - **`etc/rc.conf.thz`:** `background_dhclient="YES"`, `defaultroute_delay="0"`, `sendmail_*="NO/NONE"`, `dumpdev="NO"`, `clear_tmp_enable="YES"`.
   - **QEMU WHPX:** `Invoke-QemuStageVm` (`common.ps1`) e `run qemu`/`run iso` (`thz-distro.ps1`) passam `-accel whpx,kernel-irqchip=off -accel tcg` para usar aceleração via Windows Hypervisor Platform com fallback automático para TCG.

## Consequências

- O usuário identifica a assinatura visual **THZ-BSD Cyber Dark** desde o bootloader `loader(8)` até o LightDM, desktop MATE e terminal (`thz-fetch`).
- O tempo de boot cai drasticamente tanto no QEMU (WHPX + redução de timeouts) quanto no VirtualBox e Live ISO.
