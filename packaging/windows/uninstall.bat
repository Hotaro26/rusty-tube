@echo off
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0uninstall.ps1"
if %errorlevel% neq 0 (
    echo Uninstall failed with error %errorlevel%.
    pause
    exit /b %errorlevel%
)
echo Done!
pause
