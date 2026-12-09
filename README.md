<p align="center">
  <img src="docs/assets/thz-os-logo.svg" width="140" alt="THZ-OS Logo" />
</p>

# THZ-OS Slackel Openbox Edition (`edition/slackel`)

Edição desktop ultraleve do **THZ-OS** baseada no **Slackel 8.0 Openbox (`x86_64`)** — **Slackware Current + `glibc` + SysV/BSD-style init + `slapt-get` + Openbox Cyber Dark** ([Manual Slackel](docs/manuals/THZ-OS-SLACKEL-MANUAL.md)).

## Branches Dedicadas do Ecossistema `THZ-OS`

- **Slackel Openbox Edition (`edition/slackel`):** Esta branch (`slackel/` + `benchmarks/`).
- **Chimera Linux Edition (`edition/chimera`):** Kernel Linux + Userland FreeBSD + `musl` + `dinit` + `apk` v3 (`chimera/`).
- **FreeBSD 15.1 Native (`edition/freebsd-15.1`):** FreeBSD 15.1-RELEASE + ZFS/UFS + Linuxulator (`distro/`).
- **Micro-OS WebAssembly & Bare-Metal UEFI (`WASM-Main`):** [`THZ-OS/thz-wasm`](https://github.com/THZ-OS/thz-wasm).

## Uso Rápido — Slackel Openbox (`slackel/`)

```powershell
# 1. Verificar dependências do host Windows + WSL2
.\slackel\thz-slackel.ps1 doctor

# 2. Construir todos os estágios (QCOW2, VDI, VMDK, VHDX + Live ISO)
.\slackel\thz-slackel.ps1 build

# 3. Ver status dos estágios e artefatos em dist/
.\slackel\thz-slackel.ps1 status

# 4. Executar no VirtualBox, QEMU ou Live ISO
.\slackel\thz-slackel.ps1 run
.\slackel\thz-slackel.ps1 run qemu
.\slackel\thz-slackel.ps1 run iso
```

## Documentação & Benchmark

- **Comparativo Empírico (FreeBSD vs Chimera vs Slackel):** [`NATIVE-EDITIONS-BENCHMARK.md`](docs/comparisons/NATIVE-EDITIONS-BENCHMARK.md)
- **ADR 0014:** [`0014-slackel-edition-and-native-comparison.md`](docs/adr/0014-slackel-edition-and-native-comparison.md)
- **Manual:** [`THZ-OS-SLACKEL-MANUAL.md`](docs/manuals/THZ-OS-SLACKEL-MANUAL.md)
