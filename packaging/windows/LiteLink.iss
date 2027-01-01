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
Name: "firewall_any"; Description: "Allow LiteLink on Private & Public networks (fixes home Wi-Fi marked as Public)"; GroupDescription: "Windows Firewall (TCP 47890, UDP 47891):"; Flags: exclusive unchecked; Check: IsAdminInstallMode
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
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""LiteLink Sync (TCP 47890)"""; Flags: runhidden waituntilterminated; Tasks: firewall_private firewall_any; Check: IsAdminInstallMode
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""LiteLink Discovery (UDP 47891)"""; Flags: runhidden waituntilterminated; Tasks: firewall_private firewall_any; Check: IsAdminInstallMode
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""LiteLink Sync (TCP 47890)"" dir=in action=allow protocol=TCP localport=47890 profile=private"; Flags: runhidden waituntilterminated; Tasks: firewall_private; Check: IsAdminInstallMode
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""LiteLink Discovery (UDP 47891)"" dir=in action=allow protocol=UDP localport=47891 profile=private"; Flags: runhidden waituntilterminated; Tasks: firewall_private; Check: IsAdminInstallMode
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""LiteLink Sync (TCP 47890)"" dir=in action=allow protocol=TCP localport=47890 profile=private,public"; Flags: runhidden waituntilterminated; Tasks: firewall_any; Check: IsAdminInstallMode
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""LiteLink Discovery (UDP 47891)"" dir=in action=allow protocol=UDP localport=47891 profile=private,public"; Flags: runhidden waituntilterminated; Tasks: firewall_any; Check: IsAdminInstallMode
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/F /T /IM {#MyAppExeName}"; Flags: runhidden waituntilterminated; RunOnceId: "KillLiteLink"
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""LiteLink Sync (TCP 47890)"""; Flags: runhidden waituntilterminated; RunOnceId: "DelFwTcp"; Check: IsAdminInstallMode
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""LiteLink Discovery (UDP 47891)"""; Flags: runhidden waituntilterminated; RunOnceId: "DelFwUdp"; Check: IsAdminInstallMode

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

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    StopRunningLiteLink
  else if CurUninstallStep = usPostUninstall then
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'LiteLink');
end;
