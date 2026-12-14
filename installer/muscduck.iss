#ifndef MyAppVersion
  #define MyAppVersion "2.0.0-beta"
#endif
#ifndef MyAppExeSource
  #define MyAppExeSource "..\target\release\MuscDuck.exe"
#endif
#ifndef MyOutputDir
  #define MyOutputDir "..\target\installer"
#endif

[Setup]
AppId={{9C3F1E8A-4D7B-4A2E-B61C-7F8E2D5A9C41}
AppName=MuscDuck
AppVersion={#MyAppVersion}
AppVerName=MuscDuck {#MyAppVersion}
AppPublisher=MuscDuck
AppPublisherURL=https://github.com/yerdnarthc/muscduck
AppSupportURL=https://github.com/yerdnarthc/muscduck/issues
AppUpdatesURL=https://github.com/yerdnarthc/muscduck/releases
DefaultDirName={autopf}\MuscDuck
DefaultGroupName=MuscDuck
DisableProgramGroupPage=yes
LicenseFile=..\LICENSE
SetupIconFile=..\crates\muscduck-app\assets\app.ico
UninstallDisplayIcon={app}\MuscDuck.exe
UninstallDisplayName=MuscDuck
OutputDir={#MyOutputDir}
OutputBaseFilename=MuscDuck-{#MyAppVersion}-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
CloseApplications=yes
CloseApplicationsFilter=*.exe
RestartApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "autostart"; Description: "Start MuscDuck when Windows starts"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#MyAppExeSource}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\MuscDuck"; Filename: "{app}\MuscDuck.exe"
Name: "{autodesktop}\MuscDuck"; Filename: "{app}\MuscDuck.exe"; Tasks: desktopicon

[Registry]
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "MuscDuck"; ValueData: """{app}\MuscDuck.exe"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\MuscDuck.exe"; Description: "{cm:LaunchProgram,MuscDuck}"; Flags: nowait postinstall skipifsilent

[Code]
const
  SINGLE_INSTANCE_MUTEX = 'Local\MuscDuck.SingleInstance.v1';
  SESSION_WATCHER_TITLE = 'MuscDuck Session Watcher';
  WM_QUERYENDSESSION = $0011;
  WM_ENDSESSION = $0016;

var
  WasRunningBeforeInstall: Boolean;
  InstallCompleted: Boolean;

function HasCommandLineSwitch(const SwitchName: string): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
  begin
    if CompareText(ParamStr(I), SwitchName) = 0 then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

procedure CloseRunningMuscDuck;
var
  Hwnd: HWND;
  Retries: Integer;
begin
  if not CheckForMutexes(SINGLE_INSTANCE_MUTEX) then
    Exit;

  Hwnd := FindWindowByWindowName(SESSION_WATCHER_TITLE);
  if Hwnd <> 0 then
  begin
    SendMessage(Hwnd, WM_QUERYENDSESSION, 0, 0);
    SendMessage(Hwnd, WM_ENDSESSION, 1, 0);
  end;

  Retries := 0;
  while CheckForMutexes(SINGLE_INSTANCE_MUTEX) and (Retries < 50) do
  begin
    Sleep(100);
    Retries := Retries + 1;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): string;
begin
  WasRunningBeforeInstall := CheckForMutexes(SINGLE_INSTANCE_MUTEX);
  Result := '';
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  // Restart Manager closes an installed MuscDuck.exe before ssInstall so
  // RestartApplications relaunches it. If the mutex is still held here (e.g. a
  // portable copy running outside {app}), close it cleanly before installing.
  if CurStep = ssInstall then
    CloseRunningMuscDuck
  else if CurStep = ssPostInstall then
    InstallCompleted := True;
end;

procedure DeinitializeSetup;
var
  ResultCode: Integer;
begin
  // Fallback for silent upgrades if Windows Restart Manager did not relaunch
  // the hidden tray app (e.g. within Windows' 60-second restart cooldown).
  if WizardSilent and InstallCompleted and
     (WasRunningBeforeInstall or HasCommandLineSwitch('/RESTARTAPPLICATIONS')) and
     (not HasCommandLineSwitch('/NORESTARTAPPLICATIONS')) and
     (not CheckForMutexes(SINGLE_INSTANCE_MUTEX)) then
  begin
    ExecAsOriginalUser(ExpandConstant('{app}\MuscDuck.exe'), '', '', SW_SHOWNORMAL, ewNoWait, ResultCode);
  end;
end;

function InitializeUninstall: Boolean;
begin
  // CloseApplications does not run during Uninstall; shut down any running
  // tray instance cleanly so MuscDuck.exe is not locked.
  CloseRunningMuscDuck;
  Result := True;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  SettingsDir: string;
  SettingsFile: string;
begin
  if (CurUninstallStep = usPostUninstall) and (not UninstallSilent) then
  begin
    SettingsDir := ExpandConstant('{userappdata}\MuscDuck');
    SettingsFile := SettingsDir + '\settings.json';
    if FileExists(SettingsFile) or DirExists(SettingsDir) then
    begin
      if SuppressibleMsgBox(
        'Do you also want to remove your MuscDuck settings?',
        mbConfirmation,
        MB_YESNO or MB_DEFBUTTON2,
        IDNO
      ) = IDYES then
      begin
        if FileExists(SettingsFile) then
          DeleteFile(SettingsFile);
        RemoveDir(SettingsDir);
      end;
    end;
  end;
end;
