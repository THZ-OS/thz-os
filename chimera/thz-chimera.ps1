<#
.SYNOPSIS
    THZ-OS Chimera Edition Unified Multi-Stage CLI (doctor, status, build, stage, run, clean)
.EXAMPLE
    .\chimera\thz-chimera.ps1 doctor
    .\chimera\thz-chimera.ps1 build
    .\chimera\thz-chimera.ps1 stage 01-fetch
    .\chimera\thz-chimera.ps1 run
#>
param(
    [Parameter(Position = 0)]
    [ValidateSet("doctor", "status", "build", "stage", "run", "clean", "help")]
    [string]$Command = "help",

    [Parameter(Position = 1)]
    [string]$Target = "",

    [string]$From = "01-fetch",
    [string]$To = "06-export-iso",
    [string]$Stage = "",
    [ValidateSet("full", "bootstrap")][string]$Flavor = "full",
    [int]$SizeGb = 16,
    [int]$MemoryMb = 4096,
    [int]$Cpus = 2,
    [string]$VmName = "THZ-OS-Chimera",
    [ValidateSet("gui", "headless", "separate")][string]$VboxType = "gui",
    [switch]$Force,
    [switch]$DebugMode,
    [switch]$All
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "lib\common.ps1")

$StageOrder = @(
    "01-fetch",
    "02-rootfs",
    "03-disk-image",
    "04-verify",
    "05-export-vm",
    "06-export-iso"
)

function Show-Help {
    Write-Host "THZ-OS Chimera Edition Multi-Stage CLI" -ForegroundColor Cyan
    Write-Host "Usage: .\chimera\thz-chimera.ps1 <command> [options]`n"
    Write-Host "Commands:"
    Write-Host "  doctor                  Check Windows host & WSL2 dependencies"
    Write-Host "  status                  Show checkpoint status for all 6 stages"
    Write-Host "  build [-From X] [-To Y] Run pipeline stages in order (default: 01-fetch -> 06-export-iso)"
    Write-Host "  stage <name> [-Force]   Run a single stage (e.g., 01-fetch)"
    Write-Host "  run [vbox|qemu|iso]     Boot the generated distro (default: vbox; -DebugMode for serial)"
    Write-Host "  clean [-Stage X | -All] Remove stage checkpoints or all build/log artifacts"
}

function Invoke-Doctor {
    Write-Host "=== THZ-OS Chimera Host Doctor ===" -ForegroundColor Cyan
    $tools = @(
        @{ Name = "qemu-system-x86_64"; Required = $true },
        @{ Name = "qemu-img";           Required = $true },
        @{ Name = "wsl";                Required = $true },
        @{ Name = "tar.exe";            Required = $true },
        @{ Name = "VBoxManage";         Required = $false }
    )
    $ok = $true
    foreach ($t in $tools) {
        $path = Find-ChimeraTool -Name $t.Name -Optional
        if ($path) {
            Write-Host ("  [OK]   {0,-20} -> {1}" -f $t.Name, $path) -ForegroundColor Green
        } elseif ($t.Required) {
            Write-Host ("  [FAIL] {0,-20} -> NOT FOUND (required)" -f $t.Name) -ForegroundColor Red
            $ok = $false
        } else {
            Write-Host ("  [WARN] {0,-20} -> NOT FOUND (optional for VirtualBox)" -f $t.Name) -ForegroundColor Yellow
        }
    }
    if (-not $ok) { throw "One or more required host tools are missing." }
    Write-Host "All required host tools are available." -ForegroundColor Green
}

function Show-Status {
    $p = Get-ChimeraPaths
    Write-Host "=== THZ-OS Chimera Pipeline Status ===" -ForegroundColor Cyan
    foreach ($s in $StageOrder) {
        $st = Read-StageState -Stage $s
        if ($st) {
            $color = if ($st.status -eq "completed") { "Green" } else { "Red" }
            Write-Host ("  {0,-15} {1,-10} {2}" -f $s, $st.status.ToUpper(), $st.artifact) -ForegroundColor $color
        } else {
            Write-Host ("  {0,-15} {1,-10}" -f $s, "PENDING") -ForegroundColor DarkGray
        }
    }
    Write-Host "`nOutputs in $($p.DistDir):" -ForegroundColor Cyan
    foreach ($f in @("thz-os-chimera-amd64.qcow2", "thz-os-chimera-amd64.vdi", "thz-os-chimera-amd64.vmdk", "thz-os-chimera-amd64.vhdx", "thz-os-chimera-amd64-live.iso")) {
        $fp = Join-Path $p.DistDir $f
        if (Test-Path $fp) {
            $mb = [math]::Round((Get-Item $fp).Length / 1MB, 1)
            Write-Host ("  [READY] {0} ({1} MB)" -f $f, $mb) -ForegroundColor Green
        } else {
            Write-Host ("  [NONE]  {0}" -f $f) -ForegroundColor DarkGray
        }
    }
}

function Invoke-SingleStage {
    param([string]$StageName, [switch]$ForceRun)
    if ($StageOrder -notcontains $StageName) {
        throw "Unknown stage '$StageName'. Valid stages: $($StageOrder -join ', ')"
    }
    $p = Get-ChimeraPaths
    $scriptPath = Join-Path $p.StagesDir "$StageName.ps1"
    $stageParams = @{ Force = $ForceRun }
    switch ($StageName) {
        "01-fetch"      { $stageParams.Flavor = $Flavor }
        "03-disk-image" { $stageParams.SizeGb = $SizeGb }
        "04-verify"     { $stageParams.MemoryMb = $MemoryMb; $stageParams.Cpus = $Cpus }
    }
    & $scriptPath @stageParams
}

