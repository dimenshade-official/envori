#ifndef MyAppVersion
  #define MyAppVersion "1.0.0"
#endif

[Setup]
AppId={{7B2E4E9A-3C41-4A88-9F1A-2B9E7C4D1E8F}}
AppName=Envori
AppVersion={#MyAppVersion}
AppPublisher=Envori Contributors
AppPublisherURL=https://github.com/dimenshade-official/envori
AppSupportURL=https://github.com/dimenshade-official/envori/issues
DefaultDirName={autopf}\Envori
DefaultGroupName=Envori
AllowNoIcons=yes
LicenseFile=..\..\LICENSE
OutputDir=..\..\dist
OutputBaseFilename=Envori-Setup-windows-x86_64
SetupIconFile=..\icons\envori.ico
UninstallDisplayIcon={app}\envori.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\..\target\release\envori.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Envori"; Filename: "{app}\envori.exe"
Name: "{group}\Envori (Software Renderer)"; Filename: "{app}\envori.exe"; Parameters: "--software"
Name: "{autodesktop}\Envori"; Filename: "{app}\envori.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\envori.exe"; Description: "{cm:LaunchProgram,Envori}"; Flags: nowait postinstall skipifsilent
