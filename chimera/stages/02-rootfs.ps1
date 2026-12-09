param([switch]$Force)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "02-rootfs"
$p = Initialize-ChimeraDirs
$FetchState = Read-StageState -Stage "01-fetch"
if (-not $FetchState -or -not (Test-Path $FetchState.artifact)) {
    throw "Missing 01-fetch artifact. Run stage 01-fetch first."
}

$OutTar = Join-Path $p.BuildDir "02-rootfs.tar"
if (Test-StageSkip -Stage $Stage -ArtifactPath $OutTar -Force:$Force) { exit 0 }

$tarExe = Find-ChimeraTool -Name "tar.exe"
$OverlayTar = Join-Path $p.BuildDir "chimera-overlay.tar"
& $tarExe -cf $OverlayTar -C $p.OverlayDir .
if ($LASTEXITCODE -ne 0) { throw "Failed to pack chimera-overlay.tar" }

$wslRootfs = ConvertTo-WslPath $FetchState.artifact
$wslWork = "/var/tmp/thz_chimera_rootfs"
$wslCore = ConvertTo-WslPath (Join-Path $p.PackagesDir "core.txt")
$wslDesk = ConvertTo-WslPath (Join-Path $p.PackagesDir "desktop.txt")
$wslOverlay = ConvertTo-WslPath $OverlayTar
$wslOut = ConvertTo-WslPath $OutTar

Invoke-WslRootScript -StageName $Stage `
    -ScriptPath (Join-Path $p.ProvisionDir "02-provision-rootfs.sh") `
    -ScriptArgs @($wslRootfs, $wslWork, $wslCore, $wslDesk, $wslOverlay, $wslOut)

Write-StageState -Stage $Stage -Status "completed" -Artifact $OutTar
Write-StageBanner -Stage $Stage -Message "Completed: $OutTar"
