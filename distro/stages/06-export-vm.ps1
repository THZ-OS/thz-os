param(
    [string[]]$Formats = @("qcow2", "vdi", "vmdk", "vhdx"),
    [switch]$Force
)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "06-export-vm"
$p = Initialize-DistroDirs
$SourceQcow = Join-Path $p.BuildDir "05-verify.qcow2"
$PrimaryOut = Join-Path $p.DistDir "thz-bsd-native-amd64.qcow2"

if (-not (Test-Path $SourceQcow)) {
    throw "Missing 05-verify.qcow2. Run stage 05-verify first."
}
if (Test-StageSkip -Stage $Stage -ArtifactPath $PrimaryOut -Force:$Force) { exit 0 }

# Pre-clean all target VM files first so old 14GB artifacts don't exhaust disk space
foreach ($fmt in $Formats) {
    $stale = Join-Path $p.DistDir "thz-bsd-native-amd64.$fmt"
    if (Test-Path $stale) { Remove-Item -Force $stale }
}

$qemuImg = Find-DistroTool -Name "qemu-img"
$exported = @{}

foreach ($fmt in $Formats) {
    $outFile = Join-Path $p.DistDir "thz-bsd-native-amd64.$fmt"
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
Write-StageBanner -Stage $Stage -Message "Completed VM exports in $($p.DistDir)"
