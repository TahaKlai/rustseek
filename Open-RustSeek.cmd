@echo off
cd /d "%~dp0"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
cargo build --bin preview
if errorlevel 1 (
  pause
  exit /b 1
)
start "" "%ProgramFiles%\Mozilla Firefox\firefox.exe" http://127.0.0.1:7878/
target\debug\preview.exe
