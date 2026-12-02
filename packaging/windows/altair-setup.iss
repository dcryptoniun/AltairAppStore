; Inno Setup 6 installer script for Altair App Store
; Built automatically by .github/workflows/release.yml or packaging/windows/build-installer.ps1

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

#ifndef NumericVersion
  #define NumericVersion "0.1.0"
#endif

#ifndef SourceExe
  #define SourceExe "..\..\target\release\altair.exe"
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
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "autostart"; Description: "Launch Altair automatically when signing in to Windows"; GroupDescription: "Startup:"

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "altair.exe"; Flags: ignoreversion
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

[Run]
Filename: "{app}\altair.exe"; Parameters: "--open-window"; Verb: runas; Description: "Launch Altair App Store (as Administrator)"; Flags: shellexec postinstall skipifsilent
