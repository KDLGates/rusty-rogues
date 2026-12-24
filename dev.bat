@echo off
rem Double-click to build the game and the development launcher (first time only, a few minutes), then open the launcher.
cd /d "%~dp0"
cargo build --release
if errorlevel 1 (
    echo.
    echo The build failed. See the messages above.
    pause
    exit /b 1
)
start "" "%~dp0target\release\rusty-rogues-dev.exe"
