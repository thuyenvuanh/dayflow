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

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  // Silent uninstalls always keep user data.
  if (CurUninstallStep = usUninstall) and not UninstallSilent then
    if MsgBox('Also remove Dayflow settings, logs and the saved password?' + #13#10 + #13#10 +
              'Choose No to keep them for a later reinstall.',
              mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      RemoveUserData();
end;
