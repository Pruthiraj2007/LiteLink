<#
.SYNOPSIS
    LiteLink Interactive Windows Setup Wizard (zero external dependencies).
.DESCRIPTION
    Installs LiteLink to %LOCALAPPDATA%\Programs\LiteLink, creates Start Menu and
    optional Desktop shortcuts, and optionally enables Windows autostart.
    When run as Administrator, also creates (or removes on -Uninstall)
    Windows Firewall inbound rules for TCP 47890 and UDP 47891 scoped to
    your choice of Private or Private + Public networks.
    Pass -Uninstall to remove cleanly.
#>
param(
    [switch]$Uninstall,
    [switch]$Silent
)

$ErrorActionPreference = "Stop"
$AppName = "LiteLink"
$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\LiteLink"
$ExeTarget = Join-Path $InstallDir "litelink-desktop.exe"
$IconTarget = Join-Path $InstallDir "icon.ico"
$StartMenuShortcut = Join-Path ([Environment]::GetFolderPath("Programs")) "$AppName.lnk"
$DesktopShortcut = Join-Path ([Environment]::GetFolderPath("Desktop")) "$AppName.lnk"
$RunKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"

function Write-Banner {
    Write-Host ""
    Write-Host "  =============================================" -ForegroundColor Cyan
    Write-Host "     LiteLink Setup Wizard  (Windows x64)" -ForegroundColor White
    Write-Host "  =============================================" -ForegroundColor Cyan
    Write-Host ""
}

function Stop-LiteLinkProcess {
    Stop-Process -Name "litelink-desktop" -Force -ErrorAction SilentlyContinue
    $deadline = (Get-Date).AddSeconds(2)
    while ((Get-Process -Name "litelink-desktop" -ErrorAction SilentlyContinue) -and ((Get-Date) -lt $deadline)) {
        Start-Sleep -Milliseconds 150
    }
    if (Get-Process -Name "litelink-desktop" -ErrorAction SilentlyContinue) {
        Write-Host "  Warning: litelink-desktop is still running after 2s." -ForegroundColor Yellow
    }
}

$IsAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)

if ($Uninstall) {
    Write-Banner
    Write-Host "Stopping running LiteLink instances..."
    Stop-LiteLinkProcess
    Remove-Item $StartMenuShortcut -Force -ErrorAction SilentlyContinue
    Remove-Item $DesktopShortcut -Force -ErrorAction SilentlyContinue
    Remove-ItemProperty -Path $RunKey -Name $AppName -ErrorAction SilentlyContinue
    if ($IsAdmin) {
        netsh advfirewall firewall delete rule name="LiteLink Sync (TCP 47890)" | Out-Null
        netsh advfirewall firewall delete rule name="LiteLink Discovery (UDP 47891)" | Out-Null
    } else {
        Write-Host "  Note: Not running as Administrator; Windows Firewall rules (if any) were not removed." -ForegroundColor DarkGray
    }
    if (Test-Path $InstallDir) {
        try {
            Remove-Item $InstallDir -Recurse -Force -ErrorAction Stop
        } catch {
            Write-Host "Error: Could not remove '$InstallDir': $($_.Exception.Message)" -ForegroundColor Red
            Write-Host "Please ensure LiteLink is closed and retry uninstall." -ForegroundColor Red
            exit 1
        }
    }
    Write-Host "LiteLink has been uninstalled." -ForegroundColor Green
    exit 0
}

Write-Banner
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRootCandidate = Join-Path $ScriptDir "..\.."
$RepoRoot = if (Test-Path $RepoRootCandidate) { (Resolve-Path $RepoRootCandidate).Path } else { $ScriptDir }
$SourceExe = Join-Path $RepoRoot "target\release\litelink-desktop.exe"
if (-not (Test-Path $SourceExe)) {
    $SourceExe = Join-Path $ScriptDir "litelink-desktop.exe"
}
if (-not (Test-Path $SourceExe)) {
    Write-Host "Error: litelink-desktop.exe not found. Build it first with:" -ForegroundColor Red
    Write-Host "  cargo build --release -p litelink-desktop"
    exit 1
}

$AddDesktop = $true
$AddAutostart = $true
$LaunchNow = $true

if (-not $Silent) {
    $d = Read-Host "Create Desktop shortcut? [Y/n]"
    if ($d -match '^[nN]') { $AddDesktop = $false }
    $a = Read-Host "Start LiteLink automatically with Windows? [Y/n]"
    if ($a -match '^[nN]') { $AddAutostart = $false }
    $l = Read-Host "Launch LiteLink after install? [Y/n]"
    if ($l -match '^[nN]') { $LaunchNow = $false }
}

Write-Host ""
Write-Host "[1/4] Stopping any running LiteLink instance..." -ForegroundColor Yellow
Stop-LiteLinkProcess

