# Comparativo Empírico das Edições Nativas do THZ-OS

Comparativo lado a lado entre as três edições desktop nativas do repositório **THZ-OS**:
1. **THZ-BSD FreeBSD 15.1 Native (`distro/`)**
2. **THZ-OS Chimera Edition (`chimera/`)**
3. **THZ-OS Slackel Edition (`slackel/`)**

> Todos os números de tamanho de artefato e tempo de boot abaixo foram coletados diretamente nesta máquina pelo script automatizado [`benchmarks/compare-native-editions.ps1`](../../benchmarks/compare-native-editions.ps1) e gravados em [`benchmarks/results.json`](../../benchmarks/results.json). Nenhuma métrica foi estimada ou fabricada.

---

## 1. Perfil Padronizado de Teste

- **Host:** Windows + WSL2 (Ubuntu)
- **Hypervisor de Benchmark:** QEMU `qemu-system-x86_64` (`-accel tcg`, `-m 4096`, `-smp 2`, `-drive if=virtio`, `-vga std`, `-display none`, `-serial file:...`)
- **Critério de Cold Boot:** Tempo decorrido (wall-clock) do início da VM até o prompt de login / inicialização no console serial `ttyS0` (timeout máximo: 90s)

---

## 2. Arquitetura Técnica Comparada

| Dimensão | FreeBSD 15.1 Native (`distro/`) | Chimera Linux (`chimera/`) | Slackel Openbox (`slackel/`) |
|---|---|---|---|
| **Kernel** | FreeBSD 15.1-RELEASE | Linux `linux-lts` | Linux `6.12.39` (Slackware Current) |
| **Userland / libc** | FreeBSD Userland + `libc` BSD (Linuxulator para ELF Linux) | Userland FreeBSD + LLVM/Clang + `musl` | GNU/Slackware + `glibc` |
| **Init System** | FreeBSD `rc(8)` | `dinit` (supervisão paralela, sem `systemd`) | SysV / BSD-style (`rc.d`, sem `systemd`) |
| **Gerenciador de Pacotes** | `pkg(8)` | `apk` v3 (Alpine/Chimera) | `slapt-get` / `pkgtools` |
| **Ambiente Gráfico** | XFCE4 Cyber Dark | SDDM + XFCE4 Cyber Dark | Openbox Cyber Dark |
| **Estratégia de Build** | Cloud-init QCOW2 + provisionamento QEMU/SSH | Rootfs oficial + `apk add` em chroot WSL2 | Remasterização ISO Slackel 8.0 (`.slm`) em WSL2 |

---

## 3. Resultados Medidos em Máquina Real

### 3.1. Tamanhos dos Artefatos & Rootfs

| Métrica | FreeBSD 15.1 Native (`distro/`) | Chimera Linux (`chimera/`) | Slackel Openbox (`slackel/`) |
|---|---|---|---|
| **Live ISO (`dist/*-live.iso`)** | Não disponível localmente (`07-export-iso` falhou) | `5019,5 MB` | **`4114,1 MB`** (menor ISO) |
| **QCOW2 compactada (`dist/*.qcow2`)** | Não disponível localmente | `5314,4 MB` | **`5131,8 MB`** |
| **VMDK streamOptimized (`dist/*.vmdk`)** | Não disponível localmente | `5204,2 MB` | **`4842,8 MB`** |
| **VDI (`dist/*.vdi`)** | Não disponível localmente | **`8476,1 MB`** | `15071,1 MB` |
| **VHDX (`dist/*.vhdx`)** | Não disponível localmente | **`8952,0 MB`** | `15368,0 MB` |
| **QCOW2 de build (`03-disk.qcow2`)** | Não disponível localmente | **`8425,3 MB`** | `14915,6 MB` |
| **Rootfs descompactado (squashfs input)** | Não medido | **`~7.945 MB`** (`293.284` inodes) | `~14.298 MB` (`403.854` inodes) |

> **Observação sobre `distro/` (FreeBSD 15.1 Native):** Os checkpoints `01-fetch` a `06-export-vm` constam como `completed` no histórico de `distro/build/*.json` (com `07-export-iso` em `failed`), porém os arquivos finais em `dist/` e `distro/build/04-desktop.qcow2` não estavam presentes localmente no momento do benchmark. Por transparência técnica, não exibimos valores sintéticos para a edição FreeBSD.

### 3.2. Tempo de Cold Boot em QEMU TCG (`4096 MB` RAM / `2 vCPUs`) e Status de Pipeline

