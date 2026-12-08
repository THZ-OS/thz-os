# Shared helper library for THZ-BSD Native multi-stage pipeline (PowerShell 5.1+)
Set-StrictMode -Version Latest

function Get-DistroPaths {
    $distroDir = Split-Path -Parent $PSScriptRoot
    $repoRoot = Split-Path -Parent $distroDir
    return @{
        RepoRoot     = $repoRoot
        DistroDir    = $distroDir
        CacheDir     = Join-Path $distroDir "cache"
        BuildDir     = Join-Path $distroDir "build"
        LogsDir      = Join-Path $distroDir "logs"
        DistDir      = Join-Path $repoRoot "dist"
        OverlayDir   = Join-Path $distroDir "overlay"
        PackagesDir  = Join-Path $distroDir "packages"
        ProvisionDir = Join-Path $distroDir "provision"
        StagesDir    = Join-Path $distroDir "stages"
    }
}

function Initialize-DistroDirs {
    $p = Get-DistroPaths
    foreach ($dir in @($p.CacheDir, $p.BuildDir, $p.LogsDir, $p.DistDir)) {
        if (-not (Test-Path $dir)) {
            New-Item -ItemType Directory -Force -Path $dir | Out-Null
        }
    }
    return $p
}

function ConvertTo-WslPath {
    param([Parameter(Mandatory = $true)][string]$WinPath)
    $norm = $WinPath -replace '\\', '/'
    if ($norm -match '^([A-Za-z]):/(.*)$') {
        return "/mnt/$($Matches[1].ToLower())/$($Matches[2])"
    }
    return $norm
}

function Find-DistroTool {
    param(
        [Parameter(Mandatory = $true)][string]$Name,
        [switch]$Optional
    )
    $cmd = Get-Command $Name -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }

    if ($Name -eq "VBoxManage" -and ${env:ProgramFiles}) {
        $vboxDefault = Join-Path ${env:ProgramFiles} "Oracle\VirtualBox\VBoxManage.exe"
        if (Test-Path $vboxDefault) { return $vboxDefault }
    }
    if ($Name -in @("qemu-system-x86_64", "qemu-img") -and ${env:ProgramFiles}) {
        $qemuDefault = Join-Path ${env:ProgramFiles} "qemu\$Name.exe"
        if (Test-Path $qemuDefault) { return $qemuDefault }
    }

    if (-not $Optional) {
        throw "Required tool '$Name' not found in PATH or standard install directories. Run '.\distro\thz-distro.ps1 doctor' for details."
    }
    return $null
}

function Write-StageBanner {
    param(
        [Parameter(Mandatory = $true)][string]$Stage,
        [Parameter(Mandatory = $true)][string]$Message
    )
    $ts = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
    Write-Host "[$ts][$Stage] $Message" -ForegroundColor Cyan
}

function Write-StageLog {
    param(
        [Parameter(Mandatory = $true)][string]$Stage,
        [Parameter(Mandatory = $true)][string]$Message
    )
    $p = Initialize-DistroDirs
    $logFile = Join-Path $p.LogsDir "$Stage.log"
    $ts = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
    Add-Content -Path $logFile -Value "[$ts] $Message" -Encoding UTF8
}

function Read-StageState {
    param([Parameter(Mandatory = $true)][string]$Stage)
    $p = Get-DistroPaths
    $statePath = Join-Path $p.BuildDir "$Stage.json"
    if (-not (Test-Path $statePath)) { return $null }
    try {
        return (Get-Content -Raw -Path $statePath | ConvertFrom-Json)
    } catch {
        return $null
    }
}

function Write-StageState {
    param(
        [Parameter(Mandatory = $true)][string]$Stage,
        [Parameter(Mandatory = $true)][string]$Status,
        [string]$Artifact = "",
        [hashtable]$Metadata = @{}
    )
    $p = Initialize-DistroDirs
    $statePath = Join-Path $p.BuildDir "$Stage.json"
    $payload = @{
        stage     = $Stage
        status    = $Status
        artifact  = $Artifact
        timestamp = (Get-Date).ToString("o")
        metadata  = $Metadata
    }
    $payload | ConvertTo-Json -Depth 5 | Set-Content -Path $statePath -Encoding UTF8
}

function Test-StageSkip {
    param(
        [Parameter(Mandatory = $true)][string]$Stage,
        [Parameter(Mandatory = $true)][string]$ArtifactPath,
        [switch]$Force
    )
    if ($Force) { return $false }
    $state = Read-StageState -Stage $Stage
    if ($state -and $state.status -eq "completed" -and (Test-Path $ArtifactPath)) {
        Write-StageBanner -Stage $Stage -Message "Checkpoint already completed ($ArtifactPath). Use -Force to rebuild."
        return $true
    }
    return $false
}

