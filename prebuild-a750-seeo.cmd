@echo off
setlocal EnableExtensions DisableDelayedExpansion

for %%I in ("%~dp0.") do set "ROOT=%%~fI"
cd /d "%ROOT%"

set "EARLY_ONLY=0"
set "COMPUTE_ONLY=1"
:parse_args
if /i "%~1"=="--early" (
    set "EARLY_ONLY=1"
    set "COMPUTE_ONLY=0"
    shift
    goto :parse_args
)
if /i "%~1"=="--early-only" (
    set "EARLY_ONLY=1"
    set "COMPUTE_ONLY=0"
    shift
    goto :parse_args
)
if /i "%~1"=="--compute" (
    set "EARLY_ONLY=0"
    set "COMPUTE_ONLY=1"
    shift
    goto :parse_args
)
if /i "%~1"=="--all" (
    set "EARLY_ONLY=0"
    set "COMPUTE_ONLY=0"
    shift
    goto :parse_args
)

if exist "%ROOT%\AlchemistVI.exe" (
    set "LARP_EXE=%ROOT%\AlchemistVI.exe"
    set "LARP_SHADER_REPLACE=%ROOT%\shader-replace"
) else if exist "%ROOT%\larp.exe" (
    set "LARP_EXE=%ROOT%\larp.exe"
    set "LARP_SHADER_REPLACE=%ROOT%\shader-replace"
) else if exist "%ROOT%\target\release\AlchemistVI.exe" (
    set "LARP_EXE=%ROOT%\target\release\AlchemistVI.exe"
    set "LARP_SHADER_REPLACE=%ROOT%\target\shader-replace"
) else (
    set "LARP_EXE=%ROOT%\target\release\larp.exe"
    set "LARP_SHADER_REPLACE=%ROOT%\target\shader-replace"
)
set "LARP_DXIL=%ROOT%\dxil.dll"
set "LARP_CACHE_DIR=%LOCALAPPDATA%\larp\cache"
set "LARP_DATA_DIR=%LOCALAPPDATA%\larp\data"

if not exist "%LARP_CACHE_DIR%" mkdir "%LARP_CACHE_DIR%"
if not exist "%LARP_DATA_DIR%"  mkdir "%LARP_DATA_DIR%"
if not exist "%ROOT%\logs"      mkdir "%ROOT%\logs"

rem --- Match run-a750-seeo.cmd shader/pipeline cache keys 1:1 ---
set "LARP_HOST_FLOAT=59"
set "LARP_INTEL_NO_BUF_CLAMP=1"
set "LARP_SHADER_OPT_CONTIG=1"
set "LARP_SHADER_OPT_PS=1"
set "LARP_SHADER_SCALARIZE_CS=0"
set "LARP_WAVE_UNPIN_CS32=1"
set "LARP_WAVE_NO_S32_CS=2"
set "LARP_LIVE_QUADS=export"
set "LARP_TABLE_ATOMICS=1"
set "LARP_LDS_WAVE_FENCE=1"
set "LARP_COMMITTED_GUARD=1"
set "LARP_TYPED_ATOMIC64=1"
set "LARP_INTEL_MESH_SKIP=0"
set "LARP_INTEL_DEPTH16_AS_32=1"
set "LARP_OPT_UNIFIED_CS_ROOTSIG=1"
set "LARP_OPT_UNIFIED_GFX_ROOTSIG=1"

for /f "usebackq delims=" %%T in (`powershell -NoProfile -Command "Get-Date -Format 'yyyyMMdd_HHmmss'"`) do set "RUN_STAMP=%%T"
if not defined RUN_STAMP set "RUN_STAMP=latest"
set "LOG_BASE=%ROOT%\logs\prebuild_a750_seeo_%RUN_STAMP%"

echo ============================================================================
echo [Arc A750 SEEO Prebuild] Shards: 4 x 2 threads ^| early=%EARLY_ONLY% ^| compute=%COMPUTE_ONLY%
echo [Arc A750 SEEO Prebuild] Logs:   %LOG_BASE%_s*.log
echo ============================================================================
echo.

powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\scripts\prebuild_shards.ps1" ^
    -LarpExe "%LARP_EXE%" ^
    -LogBase "%LOG_BASE%" ^
    -Shards 4 ^
    -JobsPerShard 2 ^
    -EarlyOnly %EARLY_ONLY% ^
    -ComputeOnly %COMPUTE_ONLY% ^
    -TimeoutSec 180
set "RC=%ERRORLEVEL%"
if not "%RC%"=="0" pause
exit /b %RC%
