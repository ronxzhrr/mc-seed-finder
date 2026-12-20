@echo off
setlocal
set "NoDefaultCurrentDirectoryInExePath=1"
cd /d "%~dp0\..\.." || exit /b 1
set "WHERE_EXE=%SystemRoot%\System32\where.exe"
for /f "delims=" %%I in ('""%WHERE_EXE%" "$PATH:pythonw.exe" 2>nul"') do if not defined SEED_FINDER_PYTHONW set "SEED_FINDER_PYTHONW=%%~fI"
if not defined SEED_FINDER_PYTHONW (echo Install Python with Tk and add pythonw.exe to PATH. & exit /b 1)
for /f "delims=" %%I in ('""%WHERE_EXE%" "$PATH:python.exe" 2>nul"') do if not defined PYTHON_EXE set "PYTHON_EXE=%%~fI"
if not defined PYTHON_EXE (echo Install Python 3.10+ with Tk and add python.exe to PATH. & exit /b 1)
for /f "delims=" %%I in ('""%WHERE_EXE%" "$PATH:cargo.exe" 2>nul"') do if not defined CARGO_EXE set "CARGO_EXE=%%~fI"
if not defined CARGO_EXE (echo Install Rust and add cargo.exe to PATH. & exit /b 1)
for /f "delims=" %%I in ('""%WHERE_EXE%" "$PATH:rustc.exe" 2>nul"') do if not defined RUSTC_EXE set "RUSTC_EXE=%%~fI"
if not defined RUSTC_EXE (echo Install Rust and add rustc.exe to PATH. & exit /b 1)
"%PYTHON_EXE%" -I -c "import sys, tkinter; sys.exit(sys.version_info < (3,10))" || exit /b 1
"%CARGO_EXE%" build --release --locked -p mc-seed-finder || exit /b 1
rem The app icon rides in as a compiled .res; only the MSVC linker reads one.
set "ICON_ARGS="
"%RUSTC_EXE%" -vV | "%SystemRoot%\System32\findstr.exe" /b /c:"host:" | "%SystemRoot%\System32\findstr.exe" /c:"msvc" >nul && set "ICON_ARGS=-C link-arg=assets\logo\SeedFinder.res"
"%RUSTC_EXE%" --edition 2024 -O %ICON_ARGS% tools\control\window.rs -o target\release\SeedFinder.exe || exit /b 1
echo Ready: target\release\SeedFinder.exe
