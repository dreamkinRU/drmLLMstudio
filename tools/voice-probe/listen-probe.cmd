@echo off
rem One-click launcher for drm-voice-listen.ps1 (Windows 10, PowerShell 5.1).
rem Keep this .cmd in the SAME folder as drm-voice-listen.ps1 and double-click it.
rem The script downloads and verifies STT dependencies itself into Downloads and
rem writes only into %USERPROFILE%\Downloads\drm-voice-listen.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0drm-voice-listen.ps1" %*
echo.
echo Report: %USERPROFILE%\Downloads\drm-voice-listen\listen-report.json
pause
