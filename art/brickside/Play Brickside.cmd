@echo off
setlocal
cd /d "%~dp0..\.."
if not exist "target\quick\plastic-battalion.exe" (
  cargo build --profile quick
  if errorlevel 1 exit /b 1
)
set "game=target\quick\plastic-battalion.exe"
rem A running match can lock Cargo's normal output. Prefer the lighting build
rem only until the next successful quick build.
if exist "target\quick\brickside-lighting.exe" (
  powershell.exe -NoProfile -Command "if ((Get-Item 'target\quick\brickside-lighting.exe').LastWriteTimeUtc -gt (Get-Item 'target\quick\plastic-battalion.exe').LastWriteTimeUtc) { exit 0 } else { exit 1 }"
  if not errorlevel 1 set "game=target\quick\brickside-lighting.exe"
)
start "" "%game%" --map "art\brickside\Brickside.pbmap" --crowd 0 %*
