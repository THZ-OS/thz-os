# Shared helper library for THZ-OS Chimera Linux multi-stage pipeline (PowerShell 5.1+)
Set-StrictMode -Version Latest

function Get-ChimeraPaths {
    $chimeraDir = Split-Path -Parent $PSScriptRoot
    $repoRoot = Split-Path -Parent $chimeraDir
    return @{
        RepoRoot     = $repoRoot
        ChimeraDir   = $chimeraDir
        CacheDir     = Join-Path $chimeraDir "cache"
        BuildDir     = Join-Path $chimeraDir "build"
        LogsDir      = Join-Path $chimeraDir "logs"
        DistDir      = Join-Path $repoRoot "dist"
        OverlayDir   = Join-Path $chimeraDir "overlay"
        PackagesDir  = Join-Path $chimeraDir "packages"
        ProvisionDir = Join-Path $chimeraDir "provision"
        StagesDir    = Join-Path $chimeraDir "stages"
    }
}

function Initialize-ChimeraDirs {
    $p = Get-ChimeraPaths
    foreach ($dir in @($p.CacheDir, $p.BuildDir, $p.LogsDir, $p.DistDir)) {
        if (-not (Test-Path $dir)) {
            New-Item -ItemType Directory -Force -Path $dir | Out-Null
        }
    }
    return $p
}

function ConvertTo-WslPath {
    param([Parameter(Mandatory = $true)][string]$WinPath)
    $norm = $WinPath -replace '\\', '/'
    if ($norm -match '^([A-Za-z]):/(.*)$') {
        return "/mnt/$($Matches[1].ToLower())/$($Matches[2])"
    }
    return $norm
}

function Find-ChimeraTool {
    param(
        [Parameter(Mandatory = $true)][string]$Name,
        [switch]$Optional
    )
    $cmd = Get-Command $Name -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }

    if ($Name -eq "VBoxManage" -and ${env:ProgramFiles}) {
        $vboxDefault = Join-Path ${env:ProgramFiles} "Oracle\VirtualBox\VBoxManage.exe"
        if (Test-Path $vboxDefault) { return $vboxDefault }
    }
    if ($Name -in @("qemu-system-x86_64", "qemu-img") -and ${env:ProgramFiles}) {
        $qemuDefault = Join-Path ${env:ProgramFiles} "qemu\$Name.exe"
        if (Test-Path $qemuDefault) { return $qemuDefault }
    }

    if (-not $Optional) {
        throw "Required tool '$Name' not found. Run '.\chimera\thz-chimera.ps1 doctor' for details."
    }
    return $null
}

function Write-StageBanner {
    param(
        [Parameter(Mandatory = $true)][string]$Stage,
        [Parameter(Mandatory = $true)][string]$Message
    )
    $ts = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
    Write-Host "[$ts][$Stage] $Message" -ForegroundColor Cyan
}

function Write-StageLog {
    param(
        [Parameter(Mandatory = $true)][string]$Stage,
        [Parameter(Mandatory = $true)][string]$Message
    )
    $p = Initialize-ChimeraDirs
    $logFile = Join-Path $p.LogsDir "$Stage.log"
    $ts = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
    Add-Content -Path $logFile -Value "[$ts] $Message" -Encoding UTF8
}

function Read-StageState {
    param([Parameter(Mandatory = $true)][string]$Stage)
    $p = Get-ChimeraPaths
    $statePath = Join-Path $p.BuildDir "$Stage.json"
    if (-not (Test-Path $statePath)) { return $null }
    try {
        return (Get-Content -Raw -Path $statePath | ConvertFrom-Json)
    } catch {
        return $null
    }
}

function Write-StageState {
    param(
        [Parameter(Mandatory = $true)][string]$Stage,
        [Parameter(Mandatory = $true)][string]$Status,
        [string]$Artifact = "",
        [hashtable]$Metadata = @{}
    )
    $p = Initialize-ChimeraDirs
    $statePath = Join-Path $p.BuildDir "$Stage.json"
    $payload = @{
        stage     = $Stage
        status    = $Status
        artifact  = $Artifact
        timestamp = (Get-Date).ToString("o")
        metadata  = $Metadata
    }
    $payload | ConvertTo-Json -Depth 5 | Set-Content -Path $statePath -Encoding UTF8
}

function Test-StageSkip {
    param(
        [Parameter(Mandatory = $true)][string]$Stage,
        [Parameter(Mandatory = $true)][string]$ArtifactPath,
        [switch]$Force
    )
    if ($Force) { return $false }
    $state = Read-StageState -Stage $Stage
    if ($state -and $state.status -eq "completed" -and (Test-Path $ArtifactPath)) {
        Write-StageBanner -Stage $Stage -Message "Checkpoint already completed ($ArtifactPath). Use -Force to rebuild."
        return $true
    }
    return $false
}

function Invoke-WslRootScript {
    param(
        [Parameter(Mandatory = $true)][string]$StageName,
        [Parameter(Mandatory = $true)][string]$ScriptPath,
        [string[]]$ScriptArgs = @()
    )
    $p = Initialize-ChimeraDirs
    $wsl = Find-ChimeraTool -Name "wsl"
    $logFile = Join-Path $p.LogsDir "$StageName-wsl.log"
    if (Test-Path $logFile) { Remove-Item -Force $logFile }

    $tmpSh = Join-Path $p.BuildDir "$StageName-exec.sh"
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    $rawText = [System.IO.File]::ReadAllText($ScriptPath) -replace "`r`n", "`n" -replace "`r", "`n"
    [System.IO.File]::WriteAllText($tmpSh, $rawText, $utf8NoBom)

    $wslScript = ConvertTo-WslPath $tmpSh
    $escapedArgs = ($ScriptArgs | ForEach-Object { "'$_'" }) -join " "
    Write-StageBanner -Stage $StageName -Message "Executing WSL2 root script: $wslScript"
    $prevEap = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        & $wsl -u root sh -c "sh '$wslScript' $escapedArgs" 2>&1 | Tee-Object -FilePath $logFile | Out-Host
    } finally {
        $ErrorActionPreference = $prevEap
    }
    if ($LASTEXITCODE -ne 0) {
        throw "WSL2 script failed with exit code $LASTEXITCODE during stage $StageName. See $logFile"
    }
}
