# Backwards-compatible wrapper for .\distro\thz-distro.ps1 run vbox
param(
    [string]$VmName = "THZ-BSD-Native",
    [int]$MemoryMb = 4096,
    [int]$Cpus = 2,
    [ValidateSet("gui", "headless", "separate")][string]$Type = "gui"
)
$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "thz-distro.ps1") run vbox -VmName $VmName -MemoryMb $MemoryMb -Cpus $Cpus -VboxType $Type
