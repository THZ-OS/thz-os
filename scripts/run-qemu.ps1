# All-in-One Automated QEMU + OVMF Runner for THZ-BSD
param(
    [switch]$Rebuild,
    [switch]$Headless,
    [switch]$Usb,
    [switch]$SerialStdio,
    [int]$TimeoutSecs = 0,
    [string]$SerialLog = ""
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$DistDir = Join-Path $RepoRoot "dist"
$IsoPath = Join-Path $DistDir "thz-bsd-1.0-amd64.iso"
$UsbPath = Join-Path $DistDir "thz-bsd-1.0-amd64-usb.img"
$ToolsDir = Join-Path $RepoRoot ".thz-tools"

function Refresh-SessionPath {
    $machine = [System.Environment]::GetEnvironmentVariable("Path", "Machine")
    $user = [System.Environment]::GetEnvironmentVariable("Path", "User")
    $scoopShims = Join-Path $env:USERPROFILE "scoop\shims"
    $scoopQemu = Join-Path $env:USERPROFILE "scoop\apps\qemu\current"
    $qemuDefault = Join-Path ${env:ProgramFiles} "qemu"
    $env:Path = "$scoopQemu;$scoopShims;$qemuDefault;$user;$machine"
}

function Ensure-Qemu {
    Refresh-SessionPath
    $cmd = Get-Command "qemu-system-x86_64" -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }

    Write-Host "QEMU not found. Installing automatically..." -ForegroundColor Yellow
    if (Get-Command "scoop" -ErrorAction SilentlyContinue) {
        scoop install qemu | Out-Host
        Refresh-SessionPath
    }
    elseif (Get-Command "winget" -ErrorAction SilentlyContinue) {
        winget install --id SoftwareFreedomConservancy.QEMU --accept-source-agreements --accept-package-agreements --silent | Out-Host
        Refresh-SessionPath
    }
    else {
        throw "Neither scoop nor winget found to install QEMU automatically."
    }

    $cmd = Get-Command "qemu-system-x86_64" -ErrorAction SilentlyContinue
    if (-not $cmd) {
        throw "QEMU installation completed, but qemu-system-x86_64 was not found on PATH."
    }
    return $cmd.Source
}

function Find-OvmfCode {
    param([string]$QemuExe)
    $qemuDir = Split-Path -Parent $QemuExe
    $parentDir = Split-Path -Parent $qemuDir

    $candidates = @(
        (Join-Path $qemuDir "share\edk2-x86_64-code.fd"),
        (Join-Path $parentDir "share\edk2-x86_64-code.fd"),
        (Join-Path $parentDir "share\qemu\edk2-x86_64-code.fd"),
        (Join-Path $qemuDir "edk2-x86_64-code.fd"),
        (Join-Path $env:USERPROFILE "scoop\apps\qemu\current\share\edk2-x86_64-code.fd"),
        (Join-Path $ToolsDir "edk2-x86_64-code.fd")
    )
    foreach ($c in $candidates) {
        if (Test-Path $c) { return $c }
    }

    $found = Get-ChildItem -Path $parentDir -Filter "*edk2-x86_64-code.fd" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($found) { return $found.FullName }

    throw "Could not locate edk2-x86_64-code.fd UEFI firmware inside QEMU directory ($parentDir)."
}

# 1. Build ISO/USB if missing or -Rebuild
if ($Rebuild -or (-not (Test-Path $IsoPath)) -or (-not (Test-Path $UsbPath))) {
    & (Join-Path $PSScriptRoot "build-all.ps1")
    if ($LASTEXITCODE -ne 0) { throw "Build failed" }
}

# 2. Ensure QEMU + OVMF UEFI firmware
$qemuExe = Ensure-Qemu
$ovmfCode = Find-OvmfCode -QemuExe $qemuExe
$bootImage = if ($Usb) { $UsbPath } else { $IsoPath }

Write-Host "Booting THZ-BSD in QEMU + UEFI..." -ForegroundColor Cyan
Write-Host "  QEMU : $qemuExe"
Write-Host "  OVMF : $ovmfCode"
Write-Host "  Image: $bootImage"

$qemuArgs = @(
    "-machine", "q35",
    "-m", "512M",
    "-drive", "if=pflash,format=raw,readonly=on,file=$ovmfCode",
    "-vga", "std",
    "-device", "qemu-xhci",
    "-device", "usb-kbd",
    "-device", "usb-mouse",
    "-no-reboot"
)

if ($Usb) {
    $qemuArgs += @("-drive", "format=raw,file=$bootImage")
}
else {
    $qemuArgs += @("-cdrom", $bootImage)
}

if ($Headless) {
    $qemuArgs += @("-display", "none")
}

if (-not [string]::IsNullOrWhiteSpace($SerialLog)) {
    $qemuArgs += @("-serial", "file:$SerialLog")
}
elseif ($SerialStdio -or $Headless) {
    $qemuArgs += @("-serial", "stdio")
}
else {
    $defaultSerial = Join-Path $DistDir "qemu-serial.log"
    Write-Host "  Serial: $defaultSerial (use -SerialStdio for console stdio)"
    $qemuArgs += @("-serial", "file:$defaultSerial")
}

if ($TimeoutSecs -gt 0) {
    $proc = Start-Process -FilePath $qemuExe -ArgumentList $qemuArgs -PassThru -NoNewWindow
    $exited = $proc.WaitForExit($TimeoutSecs * 1000)
    if (-not $exited) {
        $proc.Kill()
        $proc.WaitForExit()
    }
}
else {
    & $qemuExe @qemuArgs
}
