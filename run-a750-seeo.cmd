@echo off
setlocal EnableExtensions DisableDelayedExpansion

for %%I in ("%~dp0.") do set "ROOT=%%~fI"
cd /d "%ROOT%"

set "MODE=litert"
set "PROFILE=0"
set "GPU_MAP=0"
set "DRED=0"
set "NO_FG=0"
rem XeSS frame generation: 2x (one generated frame per real one), 3x or 4x (XeSS 3
rem multi-frame; this build's XeSS-FG makes at most 3). Intel asks for 40+ real FPS.
rem Default 4x since 22 Dec: the user prefers it, and it cost no more real FPS than 2x (handoff doc 19).
set "FG=4x"
rem FG_CUT 0..1 = how readily XeSS-FG skips its generated frame when the picture changes a lot
rem (Intel's default 0.7). Higher = fewer black gaps in fast camera turns, but choppier (--fg-cut).
set "FG_CUT=0.95"
set "SKIP_HOLD=0"
rem CARD_BUDGET=16384 (above the card) = Windows' own VRAM budget (~6945 MB on this
rem A750): larp takes the lower of the two. Passing it also overrides the in-game
rem menu's "card budget" (menu_style.ini had 6144). The old 6100/6144 sat ~400-500 MB
rem under real use, which pushed textures into PC RAM for good and kept the
rem texture cache in permanent panic (every check over target): the pop-in.
set "CARD_BUDGET=16384"
set "STREAM_BUDGET=2700"
rem STREAM_RATE 1 = under 30 fps textures sharpen faster, up to 4 times the game's rate a frame (--stream-rate 0 = off)
set "STREAM_RATE=1"
rem KEEP_TEX = MB of just-used textures kept on a full card, so aiming in and out does not load them again (--keep-tex 24 = as before)
set "KEEP_TEX=192"
rem Upscaler backend: xess (default), fsr, or dittosr. Can be paired with XeSS FG.
set "UPSCALER=xess"
rem B580 mesh-rest workaround: off (0) on Alchemist A750 to avoid 35-72 dummy binds/frame.
set "MESH_REST=0"
rem Subrender recording threads: 5 (stock), 6, 7, or 8 (max). Disables title async compute.
set "WORKERS=8"
rem Upscaler mode: native, ultra-quality, quality, balanced, performance,
rem ultra-performance, or a number from 0.33 to 1. Set here, it overrides the
rem in-game menu's "Upscaler mode" (larp lets a variable win over the menu).
set "SCALE=quality"
rem Output resolution (your monitor's). Also overrides the menu.
set "RESOLUTION=1920x1080"
set "TEX_DETAIL=0"
rem Culling waits off by default: upstream's shader fixes cover what they were for,
rem and the ~345 full GPU barriers a frame cost 7-24%% FPS (2026-12-18 A/B, quality
rem 1280x720, same draw counts). --cull-chain puts them back if objects flicker.
set "CULL_WAIT=off"
rem MIP_BIAS empty = picked from SCALE below. A fixed bias, because the game makes its
rem samplers while loading, before larp learns the upscale ratio, so auto-soft
rem never applied (log: "changed 0, unchanged 82").
set "MIP_BIAS="
rem XeSS output sharpening (RCAS): off, or 0..1.
set "SHARPEN=0.45"
rem Crowd / traffic density: empty = the in-game menu's value (changes live there).
rem A value here (0.5 or 50%%) fixes it for the run and the menu can't change it.
set "CROWD="
set "TRAFFIC="
set "TAG="
rem --bench flies the benchmark route and writes logs\bench-results\*.json. The route is
rem routes\virage-reference.json if you have it, else routes\a750-short.json.
set "LARP_BENCH_ROUTE="
set "LARP_BENCH_OUT="
rem --lamp-test off|all|sync|mem: for the moving dark spots under street lights (handoff doc 20).
rem off = 16-bit shadow maps as they are (the spots come back). They are held as 32-bit float by
rem default since 22 Dec: that cured the spots on this A750.
rem sync = this build's own barrier speed-ups off, mem = Intel's stock pool sharing, all = both.
set "LAMP_TEST="
rem --hair-test all|people|strands: for hair going thin or bald at medium distance (handoff doc 24).
rem Runs the named hand-written shaders as the translator's own: people = the two people mesh shaders,
rem strands = the strand hair pixel shader, all = the three.
set "HAIR_TEST="
:parse_args
if /i "%~1"=="--hair-test" (
    set "HAIR_TEST=%~2"
    set "TAG=%TAG%-hair%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--lamp-test" (
    set "LAMP_TEST=%~2"
    set "TAG=%TAG%-lamp%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--bench" (
    set "LARP_BENCH_ROUTE=%ROOT%\routes\a750-short.json"
    if exist "%ROOT%\routes\virage-reference.json" set "LARP_BENCH_ROUTE=%ROOT%\routes\virage-reference.json"
    set "LARP_BENCH_OUT=%ROOT%\logs\bench-results"
    set "TAG=%TAG%-bench"
    shift
    goto :parse_args
)
if /i "%~1"=="--fg" (
    set "FG=%~2"
    set "TAG=%TAG%-fg%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--resolution" (
    set "RESOLUTION=%~2"
    set "TAG=%TAG%-%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--crowd" (
    set "CROWD=%~2"
    set "TAG=%TAG%-crowd%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--traffic" (
    set "TRAFFIC=%~2"
    set "TAG=%TAG%-traffic%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--mip-bias" (
    set "MIP_BIAS=%~2"
    set "TAG=%TAG%-mb%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--sharpen" (
    set "SHARPEN=%~2"
    set "TAG=%TAG%-sh%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--card-budget" (
    set "CARD_BUDGET=%~2"
    set "TAG=%TAG%-cb%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--stream-budget" (
    set "STREAM_BUDGET=%~2"
    set "TAG=%TAG%-sb%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--upscaler" (
    set "UPSCALER=%~2"
    set "TAG=%TAG%-%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--mesh-rest" (
    set "MESH_REST=1"
    set "TAG=%TAG%-meshrest"
    shift
    goto :parse_args
)
if /i "%~1"=="--workers" (
    set "WORKERS=%~2"
    set "TAG=%TAG%-w%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--stream-rate" (
    set "STREAM_RATE=%~2"
    set "TAG=%TAG%-sr%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--keep-tex" (
    set "KEEP_TEX=%~2"
    set "TAG=%TAG%-keep%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--scale" (
    set "SCALE=%~2"
    set "TAG=%TAG%-%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--tex-detail" (
    set "TEX_DETAIL=%~2"
    set "TAG=%TAG%-td%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--cull-off" (
    set "CULL_WAIT=off"
    shift
    goto :parse_args
)
if /i "%~1"=="--cull-chain" (
    set "CULL_WAIT=chain"
    set "TAG=%TAG%-cullchain"
    shift
    goto :parse_args
)
if /i "%~1"=="--no-rt" (
    set "MODE=nort"
    shift
    goto :parse_args
)
if /i "%~1"=="--lite-rt" (
    set "MODE=litert"
    shift
    goto :parse_args
)
if /i "%~1"=="--profile" (
    set "PROFILE=1"
    shift
    goto :parse_args
)
if /i "%~1"=="--gpu-map" (
    set "PROFILE=1"
    set "GPU_MAP=1"
    set "TAG=%TAG%-gpumap"
    shift
    goto :parse_args
)
if /i "%~1"=="--dred" (
    set "DRED=1"
    set "TAG=%TAG%-dred"
    shift
    goto :parse_args
)
if /i "%~1"=="--fg-cut" (
    set "FG_CUT=%~2"
    set "TAG=%TAG%-cut%~2"
    shift
    shift
    goto :parse_args
)
if /i "%~1"=="--no-fg" (
    set "NO_FG=1"
    shift
    goto :parse_args
)
if /i "%~1"=="--skip-hold" (
    set "SKIP_HOLD=1"
    shift
    goto :parse_args
)

if exist "%ROOT%\game-path.local.cmd" call "%ROOT%\game-path.local.cmd"
if not "%~1"=="" (
    set "LARP_GAME_EXE=%~1"
    for %%I in ("%~1") do set "LARP_GAME_DIR=%%~dpI"
)
if not defined LARP_GAME_EXE (
    echo.
    echo ERROR: No game executable provided.
    echo   Usage: run-quality.cmd "D:\Path\To\game_scarlett_master.exe"
    echo   Or set LARP_GAME_EXE, or create game-path.local.cmd next to this script.
    pause
    exit /b 1
)
if not defined LARP_GAME_DIR (
    for %%I in ("%LARP_GAME_EXE%") do set "LARP_GAME_DIR=%%~dpI"
)
if "%LARP_GAME_DIR:~-1%"=="\" set "LARP_GAME_DIR=%LARP_GAME_DIR:~0,-1%"

if exist "%ROOT%\AlchemistVI.exe" (
    set "LARP_EXE=%ROOT%\AlchemistVI.exe"
    set "LARP_SHADER_REPLACE=%ROOT%\shader-replace"
    set "LARP_DXIL=%ROOT%\dxil.dll"
    set "LARP_XESS_PATH=%ROOT%\xess"
    set "LARP_FSR_PATH=%ROOT%\fsr"
    set "LARP_SDL_PATH=%ROOT%"
) else if exist "%ROOT%\larp.exe" (
    set "LARP_EXE=%ROOT%\larp.exe"
    set "LARP_SHADER_REPLACE=%ROOT%\shader-replace"
    set "LARP_DXIL=%ROOT%\dxil.dll"
    set "LARP_XESS_PATH=%ROOT%\xess"
    set "LARP_FSR_PATH=%ROOT%\fsr"
    set "LARP_SDL_PATH=%ROOT%"
) else if exist "%ROOT%\target\release\AlchemistVI.exe" (
    set "LARP_EXE=%ROOT%\target\release\AlchemistVI.exe"
    set "LARP_SHADER_REPLACE=%ROOT%\target\shader-replace"
    set "LARP_DXIL=%ROOT%\dxil.dll"
    set "LARP_XESS_PATH=%ROOT%\target\release\xess"
    set "LARP_FSR_PATH=%ROOT%\target\release\fsr"
    set "LARP_SDL_PATH=%ROOT%\target\release"
) else (
    set "LARP_EXE=%ROOT%\target\release\larp.exe"
    set "LARP_SHADER_REPLACE=%ROOT%\target\shader-replace"
    set "LARP_DXIL=%ROOT%\dxil.dll"
    set "LARP_XESS_PATH=%ROOT%\target\release\xess"
    set "LARP_FSR_PATH=%ROOT%\target\release\fsr"
    set "LARP_SDL_PATH=%ROOT%\target\release"
)
set "LARP_CACHE_DIR=%LOCALAPPDATA%\larp\cache"
set "LARP_DATA_DIR=%LOCALAPPDATA%\larp\data"

if not exist "%LARP_CACHE_DIR%" mkdir "%LARP_CACHE_DIR%"
if not exist "%LARP_DATA_DIR%"  mkdir "%LARP_DATA_DIR%"
if not exist "%ROOT%\logs"      mkdir "%ROOT%\logs"

rem --- Arc A750 8 GB SEEO + A750 VRAM/Culling Port ---
set "LARP_CONSOLE=series-s"
if "%MODE%"=="litert" (
    set "LARP_RT=gi"
    set "LARP_RT_FAST_TRACE=1"
) else (
    set "LARP_RT=0"
    set "LARP_AMBIENT=0.8"
    set "LARP_AMBIENT_FLOOR=0.016"
    set "LARP_AMBIENT_AIR=1.5"
    set "LARP_AMBIENT_AIR_ROOM=1"
    set "LARP_AMBIENT_HOLD=0.25"
    set "LARP_AMBIENT_CHROMA_SCRUB=1"
)
set "LARP_AMBIENT_SPECULAR=0.4,0.05"
set "LARP_AMBIENT_SPECULAR_BOUND=1"
set "LARP_RAYMISS_ESTIMATED=1"

rem --- SEEO Alchemist Compute/Barrier/Queue Optimizations ---
set "LARP_ASYNC_COMPUTE_QUEUE=auto"
set "LARP_ONE_QUEUE=0"
set "LARP_SUBRENDER_WORKERS=%WORKERS%"
set "LARP_TEXTURE_AT_CACHE=1"
set "LARP_OPT_UNIFIED_CS_ROOTSIG=1"
set "LARP_OPT_UNIFIED_GFX_ROOTSIG=1"
set "LARP_OPT_NARROW_INDIRECT=1"
set "LARP_OPT_BUFFER_BARRIERS=1"
set "LARP_OPT_NARROW_CS_SYNC=1"
set "LARP_OPT_BARRIER_COALESCE=1"
set "LARP_OPT_VRAM_EVICT=1"
set "LARP_OPT_COPY_REPACK=1"
set "LARP_OPT_COPY_REPACK_MAX_GAP=4096"
set "LARP_TEXTURES_ASIDE=1"
set "LARP_ALIAS_SHARE=uav"
if /i "%LAMP_TEST%"=="all" set "LARP_ALIAS_SHARE=buffers"
if /i "%LAMP_TEST%"=="mem" set "LARP_ALIAS_SHARE=buffers"
set "LARP_INTEL_DEPTH16_AS_32=1"
if /i "%LAMP_TEST%"=="off" set "LARP_INTEL_DEPTH16_AS_32=0"
set "LARP_SKIP_REPLACE="
if /i "%HAIR_TEST%"=="all" set "LARP_SKIP_REPLACE=f841ad74ec6e7367,5bd95fdec765c0d6,2d0cace65bc05bb2"
if /i "%HAIR_TEST%"=="people" set "LARP_SKIP_REPLACE=f841ad74ec6e7367,5bd95fdec765c0d6"
if /i "%HAIR_TEST%"=="strands" set "LARP_SKIP_REPLACE=2d0cace65bc05bb2"
set "SYNC_OFF="
if /i "%LAMP_TEST%"=="all" set "SYNC_OFF=1"
if /i "%LAMP_TEST%"=="sync" set "SYNC_OFF=1"
if defined SYNC_OFF (
    set "LARP_OPT_NARROW_INDIRECT=0"
    set "LARP_OPT_BUFFER_BARRIERS=0"
    set "LARP_OPT_NARROW_CS_SYNC=0"
    set "LARP_OPT_BARRIER_COALESCE=0"
)

rem --- SEEO Alchemist Shader & Wave Optimizations ---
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

rem --- Proven Arc A750 Stability & Picture Settings ---
set "LARP_SAFE_MODE=0"
set "LARP_COPY_SLAB_REUSE=1"
set "LARP_TYPED_ATOMIC64=1"
set "LARP_INTEL_MESH_SKIP=0"
set "LARP_MESH_REST=%MESH_REST%"
set "LARP_CULL_WAIT=%CULL_WAIT%"
set "LARP_CARD_COPIES_MB=0"
set "LARP_KEPT_MIPS_MB=64"
if %KEEP_TEX% GTR 64 set "LARP_KEPT_MIPS_MB=%KEEP_TEX%"
set "LARP_KEPT_FLOOR_MB=%KEEP_TEX%"
set "LARP_STREAM_RATE=%STREAM_RATE%"
set "LARP_KEPT_SWEEP=1"
set "LARP_D3D12_BACKGROUND=0"
set "LARP_KEEP_DRAWN_PIPELINES=0"
set "LARP_KEEP_WORLD_LOAD=0"
if "%SKIP_HOLD%"=="1" (
    set "LARP_SKIP_MENU_HOLD=1"
    set "LARP_ON_DEMAND_PIPELINES=1"
) else (
    set "LARP_SKIP_MENU_HOLD=0"
    set "LARP_ON_DEMAND_PIPELINES=0"
)
set "LARP_PRELOAD_THREADS=4"
set "LARP_PERF_OVERLAY=medium"
set "LARP_TITLE_WATCHDOG=0"
set "LARP_SESSION_WATCH=1"
set "LARP_NO_ADVISOR=1"
set "LARP_NO_AIM_VIGNETTE=1"
set "LARP_SKIP_INTRO=1"
set "LARP_CONTROLS=auto"
rem Upscaler mode + resolution -> larp's value, the texture LOD bias log2(scale)
rem (Intel's XeSS formula) and the render size (a750-scale.ps1, larp's own rounding).
set "SCALE_ENV="
for /f "usebackq tokens=1-5 delims=|" %%a in (`powershell -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\a750-scale.ps1" "%SCALE%" "%RESOLUTION%"`) do (
    set "SCALE_ENV=%%a"
    set "SCALE_NUM=%%b"
    set "SCALE_BIAS=%%c"
    set "RENDER_W=%%d"
    set "RENDER_H=%%e"
)
if not defined SCALE_ENV (
    echo.
    echo ERROR: --scale "%SCALE%" / --resolution "%RESOLUTION%" not understood.
    echo   --scale: native, ultra-quality, quality, balanced, performance, ultra-performance, or 0.33 to 1
    echo   --resolution: WIDTHxHEIGHT, e.g. 1920x1080
    pause
    exit /b 1
)
if not defined MIP_BIAS set "MIP_BIAS=%SCALE_BIAS%"
set "LARP_MIP_BIAS=%MIP_BIAS%"
set "LARP_SHARPENING=%SHARPEN%"
set "LARP_CROWD_DENSITY="
set "LARP_TRAFFIC_DENSITY="
if defined CROWD set "LARP_CROWD_DENSITY=%CROWD%"
if defined TRAFFIC set "LARP_TRAFFIC_DENSITY=%TRAFFIC%"
set "LARP_PATCH_CLZERO=1"
set "LARP_PATCH_WAITS=1"
set "LARP_PIPELINE_WAIT_MS=2"

set "LARP_UPSCALER=%UPSCALER%"
if /i "%UPSCALER%"=="dittosr" (
    if not defined LARP_DITTOSR_PATH (
        if exist "%ROOT%\dittosr" (
            set "LARP_DITTOSR_PATH=%ROOT%\dittosr"
        ) else if exist "%ROOT%\target\release\dittosr" (
            set "LARP_DITTOSR_PATH=%ROOT%\target\release\dittosr"
        )
    )
)
set "LARP_UPSCALER_SCALE=%SCALE_ENV%"
if "%NO_FG%"=="1" (
    set "LARP_FRAME_GENERATION=off"
    set "LARP_XESS_FG=0"
) else (
    set "LARP_FRAME_GENERATION=%FG%"
    set "LARP_FRAME_GENERATOR=xess"
    set "LARP_XESS_FG_SCENE_CHANGE=%FG_CUT%"
)
set "LARP_RESOLUTION=%RESOLUTION%"
set "LARP_DISPLAY_MODE=borderless"
set "LARP_FRAME_RATE=60"
set "LARP_TEXTURE_DETAIL=%TEX_DETAIL%"

if "%PROFILE%"=="1" (
    set "LARP_FRAME_PROF=1"
    set "LARP_GPU_PROF=auto"
    set "LARP_PROBE_INDIRECT=1"
) else (
    set "LARP_FRAME_PROF=0"
    set "LARP_GPU_PROF=0"
)
rem GPU time of every frame by render phase and by shader. Slows the game: a short diagnostic run only.
set "LARP_CARD_TIMES=%GPU_MAP%"
if "%DRED%"=="1" (
    set "LARP_D3D12_DRED=1"
) else (
    set "LARP_D3D12_DRED=0"
)

echo ============================================================================
echo Starting AlchemistVI — Intel Arc A-Series (Alchemist) Build (%MODE%)
echo   Exe:      %LARP_EXE%
echo   Game:     %LARP_GAME_EXE%
echo   Upscaler: %UPSCALER% %SCALE% ^(x%SCALE_NUM%^): renders %RENDER_W%x%RENDER_H% -^> outputs %RESOLUTION% ^| FG=%LARP_FRAME_GENERATION%
echo             ^(fixed for this run; the in-game menu's upscaler mode/resolution are overridden^)
echo   WaveOpt:  UNPIN_CS32=%LARP_WAVE_UNPIN_CS32% NO_S32_CS=%LARP_WAVE_NO_S32_CS% HOST_FLOAT=%LARP_HOST_FLOAT% AsyncQ=%LARP_ASYNC_COMPUTE_QUEUE% MeshRest=%LARP_MESH_REST% Workers=%LARP_SUBRENDER_WORKERS% StreamRate=%LARP_STREAM_RATE% FgCut=%LARP_XESS_FG_SCENE_CHANGE%
set "BUDGET_ARGS=--stream-budget %STREAM_BUDGET%"
if defined CARD_BUDGET (
    set "BUDGET_ARGS=--card-budget %CARD_BUDGET% --stream-budget %STREAM_BUDGET%"
    set "BUDGET_TEXT=--card-budget %CARD_BUDGET%"
    if "%CARD_BUDGET%"=="16384" set "BUDGET_TEXT=Windows VRAM budget (--card-budget 16384, overrides the menu's)"
) else (
    set "BUDGET_TEXT=Windows VRAM budget (no --card-budget)"
)
set "LOG_TAG=%TAG%"

echo   Budget:   %BUDGET_TEXT% --stream-budget %STREAM_BUDGET% MB ^| RT=%LARP_RT% ^| GeomInPC=on
echo   Picture:  scale=%LARP_UPSCALER_SCALE% mip_bias=%LARP_MIP_BIAS% sharpen=%LARP_SHARPENING% texture_detail=%LARP_TEXTURE_DETAIL% cull_wait=%LARP_CULL_WAIT% slab_reuse=%LARP_COPY_SLAB_REUSE% dred=%DRED%
if defined CROWD (echo   World:    crowd=%CROWD% ^(fixed^)) else (echo   World:    crowd=menu)
if defined TRAFFIC (echo             traffic=%TRAFFIC% ^(fixed^)) else (echo             traffic=menu ^(larp menu, Picture page: Draw distance / Crowd / Traffic density^))
echo   Pipelines: SKIP_MENU_HOLD=%LARP_SKIP_MENU_HOLD% PRELOAD_THREADS=%LARP_PRELOAD_THREADS% Overlay=%LARP_PERF_OVERLAY% (F9 toggles)
echo   Log:      %ROOT%\logs\play-a750-seeo-^<date-time^>%LOG_TAG%.log
echo ============================================================================
echo.

powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$ErrorActionPreference='Continue'; $log = Join-Path $env:ROOT ('logs\play-a750-seeo-' + (Get-Date -Format 'yyyyMMdd-HHmmss') + $env:LOG_TAG + '.log'); Write-Host ('Logging to ' + $log); & $env:LARP_EXE run $env:LARP_GAME_EXE --console $env:LARP_CONSOLE @($env:BUDGET_ARGS -split ' ') --execute 2>&1 | ForEach-Object { $_.ToString() } | Tee-Object -FilePath $log; exit $LASTEXITCODE"
set "RC=%ERRORLEVEL%"
if not "%RC%"=="0" pause
exit /b %RC%
