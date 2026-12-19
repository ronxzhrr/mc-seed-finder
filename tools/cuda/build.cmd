@echo off
setlocal enabledelayedexpansion
cd /d "%~dp0\..\.." || exit /b 1
set "OUT=%~1"
if "%OUT%"=="" set "OUT=target\release\monument-quads-cuda.exe"
for %%F in ("%OUT%") do if not exist "%%~dpF" mkdir "%%~dpF"
where nvcc >nul 2>nul
if errorlevel 1 (
    echo nvcc not found; install the NVIDIA CUDA Toolkit first >&2
    exit /b 2
)
set "ARCH=%CUDA_ARCH%"
if "%ARCH%"=="" (
    where nvidia-smi >nul 2>nul
    if not errorlevel 1 (
        for /f "tokens=1 delims=." %%A in ('nvidia-smi --query-gpu^=compute_cap --format^=csv^,noheader 2^>nul') do (
            if not defined CAP_MAJOR set "CAP_MAJOR=%%A"
        )
        for /f "tokens=2 delims=." %%B in ('nvidia-smi --query-gpu^=compute_cap --format^=csv^,noheader 2^>nul') do (
            if not defined CAP_MINOR set "CAP_MINOR=%%B"
        )
        if defined CAP_MAJOR if defined CAP_MINOR set "ARCH=sm_!CAP_MAJOR!!CAP_MINOR!"
    )
)
if "%ARCH%"=="" set "ARCH=native"
nvcc -O3 -arch=%ARCH% --fmad=false tools\cuda\monument_quads.cu -o "%OUT%" || exit /b 1
echo Built %OUT% (arch=%ARCH%)
