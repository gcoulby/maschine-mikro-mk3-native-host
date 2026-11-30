<#
.SYNOPSIS
  Unattended USBPcap capture session for the Maschine Mikro MK3. Needs admin.

.DESCRIPTION
  Capture only. Installs nothing, changes no drivers, sends nothing to the device.
  The one active step is `pnputil /restart-device` on the HID interface (MI_00)
  ONLY, which reloads Windows' inbox HidUsb driver so the host re-reads the HID
  report descriptor and NIHardwareService re-runs its connect sequence. The DFU
  interface (MI_01) is never touched.

  Default plan (no -Label):
    1. plugin_handshake  : start capture, wait 3 s, restart MI_00, record 20 s
    2. idle_ni_service   : record 30 s of idle traffic (keepalives, LED/display refresh)

  Single capture:
    -Label <name> -Seconds <n> [-RestartHid]

  Output: captures\usb\<label>_<timestamp>.pcapng  + captures\usb\run_<timestamp>.log
  Stop the current phase early by creating captures\usb\STOP (no admin needed).

.EXAMPLE
  Start-Process powershell -Verb RunAs -ArgumentList '-ExecutionPolicy Bypass -File "P:\04_Computer_Science\_vibes\mikro-mk3\tools\usbpcap_capture.ps1"'
#>
param(
    [string]$Label,
    [int]$Seconds = 60,
    [switch]$RestartHid,
    [string]$RootHub,          # e.g. '\\.\USBPcap3'. Skips auto-detect (which matched nothing on 2026-11-30).
    [switch]$Beep,             # beep at phase start (do the action) and end (done)
    [string]$UsbPcapCmd = 'C:\Program Files\USBPcap\USBPcapCMD.exe'
)
$ErrorActionPreference = 'Stop'

$root    = Split-Path -Parent $PSScriptRoot
$outDir  = Join-Path $root 'captures\usb'
$stopFlg = Join-Path $outDir 'STOP'
New-Item -ItemType Directory -Force $outDir | Out-Null
$runTs   = Get-Date -Format 'yyyyMMdd_HHmmss'
$logFile = Join-Path $outDir "run_$runTs.log"

function Write-Log([string]$msg) {
    $line = "{0}  {1}" -f (Get-Date -Format 'HH:mm:ss.fff'), $msg
    Write-Host $line
    Add-Content -Path $logFile -Value $line -Encoding utf8
}

# ---- preconditions -------------------------------------------------------
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
           ).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) { Write-Log 'ERROR: not elevated. Re-run with -Verb RunAs.'; exit 1 }
if (-not (Test-Path $UsbPcapCmd)) { Write-Log "ERROR: $UsbPcapCmd not found"; exit 1 }
if (Test-Path $stopFlg) { Remove-Item $stopFlg -Force }

$hidIf = Get-PnpDevice -PresentOnly | Where-Object { $_.InstanceId -like 'USB\VID_17CC&PID_1700&MI_00*' } | Select-Object -First 1
if (-not $hidIf) { Write-Log 'ERROR: Mikro MK3 HID interface (MI_00) not present. Plug it in.'; exit 1 }
$svc = Get-Service NIHardwareService -ErrorAction SilentlyContinue
Write-Log "Mikro HID interface: $($hidIf.InstanceId)"
Write-Log ("NIHardwareService: " + $(if ($svc) { $svc.Status } else { 'not installed' }))
Write-Log ("NI processes: " + ((Get-Process | Where-Object { $_.ProcessName -match '^(NI|Maschine|Controller ?Editor)' } |
                                ForEach-Object { $_.ProcessName }) -join ', '))

# ---- find the root hub the Mikro is on -----------------------------------
$ifaces = & $UsbPcapCmd --extcap-interfaces 2>$null |
          ForEach-Object { if ($_ -match 'value=(\\\\\.\\USBPcap\d+)') { $Matches[1] } }
