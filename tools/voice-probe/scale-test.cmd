@echo off
rem One-click launcher for drm-voice-scale-test.ps1 (Windows 10, PowerShell 5.1).
rem Keep this .cmd in the SAME folder as drm-voice-scale-test.ps1 and double-click it.
rem The script downloads and verifies all dependencies itself into Downloads and
rem writes only into %USERPROFILE%\Downloads\drm-voice-scale.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0drm-voice-scale-test.ps1" %*
echo.
echo Report: %USERPROFILE%\Downloads\drm-voice-scale\scale-report.json
pause
