#ifndef MyAppVersion
  #define MyAppVersion "1.0.0"
#endif

[Setup]
AppId={{8E9F4C21-5B6A-4D7E-9A12-3F8C6D1E4B09}
AppName=IdleNav
AppVersion={#MyAppVersion}
AppVerName=IdleNav v{#MyAppVersion}
AppPublisher=Trinity-DS
AppPublisherURL=https://github.com/Trinity-DS/IdleNav
AppSupportURL=https://github.com/Trinity-DS/IdleNav/issues
AppUpdatesURL=https://github.com/Trinity-DS/IdleNav/releases
DefaultDirName={autopf}\IdleNav
DefaultGroupName=IdleNav
AllowNoIcons=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=IdleNav-Setup-v{#MyAppVersion}
LicenseFile=..\LICENSE
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
UninstallDisplayIcon={app}\idlenav.exe

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\dist\stage\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\IdleNav"; Filename: "{app}\idlenav.exe"
Name: "{group}\{cm:UninstallProgram,IdleNav}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\IdleNav"; Filename: "{app}\idlenav.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\idlenav.exe"; Description: "{cm:LaunchProgram,IdleNav}"; Flags: nowait postinstall skipifsilent
