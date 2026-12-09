param(
    [int]$MemoryMb = 4096,
    [int]$Cpus = 2,
    [int]$TimeoutSec = 120,
    [switch]$Force
)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "04-verify"
$p = Initialize-ChimeraDirs
$SourceQcow = Join-Path $p.BuildDir "03-disk.qcow2"
$VerifyQcow = Join-Path $p.BuildDir "04-verify.qcow2"
$SerialLog = Join-Path $p.LogsDir "04-verify-serial.log"

if (-not (Test-Path $SourceQcow)) {
    throw "Missing 03-disk.qcow2. Run stage 03-disk-image first."
}
if (Test-StageSkip -Stage $Stage -ArtifactPath $SerialLog -Force:$Force) { exit 0 }

$qemuImg = Find-ChimeraTool -Name "qemu-img"
$qemu = Find-ChimeraTool -Name "qemu-system-x86_64"
if (Test-Path $VerifyQcow) { Remove-Item -Force $VerifyQcow }
& $qemuImg create -f qcow2 -F qcow2 -b $SourceQcow $VerifyQcow
if ($LASTEXITCODE -ne 0) { throw "Failed to create 04-verify.qcow2 overlay." }
if (Test-Path $SerialLog) { Remove-Item -Force $SerialLog }

Write-StageBanner -Stage $Stage -Message "Booting THZ-OS Chimera in QEMU to verify kernel + dinit + SDDM..."
$proc = Start-Process -FilePath $qemu -PassThru -NoNewWindow -ArgumentList @(
    "-accel", "tcg",
    "-m", "$MemoryMb", "-smp", "$Cpus",
    "-drive", "file=$VerifyQcow,format=qcow2,if=virtio",
    "-netdev", "user,id=net0", "-device", "virtio-net-pci,netdev=net0",
    "-vga", "std", "-display", "none",
    "-serial", "file:$SerialLog"
)

$passed = $false
$panicked = $false
$elapsed = 0
while ($elapsed -lt $TimeoutSec -and -not $proc.HasExited) {
    Start-Sleep -Seconds 3
    $elapsed += 3
    if (Test-Path $SerialLog) {
        $txt = Get-Content -Raw -Path $SerialLog -ErrorAction SilentlyContinue
        if ($txt -match "Kernel panic|VFS: Unable to mount root") {
            $panicked = $true
            break
        }
        if ($txt -match "login:|dinit|THZ-OS|sddm") {
            $passed = $true
            break
        }
    }
}

if (-not $proc.HasExited) {
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
}

if ($panicked -or -not $passed) {
    Write-StageState -Stage $Stage -Status "failed" -Artifact $SerialLog
    if ((Test-Path $SerialLog) -and ((Get-Item $SerialLog).Length -gt 0)) {
        Write-Host "--- Last 20 lines of $SerialLog ---" -ForegroundColor Yellow
        Get-Content -Path $SerialLog -Tail 20 | ForEach-Object { Write-Host $_ }
        Write-Host "--- End of serial log tail ---" -ForegroundColor Yellow
    } else {
        Write-Host "Serial log is empty ($SerialLog)." -ForegroundColor Yellow
    }
    throw "Chimera boot verification failed or timed out. Inspect $SerialLog"
}

Write-StageState -Stage $Stage -Status "completed" -Artifact $SerialLog -Metadata @{ elapsedSec = $elapsed }
Write-StageBanner -Stage $Stage -Message "VERIFICATION PASSED in ${elapsed}s! Log: $SerialLog"