Write-Host "[2/4] Copying files to $InstallDir ..." -ForegroundColor Yellow
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Copy-Item $SourceExe $ExeTarget -Force
$SourceIcon = Join-Path $RepoRoot "assets\icon.ico"
if (-not (Test-Path $SourceIcon)) {
    $SourceIcon = Join-Path $ScriptDir "icon.ico"
}
if (Test-Path $SourceIcon) { Copy-Item $SourceIcon $IconTarget -Force }
$SelfCopy = Join-Path $InstallDir "install.ps1"
if ($MyInvocation.MyCommand.Path -ne $SelfCopy) {
    Copy-Item $MyInvocation.MyCommand.Path $SelfCopy -Force
}

Write-Host "[3/4] Creating Start Menu & Desktop shortcuts..." -ForegroundColor Yellow
$ws = New-Object -ComObject WScript.Shell
$sm = $ws.CreateShortcut($StartMenuShortcut)
$sm.TargetPath = $ExeTarget
$sm.WorkingDirectory = $InstallDir
if (Test-Path $IconTarget) { $sm.IconLocation = $IconTarget }
$sm.Description = "LiteLink — Lightweight Phone-to-PC Ecosystem"
$sm.Save()

if ($AddDesktop) {
    $dt = $ws.CreateShortcut($DesktopShortcut)
    $dt.TargetPath = $ExeTarget
    $dt.WorkingDirectory = $InstallDir
    if (Test-Path $IconTarget) { $dt.IconLocation = $IconTarget }
    $dt.Description = "LiteLink — Lightweight Phone-to-PC Ecosystem"
    $dt.Save()
}

if ($AddAutostart) {
    Set-ItemProperty -Path $RunKey -Name $AppName -Value "`"$ExeTarget`""
}

Write-Host "[4/4] Finishing setup..." -ForegroundColor Yellow
$ActiveProfile = $null
try {
    $ActiveProfile = Get-NetConnectionProfile -ErrorAction SilentlyContinue |
        Where-Object { $_.IPv4Connectivity -ne 'Disconnected' } |
        Sort-Object @{ Expression = { if ($_.InterfaceAlias -match 'Wi-Fi|WiFi|WLAN') { 0 } else { 1 } } } |
        Select-Object -First 1
} catch {}

if ($ActiveProfile) {
    $Cat = "$($ActiveProfile.NetworkCategory)"
    $PName = "$($ActiveProfile.Name)"
    if ($Cat -eq "Public") {
        Write-Host "  Note: Active network '$PName' is set to Public (Windows blocks Private-only rules on Public Wi-Fi)." -ForegroundColor Yellow
    } else {
        Write-Host "  Active network '$PName' is set to $Cat." -ForegroundColor Gray
    }
}

if ($IsAdmin) {
    $RuleProfile = "private"
    if ($ActiveProfile -and "$($ActiveProfile.NetworkCategory)" -eq "Public") {
        if ($Silent) {
            $RuleProfile = "private,public"
        } else {
            $fwChoice = Read-Host "Allow LiteLink on Public networks too (needed for '$($ActiveProfile.Name)')? [Y/n]"
            if ($fwChoice -notmatch '^[nN]') { $RuleProfile = "private,public" }
        }
    } elseif (-not $Silent) {
        $fwChoice = Read-Host "Allow LiteLink on Private & Public networks (instead of Private only)? [y/N]"
        if ($fwChoice -match '^[yY]') { $RuleProfile = "private,public" }
    }
    netsh advfirewall firewall delete rule name="LiteLink Sync (TCP 47890)" | Out-Null
    netsh advfirewall firewall delete rule name="LiteLink Discovery (UDP 47891)" | Out-Null
    netsh advfirewall firewall add rule name="LiteLink Sync (TCP 47890)" dir=in action=allow protocol=TCP localport=47890 profile=$RuleProfile | Out-Null
    netsh advfirewall firewall add rule name="LiteLink Discovery (UDP 47891)" dir=in action=allow protocol=UDP localport=47891 profile=$RuleProfile | Out-Null
    Write-Host "  Added Windows Firewall rules for profile '$RuleProfile' (TCP 47890, UDP 47891)." -ForegroundColor Gray
} else {
    Write-Host "  Note: Not running as Administrator; skipping Windows Firewall rules." -ForegroundColor DarkGray
    Write-Host "  Tip: After launch, click 'Fix Firewall (Admin)' inside LiteLink if your phone cannot connect." -ForegroundColor DarkGray
}
Write-Host ""
Write-Host "LiteLink installed successfully!" -ForegroundColor Green
Write-Host "  Location:  $InstallDir"
Write-Host "  Uninstall: powershell -File `"$SelfCopy`" -Uninstall"
Write-Host ""

if ($LaunchNow) {
    Start-Process -FilePath $ExeTarget -WorkingDirectory $InstallDir
}
