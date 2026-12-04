# Launch THZ-BSD Native (FreeBSD 15.1 + Linuxulator) in QEMU
param(
    [int]$MemoryMb = 4096,
    [int]$Cpus = 2
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$Disk = Join-Path $RepoRoot "dist\thz-bsd-native-amd64.qcow2"

if (-not (Test-Path $Disk)) {
    throw "Native disk image not found at $Disk. Run .\distro\build-native.ps1 first."
}

$qemu = Get-Command "qemu-system-x86_64" -ErrorAction SilentlyContinue
if (-not $qemu) {
    throw "qemu-system-x86_64 not found in PATH."
}

Write-Host "Starting THZ-BSD Native in QEMU (${MemoryMb}MB RAM, $Cpus vCPUs)..." -ForegroundColor Green
& $qemu.Source `
    -m $MemoryMb -smp $Cpus `
    -drive "file=$Disk,format=qcow2,if=virtio" `
    -netdev user,id=net0 -device virtio-net-pci,netdev=net0 `
    -vga std -device usb-ehci -device usb-tablet `
    -serial stdio
