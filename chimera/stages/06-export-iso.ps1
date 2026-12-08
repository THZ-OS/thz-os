param([switch]$Force)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "06-export-iso"
$p = Initialize-ChimeraDirs
$RootfsTar = Join-Path $p.BuildDir "02-rootfs.tar"
$FinalIso = Join-Path $p.DistDir "thz-os-chimera-amd64-live.iso"

if (-not (Test-Path $RootfsTar)) {
    throw "Missing 02-rootfs.tar. Run stage 02-rootfs first."
}
if (Test-StageSkip -Stage $Stage -ArtifactPath $FinalIso -Force:$Force) { exit 0 }

$wslTar = ConvertTo-WslPath $RootfsTar
$wslIso = ConvertTo-WslPath $FinalIso

Invoke-WslRootScript -StageName $Stage `
    -ScriptPath (Join-Path $p.ProvisionDir "06-build-iso.sh") `
    -ScriptArgs @($wslTar, $wslIso)

Write-StageState -Stage $Stage -Status "completed" -Artifact $FinalIso
Write-StageBanner -Stage $Stage -Message "Completed Chimera Live ISO: $FinalIso"
