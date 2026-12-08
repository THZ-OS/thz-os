param(
    [string]$Release = "15.1-RELEASE",
    [ValidateSet("ufs", "zfs")][string]$Fs = "ufs",
    [string]$ImageSize = "20G",
    [switch]$Force
)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "02-base"
$p = Initialize-DistroDirs
$XzPath = Join-Path $p.CacheDir "FreeBSD-$Release-amd64-BASIC-CLOUDINIT-$Fs.qcow2.xz"
$BaseQcow = Join-Path $p.BuildDir "02-base.qcow2"

if (-not (Test-Path $XzPath)) {
    throw "Missing input from 01-fetch: $XzPath. Run stage 01-fetch first."
}
if (Test-StageSkip -Stage $Stage -ArtifactPath $BaseQcow -Force:$Force) { exit 0 }

$wsl = Find-DistroTool -Name "wsl"
$qemuImg = Find-DistroTool -Name "qemu-img"

Write-StageBanner -Stage $Stage -Message "Decompressing .qcow2.xz via WSL xz..."
$wslXz = ConvertTo-WslPath $XzPath
$wslBase = ConvertTo-WslPath $BaseQcow
& $wsl sh -c "xz -dc '$wslXz' > '$wslBase'"
if ($LASTEXITCODE -ne 0) {
    Write-StageState -Stage $Stage -Status "failed" -Artifact $BaseQcow
    throw "WSL xz decompression failed."
}

Write-StageBanner -Stage $Stage -Message "Resizing $BaseQcow to $ImageSize..."
& $qemuImg resize $BaseQcow $ImageSize
if ($LASTEXITCODE -ne 0) {
    Write-StageState -Stage $Stage -Status "failed" -Artifact $BaseQcow
    throw "qemu-img resize failed."
}

Write-StageState -Stage $Stage -Status "completed" -Artifact $BaseQcow -Metadata @{ size = $ImageSize; release = $Release; fs = $Fs }
Write-StageBanner -Stage $Stage -Message "Completed: $BaseQcow"
