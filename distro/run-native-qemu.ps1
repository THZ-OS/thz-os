# Backwards-compatible wrapper for .\distro\thz-distro.ps1 run qemu
param(
    [int]$MemoryMb = 4096,
    [int]$Cpus = 2,
    [switch]$DebugMode
)
$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "thz-distro.ps1") run qemu -MemoryMb $MemoryMb -Cpus $Cpus -DebugMode:$DebugMode
