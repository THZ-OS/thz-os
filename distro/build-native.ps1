# Backwards-compatible wrapper for .\distro\thz-distro.ps1 build
param(
    [string]$Release = "15.1-RELEASE",
    [ValidateSet("ufs", "zfs")][string]$Fs = "ufs",
    [string]$ImageSize = "20G",
    [switch]$SkipProvision,
    [switch]$ForceRedownload
)
$ErrorActionPreference = "Stop"
$cli = Join-Path $PSScriptRoot "thz-distro.ps1"
if ($SkipProvision) {
    & $cli build -From "01-fetch" -To "02-base" -Release $Release -Fs $Fs -ImageSize $ImageSize -Force:$ForceRedownload
} else {
    & $cli build -Release $Release -Fs $Fs -ImageSize $ImageSize -Force:$ForceRedownload
}
