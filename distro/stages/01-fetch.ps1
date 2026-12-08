param(
    [string]$Release = "15.1-RELEASE",
    [ValidateSet("ufs", "zfs")][string]$Fs = "ufs",
    [switch]$Force
)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "01-fetch"
$p = Initialize-DistroDirs
$XzPath = Join-Path $p.CacheDir "FreeBSD-$Release-amd64-BASIC-CLOUDINIT-$Fs.qcow2.xz"

if (Test-StageSkip -Stage $Stage -ArtifactPath $XzPath -Force:$Force) { exit 0 }

$Url = "https://download.freebsd.org/releases/VM-IMAGES/$Release/amd64/Latest/FreeBSD-$Release-amd64-BASIC-CLOUDINIT-$Fs.qcow2.xz"
Write-StageBanner -Stage $Stage -Message "Downloading FreeBSD $Release amd64 CloudInit ($Fs)..."
Write-StageLog -Stage $Stage -Message "URL: $Url -> $XzPath"

Invoke-WebRequest -Uri $Url -OutFile $XzPath -UseBasicParsing
if (-not (Test-Path $XzPath) -or ((Get-Item $XzPath).Length -lt 10MB)) {
    Write-StageState -Stage $Stage -Status "failed" -Artifact $XzPath
    throw "Downloaded image appears invalid or too small: $XzPath"
}

Write-StageState -Stage $Stage -Status "completed" -Artifact $XzPath -Metadata @{ release = $Release; fs = $Fs; url = $Url }
Write-StageBanner -Stage $Stage -Message "Completed: $XzPath"
