@echo off
REM PadDeck: starts the PC companion and the Expo dev server. Just double-click.
cd /d "%~dp0"

REM 1) Companion: prebuilt EXE from the release, or build it yourself with Rust
if exist "PadDeck-Companion.exe" (
  start "PadDeck Companion" "PadDeck-Companion.exe"
) else (
  where cargo >nul 2>nul && (
    start "PadDeck Companion" cmd /k "cd companion && cargo run --release"
  ) || (
    echo PadDeck-Companion.exe not found and Rust is not installed.
    echo Download it from https://github.com/swulfen13/paddeck/releases/latest
    echo and put it next to this file.
    pause
    exit /b 1
  )
)

REM 2) iPad app via Expo Go
cd app
echo Installing / checking packages...
call npm install --no-audit --no-fund
call npx expo start
