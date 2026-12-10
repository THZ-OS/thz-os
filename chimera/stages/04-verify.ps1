param(
    [int]$MemoryMb = 4096,
    [int]$Cpus = 2,
    [int]$TimeoutSec = 240,
    [switch]$Force
)
$ErrorActionPreference = "Stop"
. (Join-Path (Split-Path -Parent $PSScriptRoot) "lib\common.ps1")

$Stage = "04-verify"
$p = Initialize-ChimeraDirs
$SourceQcow = Join-Path $p.BuildDir "03-disk.qcow2"
$VerifyQcow = Join-Path $p.BuildDir "04-verify.qcow2"
$SerialLog = Join-Path $p.LogsDir "04-verify-serial.log"

if (-not (Test-Path $SourceQcow)) {
    throw "Missing 03-disk.qcow2. Run stage 03-disk-image first."
}
if (Test-StageSkip -Stage $Stage -ArtifactPath $SerialLog -Force:$Force) { exit 0 }

$qemuImg = Find-ChimeraTool -Name "qemu-img"
$qemu = Find-ChimeraTool -Name "qemu-system-x86_64"
if (Test-Path $VerifyQcow) { Remove-Item -Force $VerifyQcow }
& $qemuImg create -f qcow2 -F qcow2 -b $SourceQcow $VerifyQcow
if ($LASTEXITCODE -ne 0) { throw "Failed to create 04-verify.qcow2 overlay." }
if (Test-Path $SerialLog) { Remove-Item -Force $SerialLog }

Write-StageBanner -Stage $Stage -Message "Booting THZ-OS Chimera in QEMU to verify kernel + dinit + SDDM autologin session (XFCE)..."

# Free TCP port for the interactive serial console
$listener = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Loopback, 0)
$listener.Start()
$SerialPort = $listener.LocalEndpoint.Port
$listener.Stop()

$proc = Start-Process -FilePath $qemu -PassThru -NoNewWindow -ArgumentList @(
    "-accel", "tcg",
    "-m", "$MemoryMb", "-smp", "$Cpus",
    "-drive", "file=$VerifyQcow,format=qcow2,if=virtio",
    "-netdev", "user,id=net0", "-device", "virtio-net-pci,netdev=net0",
    "-vga", "std", "-display", "none",
    "-serial", "tcp:127.0.0.1:${SerialPort},server,nowait"
)

$script:Transcript = New-Object System.Text.StringBuilder
$script:Stream = $null

function Read-SerialChunk {
    $chunk = New-Object byte[] 8192
    while ($script:Stream.DataAvailable) {
        $n = $script:Stream.Read($chunk, 0, $chunk.Length)
        if ($n -le 0) { break }
        $null = $script:Transcript.Append([System.Text.Encoding]::UTF8.GetString($chunk, 0, $n))
    }
}

function Wait-SerialText {
    param([string]$Pattern, [int]$TimeoutSec, [int]$FromIndex = 0)
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        Read-SerialChunk
        if ($script:Transcript.ToString().IndexOf($Pattern, $FromIndex, [System.StringComparison]::Ordinal) -ge 0) { return $true }
        if ($proc.HasExited) { return $false }
        Start-Sleep -Milliseconds 300
    }
    return $false
}

function Send-SerialLine {
    param([string]$Line)
    $bytes = [System.Text.Encoding]::UTF8.GetBytes($Line + "`r`n")
    $script:Stream.Write($bytes, 0, $bytes.Length)
    $script:Stream.Flush()
}

