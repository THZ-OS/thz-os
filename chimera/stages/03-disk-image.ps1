param(
    [int]$SizeGb = 16,
    [switch]$Force
)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "03-disk-image"
$p = Initialize-ChimeraDirs
$RootfsTar = Join-Path $p.BuildDir "02-rootfs.tar"
$RawImg = Join-Path $p.BuildDir "03-disk.raw"
$OutQcow = Join-Path $p.BuildDir "03-disk.qcow2"

if (-not (Test-Path $RootfsTar)) {
    throw "Missing 02-rootfs.tar. Run stage 02-rootfs first."
}
if (Test-StageSkip -Stage $Stage -ArtifactPath $OutQcow -Force:$Force) { exit 0 }

$wslTar = ConvertTo-WslPath $RootfsTar
$wslRaw = ConvertTo-WslPath $RawImg
$GrubDefaultSrc = Join-Path $p.OverlayDir "etc\default\grub.thz"
$wslGrubDefault = ConvertTo-WslPath $GrubDefaultSrc

Invoke-WslRootScript -StageName $Stage `
    -ScriptPath (Join-Path $p.ProvisionDir "03-build-disk.sh") `
    -ScriptArgs @($wslTar, $wslRaw, "$SizeGb", $wslGrubDefault)

$qemuImg = Find-ChimeraTool -Name "qemu-img"
if (Test-Path $OutQcow) { Remove-Item -Force $OutQcow }
& $qemuImg convert -f raw -O qcow2 $RawImg $OutQcow
if ($LASTEXITCODE -ne 0) { throw "qemu-img convert raw -> qcow2 failed." }
Remove-Item -Force $RawImg -ErrorAction SilentlyContinue

Write-StageState -Stage $Stage -Status "completed" -Artifact $OutQcow -Metadata @{ sizeGb = $SizeGb }
Write-StageBanner -Stage $Stage -Message "Completed: $OutQcow"
