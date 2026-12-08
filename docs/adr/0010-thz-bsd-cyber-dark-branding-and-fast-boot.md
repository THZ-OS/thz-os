# ADR 0010: Identidade Visual THZ-BSD Cyber Dark, Bootloader Lua e Fast-Boot

- **Status:** Aceito
- **Data:** 2026-12-08
- **Relacionado:** [ADR 0009](./0009-distro-multistage-pipeline-and-live-iso.md)

## Contexto

A primeira imagem funcional do THZ-BSD Native inicializava no LightDM e no MATE com aparência padrão do FreeBSD/MATE (`TraditionalOk`, fundo padrão, terminal claro), menu `loader(8)` genérico esperando 10 segundos e boot lento em emulação QEMU (`TCG` puro) além de sondas de hardware/serviços desnecessários (`sendmail`, `fdc0`, `ppc0`, `defaultroute_delay`, `usb_wait`).

## Decisões Arquiteturais

1. **Identidade Visual Oficial — THZ-BSD Cyber Dark:**
   - **Bootloader (`loader(8)` Lua):** `/boot/lua/local.lua` registra `brand` e `logo` customizados `"thz"` com arte ASCII ciano (`loader_brand="thz"`, `loader_logo="thz"`, `loader_color="YES"`).
   - **Wallpaper:** SVG vetorial 1920x1080 (`thz-cyber-dark.svg`) compartilhado entre LightDM e MATE.
   - **LightDM & MATE:** `Arc-Dark` + `Papirus-Dark` (com fallback automático para `BlackMATE`/`mate`), terminal `#0d1117` com acentos ciano `#38bdf8` via `99_thz-bsd.gschema.override`.
   - **Terminal & Banner:** comando `thz-fetch` em `/usr/local/bin/thz-fetch` executado automaticamente em shells interativos (`/home/thz/.shrc`) com prompt ciano/azul.

2. **Otimizações de Fast-Boot:**
   - **`/boot/loader.conf.thz`:** `autoboot_delay="2"`, `boot_mute="YES"`, `kern.cam.boot_delay="0"`, `hw.usb.no_boot_wait="1"`, `hint.fdc.0.disabled="1"`, `hint.ppc.0.disabled="1"`.
   - **`/etc/rc.conf.thz`:** `background_dhclient="YES"`, `defaultroute_delay="0"`, `sendmail_*="NONE/NO"`, `dumpdev="NO"`, `clear_tmp_enable="YES"`.
   - **QEMU Hardware Acceleration:** `-accel whpx,kernel-irqchip=off -accel tcg` em `common.ps1`, `thz-distro.ps1` (`run qemu`/`run iso`) e `07-export-iso.ps1`, usando Hyper-V WHPX quando disponível com fallback automático para TCG.

## Consequências

- Experiência visual coesa e reconhecível desde o bootloader até o terminal.
- Redução drástica do tempo de boot tanto no host Windows (WHPX) quanto em qualquer hypervisor/hardware (corte de delays de boot e `rc.d`).
