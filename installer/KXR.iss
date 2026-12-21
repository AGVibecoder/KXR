#define Product "KXR"
#define WebInstaller "MicrosoftEdgeWebView2RuntimeInstallerX64.exe"
[Setup]
AppId={{675C62C2-B2DB-4E0C-B727-6C770A81006C}
AppName=KXR
AppVersion=1.1
AppVerName=KXR 1.1
AppPublisher=AGVibecoder
AppPublisherURL=https://github.com/AGVibecoder/KXR
AppSupportURL=https://github.com/AGVibecoder/KXR/issues
AppUpdatesURL=https://github.com/AGVibecoder/KXR/releases
VersionInfoVersion=1.1.0.0
VersionInfoProductName=KXR
VersionInfoDescription=KXR - Kestrel x Ryuki
OutputDir=..\dist
OutputBaseFilename=KXR-1.1-Setup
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
Compression=lzma2/fast
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
AllowCancelDuringInstall=yes
CreateUninstallRegKey=not TestOnly
UsePreviousAppDir=no
SetupLogging=no

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "..\Tools\{#WebInstaller}"; Flags: dontcopy nocompression
Source: "..\stage\*"; DestDir: "{app}"; Excludes: "bin\OptiScalerRuntime\OptiScaler.ini"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\stage\bin\OptiScalerRuntime\OptiScaler.ini"; DestDir: "{app}\bin\OptiScalerRuntime"; Flags: onlyifdoesntexist

[Icons]
Name: "{autoprograms}\KXR"; Filename: "{app}\KXR.exe"; WorkingDir: "{app}"; Check: not TestOnly
Name: "{autodesktop}\KXR"; Filename: "{app}\KXR.exe"; WorkingDir: "{app}"; Tasks: desktopicon; Check: not TestOnly

[Run]
Filename: "{app}\KXR.exe"; WorkingDir: "{app}"; Description: "{cm:LaunchProgram,KXR}"; Flags: nowait postinstall skipifsilent

[Code]
function TestOnly: Boolean;
begin
  Result := ExpandConstant('{param:KXRTEST|0}') = '1';
end;

function HasWebView: Boolean;
var
  Key, Version: String;
begin
  Key := 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  Result := RegQueryStringValue(HKLM32, Key, 'pv', Version) and
            (Version <> '') and (Version <> '0.0.0.0');
  if not Result then
    Result := RegQueryStringValue(HKCU, Key, 'pv', Version) and
              (Version <> '') and (Version <> '0.0.0.0');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
  Framework: Cardinal;
begin
  Result := '';
  if (not RegQueryDWordValue(HKLM32, 'SOFTWARE\Microsoft\NET Framework Setup\NDP\v4\Full', 'Release', Framework)) or (Framework < 528040) then
  begin
    Result := 'Install .NET Framework 4.8 or later through Windows Update, then run KXR Setup again.';
    exit;
  end;
  if HasWebView then
  begin
    Log('Existing WebView2 Runtime detected.');
    exit;
  end;
  if TestOnly then
  begin
    Result := 'WebView2 is missing on this test machine.';
    exit;
  end;
  ExtractTemporaryFile('{#WebInstaller}');
  if not Exec(ExpandConstant('{tmp}\{#WebInstaller}'), '/silent /install', '', SW_HIDE, ewWaitUntilTerminated, Code) or not HasWebView then
    Result := 'WebView2 could not be installed. Run Microsoft WebView2 Runtime Setup and retry. Code ' + IntToStr(Code);
end;

