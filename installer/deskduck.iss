#ifndef MyAppVersion
  #define MyAppVersion "2.0.0-beta"
#endif
#ifndef MyAppExeSource
  #define MyAppExeSource "..\target\release\DeskDuck.exe"
#endif
#ifndef MyOutputDir
  #define MyOutputDir "..\target\installer"
#endif

[Setup]
AppId={{B4E7E2F1-6C9A-4B8D-9E2F-8A1C3D5E7F90}
AppName=DeskDuck
AppVersion={#MyAppVersion}
AppVerName=DeskDuck {#MyAppVersion}
AppPublisher=DeskDuck
AppPublisherURL=https://github.com/Arth-Andrey/DeskDuck
AppSupportURL=https://github.com/Arth-Andrey/DeskDuck/issues
AppUpdatesURL=https://github.com/Arth-Andrey/DeskDuck/releases
DefaultDirName={autopf}\DeskDuck
DefaultGroupName=DeskDuck
DisableProgramGroupPage=yes
LicenseFile=..\LICENSE
SetupIconFile=..\crates\deskduck-app\assets\app.ico
UninstallDisplayIcon={app}\DeskDuck.exe
UninstallDisplayName=DeskDuck
OutputDir={#MyOutputDir}
OutputBaseFilename=DeskDuck-{#MyAppVersion}-Setup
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
Name: "autostart"; Description: "Start DeskDuck when Windows starts"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#MyAppExeSource}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\DeskDuck"; Filename: "{app}\DeskDuck.exe"
Name: "{autodesktop}\DeskDuck"; Filename: "{app}\DeskDuck.exe"; Tasks: desktopicon

[Registry]
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "DeskDuck"; ValueData: """{app}\DeskDuck.exe"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\DeskDuck.exe"; Description: "{cm:LaunchProgram,DeskDuck}"; Flags: nowait postinstall skipifsilent

[Code]
const
  SINGLE_INSTANCE_MUTEX = 'Local\DeskDuck.SingleInstance.v1';
  SESSION_WATCHER_TITLE = 'DeskDuck Session Watcher';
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

procedure CloseRunningDeskDuck;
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
  // Restart Manager closes an installed DeskDuck.exe before ssInstall so
  // RestartApplications relaunches it. If the mutex is still held here (e.g. a
  // portable copy running outside {app}), close it cleanly before installing.
  if CurStep = ssInstall then
    CloseRunningDeskDuck
  else if CurStep = ssPostInstall then
    InstallCompleted := True;
end;

procedure DeinitializeSetup;
var
  ResultCode: Integer;
begin
  // Fallback for silent upgrades if Windows Restart Manager did not relaunch
  // the hidden tray app (e.g. within Windows' 60-second restart cooldown).
  if WizardSilent and InstallCompleted and WasRunningBeforeInstall and
     (not HasCommandLineSwitch('/NORESTARTAPPLICATIONS')) and
     (not CheckForMutexes(SINGLE_INSTANCE_MUTEX)) then
  begin
    ExecAsOriginalUser(ExpandConstant('{app}\DeskDuck.exe'), '', '', SW_SHOWNORMAL, ewNoWait, ResultCode);
  end;
end;

function InitializeUninstall: Boolean;
begin
  // CloseApplications does not run during Uninstall; shut down any running
  // tray instance cleanly so DeskDuck.exe is not locked.
  CloseRunningDeskDuck;
  Result := True;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  SettingsDir: string;
  SettingsFile: string;
begin
  if (CurUninstallStep = usPostUninstall) and (not UninstallSilent) then
  begin
    SettingsDir := ExpandConstant('{userappdata}\DeskDuck');
    SettingsFile := SettingsDir + '\settings.json';
    if FileExists(SettingsFile) or DirExists(SettingsDir) then
    begin
      if SuppressibleMsgBox(
        'Do you also want to remove your DeskDuck settings?',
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
