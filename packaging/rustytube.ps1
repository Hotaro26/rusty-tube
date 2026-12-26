$ErrorActionPreference = "Stop"

$Repo = "Hotaro26/rusty-tube"
$ApiUrl = "https://api.github.com/repos/$Repo/releases/latest"
$InstallDir = Join-Path $env:LOCALAPPDATA "RustyTube"
$ExeTarget = Join-Path $InstallDir "youtube-gpui.exe"

function Show-Header {
    Clear-Host
    $leftBraces = @("   +-", "   | ", "  -| ", "   | ", "   +-", "     ")
    $playIcon   = @("  #  ", "  ###", "  #R#", "  ###", "  #  ", "     ")
    $rightBraces = @("-+  ", " |  ", " |- ", " |  ", "-+  ", "    ")
    $banner = @(
        "  ____            _       _____      _          ",
        " |  _ \ _   _ ___| |_ _  |_   _|   _| |__   ___ ",
        " | |_) | | | / __| __| | | | || | | | '_ \ / _ \",
        " |  _ <| |_| \__ \ |_| |_| | || |_| | |_) |  __/",
        " |_| \_\\__,_|___/\__|\__, |_| \__,_|_.__/ \___|",
        "                      |___/                     "
    )
    Write-Host ""
    for ($i = 0; $i -lt $banner.Length; $i++) {
        Write-Host -NoNewline $leftBraces[$i] -ForegroundColor White
        Write-Host -NoNewline $playIcon[$i] -ForegroundColor Red
        Write-Host -NoNewline $rightBraces[$i] -ForegroundColor White
        Write-Host $banner[$i] -ForegroundColor Red
        Start-Sleep -Milliseconds 60
    }
    $installed = Test-Path $ExeTarget
    $statusText = if ($installed) { "Installed ($InstallDir)" } else { "Not installed" }
    $statusColor = if ($installed) { "Green" } else { "DarkGray" }

    Write-Host "  Developer: Hotaro26  •  https://github.com/$Repo" -ForegroundColor White
    Write-Host -NoNewline "  Desktop Installer • Windows (x86_64) • " -ForegroundColor DarkGray
    Write-Host $statusText -ForegroundColor $statusColor
    Write-Host ""
}

