param(
    [string[]]$Formats = @("qcow2", "vdi", "vmdk", "vhdx"),
    [switch]$Force
)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "05-export-vm"
$p = Initialize-SlackelDirs
$SourceQcow = Join-Path $p.BuildDir "03-disk.qcow2"
$PrimaryOut = Join-Path $p.DistDir "thz-os-slackel-amd64.qcow2"

if (-not (Test-Path $SourceQcow)) {
    throw "Missing 03-disk.qcow2. Run stage 03-disk-image first."
}
if (Test-StageSkip -Stage $Stage -ArtifactPath $PrimaryOut -Force:$Force) { exit 0 }

$sw = [System.Diagnostics.Stopwatch]::StartNew()
foreach ($fmt in $Formats) {
    $stale = Join-Path $p.DistDir "thz-os-slackel-amd64.$fmt"
    if (Test-Path $stale) { Remove-Item -Force $stale }
}

$qemuImg = Find-SlackelTool -Name "qemu-img"
$exported = @{}
foreach ($fmt in $Formats) {
    $outFile = Join-Path $p.DistDir "thz-os-slackel-amd64.$fmt"
    Write-StageBanner -Stage $Stage -Message "Exporting $fmt -> $outFile..."
    switch ($fmt) {
        "qcow2" { & $qemuImg convert -c -f qcow2 -O qcow2 $SourceQcow $outFile }
        "vmdk"  { & $qemuImg convert -f qcow2 -O vmdk -o subformat=streamOptimized $SourceQcow $outFile }
        "vhdx"  { & $qemuImg convert -f qcow2 -O vhdx -o subformat=dynamic $SourceQcow $outFile }
        default { & $qemuImg convert -f qcow2 -O $fmt $SourceQcow $outFile }
    }
    if ($LASTEXITCODE -ne 0) {
        Write-StageState -Stage $Stage -Status "failed" -Artifact $outFile
        throw "qemu-img convert to $fmt failed."
    }
    $exported[$fmt] = $outFile
}
$sw.Stop()
$exported["durationSec"] = [math]::Round($sw.Elapsed.TotalSeconds, 2)

Write-StageState -Stage $Stage -Status "completed" -Artifact $PrimaryOut -Metadata $exported
Write-StageBanner -Stage $Stage -Message "Completed Slackel VM exports in $($p.DistDir)"
