# Automated VirtualBox EFI VM Creator for THZ-BSD
param(
    [string]$VmName = "THZ-BSD",
    [switch]$Start
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$IsoPath = Join-Path $RepoRoot "dist\thz-bsd-1.0-amd64.iso"

if (-not (Test-Path $IsoPath)) {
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

# Recreate VM cleanly if it exists
$existing = & $vboxExe list vms | Select-String "`"$VmName`""
if ($existing) {
    & $vboxExe unregistervm $VmName --delete | Out-Null
}

& $vboxExe createvm --name $VmName --ostype FreeBSD_64 --register
& $vboxExe modifyvm $VmName --memory 512 --vram 32 --firmware efi --graphicscontroller vmsvga --mouse usbtablet
& $vboxExe storagectl $VmName --name "SATA" --add sata --controller IntelAhci
& $vboxExe storageattach $VmName --storagectl "SATA" --port 0 --device 0 --type dvddrive --medium $IsoPath

Write-Host "VirtualBox EFI VM '$VmName' created and attached to $IsoPath" -ForegroundColor Green
if ($Start) {
    & $vboxExe startvm $VmName
}
