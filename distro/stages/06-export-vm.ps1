param(
    [string[]]$Formats = @("qcow2", "vdi", "vmdk", "vhdx"),
    [switch]$Force
)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "06-export-vm"
$p = Initialize-DistroDirs
$SourceQcow = Join-Path $p.BuildDir "04-desktop.qcow2"
$PrimaryOut = Join-Path $p.DistDir "thz-bsd-native-amd64.qcow2"

if (-not (Test-Path $SourceQcow)) {
    throw "Missing 04-desktop.qcow2. Run stage 04-desktop first."
}
if (Test-StageSkip -Stage $Stage -ArtifactPath $PrimaryOut -Force:$Force) { exit 0 }

$qemuImg = Find-DistroTool -Name "qemu-img"
$exported = @{}

foreach ($fmt in $Formats) {
    $outFile = Join-Path $p.DistDir "thz-bsd-native-amd64.$fmt"
    Write-StageBanner -Stage $Stage -Message "Exporting $fmt -> $outFile..."
    if (Test-Path $outFile) { Remove-Item -Force $outFile }
    & $qemuImg convert -f qcow2 -O $fmt $SourceQcow $outFile
    if ($LASTEXITCODE -ne 0) {
        Write-StageState -Stage $Stage -Status "failed" -Artifact $outFile
        throw "qemu-img convert to $fmt failed."
    }
    $exported[$fmt] = $outFile
}

Write-StageState -Stage $Stage -Status "completed" -Artifact $PrimaryOut -Metadata $exported
Write-StageBanner -Stage $Stage -Message "Completed VM exports in $($p.DistDir)"
