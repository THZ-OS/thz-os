param([switch]$Force)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "01-fetch"
$p = Initialize-SlackelDirs
$FileName = "slackellive64-openbox-8.0.iso"
$ExpectedMd5 = "21512ceea3b55aaf15278fb669f22ffc"
$DownloadUrl = "https://sourceforge.net/projects/slackel/files/openbox/$FileName/download"
$IsoPath = Join-Path $p.CacheDir $FileName

if (Test-StageSkip -Stage $Stage -ArtifactPath $IsoPath -Force:$Force) { exit 0 }

$sw = [System.Diagnostics.Stopwatch]::StartNew()
Write-StageBanner -Stage $Stage -Message "Downloading $FileName from SourceForge..."
Write-StageLog -Stage $Stage -Message "URL: $DownloadUrl (md5: $ExpectedMd5)"

$curlExe = Get-Command "curl.exe" -ErrorAction SilentlyContinue
if ($curlExe) {
    & $curlExe.Source -fL -o $IsoPath $DownloadUrl
    if ($LASTEXITCODE -ne 0) { throw "curl.exe failed to download $DownloadUrl" }
} else {
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -Uri $DownloadUrl -OutFile $IsoPath -UseBasicParsing
}

Write-StageBanner -Stage $Stage -Message "Verifying MD5 checksum..."
$ActualMd5 = (Get-FileHash -Path $IsoPath -Algorithm MD5).Hash.ToLowerInvariant()
if ($ActualMd5 -ne $ExpectedMd5) {
    Remove-Item -Force $IsoPath -ErrorAction SilentlyContinue
    Write-StageState -Stage $Stage -Status "failed" -Artifact $IsoPath
    throw "MD5 mismatch! Expected $ExpectedMd5, got $ActualMd5"
}
$sw.Stop()

Write-StageState -Stage $Stage -Status "completed" -Artifact $IsoPath -Metadata @{
    fileName    = $FileName
    md5         = $ExpectedMd5
    url         = $DownloadUrl
    durationSec = [math]::Round($sw.Elapsed.TotalSeconds, 2)
}
Write-StageBanner -Stage $Stage -Message "Verified & cached in $([math]::Round($sw.Elapsed.TotalSeconds, 1))s: $IsoPath"
