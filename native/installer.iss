[Setup]
AppId={{8E7C4B2A-3D91-4F6B-9A12-5C3E8D4F1A01}
AppName=Refboard
AppVersion=3.0.0
AppPublisher=Refboard
DefaultDirName={autopf}\Refboard
DefaultGroupName=Refboard
OutputDir=..\dist-installer
OutputBaseFilename=Refboard-Setup-3.0.0
SetupIconFile=assets\icon.ico
UninstallDisplayIcon={app}\refboard-native.exe
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest

[Tasks]
Name: "desktopicon"; Description: "Create a &Desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[Files]
Source: "target\release\refboard-native.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Refboard"; Filename: "{app}\refboard-native.exe"
Name: "{autodesktop}\Refboard"; Filename: "{app}\refboard-native.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\refboard-native.exe"; Description: "Launch Refboard"; Flags: nowait postinstall skipifsilent
