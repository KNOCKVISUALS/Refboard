#define AppId "8E7C4B2A-3D91-4F6B-9A12-5C3E8D4F1A01"
#define AppVersion "3.6.0"
#define AppExe "refboard-native.exe"

[Setup]
AppId={{{#AppId}}
AppName=Refboard
AppVersion={#AppVersion}
AppPublisher=Refboard
DefaultDirName={autopf}\Refboard
DefaultGroupName=Refboard
OutputDir=..\dist-installer
OutputBaseFilename=Refboard-Setup-{#AppVersion}
SetupIconFile=assets\icon.ico
; Drawn from the geometry in src/brand.rs: cargo test --release brand_assets -- --ignored
WizardImageFile=assets\wizard.png
WizardSmallImageFile=assets\wizard-small.png
WizardImageBackColor=#1c1d21
VersionInfoVersion={#AppVersion}
VersionInfoDescription=Refboard Setup
VersionInfoProductName=Refboard
AppPublisherURL=https://github.com/KNOCKVISUALS/Refboard
AppComments=Your references, pinned up while you work.
UninstallDisplayName=Refboard
UninstallDisplayIcon={app}\{#AppExe}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern dynamic
PrivilegesRequired=lowest
CloseApplications=yes
RestartApplications=no

[Messages]
FinishedHeadingLabel=Refboard is ready

[Tasks]
Name: "desktopicon"; Description: "Create a &Desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[Files]
Source: "target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion

; An update leaves the existing shortcuts alone, including ones the user deleted or moved.
[Icons]
Name: "{group}\Refboard"; Filename: "{app}\{#AppExe}"; Check: not IsUpdate
Name: "{autodesktop}\Refboard"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon; Check: not IsUpdate

[Run]
Filename: "{app}\{#AppExe}"; Description: "Launch Refboard"; Flags: nowait postinstall skipifsilent
; The in-app updater runs this setup silently and asks for the new version to be started again.
Filename: "{app}\{#AppExe}"; Flags: nowait; Check: WantsRelaunch

[Code]
const
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{{#AppId}}_is1';

var
  ModePage: TInputOptionWizardPage;
  InstalledVersion: String;

{ True when an existing copy was found and only the program file should be replaced.
  Silent installs over an existing copy take this path too. }
function IsUpdate: Boolean;
begin
  Result := (ModePage <> nil) and (ModePage.SelectedValueIndex = 0);
end;

function WantsRelaunch: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:RELAUNCH|0}') = '1');
end;

function FindInstalled: Boolean;
var
  Dir: String;
begin
  Result :=
    RegQueryStringValue(HKA, UninstallKey, 'DisplayVersion', InstalledVersion) and
    RegQueryStringValue(HKA, UninstallKey, 'InstallLocation', Dir) and
    FileExists(AddBackslash(Dir) + '{#AppExe}');
end;

{ Negative when the installed version is older than this one. }
function CompareInstalled: Integer;
var
  Installed, Mine: Int64;
begin
  Result := -1;
  if StrToVersion(InstalledVersion, Installed) and StrToVersion('{#AppVersion}', Mine) then
    Result := ComparePackedVersion(Installed, Mine);
end;

procedure UpdateNextButton;
begin
  if IsUpdate then
    WizardForm.NextButton.Caption := ModePage.CheckListBox.ItemCaption[0]
  else
    WizardForm.NextButton.Caption := SetupMessage(msgButtonNext);
end;

procedure ModeClicked(Sender: TObject);
begin
  UpdateNextButton;
end;

procedure InitializeWizard;
var
  Action, Note: String;
begin
  if not FindInstalled then
    Exit;

  Action := '&Update';
  Note := 'Update replaces only the program file with version {#AppVersion}.';
  if CompareInstalled = 0 then
  begin
    Action := '&Reinstall';
    Note := 'This version is already installed. Reinstall replaces only the program file.';
  end
  else if CompareInstalled > 0 then
  begin
    Action := '&Downgrade';
    Note := 'The installed version is newer. Downgrade replaces only the program file with the older version {#AppVersion}.';
  end;

  ModePage := CreateInputOptionPage(wpWelcome,
    'Refboard is already installed',
    'Version ' + InstalledVersion + ' was found on this computer.',
    Note + ' Your boards, settings and shortcuts stay as they are. If Refboard is open, it will be closed.',
    True, False);
  ModePage.Add(Action);
  ModePage.Add('Run the &full setup (choose shortcuts again)');
  ModePage.SelectedValueIndex := 0;
  ModePage.CheckListBox.OnClickCheck := @ModeClicked;
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := IsUpdate and
    ((PageID = wpSelectDir) or (PageID = wpSelectProgramGroup) or
     (PageID = wpSelectTasks) or (PageID = wpReady));
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if (ModePage <> nil) and (CurPageID = ModePage.ID) then
    UpdateNextButton;
end;
