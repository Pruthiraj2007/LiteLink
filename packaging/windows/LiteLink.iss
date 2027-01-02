; LiteLink Inno Setup 6 Installer Script
; Build locally: ISCC.exe /DMyAppVersion=1.0.14 packaging\windows\LiteLink.iss

#ifndef MyAppVersion
  #define MyAppVersion "1.0.14"
#endif

#define MyAppName "LiteLink"
#define MyAppPublisher "Pruthiraj Lenka"
#define MyAppURL "https://github.com/Pruthiraj2007/LiteLink"
#define MyAppExeName "litelink-desktop.exe"

[Setup]
AppId={{C94C4E6E-98D1-4B28-92A1-44353E362211}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={autopf}\{#MyAppName}
DisableDirPage=no
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
LicenseFile=..\..\LICENSE
OutputDir=..\..\dist
OutputBaseFilename=LiteLink-v{#MyAppVersion}-Windows-x64-Setup
SetupIconFile=..\..\assets\icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "startup"; Description: "Start LiteLink automatically when I sign in to Windows"; GroupDescription: "Startup:"
Name: "firewall_private"; Description: "Allow LiteLink on Private networks only (recommended for trusted home Wi-Fi)"; GroupDescription: "Windows Firewall (TCP 47890, UDP 47891):"; Flags: exclusive; Check: IsAdminInstallMode
Name: "firewall_any"; Description: "Allow LiteLink on Private & Public networks (WARNING: exposes ports on Public Wi-Fi; use only on trusted networks)"; GroupDescription: "Windows Firewall (TCP 47890, UDP 47891):"; Flags: exclusive unchecked; Check: IsAdminInstallMode
Name: "firewall_none"; Description: "Do not modify Windows Firewall rules"; GroupDescription: "Windows Firewall (TCP 47890, UDP 47891):"; Flags: exclusive unchecked; Check: IsAdminInstallMode

[Files]
Source: "..\..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\assets\icon.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\assets\logo.svg"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\icon.ico"
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\icon.ico"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "LiteLink"; ValueData: """{app}\{#MyAppExeName}"""; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""LiteLink Sync (TCP 47890)"""; Flags: runhidden waituntilterminated; Tasks: firewall_private firewall_any; Check: IsAdminInstallMode
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""LiteLink Discovery (UDP 47891)"""; Flags: runhidden waituntilterminated; Tasks: firewall_private firewall_any; Check: IsAdminInstallMode
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""LiteLink Sync (TCP 47890)"" dir=in action=allow protocol=TCP localport=47890 program=""{app}\{#MyAppExeName}"" profile=private"; Flags: runhidden waituntilterminated; Tasks: firewall_private; Check: IsAdminInstallMode
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""LiteLink Discovery (UDP 47891)"" dir=in action=allow protocol=UDP localport=47891 program=""{app}\{#MyAppExeName}"" profile=private"; Flags: runhidden waituntilterminated; Tasks: firewall_private; Check: IsAdminInstallMode
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""LiteLink Sync (TCP 47890)"" dir=in action=allow protocol=TCP localport=47890 program=""{app}\{#MyAppExeName}"" profile=private,public"; Flags: runhidden waituntilterminated; Tasks: firewall_any; Check: IsAdminInstallMode
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""LiteLink Discovery (UDP 47891)"" dir=in action=allow protocol=UDP localport=47891 program=""{app}\{#MyAppExeName}"" profile=private,public"; Flags: runhidden waituntilterminated; Tasks: firewall_any; Check: IsAdminInstallMode
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/F /T /IM {#MyAppExeName}"; Flags: runhidden waituntilterminated; RunOnceId: "KillLiteLink"
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""LiteLink Sync (TCP 47890)"""; Flags: runhidden waituntilterminated; RunOnceId: "DelFwTcp"; Check: IsAdmin
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""LiteLink Discovery (UDP 47891)"""; Flags: runhidden waituntilterminated; RunOnceId: "DelFwUdp"; Check: IsAdmin

[UninstallDelete]
Type: filesandordirs; Name: "{app}"

[Code]
procedure StopRunningLiteLink;
var
  ResultCode: Integer;
begin
  if Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /T /IM {#MyAppExeName}', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
  begin
    if ResultCode = 0 then
      Sleep(500);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopRunningLiteLink;
  Result := '';
end;

function IsActiveNetworkPublic: Boolean;
var
  ResultCode: Integer;
begin
  Result := False;
  if Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    '-NoProfile -NonInteractive -WindowStyle Hidden -Command "if (Get-NetConnectionProfile -ErrorAction SilentlyContinue | Where-Object { $_.IPv4Connectivity -ne ''Disconnected'' -and $_.NetworkCategory -eq ''Public'' }) { exit 0 } else { exit 1 }"',
    '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
  begin
    Result := (ResultCode = 0);
  end;
end;

function FirewallRuleExists(const RuleName: String): Boolean;
var
  ResultCode: Integer;
begin
  Result := False;
  if Exec(ExpandConstant('{sys}\netsh.exe'),
    'advfirewall firewall show rule name="' + RuleName + '"',
    '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
  begin
    Result := (ResultCode = 0);
  end;
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID = wpSelectTasks) and IsAdminInstallMode and (not WizardSilent) then
  begin
    if WizardIsTaskSelected('firewall_any') then
    begin
      if MsgBox(
        'Warning: Allowing LiteLink on Public networks exposes TCP 47890 and UDP 47891 (scoped to litelink-desktop.exe) on any Public Wi-Fi you join.' + #13#10#13#10 +
        'Only continue if you accept the risk, or switch your home Wi-Fi network profile to Private in Windows Settings.' + #13#10#13#10 +
        'Continue with Private & Public firewall rules?',
        mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDNO then
      begin
        Result := False;
      end;
    end
    else if WizardIsTaskSelected('firewall_private') and IsActiveNetworkPublic then
    begin
      MsgBox(
        'Note: An active network connection is currently set to Public.' + #13#10#13#10 +
        'LiteLink will add Private-only firewall rules scoped to litelink-desktop.exe. Windows Firewall will block phone connections on Public Wi-Fi until you switch your home Wi-Fi to Private in Windows Settings (recommended) or select the Private & Public firewall task.',
        mbInformation, MB_OK);
    end;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    StopRunningLiteLink
  else if CurUninstallStep = usPostUninstall then
  begin
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'LiteLink');
    if (not IsAdmin) and (not UninstallSilent) then
    begin
      if FirewallRuleExists('LiteLink Sync (TCP 47890)') or
         FirewallRuleExists('LiteLink Discovery (UDP 47891)') then
      begin
        MsgBox(
          'Note: Windows Firewall rules for LiteLink still exist because removing them requires Administrator privileges.' + #13#10#13#10 +
          'Re-run Uninstall as Administrator, or execute in an Administrator terminal:' + #13#10 +
          '  netsh advfirewall firewall delete rule name="LiteLink Sync (TCP 47890)"' + #13#10 +
          '  netsh advfirewall firewall delete rule name="LiteLink Discovery (UDP 47891)"',
          mbInformation, MB_OK);
      end;
    end;
  end;
end;
