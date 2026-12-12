param(
    [int]$MemoryMb = 4096,
    [int]$Cpus = 2,
    [int]$TimeoutSec = 90,
    [switch]$Force
)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "04-verify"
$p = Initialize-SlackelDirs
$SourceQcow = Join-Path $p.BuildDir "03-disk.qcow2"
$VerifyQcow = Join-Path $p.BuildDir "04-verify.qcow2"
$SerialLog = Join-Path $p.LogsDir "04-verify-serial.log"

if (-not (Test-Path $SourceQcow)) {
    throw "Missing 03-disk.qcow2. Run stage 03-disk-image first."
}
if (Test-StageSkip -Stage $Stage -ArtifactPath $SerialLog -Force:$Force) { exit 0 }

$qemuImg = Find-SlackelTool -Name "qemu-img"
$qemu = Find-SlackelTool -Name "qemu-system-x86_64"
if (Test-Path $VerifyQcow) { Remove-Item -Force $VerifyQcow }
& $qemuImg create -f qcow2 -F qcow2 -b $SourceQcow $VerifyQcow
if ($LASTEXITCODE -ne 0) { throw "Failed to create 04-verify.qcow2 overlay." }
if (Test-Path $SerialLog) { Remove-Item -Force $SerialLog }

Write-StageBanner -Stage $Stage -Message "Booting THZ-OS Slackel in QEMU to verify kernel + SysV init + Openbox..."
$sw = [System.Diagnostics.Stopwatch]::StartNew()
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
    Start-Sleep -Seconds 2
    $elapsed += 2
    if (Test-Path $SerialLog) {
        $txt = Get-Content -Raw -Path $SerialLog -ErrorAction SilentlyContinue
        if ($txt -match "Kernel panic|VFS: Unable to mount root") {
            $panicked = $true
            break
        }
        if ($txt -match "login:|thz-os-slackel|INIT: Entering runlevel") {
            $passed = $true
            break
        }
    }
}
$sw.Stop()

if (-not $proc.HasExited) {
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
}

if ($panicked -or -not $passed) {
    Write-StageState -Stage $Stage -Status "failed" -Artifact $SerialLog
    throw "Slackel boot verification failed or timed out. Inspect $SerialLog"
}

Write-StageState -Stage $Stage -Status "completed" -Artifact $SerialLog -Metadata @{
    elapsedSec  = [math]::Round($sw.Elapsed.TotalSeconds, 2)
    memoryMb    = $MemoryMb
    cpus        = $Cpus
}
Write-StageBanner -Stage $Stage -Message "VERIFICATION PASSED in $([math]::Round($sw.Elapsed.TotalSeconds, 1))s! Log: $SerialLog"