function New-Qcow2Overlay {
    param(
        [Parameter(Mandatory = $true)][string]$BackingFile,
        [Parameter(Mandatory = $true)][string]$OutFile
    )
    if (-not (Test-Path $BackingFile)) {
        throw "Backing QCOW2 file not found: $BackingFile"
    }
    $qemuImg = Find-DistroTool -Name "qemu-img"
    if (Test-Path $OutFile) { Remove-Item -Force $OutFile }
    & $qemuImg create -f qcow2 -F qcow2 -b $BackingFile $OutFile
    if ($LASTEXITCODE -ne 0) {
        throw "qemu-img create overlay failed for $OutFile (backing: $BackingFile)"
    }
}

function New-SeedIso {
    param(
        [Parameter(Mandatory = $true)][string]$StageName,
        [Parameter(Mandatory = $true)][string]$RunCmd,
        [string[]]$CopyFiles = @(),
        [switch]$IncludeOverlay,
        [Parameter(Mandatory = $true)][string]$OutIso
    )
    $p = Initialize-DistroDirs
    $cargo = Find-DistroTool -Name "cargo"
    $seedStage = Join-Path $p.BuildDir "seed-$StageName"
    if (Test-Path $seedStage) { Remove-Item -Recurse -Force $seedStage }
    New-Item -ItemType Directory -Force -Path $seedStage | Out-Null

    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    foreach ($f in $CopyFiles) {
        if (-not (Test-Path $f)) { throw "Seed file missing: $f" }
        $destFile = Join-Path $seedStage (Split-Path -Leaf $f)
        if ($f -match '\.(sh|txt)$') {
            $rawText = [System.IO.File]::ReadAllText($f) -replace "`r`n", "`n" -replace "`r", "`n"
            [System.IO.File]::WriteAllText($destFile, $rawText, $utf8NoBom)
        } else {
            Copy-Item -Force $f $destFile
        }
    }

    if ($IncludeOverlay) {
        $tarExe = Find-DistroTool -Name "tar.exe"
        $overlayTar = Join-Path $seedStage "overlay.tar"
        & $tarExe -cf $overlayTar -C $p.OverlayDir .
        if ($LASTEXITCODE -ne 0) { throw "Failed to create overlay.tar" }
    }

    $metaData = "instance-id: thz-bsd-$StageName`nlocal-hostname: thz-bsd`n"
    $escapedCmd = $RunCmd -replace '"', '\"'
    $userData = "#cloud-config`nruncmd:`n  - `"$escapedCmd`"`n"

    # Write UTF-8 without BOM and LF endings
    [System.IO.File]::WriteAllText((Join-Path $seedStage "meta-data"), $metaData, $utf8NoBom)
    [System.IO.File]::WriteAllText((Join-Path $seedStage "user-data"), $userData, $utf8NoBom)

    & $cargo run --manifest-path (Join-Path $p.RepoRoot "Cargo.toml") -p thz-mkimage --release -- --cidata $seedStage --out $OutIso
    if ($LASTEXITCODE -ne 0) {
        throw "thz-mkimage failed to build seed ISO $OutIso"
    }
}

function Invoke-QemuStageVm {
    param(
        [Parameter(Mandatory = $true)][string]$StageName,
        [Parameter(Mandatory = $true)][string]$DiskQcow2,
        [Parameter(Mandatory = $true)][string]$SeedIso,
        [int]$MemoryMb = 4096,
        [int]$Cpus = 2,
        [string]$ExtraDrive = "",
        [switch]$WithGraphics
    )
    $p = Initialize-DistroDirs
    $qemu = Find-DistroTool -Name "qemu-system-x86_64"
    $serialLog = Join-Path $p.LogsDir "$StageName-serial.log"
    if (Test-Path $serialLog) { Remove-Item -Force $serialLog }

    $accelArgs = if ($WithGraphics) {
        @("-accel", "tcg")
    } else {
        @("-accel", "whpx,kernel-irqchip=off", "-accel", "tcg")
    }

    $argsList = $accelArgs + @(
        "-m", "$MemoryMb",
        "-smp", "$Cpus",
        "-drive", "file=$DiskQcow2,format=qcow2,if=virtio",
        "-cdrom", "$SeedIso",
        "-netdev", "user,id=net0",
        "-device", "virtio-net-pci,netdev=net0"
    )

    if ($ExtraDrive) {
        $argsList += @("-drive", $ExtraDrive)
    }

    if ($WithGraphics) {
        $argsList += @("-vga", "std", "-display", "none", "-serial", "file:$serialLog")
    } else {
        $argsList += @("-display", "none", "-chardev", "stdio,id=char0,logfile=$serialLog,signal=off", "-serial", "chardev:char0")
    }

    Write-StageBanner -Stage $StageName -Message "Booting QEMU VM (RAM=${MemoryMb}MB, vCPUs=$Cpus)..."
    Write-StageLog -Stage $StageName -Message "QEMU args: $($argsList -join ' ')"

    & $qemu @argsList | Out-Host
    if ($LASTEXITCODE -ne 0) {
        throw "QEMU exited with code $LASTEXITCODE during stage $StageName"
    }
    return $serialLog
}
