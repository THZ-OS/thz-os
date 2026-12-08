param(
    [int]$MemoryMb = 4096,
    [int]$Cpus = 2,
    [string]$RawSize = "6G",
    [switch]$Force
)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "07-export-iso"
$p = Initialize-DistroDirs
$BuilderBase = Join-Path $p.BuildDir "02-base.qcow2"
$TargetDisk = Join-Path $p.DistDir "thz-bsd-native-amd64.qcow2"
$BuilderQcow = Join-Path $p.BuildDir "07-iso-builder.qcow2"
$RawOut = Join-Path $p.BuildDir "07-iso-out.raw"
$FinalIso = Join-Path $p.DistDir "thz-bsd-native-amd64-live.iso"
$SeedIso = Join-Path $p.BuildDir "seed-07-export-iso.iso"

if (-not (Test-Path $TargetDisk)) {
    throw "Missing consolidated disk $TargetDisk. Run stage 06-export-vm first."
}
if (Test-StageSkip -Stage $Stage -ArtifactPath $FinalIso -Force:$Force) { exit 0 }

$qemuImg = Find-DistroTool -Name "qemu-img"
New-Qcow2Overlay -BackingFile $BuilderBase -OutFile $BuilderQcow

if (Test-Path $RawOut) { Remove-Item -Force $RawOut }
& $qemuImg create -f raw $RawOut $RawSize
if ($LASTEXITCODE -ne 0) { throw "Failed to create raw output disk $RawOut" }

$runCmd = "[ -w /dev/ttyu0 ] && exec >/dev/ttyu0 2>&1; mkdir -p /mnt/thzseed && (umount /dev/cd0 2>/dev/null || true); if mount -t cd9660 /dev/cd0 /mnt/thzseed; then cp /mnt/thzseed/07-build-iso.sh /tmp/07-build-iso.sh && if sh /tmp/07-build-iso.sh; then echo THZ_STAGE_OK; else echo THZ_STAGE_FAIL; fi; umount /mnt/thzseed 2>/dev/null || true; sync; sync; shutdown -p now; fi"
New-SeedIso -StageName $Stage `
    -RunCmd $runCmd `
    -CopyFiles @((Join-Path $p.ProvisionDir "07-build-iso.sh")) `
    -OutIso $SeedIso

$serialLog = Join-Path $p.LogsDir "$Stage-serial.log"
if (Test-Path $serialLog) { Remove-Item -Force $serialLog }

$qemu = Find-DistroTool -Name "qemu-system-x86_64"
$argsList = @(
    "-accel", "whpx,kernel-irqchip=off",
    "-accel", "tcg",
    "-m", "$MemoryMb",
    "-smp", "$Cpus",
    "-drive", "file=$BuilderQcow,format=qcow2,if=virtio",
    "-drive", "file=$TargetDisk,format=qcow2,if=virtio,readonly=on",
    "-drive", "file=$RawOut,format=raw,if=virtio",
    "-cdrom", "$SeedIso",
    "-netdev", "user,id=net0",
    "-device", "virtio-net-pci,netdev=net0",
    "-display", "none",
    "-chardev", "stdio,id=char0,logfile=$serialLog,signal=off",
    "-serial", "chardev:char0"
)

Write-StageBanner -Stage $Stage -Message "Booting FreeBSD builder VM to generate hybrid Live ISO..."
& $qemu @argsList
if ($LASTEXITCODE -ne 0) {
    Write-StageState -Stage $Stage -Status "failed" -Artifact $FinalIso
    throw "QEMU ISO builder exited with code $LASTEXITCODE"
}

if (-not (Test-Path $serialLog) -or -not ((Get-Content -Raw -Path $serialLog) -match "THZ_STAGE_OK")) {
    Write-StageState -Stage $Stage -Status "failed" -Artifact $FinalIso
    throw "Stage $Stage did not emit THZ_STAGE_OK. Inspect $serialLog for details."
}

Move-Item -Force $RawOut $FinalIso
Write-StageState -Stage $Stage -Status "completed" -Artifact $FinalIso -Metadata @{ source = $TargetDisk }
Write-StageBanner -Stage $Stage -Message "Completed Live ISO: $FinalIso"
