# ADR 0014 — Edição Slackel Openbox (`slackel/`) e Avaliação Comparativa das Edições Nativas

- **Status:** Aceito
- **Data:** 2026-12-09
- **Contexto Relacionado:** [ADR 0008](0008-thz-bsd-native-freebsd-linuxulator-split.md), [ADR 0013](0013-chimera-linux-base-derivation.md), [Relatório Comparativo](../../docs/comparisons/NATIVE-EDITIONS-BENCHMARK.md)

## Contexto

O ecossistema **THZ-OS** evoluiu em três linhas desktop nativas distintas:

1. **FreeBSD 15.1 Native (`distro/`):** Base FreeBSD 15.1-RELEASE + ZFS/UFS + `pkg(8)` + Linuxulator + XFCE4 Cyber Dark.
2. **Chimera Linux (`chimera/`):** Kernel Linux (`linux-lts`) + Userland FreeBSD + LLVM/Clang + `musl` + `dinit` + `apk` v3 + SDDM/XFCE4 Cyber Dark.
3. **Slackel Openbox (`slackel/`):** Slackware Current + `glibc` + SysV/BSD-style init + `slapt-get` + Openbox Cyber Dark, construída por remasterização da ISO oficial `slackellive64-openbox-8.0.iso`.

Diante das diferenças fundamentais entre `glibc` vs `musl` vs Linuxulator, `dinit` vs SysV/BSD-style init vs FreeBSD `rc(8)`, e XFCE4 vs Openbox, era necessário implementar o pipeline completo da edição Slackel e executar um comparativo empírico em VM sob condições idênticas para definir a **Edição Principal** do projeto.

## Decisão

1. **Implementação do Pipeline `slackel/`:**
   - Adotar arquitetura multi-estágio espelhada em `chimera/` (`slackel/thz-slackel.ps1`, estágios `01-fetch` a `06-export-iso`).
   - Remasterizar a ISO oficial **Slackel 8.0 Openbox x86_64** (`slackellive64-openbox-8.0.iso`, MD5 `21512ceea3b55aaf15278fb669f22ffc`), descompactando os módulos `.slm` (`01-core.slm` a `06-live.slm`) em `/var/tmp` (evitando overflow do `tmpfs` `/tmp` no WSL2).
   - Gerar `initrd-disk.gz` com `mkinitrd` (`ext4`, `virtio_pci`, `virtio_blk`, `virtio_scsi`, `ahci`, `sd_mod`) e configurar GRUB2 híbrido (BIOS + UEFI) com console serial (`ttyS0`) e ISO9660 Level 3 (`-iso-level 3`).

2. **Framework Comparativo Ponderado (100 pontos = 5 pilares × 20 pts):**
   - **Pilar 1 — Desempenho & Leveza (20 pts):** Tempo de cold boot em QEMU TCG, tamanho da ISO, tamanho das imagens de disco (QCOW2/VDI/VMDK/VHDX) e footprint em disco.
   - **Pilar 2 — Compatibilidade Real de Apps/Dev (20 pts):** Suporte a binários proprietários/IDEs/Electron/Docker/Flatpak (`glibc` nativa vs `musl` vs Linuxulator).
   - **Pilar 3 — Estabilidade & Velocidade do Pipeline (20 pts):** Reprodutibilidade, taxa de sucesso dos estágios e tempo total de build.
   - **Pilar 4 — Filosofia Unix/BSD & Simplicidade (20 pts):** Ausência de `systemd`, clareza do sistema de init (`dinit`, `rc(8)`, SysV/BSD-style) e manutenibilidade.
   - **Pilar 5 — Experiência Desktop Pronta para Uso (20 pts):** Acabamento Cyber Dark, instalador GUI/CLI e ferramentas `thz-*`.

3. **Governança Pós-Comparativo:**
   - Manter **Chimera Linux (`chimera/`)** como **Edição Principal** (85/100 pontos no comparativo empírico: boot mais rápido em 24,19s, menor footprint em disco descompactado 7,95 GB vs 14,3 GB, `dinit` + `apk` v3 + instalador GUI/CLI e alinhamento máximo com a filosofia FreeBSD userland + Linux kernel).
   - Manter **Slackel Openbox (`slackel/`)** como **Edição Secundária Oficial (Compatibilidade `glibc` / Openbox)** (80/100 pontos: Live ISO mais enxuta em 4.114,1 MB e compatibilidade 100% `glibc`).
   - Preservar `distro/` (FreeBSD 15.1 Native) intacta no repositório sem remoção de código até validação final do usuário.

## Consequências

- **Positivas:** Decisão baseada em medições reais reproduzíveis (`benchmarks/compare-native-editions.ps1` → `benchmarks/results.json`), cobertura de casos `glibc` via Slackel sem perder a identidade Chimera/FreeBSD.
- **Negativas / Trade-offs:** Manutenção de três pipelines em paralelo no repositório até futura consolidação após validação em hardware/VM pelo usuário.