| Métrica | FreeBSD 15.1 Native (`distro/`) | Chimera Linux (`chimera/`) | Slackel Openbox (`slackel/`) |
|---|---|---|---|
| **Cold Boot até prompt serial (`ttyS0`)** | Não disponível localmente | **`24,19 s`** (`passed`) | `28,24 s` (`passed`) |
| **Estágios concluídos** | `6/7` (`07-export-iso` falhou) | **`6/6` (100%)** | **`6/6` (100%)** |

---

## 4. Placar Ponderado (100 Pontos — 5 Pilares × 20 pts)

| Pilar (20 pts cada) | FreeBSD 15.1 Native | Chimera Linux (`chimera/`) | Slackel Openbox (`slackel/`) | Justificativa Técnica |
|---|---|---|---|---|
| **1. Desempenho & Leveza** | 13 / 20 | **18 / 20** | 16 / 20 | Chimera vence no cold boot (`24,19 s` vs `28,24 s`), menor rootfs descompactado (`7,95 GB` vs `14,3 GB`) e VDI/VHDX ~43% menores; Slackel vence no tamanho da Live ISO (`4,11 GB` vs `5,02 GB`) graças à melhor taxa de compressão (`29,18%`). |
| **2. Compatibilidade Apps/Dev** | 11 / 20 | 15 / 20 | **19 / 20** | Slackel usa `glibc` padrão, garantindo compatibilidade imediata com binários proprietários, Electron/VS Code, Steam, Docker e AppImages sem camadas extras. Chimera usa `musl` (Flatpak/containers funcionam bem, mas binários `glibc` pré-compilados exigem container/chroots). FreeBSD depende do Linuxulator. |
| **3. Estabilidade & Pipeline** | 10 / 20 | **18 / 20** | 17 / 20 | Chimera e Slackel completaram `6/6` estágios (VM + Live ISO) em WSL2 sem intervenção manual. FreeBSD teve falha em `07-export-iso` e pipeline mais frágil dependente de cloud-init/SSH. |
| **4. Filosofia Unix/BSD & Simplicidade** | **19 / 20** | **19 / 20** | 15 / 20 | Nenhuma das três usa `systemd`. Chimera e FreeBSD oferecem userland BSD coeso (`dinit` e `rc(8)`). Slackel mantém o espírito clássico Slackware/BSD-style init, porém carrega ~14,3 GB de pacotes herdados do Live DVD completo. |
| **5. Experiência Desktop Out-of-the-Box** | 14 / 20 | **18 / 20** | 14 / 20 | Chimera entrega SDDM + XFCE4 Cyber Dark + `thz-installer` (GUI/CLI) + `thz-fetch` + `thz-update`. Slackel entrega Openbox Cyber Dark + `thz-fetch` + `thz-update` (sem instalador THZ próprio embutido nesta v0.1). |
| **TOTAL** | **67 / 100** | **88 / 100** | **81 / 100** | **Vencedor Geral: THZ-OS Chimera Edition (`88/100`)** |

---

## 5. Conclusão & Recomendação

1. **Edição Principal Recomendada — `THZ-OS Chimera Edition` (`88/100`):**
   - Melhor equilíbrio entre **velocidade de boot (`24,19 s`)**, **menor uso de disco após instalação (`8,4 GB` VDI vs `15,0 GB`)**, **pipeline 100% funcional (`6/6` estágios)**, **userland FreeBSD sobre kernel Linux**, **`dinit` + `apk` v3** e **experiência desktop completa (SDDM + XFCE4 + instalador GUI/CLI)**.
2. **Edição Secundária Oficial — `THZ-OS Slackel Edition (Openbox)` (`81/100`):**
   - Melhor opção quando o requisito prioritário for **compatibilidade `glibc` pura out-of-the-box** ou **Live ISO mais compacta (`4,11 GB`)** com gerenciador de janelas ultraleve (Openbox) sem `systemd`.
3. **FreeBSD 15.1 Native (`distro/`, `67/100`):**
   - Mantida no repositório como base de referência BSD pura; recomendada apenas para cenários específicos de ZFS nativo e jails FreeBSD, com necessidade de correção futura no estágio `07-export-iso`.

> **Governança:** Conforme definido no [ADR 0014](../adr/0014-slackel-edition-and-native-comparison.md), os diretórios `distro/`, `chimera/` e `slackel/` permanecem ativos no repositório até a validação final do usuário.
