@echo off
setlocal
cd /d "%~dp0.."
if not exist "target\quick\plastic-battalion.exe" (
  if not exist "target\release\plastic-battalion.exe" (
    cargo build --profile quick
    if errorlevel 1 goto failed
  ) else (
    start "" "target\release\plastic-battalion.exe" --editor %*
    exit /b 0
  )
)
start "" "target\quick\plastic-battalion.exe" --editor %*
exit /b 0
:failed
echo Workshop build failed.
pause
exit /b 1
