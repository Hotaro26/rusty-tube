$ErrorActionPreference = "Stop"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$InstallDir = Join-Path $env:LOCALAPPDATA "RustyTube"
$ExeSrc = Join-Path $ScriptDir "youtube-gpui.exe"
$DllSrc = Join-Path $ScriptDir "libmpv-2.dll"
$IcoSrc = Join-Path $ScriptDir "rustytube.ico"

if (-not (Test-Path $ExeSrc)) {
    Write-Error "youtube-gpui.exe not found in $ScriptDir"
    exit 1
}

# Check Microsoft Visual C++ Redistributable (x64)
$vcKey = "HKLM:\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64"
$hasVc = (Test-Path $vcKey) -and ((Get-ItemProperty $vcKey -ErrorAction SilentlyContinue).Installed -eq 1)
if (-not $hasVc) {
    if (Get-Command winget -ErrorAction SilentlyContinue) {
        Write-Host "Installing Microsoft Visual C++ Redistributable (x64)..."
        winget install --id Microsoft.VCRedist.2015+.x64 --silent --accept-package-agreements --accept-source-agreements | Out-Null
    } else {
        Write-Warning "Visual C++ Redistributable (x64) not detected. If the app fails to launch, install it from https://aka.ms/vs/17/release/vc_redist.x64.exe"
    }
}

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Copy-Item $ExeSrc (Join-Path $InstallDir "youtube-gpui.exe") -Force
if (Test-Path $DllSrc) {
    Copy-Item $DllSrc (Join-Path $InstallDir "libmpv-2.dll") -Force
} else {
    Write-Warning "libmpv-2.dll not found next to installer."
}
if (Test-Path $IcoSrc) {
    Copy-Item $IcoSrc (Join-Path $InstallDir "rustytube.ico") -Force
}

$YtDlpExe = Join-Path $InstallDir "yt-dlp.exe"
if (-not (Get-Command yt-dlp -ErrorAction SilentlyContinue) -and -not (Test-Path $YtDlpExe)) {
    Write-Host "yt-dlp not found. Downloading yt-dlp.exe..."
    try {
        Invoke-WebRequest -Uri "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe" -OutFile $YtDlpExe
    } catch {
        Write-Warning "Failed to download yt-dlp.exe; fallback playback/download will remain optional."
    }
}

$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if (-not $userPath) { $userPath = "" }
$pathParts = $userPath -split ";" | Where-Object { $_ -ne "" }
if ($pathParts -notcontains $InstallDir) {
    $newPath = if ($userPath) { "$userPath;$InstallDir" } else { $InstallDir }
    [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
    $env:Path = "$env:Path;$InstallDir"
}

$WshShell = New-Object -ComObject WScript.Shell
$TargetExe = Join-Path $InstallDir "youtube-gpui.exe"
$TargetIco = Join-Path $InstallDir "rustytube.ico"

$StartMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
foreach ($ShortcutPath in @(
    (Join-Path $StartMenuDir "RustyTube.lnk"),
    (Join-Path ([Environment]::GetFolderPath("Desktop")) "RustyTube.lnk")
)) {
    $sc = $WshShell.CreateShortcut($ShortcutPath)
    $sc.TargetPath = $TargetExe
    $sc.WorkingDirectory = $InstallDir
    if (Test-Path $TargetIco) {
        $sc.IconLocation = $TargetIco
    }
    $sc.Save()
}

Write-Host "Installed RustyTube to $InstallDir and created Start Menu & Desktop shortcuts."
