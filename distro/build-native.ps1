# Automated THZ-BSD Native (FreeBSD 15.1-RELEASE + Linuxulator) Image Builder
param(
    [string]$Release = "15.1-RELEASE",
    [ValidateSet("ufs", "zfs")]
    [string]$Fs = "ufs",
    [string]$ImageSize = "20G",
    [switch]$SkipProvision,
    [switch]$ForceRedownload
)

$ErrorActionPreference = "Stop"

function ConvertTo-WslPath([string]$WinPath) {
    $norm = $WinPath -replace '\\', '/'
    if ($norm -match '^([A-Za-z]):/(.*)$') {
        return "/mnt/$($Matches[1].ToLower())/$($Matches[2])"
    }
    return $norm
}

$RepoRoot = Split-Path -Parent $PSScriptRoot
$CacheDir = Join-Path $PSScriptRoot "cache"
$DistDir = Join-Path $RepoRoot "dist"
New-Item -ItemType Directory -Force -Path $CacheDir, $DistDir | Out-Null

$FreeBsdUrl = "https://download.freebsd.org/releases/VM-IMAGES/$Release/amd64/Latest/FreeBSD-$Release-amd64-BASIC-CLOUDINIT-$Fs.qcow2.xz"
$XzPath = Join-Path $CacheDir "FreeBSD-$Release-amd64-BASIC-CLOUDINIT-$Fs.qcow2.xz"
$BaseQcow = Join-Path $CacheDir "freebsd-$Release-$Fs-base.qcow2"
$OutQcow = Join-Path $DistDir "thz-bsd-native-amd64.qcow2"
$OutVdi = Join-Path $DistDir "thz-bsd-native-amd64.vdi"
$SeedIso = Join-Path $CacheDir "thz-seed.iso"

$qemu = Get-Command "qemu-system-x86_64" -ErrorAction SilentlyContinue
$qemuImg = Get-Command "qemu-img" -ErrorAction SilentlyContinue
if (-not $qemu -or -not $qemuImg) {
    throw "QEMU (qemu-system-x86_64 and qemu-img) is required. Install via Scoop or QEMU installer."
}

if ($ForceRedownload -or -not (Test-Path $XzPath)) {
    Write-Host "Downloading FreeBSD $Release amd64 CloudInit ($Fs) VM image..." -ForegroundColor Cyan
    Invoke-WebRequest -Uri $FreeBsdUrl -OutFile $XzPath -UseBasicParsing
}

if ($ForceRedownload -or -not (Test-Path $BaseQcow)) {
    Write-Host "Decompressing .qcow2.xz via WSL..." -ForegroundColor Cyan
    $wslXz = ConvertTo-WslPath $XzPath
    $wslBase = ConvertTo-WslPath $BaseQcow
    & wsl sh -c "xz -dc '$wslXz' > '$wslBase'"
    if ($LASTEXITCODE -ne 0) { throw "Failed to decompress $XzPath via WSL xz" }
}

Copy-Item -Force $BaseQcow $OutQcow
Write-Host "Resizing $OutQcow to $ImageSize..." -ForegroundColor Cyan
& $qemuImg.Source resize $OutQcow $ImageSize
if ($LASTEXITCODE -ne 0) { throw "qemu-img resize failed" }

# Build cloud-init NoCloud seed ISO (cidata) containing provision.sh, packages.txt, overlay/
$SeedStage = Join-Path $CacheDir "seed-stage"
if (Test-Path $SeedStage) { Remove-Item -Recurse -Force $SeedStage }
New-Item -ItemType Directory -Force -Path $SeedStage | Out-Null

Copy-Item -Force (Join-Path $PSScriptRoot "provision.sh") $SeedStage
Copy-Item -Force (Join-Path $PSScriptRoot "packages.txt") $SeedStage
$OverlayTar = Join-Path $SeedStage "overlay.tar"
& tar.exe -cf $OverlayTar -C (Join-Path $PSScriptRoot "overlay") .
if ($LASTEXITCODE -ne 0) { throw "Failed to create overlay.tar" }

$MetaData = "instance-id: thz-bsd-native-1`nlocal-hostname: thz-bsd`n"
$UserData = "#cloud-config`nruncmd:`n  - `"mkdir -p /mnt/thzseed && (umount /dev/cd0 2>/dev/null || true) && mount -t cd9660 /dev/cd0 /mnt/thzseed && sh /mnt/thzseed/provision.sh && umount /mnt/thzseed && shutdown -p now`"`n"
[System.IO.File]::WriteAllText((Join-Path $SeedStage "meta-data"), $MetaData)
[System.IO.File]::WriteAllText((Join-Path $SeedStage "user-data"), $UserData)

Write-Host "Building cidata seed ISO with thz-mkimage..." -ForegroundColor Cyan
& cargo run --manifest-path (Join-Path $RepoRoot "Cargo.toml") -p thz-mkimage --release -- --cidata $SeedStage --out $SeedIso
if ($LASTEXITCODE -ne 0) { throw "Failed to build cidata seed ISO with thz-mkimage" }

if (-not $SkipProvision) {
    Write-Host "Booting QEMU to provision THZ-BSD Native (Wayland, MATE, Fluxbox, LibreOffice, Linuxulator)..." -ForegroundColor Green
    Write-Host "This downloads & installs packages inside the VM and may take 5-15 minutes; please wait until QEMU powers off." -ForegroundColor Yellow
    & $qemu.Source `
        -m 4096 -smp 2 `
        -drive "file=$OutQcow,format=qcow2,if=virtio" `
        -cdrom $SeedIso `
        -netdev user,id=net0 -device virtio-net-pci,netdev=net0 `
        -nographic
    if ($LASTEXITCODE -ne 0) { throw "QEMU provisioning exited with code $LASTEXITCODE" }
}

Write-Host "Converting $OutQcow -> $OutVdi for VirtualBox..." -ForegroundColor Cyan
& $qemuImg.Source convert -f qcow2 -O vdi $OutQcow $OutVdi
if ($LASTEXITCODE -ne 0) { throw "qemu-img convert to VDI failed" }

Write-Host "THZ-BSD Native artifacts ready:" -ForegroundColor Green
Write-Host "  QEMU:       $OutQcow"
Write-Host "  VirtualBox: $OutVdi"
