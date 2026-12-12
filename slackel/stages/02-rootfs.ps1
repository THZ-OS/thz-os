param([switch]$Force)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "02-rootfs"
$p = Initialize-SlackelDirs
$FetchState = Read-StageState -Stage "01-fetch"
if (-not $FetchState -or -not (Test-Path $FetchState.artifact)) {
    throw "Missing 01-fetch artifact. Run stage 01-fetch first."
}

$OutTar = Join-Path $p.BuildDir "02-rootfs.tar"
if (Test-StageSkip -Stage $Stage -ArtifactPath $OutTar -Force:$Force) { exit 0 }

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$tarExe = Find-SlackelTool -Name "tar.exe"
$OverlayTar = Join-Path $p.BuildDir "slackel-overlay.tar"
& $tarExe -cf $OverlayTar -C $p.OverlayDir .
if ($LASTEXITCODE -ne 0) { throw "Failed to pack slackel-overlay.tar" }

$wslIso = ConvertTo-WslPath $FetchState.artifact
$wslWork = "/var/tmp/thz_slackel_rootfs"
$wslOverlay = ConvertTo-WslPath $OverlayTar
$wslOut = ConvertTo-WslPath $OutTar

Invoke-WslRootScript -StageName $Stage `
    -ScriptPath (Join-Path $p.ProvisionDir "02-provision-rootfs.sh") `
    -ScriptArgs @($wslIso, $wslWork, $wslOverlay, $wslOut)
$sw.Stop()

Write-StageState -Stage $Stage -Status "completed" -Artifact $OutTar -Metadata @{
    durationSec = [math]::Round($sw.Elapsed.TotalSeconds, 2)
}
Write-StageBanner -Stage $Stage -Message "Completed in $([math]::Round($sw.Elapsed.TotalSeconds, 1))s: $OutTar"
