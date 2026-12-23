@echo off
setlocal
cd /d "%~dp0"
if not exist "node_modules\electron\dist\electron.exe" (
  call npm ci
  if errorlevel 1 goto failed
)
if not exist "..\target\quick\plastic-battalion.exe" (
  pushd ..
  cargo build --profile quick
  if errorlevel 1 goto failed
  popd
)
start "" "%~dp0node_modules\electron\dist\electron.exe" "%~dp0."
exit /b 0
:failed
echo Workshop setup failed. Check the output above.
pause
exit /b 1
