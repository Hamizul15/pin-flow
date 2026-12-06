#ifndef MyAppVersion
  #define MyAppVersion "0.1.0"
#endif

[Setup]
AppId={{B4E7F1C2-8D93-4A5E-9F6B-2A1D3C4E5F60}
AppName=PinFlow
AppVersion={#MyAppVersion}
AppVerName=PinFlow {#MyAppVersion}
AppPublisher=mdan.hf
AppPublisherURL=https://github.com/Hamizul15/pin-flow
AppSupportURL=https://github.com/Hamizul15/pin-flow/issues
DefaultDirName={localappdata}\Programs\PinFlow
DefaultGroupName=PinFlow
AllowNoIcons=yes
DisableProgramGroupPage=yes
DisableDirPage=no
LicenseFile=..\LICENSE
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\dist
OutputBaseFilename=PinFlow-Setup
SetupIconFile=..\assets\pinflow.ico
UninstallDisplayIcon={app}\pinflow.exe
UninstallDisplayName=PinFlow
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\release\pinflow.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\PinFlow"; Filename: "{app}\pinflow.exe"
Name: "{group}\{cm:UninstallProgram,PinFlow}"; Filename: "{uninstallexe}"
Name: "{userdesktop}\PinFlow"; Filename: "{app}\pinflow.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\pinflow.exe"; Description: "{cm:LaunchProgram,PinFlow}"; Flags: nowait postinstall skipifsilent
