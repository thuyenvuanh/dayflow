; Dayflow installer (OPS-4, PRP `installer`). Built by scripts/build-installer.ps1:
;   ISCC /DAppVersion=0.2.0 /DAppNumVersion=0.2.0 /DSourceExe=... /DLicenses=... /O<dir> installer\dayflow.iss
; Works with Inno Setup 6.7+ and 7.x.
;
; Per-user install, no UAC: %LOCALAPPDATA%\Programs\Dayflow.
; User data is NOT under the install dir:
;   config   %APPDATA%\Dayflow\config\config.toml
;   logs     %LOCALAPPDATA%\Dayflow\data\logs\
;   password Windows Credential Manager, service "Dayflow"

#ifndef AppVersion
  #error Pass /DAppVersion=<version>
#endif
#ifndef AppNumVersion
  #define AppNumVersion AppVersion
#endif
#ifndef SourceExe
  #error Pass /DSourceExe=<path to dayflow.exe>
#endif
#ifndef Licenses
  #error Pass /DLicenses=<path to THIRD_PARTY_LICENSES.html>
#endif

[Setup]
; NEVER change AppId: Windows would treat a new id as a different app, and
; upgrades would install side by side instead of replacing the old version.
AppId={{E99596D7-7D32-4076-BC0F-D9F87A591A44}
AppName=Dayflow
AppVersion={#AppVersion}
AppVerName=Dayflow {#AppVersion}
AppPublisher=thuyenvuanh
AppCopyright=(c) thuyenvuanh. All rights reserved.
VersionInfoVersion={#AppNumVersion}
VersionInfoProductVersion={#AppNumVersion}
VersionInfoDescription=Dayflow Setup

PrivilegesRequired=lowest
DefaultDirName={autopf}\Dayflow
DisableDirPage=auto
DisableProgramGroupPage=yes
DisableReadyPage=yes
UsePreviousTasks=yes

ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0

; Close a running Dayflow (Restart Manager) before replacing or removing it.
CloseApplications=yes
CloseApplicationsFilter=dayflow.exe
RestartApplications=no

SetupIconFile=..\crates\dayflow-app\assets\dayflow.ico
; Makes Setup call SHChangeNotify(SHCNE_ASSOCCHANGED) at the end so Explorer
; and the taskbar refresh cached icons of shortcuts after an upgrade (icon change).
ChangesAssociations=yes
UninstallDisplayIcon={app}\dayflow.exe
UninstallDisplayName=Dayflow
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputBaseFilename=dayflow-{#AppVersion}-windows-x64-setup

[Tasks]
Name: "autostart"; Description: "Start Dayflow when I sign in to Windows"
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "dayflow.exe"; Flags: ignoreversion
Source: "{#Licenses}"; DestDir: "{app}"; DestName: "THIRD_PARTY_LICENSES.html"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Dayflow"; Filename: "{app}\dayflow.exe"
Name: "{autodesktop}\Dayflow"; Filename: "{app}\dayflow.exe"; Tasks: desktopicon

[Registry]
; Listed (and switchable) in Settings > Apps > Startup. Windows keeps the
; on/off choice in a separate StartupApproved key, so an upgrade does not
; re-enable an entry the owner turned off.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Dayflow"; ValueData: """{app}\dayflow.exe"" --minimized"; Flags: uninsdeletevalue; Tasks: autostart

; P1-NOTIF: the app registers its toast name/icon here at run time; remove it on uninstall.
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\VN.Dayflow"; Flags: uninsdeletekey

[Run]
Filename: "{app}\dayflow.exe"; Description: "Launch Dayflow"; Flags: nowait postinstall skipifsilent

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

procedure CurStepChanged(CurStep: TSetupStep);
begin
  // [Registry] only writes; drop a stale autostart value when the task is off.
  if (CurStep = ssPostInstall) and not WizardIsTaskSelected('autostart') then
    RegDeleteValue(HKEY_CURRENT_USER, RunKey, 'Dayflow');
end;

procedure RemoveUserData();
var
  ResultCode: Integer;
begin
  // The exe knows which Credential Manager entry is ours (it reads the
  // config), so ask it before the files go. It always exits 0.
  if not Exec(ExpandConstant('{app}\dayflow.exe'), '--forget-credentials', '',
              SW_HIDE, ewWaitUntilTerminated, ResultCode) then
    Log('forget-credentials could not start: ' + SysErrorMessage(ResultCode));
  // Exactly these two folders. {localappdata}\Programs\Dayflow is the
  // install dir and is removed by the uninstaller itself.
  DelTree(ExpandConstant('{userappdata}\Dayflow'), True, True, True);
  DelTree(ExpandConstant('{localappdata}\Dayflow'), True, True, True);
end;

var
  // Set by the "Options" step of the uninstaller; silent uninstalls never set it.
  RemoveData: Boolean;

// Shows an extra step inside the uninstall window, before files are removed:
// a checkbox (off by default) to also remove user data. Inno's uninstaller has
// no wizard pages, so the step is a page on the progress form's notebook,
// shown modally until "Uninstall" or "Cancel" is pressed.
procedure InitializeUninstallProgressForm();
var
  Page: TNewNotebookPage;
  Hint: TNewStaticText;
  DataBox: TNewCheckBox;
  UninstallButton: TNewButton;
  SavedName, SavedDescription: String;
  SavedCancelEnabled: Boolean;
  SavedCancelResult: Integer;
begin
  RemoveData := False;
  if UninstallSilent then
    Exit;

  Page := TNewNotebookPage.Create(UninstallProgressForm);
  Page.Notebook := UninstallProgressForm.InnerNotebook;
  Page.Parent := UninstallProgressForm.InnerNotebook;
  Page.Align := alClient;

  DataBox := TNewCheckBox.Create(UninstallProgressForm);
  DataBox.Parent := Page;
  // Same column as the page heading (the notebook sits flush with the window edge).
  DataBox.Left := UninstallProgressForm.PageNameLabel.Left - UninstallProgressForm.InnerNotebook.Left;
  DataBox.Top := ScaleY(8);
  DataBox.Width := Page.Width - DataBox.Left;
  DataBox.Height := ScaleY(17);
  DataBox.Caption := 'Also remove my Dayflow settings, logs and saved password';
  DataBox.Checked := False;

  Hint := TNewStaticText.Create(UninstallProgressForm);
  Hint.Parent := Page;
  Hint.Top := DataBox.Top + DataBox.Height + ScaleY(8);
  Hint.Left := DataBox.Left + ScaleX(17);
  Hint.Width := Page.Width - Hint.Left;
  Hint.AutoSize := False;
  Hint.WordWrap := True;
  Hint.Height := ScaleY(60);
  Hint.Caption := 'Leave this unticked to keep your server settings and password, ' +
    'so a later reinstall works right away. Your calendars on the server are never touched.';

  UninstallProgressForm.InnerNotebook.ActivePage := Page;
  SavedName := UninstallProgressForm.PageNameLabel.Caption;
  SavedDescription := UninstallProgressForm.PageDescriptionLabel.Caption;
  UninstallProgressForm.PageNameLabel.Caption := 'Uninstall options';
  UninstallProgressForm.PageDescriptionLabel.Caption := 'Choose what to remove besides the app.';

  UninstallButton := TNewButton.Create(UninstallProgressForm);
  UninstallButton.Parent := UninstallProgressForm;
  UninstallButton.Width := UninstallProgressForm.CancelButton.Width;
  UninstallButton.Height := UninstallProgressForm.CancelButton.Height;
  UninstallButton.Top := UninstallProgressForm.CancelButton.Top;
  UninstallButton.Left := UninstallProgressForm.CancelButton.Left - UninstallButton.Width - ScaleX(10);
  UninstallButton.Caption := '&Uninstall';
  UninstallButton.Default := True;
  // Closes the modal loop below with mrOk (TForm.ModalResult is not scriptable).
  UninstallButton.ModalResult := mrOk;

  SavedCancelEnabled := UninstallProgressForm.CancelButton.Enabled;
  SavedCancelResult := UninstallProgressForm.CancelButton.ModalResult;
  UninstallProgressForm.CancelButton.Enabled := True;
  UninstallProgressForm.CancelButton.ModalResult := mrCancel;

  if UninstallProgressForm.ShowModal = mrCancel then
    Abort;

  RemoveData := DataBox.Checked;

  // Back to the normal progress step.
  UninstallButton.Visible := False;
  UninstallProgressForm.CancelButton.Enabled := SavedCancelEnabled;
  UninstallProgressForm.CancelButton.ModalResult := SavedCancelResult;
  UninstallProgressForm.PageNameLabel.Caption := SavedName;
  UninstallProgressForm.PageDescriptionLabel.Caption := SavedDescription;
  UninstallProgressForm.InnerNotebook.ActivePage := UninstallProgressForm.InstallingPage;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if (CurUninstallStep = usUninstall) and RemoveData then
    RemoveUserData();
end;
