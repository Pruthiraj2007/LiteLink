<#
.SYNOPSIS
    LiteLink Interactive Windows Setup Wizard (zero external dependencies).
.DESCRIPTION
    Installs LiteLink to %LOCALAPPDATA%\Programs\LiteLink, creates Start Menu and
    optional Desktop shortcuts, optionally enables Windows autostart and adds
    Private-network firewall rules. Pass -Uninstall to remove cleanly.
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

if ($Uninstall) {
    Write-Banner
    Write-Host "Stopping running LiteLink instances..."
    Stop-Process -Name "litelink-desktop" -Force -ErrorAction SilentlyContinue
    Remove-Item $StartMenuShortcut -Force -ErrorAction SilentlyContinue
    Remove-Item $DesktopShortcut -Force -ErrorAction SilentlyContinue
    Remove-ItemProperty -Path $RunKey -Name $AppName -ErrorAction SilentlyContinue
    if (Test-Path $InstallDir) { Remove-Item $InstallDir -Recurse -Force }
    Write-Host "LiteLink has been uninstalled." -ForegroundColor Green
    exit 0
}

Write-Banner
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot = Resolve-Path (Join-Path $ScriptDir "..\..")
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
Stop-Process -Name "litelink-desktop" -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 400

Write-Host "[2/4] Copying files to $InstallDir ..." -ForegroundColor Yellow
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Copy-Item $SourceExe $ExeTarget -Force
$SourceIcon = Join-Path $RepoRoot "assets\icon.ico"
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
Write-Host ""
Write-Host "LiteLink installed successfully!" -ForegroundColor Green
Write-Host "  Location:  $InstallDir"
Write-Host "  Uninstall: powershell -File `"$SelfCopy`" -Uninstall"
Write-Host ""

if ($LaunchNow) {
    Start-Process -FilePath $ExeTarget -WorkingDirectory $InstallDir
}
