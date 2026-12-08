param(
    [string[]]$Formats = @("qcow2", "vdi", "vmdk", "vhdx"),
    [switch]$Force
)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "05-export-vm"
$p = Initialize-ChimeraDirs
$SourceQcow = Join-Path $p.BuildDir "03-disk.qcow2"
$PrimaryOut = Join-Path $p.DistDir "thz-os-chimera-amd64.qcow2"

if (-not (Test-Path $SourceQcow)) {
    throw "Missing 03-disk.qcow2. Run stage 03-disk-image first."
}
if (Test-StageSkip -Stage $Stage -ArtifactPath $PrimaryOut -Force:$Force) { exit 0 }

foreach ($fmt in $Formats) {
    $stale = Join-Path $p.DistDir "thz-os-chimera-amd64.$fmt"
    if (Test-Path $stale) { Remove-Item -Force $stale }
}

$qemuImg = Find-ChimeraTool -Name "qemu-img"
$exported = @{}
foreach ($fmt in $Formats) {
    $outFile = Join-Path $p.DistDir "thz-os-chimera-amd64.$fmt"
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

Write-StageState -Stage $Stage -Status "completed" -Artifact $PrimaryOut -Metadata $exported
Write-StageBanner -Stage $Stage -Message "Completed Chimera VM exports in $($p.DistDir)"
