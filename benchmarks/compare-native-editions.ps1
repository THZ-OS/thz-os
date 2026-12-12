<#
.SYNOPSIS
    Automated 3-Way Native Editions Benchmark (FreeBSD 15.1 vs Chimera Linux vs Slackel Openbox)
.DESCRIPTION
    Measures real disk/ISO artifact sizes, pipeline stage checkpoints, and standardized QEMU TCG
    headless serial cold-boot times across all available THZ-OS desktop editions, saving raw
    metrics to benchmarks/results.json.
#>
param(
    [int]$MemoryMb = 4096,
    [int]$Cpus = 2,
    [int]$TimeoutSec = 90,
    [switch]$SkipBoot
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$DistDir = Join-Path $RepoRoot "dist"
$OutJson = Join-Path $PSScriptRoot "results.json"

function Find-Tool([string]$Name) {
    $cmd = Get-Command $Name -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    if ($env:ProgramFiles) {
        $p = Join-Path $env:ProgramFiles "qemu\$Name.exe"
        if (Test-Path $p) { return $p }
    }
    throw "Required tool '$Name' not found."
}

function Get-FileSizeMb([string]$Path) {
    if ($Path -and (Test-Path $Path)) {
        return [math]::Round((Get-Item $Path).Length / 1MB, 1)
    }
    return $null
}

function Measure-QemuColdBoot {
    param(
        [string]$EditionId,
        [string]$BaseQcow,
        [string]$BootRegex
    )
    if (-not $BaseQcow -or -not (Test-Path $BaseQcow)) {
        return @{ status = "not_available"; reason = "QCOW2 not built locally" }
    }
    $qemuImg = Find-Tool "qemu-img"
    $qemu = Find-Tool "qemu-system-x86_64"
    $tmpDir = Join-Path $PSScriptRoot "tmp"
    if (-not (Test-Path $tmpDir)) { New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null }
    $overlay = Join-Path $tmpDir "$EditionId-bench.qcow2"
    $serialLog = Join-Path $tmpDir "$EditionId-bench-serial.log"
    if (Test-Path $overlay) { Remove-Item -Force $overlay }
    if (Test-Path $serialLog) { Remove-Item -Force $serialLog }

    & $qemuImg create -f qcow2 -F qcow2 -b $BaseQcow $overlay | Out-Null
    if ($LASTEXITCODE -ne 0) {
        return @{ status = "error"; reason = "qemu-img overlay failed" }
    }

    Write-Host "  [BENCH] Booting $EditionId ($BaseQcow) with -m $MemoryMb -smp $Cpus..." -ForegroundColor Cyan
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $proc = Start-Process -FilePath $qemu -PassThru -NoNewWindow -ArgumentList @(
        "-accel", "tcg",
        "-m", "$MemoryMb", "-smp", "$Cpus",
        "-drive", "file=$overlay,format=qcow2,if=virtio",
        "-netdev", "user,id=net0", "-device", "virtio-net-pci,netdev=net0",
        "-vga", "std", "-display", "none",
        "-serial", "file:$serialLog"
    )

    $matched = $false
    $panicked = $false
    $loginSec = $null
    while ($sw.Elapsed.TotalSeconds -lt $TimeoutSec -and -not $proc.HasExited) {
        Start-Sleep -Seconds 1
        if (Test-Path $serialLog) {
            $txt = Get-Content -Raw -Path $serialLog -ErrorAction SilentlyContinue
            if ($txt -match "Kernel panic|VFS: Unable to mount root") {
                $panicked = $true
                break
            }
            if ($txt -match $BootRegex) {
                $matched = $true
                $loginSec = [math]::Round($sw.Elapsed.TotalSeconds, 2)
                break
            }
        }
    }
    $sw.Stop()
    if (-not $proc.HasExited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    }
    Remove-Item -Force $overlay -ErrorAction SilentlyContinue

    if ($panicked) {
        return @{ status = "panic"; elapsedSec = [math]::Round($sw.Elapsed.TotalSeconds, 2); log = $serialLog }
    }
    if (-not $matched) {
        return @{ status = "timeout"; elapsedSec = [math]::Round($sw.Elapsed.TotalSeconds, 2); log = $serialLog }
    }
    return @{ status = "passed"; bootToPromptSec = $loginSec; log = $serialLog }
}

$editions = @(
    @{
        id        = "freebsd-15.1"
        name      = "THZ-BSD FreeBSD 15.1 Native"
        dir       = "distro"
        distPrefix= "thz-bsd-native-amd64"
        buildQcow = (Join-Path $RepoRoot "distro\build\04-desktop.qcow2")
        bootRegex = "login:|FreeBSD/amd64"
    },
    @{
        id        = "chimera-linux"
        name      = "THZ-OS Chimera Edition"
        dir       = "chimera"
        distPrefix= "thz-os-chimera-amd64"
        buildQcow = (Join-Path $RepoRoot "chimera\build\03-disk.qcow2")
        bootRegex = "login:|dinit|sddm"
    },
    @{
        id        = "slackel-openbox"
        name      = "THZ-OS Slackel Edition (Openbox)"
        dir       = "slackel"
        distPrefix= "thz-os-slackel-amd64"
        buildQcow = (Join-Path $RepoRoot "slackel\build\03-disk.qcow2")
        bootRegex = "login:|thz-os-slackel|INIT: Entering runlevel"
    }
)

$results = [ordered]@{
    generatedAt = (Get-Date).ToString("o")
    vmProfile   = @{ accel = "tcg"; memoryMb = $MemoryMb; cpus = $Cpus; timeoutSec = $TimeoutSec }
    editions    = @()
}

foreach ($ed in $editions) {
    $distQcow = Join-Path $DistDir "$($ed.distPrefix).qcow2"
    $bootTarget = if (Test-Path $distQcow) { $distQcow } elseif (Test-Path $ed.buildQcow) { $ed.buildQcow } else { $null }

    $stages = @{}
    $buildDir = Join-Path $RepoRoot "$($ed.dir)\build"
    if (Test-Path $buildDir) {
        Get-ChildItem -Path $buildDir -Filter "*.json" | Sort-Object Name | ForEach-Object {
            try {
                $st = Get-Content -Raw -Path $_.FullName | ConvertFrom-Json
                $stages[$st.stage] = @{ status = $st.status; timestamp = $st.timestamp }
            } catch {}
        }
    }

    $sizes = [ordered]@{
        qcow2Mb    = Get-FileSizeMb (Join-Path $DistDir "$($ed.distPrefix).qcow2")
        buildQcowMb= Get-FileSizeMb $ed.buildQcow
        vdiMb      = Get-FileSizeMb (Join-Path $DistDir "$($ed.distPrefix).vdi")
        vmdkMb     = Get-FileSizeMb (Join-Path $DistDir "$($ed.distPrefix).vmdk")
        vhdxMb     = Get-FileSizeMb (Join-Path $DistDir "$($ed.distPrefix).vhdx")
        liveIsoMb  = Get-FileSizeMb (Join-Path $DistDir "$($ed.distPrefix)-live.iso")
    }

    $boot = if ($SkipBoot) { @{ status = "skipped" } } else { Measure-QemuColdBoot -EditionId $ed.id -BaseQcow $bootTarget -BootRegex $ed.bootRegex }

    $results.editions += [ordered]@{
        id     = $ed.id
        name   = $ed.name
        sizes  = $sizes
        stages = $stages
        boot   = $boot
    }
}

$results | ConvertTo-Json -Depth 6 | Set-Content -Path $OutJson -Encoding UTF8
Write-Host "`nBenchmark results saved to $OutJson" -ForegroundColor Green
$results.editions | ForEach-Object {
    Write-Host ("  {0,-34} ISO: {1,7} MB | QCOW2: {2,7} MB | Boot: {3}" -f $_.name, ($_.sizes.liveIsoMb -as [string]), ($_.sizes.qcow2Mb -as [string]), ($_.boot.bootToPromptSec -as [string]))
}
