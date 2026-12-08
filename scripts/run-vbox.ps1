# VirtualBox EFI VM Launcher for THZ-BSD
param(
    [string]$VmName = "THZ-BSD",
    [ValidateSet("gui", "headless", "separate")]
    [string]$Type = "gui",
    [switch]$Rebuild
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$IsoPath = Join-Path $RepoRoot "dist\thz-bsd-1.0-amd64.iso"

if ($Rebuild -or -not (Test-Path $IsoPath)) {
    & (Join-Path $PSScriptRoot "build-all.ps1")
    if ($LASTEXITCODE -ne 0) { throw "Build failed" }
}

$vbox = Get-Command "VBoxManage" -ErrorAction SilentlyContinue
if (-not $vbox) {
    $defaultVbox = Join-Path ${env:ProgramFiles} "Oracle\VirtualBox\VBoxManage.exe"
    if (Test-Path $defaultVbox) {
        $vbox = Get-Item $defaultVbox
    }
    else {
        throw "VirtualBox (VBoxManage) not found. Install VirtualBox or use .\scripts\run-qemu.ps1 instead."
    }
}

$vboxExe = if ($vbox.Source) { $vbox.Source } else { $vbox.FullName }

# Create VM automatically if it does not exist yet
$existing = & $vboxExe list vms | Select-String "`"$VmName`""
if (-not $existing) {
    Write-Host "VM '$VmName' not found. Creating it with create-vbox-vm.ps1..." -ForegroundColor Yellow
    & (Join-Path $PSScriptRoot "create-vbox-vm.ps1") -VmName $VmName
    if ($LASTEXITCODE -ne 0) { throw "Failed to create VirtualBox VM '$VmName'" }
}

# Check if already running
$running = & $vboxExe list runningvms | Select-String "`"$VmName`""
if ($running) {
    Write-Host "VirtualBox VM '$VmName' is already running." -ForegroundColor Cyan
    exit 0
}

# Ensure ISO is attached before starting
& $vboxExe storageattach $VmName --storagectl "SATA" --port 0 --device 0 --type dvddrive --medium $IsoPath
if ($LASTEXITCODE -ne 0) { throw "Failed to attach ISO $IsoPath to VM '$VmName'" }

Write-Host "Starting VirtualBox EFI VM '$VmName' (mode: $Type)..." -ForegroundColor Green
& $vboxExe startvm $VmName --type $Type
if ($LASTEXITCODE -ne 0) { throw "Failed to start VirtualBox VM '$VmName'" }
