@echo off
setlocal
cd /d "%~dp0..\.."
if not exist "target\quick\plastic-battalion.exe" (
  cargo build --profile quick
  if errorlevel 1 exit /b 1
)
start "" "target\quick\plastic-battalion.exe" --map "art\hosepipe_hollow\Hosepipe Hollow.pbmap" --crowd 0