$targets = @()
if ($RootHub) { $ifaces = @() ; $targets = @($RootHub); Write-Log "Using root hub $RootHub (given)" }
foreach ($i in $ifaces) {
    $cfg = (& $UsbPcapCmd --extcap-interface $i --extcap-config 2>&1) -join "`n"
    Add-Content -Path $logFile -Value "---- extcap-config $i ----`n$cfg" -Encoding utf8
    if ($cfg -match 'Mikro|VID_17CC|17cc|Native Instruments') { $targets += $i }
}
if ($RootHub) {
} elseif ($targets.Count -eq 1) {
    Write-Log "Mikro found on $($targets[0])"
} else {
    Write-Log "Could not pin Mikro to one root hub (matches: $($targets -join ',')). Capturing ALL: $($ifaces -join ',')"
    $targets = $ifaces
}

# ---- capture helpers -----------------------------------------------------
function Start-Capture([string]$name) {
    $ts = Get-Date -Format 'yyyyMMdd_HHmmss'
    $procs = @()
    foreach ($t in $targets) {
        $suffix = if ($targets.Count -gt 1) { '_' + ($t -replace '.*\\', '') } else { '' }
        $file = Join-Path $outDir "$name$suffix`_$ts.pcapng"
        $cliArgs = @('-d', $t, '-o', "`"$file`"", '-A', '--inject-descriptors', '-b', '8388608', '-s', '65535')
        $p = Start-Process -FilePath $UsbPcapCmd -ArgumentList $cliArgs -WindowStyle Hidden -PassThru
        Write-Log "capture start [$name] $t pid=$($p.Id) -> $file"
        $procs += [pscustomobject]@{ Proc = $p; File = $file }
    }
    Start-Sleep -Milliseconds 1500   # let USBPcap attach and inject descriptors
    return $procs
}

function Stop-Capture($procs, [string]$name) {
    Start-Sleep -Milliseconds 500
    foreach ($c in $procs) {
        if (-not $c.Proc.HasExited) { Stop-Process -Id $c.Proc.Id -Force }
        $size = if (Test-Path $c.File) { (Get-Item $c.File).Length } else { 0 }
        Write-Log "capture stop  [$name] $($c.File) ($size bytes)"
    }
}

function Wait-Phase([int]$secs) {
    $deadline = (Get-Date).AddSeconds($secs)
    while ((Get-Date) -lt $deadline) {
        if (Test-Path $stopFlg) { Write-Log 'STOP flag seen, ending phase early'; Remove-Item $stopFlg -Force; return }
        Start-Sleep -Milliseconds 250
    }
}

function Restart-HidInterface {
    Write-Log "ACTION: pnputil /restart-device `"$($hidIf.InstanceId)`""
    $out = & pnputil.exe /restart-device "$($hidIf.InstanceId)" 2>&1
    Write-Log ("pnputil: " + (($out | Where-Object { $_ }) -join ' | '))
}

function Invoke-Phase([string]$name, [int]$secs, [bool]$restart) {
    Write-Log "== phase $name ($secs s, restartHid=$restart)"
    $procs = Start-Capture $name
    try {
        if ($Beep) { [console]::Beep(880, 300); [console]::Beep(1320, 300); Write-Log 'BEEP: go (do the action now)' }
        if ($restart) { Start-Sleep -Seconds 3; Restart-HidInterface }
        Wait-Phase $secs
    } finally {
        Stop-Capture $procs $name
        if ($Beep) { [console]::Beep(660, 600); Write-Log 'BEEP: phase done' }
    }
}

# ---- run -----------------------------------------------------------------
try {
    if ($Label) {
        Invoke-Phase $Label $Seconds $RestartHid.IsPresent
    } else {
        Invoke-Phase 'plugin_handshake' 20 $true
        Invoke-Phase 'idle_ni_service' 30 $false
    }
    Start-Sleep -Seconds 1
    $back = Get-PnpDevice -PresentOnly | Where-Object { $_.InstanceId -eq $hidIf.InstanceId }
    Write-Log ("Mikro HID interface after run: " + $(if ($back) { $back.Status } else { 'MISSING' }))
    Write-Log 'done'
} catch {
    Write-Log "ERROR: $_"
    Get-Process USBPcapCMD -ErrorAction SilentlyContinue | Stop-Process -Force
    exit 1
}
