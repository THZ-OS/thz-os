# Create (if missing) and start THZ-BSD Native (FreeBSD 15.1 + Linuxulator) in VirtualBox
param(
    [string]$VmName = "THZ-BSD-Native",
    [int]$MemoryMb = 4096,
    [int]$Cpus = 2,
    [ValidateSet("gui", "headless", "separate")]
    [string]$Type = "gui"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$VdiPath = Join-Path $RepoRoot "dist\thz-bsd-native-amd64.vdi"

if (-not (Test-Path $VdiPath)) {
    throw "Native VDI image not found at $VdiPath. Run .\distro\build-native.ps1 first."
}

$vbox = Get-Command "VBoxManage" -ErrorAction SilentlyContinue
if (-not $vbox) {
    $defaultVbox = Join-Path ${env:ProgramFiles} "Oracle\VirtualBox\VBoxManage.exe"
    if (Test-Path $defaultVbox) {
        $vbox = Get-Item $defaultVbox
    } else {
        throw "VirtualBox (VBoxManage) not found."
    }
}
$vboxExe = if ($vbox.Source) { $vbox.Source } else { $vbox.FullName }

$existing = & $vboxExe list vms | Select-String "`"$VmName`""
if (-not $existing) {
    Write-Host "Creating VirtualBox VM '$VmName'..." -ForegroundColor Cyan
    & $vboxExe createvm --name $VmName --ostype FreeBSD_64 --register
    & $vboxExe modifyvm $VmName --memory $MemoryMb --cpus $Cpus --vram 128 --graphicscontroller vmsvga --mouse usbtablet --nic1 nat
    & $vboxExe storagectl $VmName --name "SATA" --add sata --controller IntelAhci
    & $vboxExe storageattach $VmName --storagectl "SATA" --port 0 --device 0 --type hdd --medium $VdiPath
}

$running = & $vboxExe list runningvms | Select-String "`"$VmName`""
if ($running) {
    Write-Host "VirtualBox VM '$VmName' is already running." -ForegroundColor Cyan
    exit 0
}

Write-Host "Starting VirtualBox VM '$VmName' (mode: $Type)..." -ForegroundColor Green
& $vboxExe startvm $VmName --type $Type
