#define AppName "RustyTube"
#define AppPublisher "Hotaro26"
#define AppURL "https://github.com/Hotaro26/rusty-tube"
#define AppExeName "youtube-gpui.exe"
#define AppVersion GetEnv("RUSTYTUBE_VERSION")
#if AppVersion == ""
  #define AppVersion "0.1.25"
#endif
#define StageDir GetEnv("RUSTYTUBE_STAGE")
#if StageDir == ""
  #error RUSTYTUBE_STAGE is not set
#endif
#define OutputDir GetEnv("RUSTYTUBE_DIST")
#if OutputDir == ""
  #define OutputDir "."
#endif

[Setup]
AppId={{6D4A8C3E-1F92-4B7A-9C51-7E2D4B8F0A19}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}
AppUpdatesURL={#AppURL}/releases
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\rustytube.ico
OutputDir={#OutputDir}
OutputBaseFilename=rustytube-windows-x86_64-setup
SetupIconFile=..\..\assets\rustytube.ico
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=commandline dialog
WizardStyle=modern
ChangesEnvironment=yes

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"
Name: "ytdlp"; Description: "Download and install yt-dlp (recommended for fallback playback && downloads)"; GroupDescription: "Optional components:"
Name: "addtopath"; Description: "Add RustyTube folder to user PATH"; GroupDescription: "System integration:"

[Files]
Source: "{#StageDir}\youtube-gpui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\libmpv-2.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\rustytube.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\rustytube.ico"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\rustytube.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "Launch {#AppName}"; Flags: nowait postinstall skipifsilent

[Code]
function HasVcRedistX64(): Boolean;
var
  Installed: Cardinal;
begin
  Result := RegQueryDWordValue(HKLM, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64', 'Installed', Installed)
    and (Installed = 1);
end;

procedure RunPowerShellHidden(const Script: String);
var
  ResultCode: Integer;
begin
  Exec('powershell.exe',
    '-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -Command "' + Script + '"',
    '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

procedure EnsureVcRedistX64();
var
  Script: String;
begin
  if HasVcRedistX64() then
    Exit;

  Script :=
    '$tmp = Join-Path $env:TEMP ''vc_redist.x64.exe''; ' +
    'try { ' +
    '  Invoke-WebRequest -Uri ''https://aka.ms/vs/17/release/vc_redist.x64.exe'' -OutFile $tmp -UseBasicParsing; ' +
    '  Start-Process -FilePath $tmp -ArgumentList ''/install'',''/passive'',''/norestart'' -Wait; ' +
    '} catch {} finally { Remove-Item $tmp -Force -ErrorAction SilentlyContinue }';
  RunPowerShellHidden(Script);
end;

procedure InstallYtDlp();
var
  AppDir: String;
  Script: String;
begin
  AppDir := ExpandConstant('{app}');
  if FileExists(AppDir + '\yt-dlp.exe') then
    Exit;

  Script :=
    'if (-not (Get-Command yt-dlp -ErrorAction SilentlyContinue)) { ' +
    '  try { ' +
    '    Invoke-WebRequest -Uri ''https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe'' ' +
    '      -OutFile ''' + AppDir + '\yt-dlp.exe'' -UseBasicParsing; ' +
    '  } catch {} ' +
    '}';
  RunPowerShellHidden(Script);
end;

procedure AddInstallDirToUserPath();
var
  AppDir, CurrentPath: String;
begin
  AppDir := ExpandConstant('{app}');
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', CurrentPath) then
    CurrentPath := '';

  if Pos(';' + Lowercase(AppDir) + ';', ';' + Lowercase(CurrentPath) + ';') = 0 then
  begin
    if CurrentPath <> '' then
      CurrentPath := CurrentPath + ';' + AppDir
    else
      CurrentPath := AppDir;
    RegWriteExpandStringValue(HKCU, 'Environment', 'Path', CurrentPath);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    EnsureVcRedistX64();
    if WizardIsTaskSelected('ytdlp') then
      InstallYtDlp();
    if WizardIsTaskSelected('addtopath') then
      AddInstallDirToUserPath();
  end;
end;
