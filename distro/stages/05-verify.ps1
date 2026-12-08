param(
    [int]$MemoryMb = 4096,
    [int]$Cpus = 2,
    [switch]$Force
)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "05-verify"
$p = Initialize-DistroDirs
$Backing = Join-Path $p.BuildDir "04-desktop.qcow2"
$VerifyQcow = Join-Path $p.BuildDir "05-verify.qcow2"
$SeedIso = Join-Path $p.BuildDir "seed-05-verify.iso"
$GuestLog = Join-Path $p.LogsDir "05-verify-serial.log"

if (Test-StageSkip -Stage $Stage -ArtifactPath $GuestLog -Force:$Force) { exit 0 }

# Disposable overlay so verification never mutates 04-desktop.qcow2
New-Qcow2Overlay -BackingFile $Backing -OutFile $VerifyQcow

$runCmd = "[ -w /dev/ttyu0 ] && exec >/dev/ttyu0 2>&1; mkdir -p /mnt/thzseed && (umount /dev/cd0 2>/dev/null || true); if mount -t cd9660 /dev/cd0 /mnt/thzseed; then cp /mnt/thzseed/05-verify.sh /tmp/05-verify.sh && (sh /tmp/05-verify.sh || echo THZ_VERIFY_FAIL); umount /mnt/thzseed 2>/dev/null || true; sync; sync; shutdown -p now; fi"
New-SeedIso -StageName $Stage `
    -RunCmd $runCmd `
    -CopyFiles @((Join-Path $p.ProvisionDir "05-verify.sh")) `
    -OutIso $SeedIso

try {
    Invoke-QemuStageVm -StageName $Stage -DiskQcow2 $VerifyQcow -SeedIso $SeedIso -MemoryMb $MemoryMb -Cpus $Cpus -WithGraphics | Out-Null
} catch {
    Write-StageState -Stage $Stage -Status "failed" -Artifact $GuestLog
    throw
}

if (-not (Test-Path $GuestLog)) {
    Write-StageState -Stage $Stage -Status "failed" -Artifact $GuestLog
    throw "Verification serial log not produced: $GuestLog"
}

$logText = Get-Content -Raw -Path $GuestLog
if ($logText -match "THZ_VERIFY_PASS") {
    Write-StageState -Stage $Stage -Status "completed" -Artifact $GuestLog -Metadata @{ verified = $true }
    Write-StageBanner -Stage $Stage -Message "VERIFICATION PASSED! LightDM + Xorg + Greeter active. Log: $GuestLog"
} else {
    Write-StageState -Stage $Stage -Status "failed" -Artifact $GuestLog -Metadata @{ verified = $false }
    throw "VERIFICATION FAILED. Inspect $GuestLog for details."
}
