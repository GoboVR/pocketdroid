@echo off
rem SPDX-License-Identifier: GPL-3.0-or-later
rem One-click Pocketdroid installer for Windows.
rem Downloads install.ps1, runs it, and pauses only if something went wrong.
setlocal
set "PS=%TEMP%\pocketdroid-install.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -Command "try { [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 } catch {}; Invoke-WebRequest -UseBasicParsing -Uri 'https://raw.githubusercontent.com/GoboVR/pocketdroid/main/installers/windows/install.ps1' -OutFile '%PS%'"
if errorlevel 1 (
  echo Could not download the Pocketdroid installer.
  pause
  exit /b 1
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%PS%" %*
set RC=%ERRORLEVEL%
del "%PS%" >nul 2>nul
if not "%RC%"=="0" (
  echo.
  echo Pocketdroid setup failed. Read the message above.
  pause
)
exit /b %RC%
