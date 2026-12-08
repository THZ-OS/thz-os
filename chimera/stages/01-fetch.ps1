param(
    [ValidateSet("full", "bootstrap")][string]$Flavor = "full",
    [switch]$Force
)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "01-fetch"
$p = Initialize-ChimeraDirs
$BaseUrl = "https://repo.chimera-linux.org/live/latest"
$ShaUrl = "$BaseUrl/sha256sums.txt"

Write-StageBanner -Stage $Stage -Message "Resolving latest Chimera Linux x86_64 ROOTFS ($Flavor)..."
$shaText = (Invoke-WebRequest -Uri $ShaUrl -UseBasicParsing).Content
$match = [regex]::Match($shaText, "([a-f0-9]{64})\s+(chimera-linux-x86_64-ROOTFS-\d{8}-$Flavor\.tar\.gz)")
if (-not $match.Success) {
    throw "Could not find chimera-linux-x86_64-ROOTFS-*-$Flavor.tar.gz in $ShaUrl"
}

$ExpectedSha = $match.Groups[1].Value.ToLowerInvariant()
$FileName = $match.Groups[2].Value
$TarPath = Join-Path $p.CacheDir $FileName

if (Test-StageSkip -Stage $Stage -ArtifactPath $TarPath -Force:$Force) { exit 0 }

$DownloadUrl = "$BaseUrl/$FileName"
Write-StageBanner -Stage $Stage -Message "Downloading $FileName..."
Write-StageLog -Stage $Stage -Message "URL: $DownloadUrl (sha256: $ExpectedSha)"

$curlExe = Get-Command "curl.exe" -ErrorAction SilentlyContinue
if ($curlExe) {
    & $curlExe.Source -fL -o $TarPath $DownloadUrl
    if ($LASTEXITCODE -ne 0) { throw "curl.exe failed to download $DownloadUrl" }
} else {
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -Uri $DownloadUrl -OutFile $TarPath -UseBasicParsing
}
$ActualSha = (Get-FileHash -Path $TarPath -Algorithm SHA256).Hash.ToLowerInvariant()
if ($ActualSha -ne $ExpectedSha) {
    Remove-Item -Force $TarPath -ErrorAction SilentlyContinue
    Write-StageState -Stage $Stage -Status "failed" -Artifact $TarPath
    throw "SHA-256 mismatch! Expected $ExpectedSha, got $ActualSha"
}

Write-StageState -Stage $Stage -Status "completed" -Artifact $TarPath -Metadata @{
    fileName = $FileName
    sha256   = $ExpectedSha
    url      = $DownloadUrl
    flavor   = $Flavor
}
Write-StageBanner -Stage $Stage -Message "Verified & cached: $TarPath"
