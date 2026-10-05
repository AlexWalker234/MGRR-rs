@echo off
rem Builds MGRR-rs (release) and starts the game. Run it from anywhere.
rem Needs: Rust (x86_64-pc-windows-gnullvm toolchain), LLVM-MinGW on PATH, and a
rem Steam install of METAL GEAR RISING: REVENGEANCE (set MGRR_GAME_DIR if it is
rem not in the default Steam library). See CLAUDE.md section 5 for setup.
rem The first build takes a few minutes; later starts are quick.
cd /d "%~dp0"
set PATH=%USERPROFILE%\.cargo\bin;%LOCALAPPDATA%\Microsoft\WinGet\Links;%PATH%
for /d %%D in ("%LOCALAPPDATA%\Microsoft\WinGet\Packages\MartinStorsjo.LLVM-MinGW.UCRT_*") do for /d %%E in ("%%D\llvm-mingw-*") do set PATH=%%E\bin;%PATH%
echo Building the game (release)...
cargo build --release -p mgrr-game
if errorlevel 1 (
  echo Build failed.
  pause
  exit /b 1
)
echo Starting MGRR-rs...
target\release\mgrr.exe %*
if errorlevel 1 pause
