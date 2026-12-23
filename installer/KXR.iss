#define Product "KXR"
#ifndef StageName
  #error Build with build.ps1 to select a clean stage
#endif
[Setup]
AppId={{675C62C2-B2DB-4E0C-B727-6C770A81006C}
AppName=KXR
AppVersion=1.8.1
AppVerName=KXR 1.8.1
AppPublisher=AGVibecoder
AppPublisherURL=https://github.com/AGVibecoder/KXR
AppSupportURL=https://github.com/AGVibecoder/KXR/issues
AppUpdatesURL=https://github.com/AGVibecoder/KXR/releases
VersionInfoVersion=1.8.1.0
VersionInfoProductName=KXR
VersionInfoDescription=KXR - Kestrel x Ryuki
OutputDir=..\dist
OutputBaseFilename=KXR-1.8.1-Setup
SetupIconFile=..\launcher\res\launcher.ico
UninstallDisplayIcon={app}\KXR.exe
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\KXR
DisableDirPage=no
DisableProgramGroupPage=yes
DirExistsWarning=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19041
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
AllowCancelDuringInstall=yes
Uninstallable=not PortableUpdate
CreateUninstallRegKey=not TestOnly and not PortableUpdate
UsePreviousAppDir=no
SetupLogging=no

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
#include "..\obj\package.iss"
Source: "..\{#StageName}\bin\OptiScalerRuntime\OptiScaler.ini"; DestDir: "{app}\bin\OptiScalerRuntime"; Flags: onlyifdoesntexist

[Icons]
Name: "{autoprograms}\KXR"; Filename: "{app}\KXR.exe"; WorkingDir: "{app}"; Check: not TestOnly and not PortableUpdate
Name: "{autodesktop}\KXR"; Filename: "{app}\KXR.exe"; WorkingDir: "{app}"; Tasks: desktopicon; Check: not TestOnly and not PortableUpdate

[Run]
Filename: "{app}\KXR.exe"; WorkingDir: "{app}"; Description: "{cm:LaunchProgram,KXR}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\KXR.exe"; WorkingDir: "{app}"; Flags: nowait; Check: Relaunch and not TestOnly

[Code]
function TestOnly: Boolean;
begin
  Result := ExpandConstant('{param:KXRTEST|0}') = '1';
end;

function Relaunch: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:RELAUNCH|0}') = '1');
end;

function PortableUpdate: Boolean;
begin
  Result := FileExists(ExpandConstant('{app}\KXR-Portable.txt'));
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Framework: Cardinal;
  Launcher: String;
  WaitCount: Integer;
begin
  Result := '';
  if Relaunch then
  begin
    Launcher := ExpandConstant('{param:KXRWAIT|}');
    if (Pos('Local\KXR.Launcher.', Launcher) <> 1) or
       (not FileExists(ExpandConstant('{app}\KXR.exe'))) then
    begin
      Result := 'KXR could not confirm the existing installation.';
      exit;
    end;
    for WaitCount := 1 to 200 do
    begin
      if not CheckForMutexes(Launcher) then break;
      Sleep(100);
    end;
    if CheckForMutexes(Launcher) then
    begin
      Result := 'Close the running KXR launcher before updating.';
      exit;
    end;
  end;
  if (not RegQueryDWordValue(HKLM32, 'SOFTWARE\Microsoft\NET Framework Setup\NDP\v4\Full', 'Release', Framework)) or (Framework < 528040) then
  begin
    Result := 'Install .NET Framework 4.8 or later through Windows Update, then run KXR Setup again.';
    exit;
  end;
end;
