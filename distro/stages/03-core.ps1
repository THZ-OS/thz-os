param(
    [int]$MemoryMb = 4096,
    [int]$Cpus = 2,
    [switch]$Force
)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "03-core"
$p = Initialize-DistroDirs
$Backing = Join-Path $p.BuildDir "02-base.qcow2"
$OutQcow = Join-Path $p.BuildDir "03-core.qcow2"
$SeedIso = Join-Path $p.BuildDir "seed-03-core.iso"

if (Test-StageSkip -Stage $Stage -ArtifactPath $OutQcow -Force:$Force) { exit 0 }

New-Qcow2Overlay -BackingFile $Backing -OutFile $OutQcow

$runCmd = "[ -w /dev/ttyu0 ] && exec >/dev/ttyu0 2>&1; mkdir -p /mnt/thzseed && (umount /dev/cd0 2>/dev/null || true); if mount -t cd9660 /dev/cd0 /mnt/thzseed; then cp /mnt/thzseed/03-core.sh /tmp/03-core.sh && cp /mnt/thzseed/core.txt /tmp/core.txt && cp /mnt/thzseed/overlay.tar /tmp/overlay.tar && if sh /tmp/03-core.sh; then echo THZ_STAGE_OK; else echo THZ_STAGE_FAIL; fi; umount /mnt/thzseed 2>/dev/null || true; sync; sync; shutdown -p now; fi"
New-SeedIso -StageName $Stage `
    -RunCmd $runCmd `
    -CopyFiles @((Join-Path $p.ProvisionDir "03-core.sh"), (Join-Path $p.PackagesDir "core.txt")) `
    -IncludeOverlay `
    -OutIso $SeedIso

$serialLog = Join-Path $p.LogsDir "$Stage-serial.log"
try {
    Invoke-QemuStageVm -StageName $Stage -DiskQcow2 $OutQcow -SeedIso $SeedIso -MemoryMb $MemoryMb -Cpus $Cpus | Out-Null
} catch {
    Write-StageState -Stage $Stage -Status "failed" -Artifact $OutQcow
    throw
}

if (-not (Test-Path $serialLog) -or -not ((Get-Content -Raw -Path $serialLog) -match "THZ_STAGE_OK")) {
    Write-StageState -Stage $Stage -Status "failed" -Artifact $OutQcow
    throw "Stage $Stage did not emit THZ_STAGE_OK. Inspect $serialLog for details."
}

Write-StageState -Stage $Stage -Status "completed" -Artifact $OutQcow -Metadata @{ backing = $Backing; serialLog = $serialLog }
Write-StageBanner -Stage $Stage -Message "Completed: $OutQcow"
