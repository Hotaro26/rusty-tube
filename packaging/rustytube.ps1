$ErrorActionPreference = "Stop"

$Repo = "Hotaro26/rusty-tube"
$ApiUrl = "https://api.github.com/repos/$Repo/releases/latest"
$InstallDir = Join-Path $env:LOCALAPPDATA "RustyTube"

function Show-Header {
    Clear-Host
    Write-Host ""
    Write-Host "  ____            _       _____      _          " -ForegroundColor Red
    Write-Host " |  _ \ _   _ ___| |_ _  |_   _|   _| |__   ___ " -ForegroundColor Red
    Write-Host " | |_) | | | / __| __| | | | || | | | '_ \ / _ \" -ForegroundColor Red
    Write-Host " |  _ <| |_| \__ \ |_| |_| | || |_| | |_) |  __/" -ForegroundColor Red
    Write-Host " |_| \_\\__,_|___/\__|\__, |_| \__,_|_.__/ \___|" -ForegroundColor Red
    Write-Host "                      |___/                     " -ForegroundColor Red
    Write-Host "  Developer: Hotaro26  •  https://github.com/$Repo" -ForegroundColor Gray
    Write-Host "  Desktop Installer • Windows (x86_64)" -ForegroundColor DarkGray
    Write-Host ""
    Write-Host "  Use Up/Down (or 1-4) and press Enter:" -ForegroundColor White
    Write-Host ""
}

function Show-Options {
    param([int]$Selected, [int]$MenuTop)
    $options = @("Install RustyTube", "Update RustyTube", "Uninstall RustyTube", "Exit")
    [Console]::SetCursorPosition(0, $MenuTop)
    for ($i = 0; $i -lt $options.Length; $i++) {
        $num = $i + 1
        $line = if ($i -eq $Selected) { "  > $num) $($options[$i])" } else { "    $num) $($options[$i])" }
        $padded = $line.PadRight(48)
        if ($i -eq $Selected) {
            Write-Host $padded -ForegroundColor Red
        } else {
            Write-Host $padded -ForegroundColor Gray
        }
    }
}

function Choose-Action {
    $selected = 0
    $count = 4
    $prevCursor = [Console]::CursorVisible
    try {
        [Console]::CursorVisible = $false
        Show-Header
        $menuTop = [Console]::CursorTop
        Show-Options -Selected $selected -MenuTop $menuTop
        while ($true) {
            $key = $Host.UI.RawUI.ReadKey("NoEcho,IncludeKeyDown")
            $redraw = $false
            switch ($key.VirtualKeyCode) {
                38 { $selected = ($selected - 1 + $count) % $count; $redraw = $true }
                40 { $selected = ($selected + 1) % $count; $redraw = $true }
                13 { return ($selected + 1) }
                49 { return 1 }
                50 { return 2 }
                51 { return 3 }
                52 { return 4 }
                81 { return 4 }
            }
            if ($redraw) {
                Show-Options -Selected $selected -MenuTop $menuTop
            }
        }
    } finally {
        [Console]::CursorVisible = $prevCursor
    }
}

function Confirm-Action {
    param([string]$Prompt)
    $ans = Read-Host "  $Prompt [Y/n]"
    return ($ans -eq "" -or $ans -match "^[yY]")
}

function Add-ToUserPath {
    param([string]$Dir)
    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    if (-not $userPath) { $userPath = "" }
    $parts = $userPath.Split(';', [System.StringSplitOptions]::RemoveEmptyEntries)
    if ($parts -notcontains $Dir) {
        $newPath = ($parts + $Dir) -join ';'
        [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
        $env:Path = "$env:Path;$Dir"
    }
}

function Install-Or-Update {
    param([string]$Mode)
    Write-Host ""
    Write-Host "  Checking latest RustyTube release..." -ForegroundColor Cyan
    $rel = Invoke-RestMethod -Headers @{ "User-Agent" = "RustyTube-Installer" } $ApiUrl
    $version = $rel.tag_name
    $asset = $rel.assets | Where-Object { $_.name -match "rustytube-windows-x86_64\.zip$" } | Select-Object -First 1
    if (-not $asset) {
        throw "Could not find rustytube-windows-x86_64.zip in latest release."
    }

    Write-Host ""
    Write-Host "  Action:  $Mode RustyTube" -ForegroundColor White
    Write-Host "  Version: $version" -ForegroundColor Green
    Write-Host "  Path:    $InstallDir" -ForegroundColor Gray
    Write-Host ""
    if (-not (Confirm-Action "Proceed with $($Mode.ToLower())?")) {
        Write-Host "  Cancelled."
        return
    }

    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("rustytube-" + [guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $tmp | Out-Null
    try {
        $zipPath = Join-Path $tmp "rustytube.zip"
        $extractDir = Join-Path $tmp "extracted"
        Write-Host ""
        Write-Host "  Downloading $version..." -ForegroundColor Cyan
        Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $zipPath
        Expand-Archive -Path $zipPath -DestinationPath $extractDir -Force

        $installer = Get-ChildItem -Path $extractDir -Recurse -Filter "install.ps1" | Select-Object -First 1
        if ($installer) {
            & $installer.FullName
        } else {
            throw "Extracted archive is missing install.ps1."
        }
        Add-ToUserPath -Dir $InstallDir
        Write-Host ""
        Write-Host "  RustyTube $version installed to $InstallDir!" -ForegroundColor Green
    } finally {
        Remove-Item -Path $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
}

function Uninstall-RustyTube {
    Write-Host ""
    Write-Host "  Action: Uninstall RustyTube" -ForegroundColor White
    Write-Host "  Path:   $InstallDir" -ForegroundColor Gray
    Write-Host ""
    if (-not (Confirm-Action "Proceed with uninstall?")) {
        Write-Host "  Cancelled."
        return
    }

    $StartMenuShortcut = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\RustyTube.lnk"
    $DesktopShortcut = Join-Path ([Environment]::GetFolderPath("Desktop")) "RustyTube.lnk"
    foreach ($sc in @($StartMenuShortcut, $DesktopShortcut)) {
        if (Test-Path $sc) { Remove-Item $sc -Force }
    }
    if (Test-Path $InstallDir) {
        Remove-Item $InstallDir -Recurse -Force
    }
    Write-Host ""
    Write-Host "  Uninstalled RustyTube from $InstallDir" -ForegroundColor Green
}

$choice = Choose-Action
switch ($choice) {
    1 { Install-Or-Update -Mode "Install" }
    2 { Install-Or-Update -Mode "Update" }
    3 { Uninstall-RustyTube }
    4 { Write-Host "  Cancelled." }
}
