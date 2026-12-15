@echo off
setlocal
cd /d "%~dp0" || exit /b 1
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
if not exist "target\release\jobhunter.exe" (
  cargo build --release --locked
  if errorlevel 1 (
    pause
    exit /b 1
  )
)
echo Open http://127.0.0.1:8787/ in your browser. Press Ctrl+C here to stop.
"target\release\jobhunter.exe"
if errorlevel 1 pause