function Show-Options {
    param([int]$Selected, [int]$MenuTop)
    $options = @("Install RustyTube", "Update RustyTube", "Uninstall RustyTube", "Exit")
    $hints = @("Download & install latest release", "Upgrade existing installation", "Remove app & shortcuts", "Quit installer")
    [Console]::SetCursorPosition(0, $MenuTop)
    Write-Host ("  +----------------------------------------------------+") -ForegroundColor DarkGray
    for ($i = 0; $i -lt $options.Length; $i++) {
        $num = $i + 1
        if ($i -eq $Selected) {
            $txt = "  | > $num) $($options[$i]) - $($hints[$i])"
            Write-Host $txt.PadRight(56) -ForegroundColor Red
        } else {
            $txt = "  |   $num) $($options[$i])"
            Write-Host $txt.PadRight(56) -ForegroundColor Gray
        }
    }
    Write-Host ("  +----------------------------------------------------+") -ForegroundColor DarkGray
    Write-Host "  Up/Down or 1-4 to select • Enter to confirm • Q to quit" -ForegroundColor DarkGray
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

function Confirm-Toggle {
    param([string]$Title, [string]$YesLabel = "Yes", [string]$NoLabel = "No")
    $choice = 0
    $prevCursor = [Console]::CursorVisible
    try {
        [Console]::CursorVisible = $false
        $row = [Console]::CursorTop
        while ($true) {
            [Console]::SetCursorPosition(0, $row)
            Write-Host -NoNewline ("  $Title  ") -ForegroundColor White
            if ($choice -eq 0) {
                Write-Host -NoNewline " [v $YesLabel] " -BackgroundColor Green -ForegroundColor Black
                Write-Host -NoNewline "   $NoLabel   " -ForegroundColor DarkGray
            } else {
                Write-Host -NoNewline "   $YesLabel   " -ForegroundColor DarkGray
                Write-Host -NoNewline " [x $NoLabel] " -BackgroundColor Red -ForegroundColor White
            }
            $key = $Host.UI.RawUI.ReadKey("NoEcho,IncludeKeyDown")
            switch ($key.VirtualKeyCode) {
                37 { $choice = 1 - $choice }
                39 { $choice = 1 - $choice }
                89 { Write-Host ""; return $true }
                78 { Write-Host ""; return $false }
                13 { Write-Host ""; return ($choice -eq 0) }
            }
        }
    } finally {
        [Console]::CursorVisible = $prevCursor
    }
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

function Show-InfoBox {
    param([string[]]$Rows)
    $innerW = 54
    foreach ($r in $Rows) {
        $plainLen = ($r -replace '\|', '').Length
        if ($plainLen -gt $innerW) { $innerW = $plainLen }
    }
    $border = "-" * ($innerW + 2)
    Write-Host "  +$border+" -ForegroundColor DarkGray
    foreach ($r in $Rows) {
        $parts = $r.Split('|', 2)
        $lbl = $parts[0]
        $val = $parts[1]
        $pad = " " * [Math]::Max(0, $innerW - ($lbl.Length + $val.Length))
        $valColor = if ($lbl.StartsWith("Version:")) { "Green" } else { "Gray" }
        Write-Host -NoNewline "  | " -ForegroundColor DarkGray
        Write-Host -NoNewline $lbl -ForegroundColor White
        Write-Host -NoNewline "$val$pad" -ForegroundColor $valColor
        Write-Host " |" -ForegroundColor DarkGray
    }
    Write-Host "  +$border+" -ForegroundColor DarkGray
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
    Show-InfoBox @(
        "Action:  |$Mode RustyTube",
        "Version: |$version",
        "Target:  |$InstallDir"
    )
    Write-Host ""
    if (-not (Confirm-Toggle -Title "Proceed with $($Mode.ToLower())?" -YesLabel "Confirm" -NoLabel "Cancel")) {
        Write-Host "  Cancelled." -ForegroundColor DarkGray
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
        Write-Host "  Extracting archive..." -ForegroundColor Cyan
        Expand-Archive -Path $zipPath -DestinationPath $extractDir -Force

        $installer = Get-ChildItem -Path $extractDir -Recurse -Filter "install.ps1" | Select-Object -First 1
        if ($installer) {
            & $installer.FullName
        } else {
            throw "Extracted archive is missing install.ps1."
        }
        Add-ToUserPath -Dir $InstallDir
        Write-Host ""
        Write-Host "  [ok] RustyTube $version installed cleanly to $InstallDir" -ForegroundColor Green
        Write-Host ""
        if (Confirm-Toggle -Title "Launch RustyTube now?" -YesLabel "Launch" -NoLabel "Done") {
            Start-Process -FilePath $ExeTarget -WorkingDirectory $InstallDir
        }
    } finally {
        Remove-Item -Path $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
}

function Uninstall-RustyTube {
    Write-Host ""
    Show-InfoBox @(
        "Action: |Uninstall RustyTube",
        "Target: |$InstallDir"
    )
    Write-Host ""
    if (-not (Confirm-Toggle -Title "Remove RustyTube from this system?" -YesLabel "Uninstall" -NoLabel "Cancel")) {
        Write-Host "  Cancelled." -ForegroundColor DarkGray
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
    Write-Host "  [ok] Uninstalled RustyTube from $InstallDir" -ForegroundColor Green
}

$choice = Choose-Action
switch ($choice) {
    1 { Install-Or-Update -Mode "Install" }
    2 {
        if (-not (Test-Path $ExeTarget)) {
            Write-Host ""
            Write-Host "  RustyTube is not installed yet ($InstallDir)." -ForegroundColor Yellow
            Write-Host ""
            if (Confirm-Toggle -Title "Would you like to install RustyTube instead?" -YesLabel "Install" -NoLabel "Cancel") {
                Install-Or-Update -Mode "Install"
            }
        } else {
            Install-Or-Update -Mode "Update"
        }
    }
    3 {
        if (-not (Test-Path $ExeTarget)) {
            Write-Host ""
            Write-Host "  RustyTube is not installed on this system." -ForegroundColor Yellow
        } else {
            Uninstall-RustyTube
        }
    }
    4 { Write-Host "  Cancelled." }
}
