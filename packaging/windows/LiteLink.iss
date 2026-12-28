; LiteLink Inno Setup 6 Installer Script
; Build locally: ISCC.exe /DMyAppVersion=1.0.3 packaging\windows\LiteLink.iss

#ifndef MyAppVersion
  #define MyAppVersion "1.0.3"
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
Name: "firewall"; Description: "Allow LiteLink through Windows Firewall (Private Wi-Fi networks)"; GroupDescription: "Networking:"; Check: IsAdminInstallMode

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
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""LiteLink Sync (TCP 47890)"" dir=in action=allow protocol=TCP localport=47890 profile=private"; Flags: runhidden waituntilterminated; Tasks: firewall; Check: IsAdminInstallMode
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""LiteLink Discovery (UDP 47891)"" dir=in action=allow protocol=UDP localport=47891 profile=private"; Flags: runhidden waituntilterminated; Tasks: firewall; Check: IsAdminInstallMode
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""LiteLink Sync (TCP 47890)"""; Flags: runhidden waituntilterminated; RunOnceId: "DelFwTcp"; Check: IsAdminInstallMode
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""LiteLink Discovery (UDP 47891)"""; Flags: runhidden waituntilterminated; RunOnceId: "DelFwUdp"; Check: IsAdminInstallMode