function Invoke-Build {
    $fromIdx = [array]::IndexOf($StageOrder, $From)
    $toIdx = [array]::IndexOf($StageOrder, $To)
    if ($fromIdx -lt 0 -or $toIdx -lt 0 -or $fromIdx -gt $toIdx) {
        throw "Invalid stage range: -From $From -To $To"
    }
    for ($i = $fromIdx; $i -le $toIdx; $i++) {
        Invoke-SingleStage -StageName $StageOrder[$i] -ForceRun:$Force
    }
}

function Invoke-Run {
    param([string]$Mode)
    if ([string]::IsNullOrWhiteSpace($Mode)) { $Mode = "vbox" }
    $p = Get-ChimeraPaths
    switch ($Mode) {
        "qemu" {
            $disk = Join-Path $p.DistDir "thz-os-chimera-amd64.qcow2"
            if (-not (Test-Path $disk)) { throw "Disk not found: $disk. Run 'build' first." }
            $qemu = Find-ChimeraTool -Name "qemu-system-x86_64"
            $argsList = @(
                "-accel", "tcg", "-m", "$MemoryMb", "-smp", "$Cpus",
                "-drive", "file=$disk,format=qcow2,if=virtio",
                "-netdev", "user,id=net0", "-device", "virtio-net-pci,netdev=net0",
                "-vga", "std", "-device", "usb-ehci", "-device", "usb-tablet"
            )
            if ($DebugMode) { $argsList += @("-serial", "stdio") }
            & $qemu @argsList
        }
        "iso" {
            $iso = Join-Path $p.DistDir "thz-os-chimera-amd64-live.iso"
            if (-not (Test-Path $iso)) { throw "Live ISO not found: $iso. Run 'build' first." }
            $qemu = Find-ChimeraTool -Name "qemu-system-x86_64"
            $argsList = @(
                "-accel", "tcg", "-m", "$MemoryMb", "-smp", "$Cpus",
                "-cdrom", "$iso", "-boot", "d",
                "-netdev", "user,id=net0", "-device", "virtio-net-pci,netdev=net0",
                "-vga", "std", "-device", "usb-ehci", "-device", "usb-tablet"
            )
            if ($DebugMode) { $argsList += @("-serial", "stdio") }
            & $qemu @argsList
        }
        "vbox" {
            $vdi = Join-Path $p.DistDir "thz-os-chimera-amd64.vdi"
            if (-not (Test-Path $vdi)) { throw "VDI not found: $vdi. Run 'build' first." }
            $vboxExe = Find-ChimeraTool -Name "VBoxManage"
            $existing = & $vboxExe list vms | Select-String "`"$VmName`""
            $running = & $vboxExe list runningvms | Select-String "`"$VmName`""
            if ($running) {
                Write-Host "VirtualBox VM '$VmName' is already running." -ForegroundColor Yellow
                return
            }
            if (-not $existing) {
                & $vboxExe createvm --name $VmName --ostype Linux_64 --register
                & $vboxExe storagectl $VmName --name "SATA" --add sata --controller IntelAhci
            } else {
                & $vboxExe storageattach $VmName --storagectl "SATA" --port 0 --device 0 --medium none 2>$null | Out-Null
                & $vboxExe closemedium disk $vdi 2>$null | Out-Null
            }
            & $vboxExe modifyvm $VmName --firmware efi --memory $MemoryMb --cpus $Cpus --vram 128 --graphicscontroller vboxvga --mouse usbtablet --nic1 nat
            if ($DebugMode) {
                $vboxSerial = Join-Path $p.LogsDir "vbox-serial.log"
                & $vboxExe modifyvm $VmName --uart1 0x3F8 4 --uartmode1 file $vboxSerial
            }
            & $vboxExe storageattach $VmName --storagectl "SATA" --port 0 --device 0 --type hdd --medium $vdi
            & $vboxExe startvm $VmName --type $VboxType
        }
        default { throw "Unknown run target '$Mode'. Use: vbox, qemu, or iso." }
    }
}

function Invoke-Clean {
    $p = Get-ChimeraPaths
    if ($All) {
        foreach ($d in @($p.BuildDir, $p.LogsDir)) {
            if (Test-Path $d) { Remove-Item -Recurse -Force $d }
        }
        Write-Host "Cleaned chimera/build/ and chimera/logs/ directories." -ForegroundColor Green
        return
    }
    $targetStage = if ($Stage) { $Stage } else { $Target }
    if (-not $targetStage) { throw "Specify -Stage <name> or -All." }
    Get-ChildItem -Path $p.BuildDir -Filter "$targetStage*" -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force
    Write-Host "Cleaned stage '$targetStage'." -ForegroundColor Green
}

switch ($Command) {
    "help"   { Show-Help }
    "doctor" { Invoke-Doctor }
    "status" { Show-Status }
    "build"  { Invoke-Build }
    "stage"  { Invoke-SingleStage -StageName $Target -ForceRun:$Force }
    "run"    { Invoke-Run -Mode $Target }
    "clean"  { Invoke-Clean }
}
