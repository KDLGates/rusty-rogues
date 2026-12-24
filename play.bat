@echo off
rem Double-click to build (first time only, a few minutes) and play Rusty Rogues.
rem Extra arguments pass through, e.g. play.bat --seed 7
cd /d "%~dp0"
cargo run --release -- %*
if errorlevel 1 (
    echo.
    echo The game stopped with an error. See the messages above.
    pause
)
