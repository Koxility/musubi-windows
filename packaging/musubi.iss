; The setup of Musubi. packaging/package.ps1 fills dist\stage and runs this script:
;
;   ISCC /DVersion=0.10.5 packaging\musubi.iss
;
; Musubi itself passes two parameters when it updates:
;   /RELAUNCH="<path of musubi.exe>"  start it again, also if the setup fails
;   /TRAY=1                           without a window

#ifndef Version
  #error Pass the version with /DVersion=x.y.z
#endif

[Setup]
; musubi-core looks for this ID to tell how a copy was installed. Never change it.
AppId={{7B0C5C1E-6D0B-4C55-9E0B-3F6A2D1C8E47}
AppName=Musubi
AppVersion={#Version}
AppVerName=Musubi {#Version}
AppPublisher=Koxility
AppPublisherURL=https://github.com/Koxility/musubi-windows
AppSupportURL=https://github.com/Koxility/musubi-windows/issues
VersionInfoVersion={#Version}
SourceDir=..
OutputDir=dist
OutputBaseFilename=musubi-{#Version}-x86_64-setup
DefaultDirName={autopf}\Musubi
DisableProgramGroupPage=yes
DisableDirPage=auto
LicenseFile=LICENSE
; For the current user, so no administrator is needed, neither now nor for updates.
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
SetupIconFile=packaging\musubi.ico
UninstallDisplayIcon={app}\bin\musubi.exe
UninstallDisplayName=Musubi
CloseApplications=force
RestartApplications=no

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[InstallDelete]
; Libraries an earlier version had and this one does not.
Type: files; Name: "{app}\bin\*.dll"
Type: filesandordirs; Name: "{app}\lib"

[Files]
Source: "dist\stage\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Musubi"; Filename: "{app}\bin\musubi.exe"
Name: "{autodesktop}\Musubi"; Filename: "{app}\bin\musubi.exe"; Tasks: desktopicon

[Registry]
; The name and picture on notifications. The key is APP_ID in musubi-core.
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\Koxility.Musubi"; ValueType: string; ValueName: "DisplayName"; ValueData: "Musubi"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\Koxility.Musubi"; ValueType: string; ValueName: "IconUri"; ValueData: "{app}\musubi.png"

[Run]
Filename: "{app}\bin\musubi.exe"; Description: "{cm:LaunchProgram,Musubi}"; Flags: nowait postinstall skipifsilent

[Code]
{ Asks a running Musubi to quit and waits until its program file is free. }
procedure QuitMusubi;
var
  Code, Attempt: Integer;
  Exe: String;
begin
  Exe := ExpandConstant('{app}\bin\musubi.exe');
  if not FileExists(Exe) then
    Exit;
  Exec(ExpandConstant('{app}\bin\musubi-cli.exe'), 'quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  for Attempt := 1 to 40 do
  begin
    try
      with TFileStream.Create(Exe, fmOpenReadWrite or fmShareExclusive) do
        Free;
      Exit;
    except
      Sleep(250);
    end;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  QuitMusubi;
  Result := '';
end;

procedure DeinitializeSetup;
var
  Code: Integer;
  Exe, Params: String;
begin
  Exe := ExpandConstant('{param:RELAUNCH|}');
  if (Exe = '') or not FileExists(Exe) then
    Exit;
  Params := 'gui';
  if ExpandConstant('{param:TRAY|0}') = '1' then
    Params := 'gui --hidden';
  Exec(Exe, Params, '', SW_SHOWNORMAL, ewNoWait, Code);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then
  begin
    QuitMusubi;
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Musubi');
  end;
end;
