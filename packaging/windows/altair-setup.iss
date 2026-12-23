; Inno Setup 7 (64-bit) installer script for Altair App Store
; Built automatically by .github/workflows/release.yml or packaging/windows/build-installer.ps1

#ifndef AppVersion
  #define AppVersion "0.6.3"
#endif

#ifndef NumericVersion
  #define NumericVersion "0.6.3"
#endif

#ifndef SourceExe
  #define SourceExe "..\..\target\release\altair.exe"
#endif

#ifndef CliSourceExe
  #define CliSourceExe "..\..\target\release\altair-cli.exe"
#endif

#ifndef ElevatorSourceExe
  #define ElevatorSourceExe "..\..\target\release\altair-elevator.exe"
#endif

#ifndef OutputDir
  #define OutputDir "..\..\dist"
#endif

#ifndef OutputBaseFilename
  #define OutputBaseFilename "altair-v" + AppVersion + "-windows-x64-setup"
#endif

[Setup]
; Stable GUID ensures smooth in-place upgrades in Windows Installed Apps
AppId={{9F4E8C72-3D61-4C5E-A289-4F0B7C5E8A12}
AppName=Altair App Store
AppVersion={#AppVersion}
AppVerName=Altair App Store v{#AppVersion}
AppPublisher=dcryptoniun
AppPublisherURL=https://github.com/dcryptoniun/AltairAppStore
AppSupportURL=https://github.com/dcryptoniun/AltairAppStore/issues
AppUpdatesURL=https://github.com/dcryptoniun/AltairAppStore/releases
VersionInfoVersion={#NumericVersion}.0
DefaultDirName={autopf}\Altair App Store
DefaultGroupName=Altair App Store
DisableProgramGroupPage=yes
LicenseFile=..\..\LICENSE-MIT
OutputDir={#OutputDir}
OutputBaseFilename={#OutputBaseFilename}
SetupIconFile=..\..\assets\icons\altair.ico
UninstallDisplayIcon={app}\altair.exe
UninstallDisplayName=Altair App Store
; Install per-user under %LocalAppData%\Programs without UAC by default, or allow elevating for all users
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
SetupArchitecture=x64
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern dynamic
CloseApplications=yes
RestartApplications=no
ChangesEnvironment=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "addtopath"; Description: "Add Altair CLI (altair) to Windows PATH"; GroupDescription: "Command Line:"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "autostart"; Description: "Launch Altair automatically when signing in to Windows"; GroupDescription: "Startup:"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "altair.exe"; Flags: ignoreversion
Source: "{#CliSourceExe}"; DestDir: "{app}"; DestName: "altair.com"; Flags: ignoreversion
Source: "{#ElevatorSourceExe}"; DestDir: "{app}"; DestName: "altair-elevator.exe"; Flags: ignoreversion
Source: "..\..\LICENSE-MIT"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE-APACHE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Altair App Store"; Filename: "{app}\altair.exe"
Name: "{autoprograms}\Uninstall Altair App Store"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Altair App Store"; Filename: "{app}\altair.exe"; Tasks: desktopicon

[Registry]
; Matches altair-pm startup integration (HKCU\...\Run\AltairAppStore) and enables Task Manager StartupApproved state
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "AltairAppStore"; ValueData: """{app}\altair.exe"""; Tasks: autostart; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"; ValueType: binary; ValueName: "AltairAppStore"; ValueData: "02 00 00 00 00 00 00 00 00 00 00 00"; Tasks: autostart; Flags: uninsdeletevalue
; Register App Paths so Win+R / ShellExecute / Start-Process find altair.exe
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\altair.exe"; ValueType: string; ValueName: ""; ValueData: "{app}\altair.exe"; Tasks: addtopath; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\altair.exe"; ValueType: string; ValueName: "Path"; ValueData: "{app}"; Tasks: addtopath

[Run]
Filename: "{app}\altair.exe"; Parameters: "--open-window"; Description: "Launch Altair App Store"; Flags: shellexec nowait postinstall skipifsilent runasoriginaluser

[Code]
function GetPathRootAndSubkey(var Subkey: string): Integer;
begin
  if IsAdminInstallMode then
  begin
    Result := HKLM;
    Subkey := 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment';
  end
  else
  begin
    Result := HKCU;
    Subkey := 'Environment';
  end;
end;

function NormalizePathSegment(const Value: string): string;
begin
  Result := Uppercase(RemoveBackslashUnlessRoot(Trim(Value)));
end;

function PathContainsSegment(const Paths, Target: string): Boolean;
var
  Remaining, Segment, NormTarget: string;
  SepPos: Integer;
begin
  Result := False;
  NormTarget := NormalizePathSegment(Target);
  if NormTarget = '' then
    Exit;
  Remaining := Paths;
  while Remaining <> '' do
  begin
    SepPos := Pos(';', Remaining);
    if SepPos > 0 then
    begin
      Segment := Copy(Remaining, 1, SepPos - 1);
      Remaining := Copy(Remaining, SepPos + 1, Length(Remaining));
    end
    else
    begin
      Segment := Remaining;
      Remaining := '';
    end;
    if NormalizePathSegment(Segment) = NormTarget then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

procedure EnvAddPath(const PathToAdd: string);
var
  RootKey: Integer;
  Subkey, OrigPath, NewPath, CleanAdd: string;
begin
  RootKey := GetPathRootAndSubkey(Subkey);
  CleanAdd := RemoveBackslashUnlessRoot(Trim(PathToAdd));
  if CleanAdd = '' then
    Exit;
  if not RegQueryStringValue(RootKey, Subkey, 'Path', OrigPath) then
    OrigPath := '';
  if PathContainsSegment(OrigPath, CleanAdd) then
    Exit;
  if Trim(OrigPath) = '' then
    NewPath := CleanAdd
  else if OrigPath[Length(OrigPath)] = ';' then
    NewPath := OrigPath + CleanAdd
  else
    NewPath := OrigPath + ';' + CleanAdd;
  RegWriteExpandStringValue(RootKey, Subkey, 'Path', NewPath);
end;

procedure EnvRemovePath(const PathToRemove: string);
var
  RootKey: Integer;
  Subkey, OrigPath, Remaining, Segment, Rebuilt, NormTarget: string;
  SepPos: Integer;
begin
  RootKey := GetPathRootAndSubkey(Subkey);
  if not RegQueryStringValue(RootKey, Subkey, 'Path', OrigPath) then
    Exit;
  NormTarget := NormalizePathSegment(PathToRemove);
  Rebuilt := '';
  Remaining := OrigPath;
  while Remaining <> '' do
  begin
    SepPos := Pos(';', Remaining);
    if SepPos > 0 then
    begin
      Segment := Trim(Copy(Remaining, 1, SepPos - 1));
      Remaining := Copy(Remaining, SepPos + 1, Length(Remaining));
    end
    else
    begin
      Segment := Trim(Remaining);
      Remaining := '';
    end;
    if (Segment <> '') and (NormalizePathSegment(Segment) <> NormTarget) then
    begin
      if Rebuilt = '' then
        Rebuilt := Segment
      else
        Rebuilt := Rebuilt + ';' + Segment;
    end;
  end;
  if Rebuilt = '' then
    RegDeleteValue(RootKey, Subkey, 'Path')
  else
    RegWriteExpandStringValue(RootKey, Subkey, 'Path', Rebuilt);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addtopath') then
    EnvAddPath(ExpandConstant('{app}'));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    EnvRemovePath(ExpandConstant('{app}'));
end;
