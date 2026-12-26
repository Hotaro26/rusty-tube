$ErrorActionPreference = "Stop"

$Repo = "Hotaro26/rusty-tube"
$ApiUrl = "https://api.github.com/repos/$Repo/releases/latest"

function Show-Menu {
    param([int]$Selected)
    $options = @("Install RustyTube", "Update RustyTube", "Uninstall RustyTube", "Exit")
    Clear-Host
    Write-Host ""
    Write-Host "  ____            _       _____      _          " -ForegroundColor Red
    Write-Host " |  _ \ _   _ ___| |_ _  |_   _|   _| |__   ___ " -ForegroundColor Red
    Write-Host " | |_) | | | / __| __| | | | || | | | '_ \ / _ \" -ForegroundColor Red
    Write-Host " |  _ <| |_| \__ \ |_| |_| | || |_| | |_) |  __/" -ForegroundColor Red
    Write-Host " |_| \_\\__,_|___/\__|\__, |_| \__,_|_.__/ \___|" -ForegroundColor Red
    Write-Host "                      |___/                     " -ForegroundColor Red
    Write-Host "  Desktop Installer • Windows (x86_64)" -ForegroundColor DarkGray
    Write-Host ""
    Write-Host "  Use Up/Down (or 1-4) and press Enter:" -ForegroundColor White
    Write-Host ""
    for ($i = 0; $i -lt $options.Length; $i++) {
        $num = $i + 1
        if ($i -eq $Selected) {
            Write-Host "  > $num) $($options[$i])" -ForegroundColor Red
        } else {
            Write-Host "    $num) $($options[$i])" -ForegroundColor Gray
        }
    }
    Write-Host ""
}

function Choose-Action {
    $selected = 0
    $count = 4
    while ($true) {
        Show-Menu -Selected $selected
        $key = $Host.UI.RawUI.ReadKey("NoEcho,IncludeKeyDown")
        switch ($key.VirtualKeyCode) {
            38 { $selected = ($selected - 1 + $count) % $count } # Up
            40 { $selected = ($selected + 1) % $count }          # Down
            13 { return ($selected + 1) }                        # Enter
            49 { return 1 }                                      # 1
            50 { return 2 }                                      # 2
            51 { return 3 }                                      # 3
            52 { return 4 }                                      # 4
            81 { return 4 }                                      # Q
        }
    }
}

function Install-Or-Update {
    param([string]$Mode)
    Write-Host "Fetching latest RustyTube release..." -ForegroundColor Cyan
    $rel = Invoke-RestMethod -Headers @{ "User-Agent" = "RustyTube-Installer" } $ApiUrl
    $asset = $rel.assets | Where-Object { $_.name -match "rustytube-windows-x86_64\.zip$" } | Select-Object -First 1
    if (-not $asset) {
        throw "Could not find rustytube-windows-x86_64.zip in latest release."
    }

    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("rustytube-" + [guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $tmp | Out-Null
    try {
        $zipPath = Join-Path $tmp "rustytube.zip"
        $extractDir = Join-Path $tmp "extracted"
        Write-Host "${Mode}ing from $($asset.browser_download_url)..." -ForegroundColor Cyan
        Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $zipPath
        Expand-Archive -Path $zipPath -DestinationPath $extractDir -Force

        $installer = Get-ChildItem -Path $extractDir -Recurse -Filter "install.ps1" | Select-Object -First 1
        if ($installer) {
            & $installer.FullName
        } else {
            throw "Extracted archive is missing install.ps1."
        }
        Write-Host "RustyTube ${Mode} complete!" -ForegroundColor Green
    } finally {
        Remove-Item -Path $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
}

function Uninstall-RustyTube {
    Write-Host "Uninstalling RustyTube..." -ForegroundColor Yellow
    $InstallDir = Join-Path $env:LOCALAPPDATA "RustyTube"
    $StartMenuShortcut = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\RustyTube.lnk"
    $DesktopShortcut = Join-Path ([Environment]::GetFolderPath("Desktop")) "RustyTube.lnk"
    foreach ($sc in @($StartMenuShortcut, $DesktopShortcut)) {
        if (Test-Path $sc) { Remove-Item $sc -Force }
    }
    if (Test-Path $InstallDir) {
        Remove-Item $InstallDir -Recurse -Force
    }
    Write-Host "Uninstalled RustyTube from $InstallDir" -ForegroundColor Green
}

$choice = Choose-Action
switch ($choice) {
    1 { Install-Or-Update -Mode "Install" }
    2 { Install-Or-Update -Mode "Update" }
    3 { Uninstall-RustyTube }
    4 { Write-Host "Cancelled." }
}
