<#
.SYNOPSIS
    LiteLink Interactive Windows Setup Wizard (zero external dependencies).
.DESCRIPTION
    Installs LiteLink to %LOCALAPPDATA%\Programs\LiteLink, creates Start Menu and
    optional Desktop shortcuts, and optionally enables Windows autostart.
    When run as Administrator, also creates (or removes on -Uninstall)
    Windows Firewall inbound rules for TCP 47890 and UDP 47891 scoped to
    litelink-desktop.exe and your active Private/Domain profile (pass
    -AllowPublicFirewall / -FirewallAny to also allow Public networks).
    Pass -Uninstall to remove cleanly.
#>
param(
    [switch]$Uninstall,
    [switch]$Silent,
    [Alias("FirewallAny")]
    [switch]$AllowPublicFirewall,
    [string]$InstallDir = ""
)

$ErrorActionPreference = "Stop"
$AppName = "LiteLink"
$DefaultInstallDir = Join-Path $env:LOCALAPPDATA "Programs\LiteLink"
$InstallDirExplicit = -not [string]::IsNullOrWhiteSpace($InstallDir)
if (-not $InstallDirExplicit) {
    $InstallDir = $DefaultInstallDir
}
$ExeTarget = Join-Path $InstallDir "litelink-desktop.exe"
$IconTarget = Join-Path $InstallDir "icon.ico"
$StartMenuShortcut = Join-Path ([Environment]::GetFolderPath("Programs")) "$AppName.lnk"
$DesktopShortcut = Join-Path ([Environment]::GetFolderPath("Desktop")) "$AppName.lnk"
$RunKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$FirewallRuleTcp = "LiteLink Sync (TCP 47890)"
$FirewallRuleUdp = "LiteLink Discovery (UDP 47891)"
$NetshExe = Join-Path $env:SystemRoot "System32\netsh.exe"
if (-not (Test-Path $NetshExe)) { $NetshExe = "netsh" }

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

function Invoke-Netsh {
    param(
        [Parameter(Mandatory = $true)]
        [string[]]$Arguments,
        [switch]$AllowNoMatch
    )
    $prevPref = $ErrorActionPreference
    $output = ""
    $code = 1
    try {
        $ErrorActionPreference = "Continue"
        $output = (& $NetshExe @Arguments 2>&1 | Out-String).Trim()
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prevPref
    }
    if ($code -ne 0) {
        if ($AllowNoMatch -and $output -match 'No rules match the specified criteria') {
            return
        }
        $detail = if ($output) { ": $output" } else { "" }
        throw "netsh $($Arguments -join ' ') failed with exit code $code$detail"
    }
}

function Test-FirewallRuleExists {
    param(
        [Parameter(Mandatory = $true)]
        [string]$RuleName
    )
    try {
        $existing = Get-NetFirewallRule -DisplayName $RuleName -ErrorAction SilentlyContinue
        return ($null -ne $existing)
    } catch {
        return $null
    }
}