$elapsed = 0
$sessionOk = $false
$logClean = $false
$client = $null
try {
    $overallDeadline = (Get-Date).AddSeconds($TimeoutSec)
    $startedAt = Get-Date

    # Connect (retry while QEMU starts)
    $connectDeadline = (Get-Date).AddSeconds(60)
    while (-not $client -and (Get-Date) -lt $connectDeadline -and -not $proc.HasExited) {
        try {
            $client = New-Object System.Net.Sockets.TcpClient
            $client.Connect("127.0.0.1", $SerialPort)
        } catch {
            Start-Sleep -Seconds 2
            $client = $null
        }
    }
    if (-not $client) { throw "Could not connect to QEMU serial port $SerialPort" }
    $script:Stream = $client.GetStream()
    $script:Stream.ReadTimeout = 1000

    # Login prompt on ttyS0 (serial getty)
    Send-SerialLine ""
    if (-not (Wait-SerialText "login:" 120)) { throw "Serial login prompt not seen within timeout" }

    # Root login via serial console
    $fromIdx = $script:Transcript.Length
    Send-SerialLine "root"
    if (-not (Wait-SerialText -Pattern "Password:" -TimeoutSec 30 -FromIndex $fromIdx)) { throw "Serial password prompt not seen" }
    $fromIdx = $script:Transcript.Length
    Send-SerialLine "thzbsd"
    if (-not (Wait-SerialText -Pattern "# " -TimeoutSec 30 -FromIndex $fromIdx)) { throw "Root shell prompt not seen after login" }

    # Poll until SDDM autologin has a live XFCE session as user thz.
    # The grep uses the [x] trick so the echoed command cannot false-positive;
    # a genuine ps line looks like: thz <pid> ... xfce4-session
    $iter = 0
    while ((Get-Date) -lt $overallDeadline -and -not $proc.HasExited) {
        $iter++
        $fromIdx = $script:Transcript.Length
        Send-SerialLine "ps aux | grep '[x]fce4-session'; echo VERIFYPS_${iter}_`"`"DONE"
        if (Wait-SerialText -Pattern "VERIFYPS_${iter}_DONE" -TimeoutSec 30 -FromIndex $fromIdx) {
            $slice = $script:Transcript.ToString($fromIdx, $script:Transcript.Length - $fromIdx)
            if ($slice -match "(?m)^thz\s+\d+\s+.*xfce4-session") {
                $sessionOk = $true
                break
            }
        }
        Start-Sleep -Seconds 5
    }

    # The SDDM session log must not contain the .shrc dot failure
    # (symptom of CRLF in ~/.profile killing Xsession before startxfce4)
    $fromIdx = $script:Transcript.Length
    Send-SerialLine "cat /home/thz/.local/share/sddm/xorg-session.log 2>&1; echo VERIFYLOG_`"`"DONE"
    if (Wait-SerialText -Pattern "VERIFYLOG_DONE" -TimeoutSec 30 -FromIndex $fromIdx) {
        $logSlice = $script:Transcript.ToString($fromIdx, $script:Transcript.Length - $fromIdx)
        if ($logSlice -match "cannot open /home/thz/\.shrc") {
            $logClean = $false
        } else {
            $logClean = $true
        }
    }

    $elapsed = [int]((Get-Date) - $startedAt).TotalSeconds
} finally {
    Set-Content -Path $SerialLog -Value $script:Transcript.ToString() -Encoding UTF8
    if ($client) { $client.Close() }
    if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
}

if ($script:Transcript.ToString() -match "Kernel panic|VFS: Unable to mount root") {
    Write-StageState -Stage $Stage -Status "failed" -Artifact $SerialLog
    throw "Chimera boot verification failed (kernel panic). Inspect $SerialLog"
}
if (-not $sessionOk -or -not $logClean) {
    Write-StageState -Stage $Stage -Status "failed" -Artifact $SerialLog -Metadata @{ elapsedSec = $elapsed; xfceSession = $sessionOk }
    throw "Chimera SDDM/XFCE verification FAILED: autologin session not running (xfceSession=$sessionOk, sessionLogClean=$logClean). Inspect $SerialLog (check ~/.local/share/sddm/xorg-session.log in guest)."
}

Write-StageState -Stage $Stage -Status "completed" -Artifact $SerialLog -Metadata @{ elapsedSec = $elapsed; xfceSession = $true }
Write-StageBanner -Stage $Stage -Message "VERIFICATION PASSED in ${elapsed}s (SDDM autologin + XFCE session running)! Log: $SerialLog"
