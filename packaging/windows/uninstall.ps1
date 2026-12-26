$ErrorActionPreference = "Stop"

$InstallDir = Join-Path $env:LOCALAPPDATA "RustyTube"
$StartMenuShortcut = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\RustyTube.lnk"
$DesktopShortcut = Join-Path ([Environment]::GetFolderPath("Desktop")) "RustyTube.lnk"

foreach ($sc in @($StartMenuShortcut, $DesktopShortcut)) {
    if (Test-Path $sc) {
        Remove-Item $sc -Force
    }
}

if (Test-Path $InstallDir) {
    Remove-Item $InstallDir -Recurse -Force
}

Write-Host "Uninstalled RustyTube from $InstallDir"
Write-Host "User settings/cookies (if any) remain in $(Join-Path $env:APPDATA 'youtube-gpui')"