function Remove-LiteLinkFirewallRule {
    param(
        [Parameter(Mandatory = $true)]
        [string]$RuleName
    )
    $exists = Test-FirewallRuleExists -RuleName $RuleName
    if ($exists -eq $false) {
        return
    }
    $argsList = @('advfirewall', 'firewall', 'delete', 'rule', "name=`"$RuleName`"")
    if ($exists -eq $true) {
        Invoke-Netsh -Arguments $argsList
    } else {
        Invoke-Netsh -Arguments $argsList -AllowNoMatch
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
    $FirewallErrors = @()
    if ($IsAdmin) {
        foreach ($ruleName in @($FirewallRuleTcp, $FirewallRuleUdp)) {
            try {
                Remove-LiteLinkFirewallRule -RuleName $ruleName
            } catch {
                $FirewallErrors += $_.Exception.Message
                Write-Host "  Error removing firewall rule '$ruleName': $($_.Exception.Message)" -ForegroundColor Red
            }
        }
    } else {
        $hasTcp = Test-FirewallRuleExists -RuleName $FirewallRuleTcp
        $hasUdp = Test-FirewallRuleExists -RuleName $FirewallRuleUdp
        if (($hasTcp -eq $true) -or ($hasUdp -eq $true)) {
            Write-Host "  Warning: LiteLink Windows Firewall rules still exist; re-run -Uninstall as Administrator to remove them." -ForegroundColor Yellow
        } else {
            Write-Host "  Note: Not running as Administrator; Windows Firewall rules (if any) were not removed." -ForegroundColor DarkGray
        }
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
    if ($FirewallErrors.Count -gt 0) {
        Write-Host "Uninstall completed with firewall cleanup errors." -ForegroundColor Red
        exit 1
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
    if (-not $InstallDirExplicit) {
        $chosenDir = Read-Host "Install location [$InstallDir]"
        if (-not [string]::IsNullOrWhiteSpace($chosenDir)) {
            $InstallDir = $chosenDir.Trim().Trim('"')
            $ExeTarget = Join-Path $InstallDir "litelink-desktop.exe"
            $IconTarget = Join-Path $InstallDir "icon.ico"
        }
    }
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
$ActiveProfiles = @()
try {
    $ActiveProfiles = @(Get-NetConnectionProfile -ErrorAction SilentlyContinue |
        Where-Object { $_.IPv4Connectivity -ne 'Disconnected' } |
        Sort-Object @{ Expression = { if ($_.InterfaceAlias -match 'Wi-Fi|WiFi|WLAN') { 0 } else { 1 } } })
} catch {}
$ActiveProfile = if ($ActiveProfiles.Count -gt 0) { $ActiveProfiles[0] } else { $null }
$HasDomainProfile = @($ActiveProfiles | Where-Object { "$($_.NetworkCategory)" -eq "DomainAuthenticated" }).Count -gt 0
$IsPublicActive = ($null -ne $ActiveProfile) -and ("$($ActiveProfile.NetworkCategory)" -eq "Public")

if ($ActiveProfile) {
    $Cat = "$($ActiveProfile.NetworkCategory)"
    $PName = "$($ActiveProfile.Name)"
    if ($IsPublicActive) {
        Write-Host "  WARNING: Active network '$PName' is set to Public." -ForegroundColor Yellow
        Write-Host "           Private-only firewall rules block phone connections on Public Wi-Fi." -ForegroundColor Yellow
        Write-Host "           Recommended: switch trusted home Wi-Fi to Private in Windows Settings." -ForegroundColor Yellow
        Write-Host "           Opening Public exposes TCP 47890 & UDP 47891 (scoped to litelink-desktop.exe) on Public Wi-Fi." -ForegroundColor Yellow
    } else {
        Write-Host "  Active network '$PName' is set to $Cat." -ForegroundColor Gray
    }
}

if ($IsAdmin) {
    $BaseProfile = if ($HasDomainProfile) { "domain,private" } else { "private" }
    $RuleProfile = $BaseProfile
    if ($AllowPublicFirewall) {
        $RuleProfile = "$BaseProfile,public"
        Write-Host "  WARNING: -AllowPublicFirewall enabled; rules will also apply to Public networks." -ForegroundColor Yellow
    } elseif (-not $Silent) {
        if ($IsPublicActive) {
            $fwChoice = Read-Host "Allow LiteLink on Public networks too (WARNING: exposes ports on Public Wi-Fi; needed if '$($ActiveProfile.Name)' stays Public)? [y/N]"
            if ($fwChoice -match '^[yY]') { $RuleProfile = "$BaseProfile,public" }
        } else {
            $fwChoice = Read-Host "Allow LiteLink on Public networks too (instead of $BaseProfile only)? [y/N]"
            if ($fwChoice -match '^[yY]') { $RuleProfile = "$BaseProfile,public" }
        }
    } elseif ($IsPublicActive) {
        Write-Host "  Note: Silent install keeps firewall profile '$RuleProfile' (does not blindly open Public). Pass -AllowPublicFirewall to include Public." -ForegroundColor Yellow
    }

    try {
        Remove-LiteLinkFirewallRule -RuleName $FirewallRuleTcp
        Remove-LiteLinkFirewallRule -RuleName $FirewallRuleUdp
        Invoke-Netsh -Arguments @('advfirewall', 'firewall', 'add', 'rule', "name=`"$FirewallRuleTcp`"", 'dir=in', 'action=allow', 'protocol=TCP', 'localport=47890', "program=`"$ExeTarget`"", "profile=$RuleProfile")
        Invoke-Netsh -Arguments @('advfirewall', 'firewall', 'add', 'rule', "name=`"$FirewallRuleUdp`"", 'dir=in', 'action=allow', 'protocol=UDP', 'localport=47891', "program=`"$ExeTarget`"", "profile=$RuleProfile")
        Write-Host "  Added Windows Firewall rules for profile '$RuleProfile' scoped to '$ExeTarget' (TCP 47890, UDP 47891)." -ForegroundColor Gray
    } catch {
        Write-Host "Error: Failed to configure Windows Firewall rules: $($_.Exception.Message)" -ForegroundColor Red
        exit 1
    }
} else {
    if ($AllowPublicFirewall) {
        Write-Host "  Warning: -AllowPublicFirewall requires running as Administrator; firewall rules were not changed." -ForegroundColor Yellow
    } else {
        Write-Host "  Note: Not running as Administrator; skipping Windows Firewall rules." -ForegroundColor DarkGray
    }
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
