@echo off
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1"
if %errorlevel% neq 0 (
    echo Installation failed with error %errorlevel%.
    pause
    exit /b %errorlevel%
)
echo Done! You can now launch RustyTube from your Start Menu or Desktop.
pause
