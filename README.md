# AlchemistVI

**Multi-Fork Intel Arc Alchemist (A750 / A580 / A770 8 GB) Compatibility Build**

AlchemistVI is a tuned, battle-tested, daily-playable Windows build for running modern Xbox Series titles on **8 GB Intel Arc Alchemist GPUs** — fusing the strongest fixes from across the open-source ecosystem (`larp-on-arc` `seeo-branch`, **VODKA 0.8.1**, and **Arc VI / LarpCity**) with original Arc A750 8 GB VRAM, mip-bias, sharpening, and barrier engineering.

> **Disclaimer:** This repository contains **no game files, code, or assets**. You need your own copy of the game. It is not affiliated with or endorsed by the game's developer or publisher.

---

## Why AlchemistVI?

Getting an Xbox Series title running smoothly on an **8 GB Intel Arc Alchemist** GPU is genuinely hard mode. Compared to Battlemage or RTX cards, Alchemist reports:
- `BarycentricsSupported = FALSE` (stock builds refuse to boot or drop huge geometry sets)
- `DoublePrecisionFloatShaderOps = FALSE`
- `AtomicInt64OnTypedResourceSupported = FALSE`
- Strict **~7.0–7.2 GB DXGI VRAM ceiling** (where overflowing triggers catastrophic WDDM eviction stalls)
- 16-lane Xe-HPG SIMD execution that historically broke Wave32 culling shaders (causing **whole roads, bridges, dirt islands, and props to vanish depending on camera angle**)

Stock builds meant **9–13 FPS cutscenes, WDDM stalls, blurry upscaling, and disappearing terrain**. **AlchemistVI fuses the best community engineering from multiple GPL forks with targeted A750 fixes into one cohesive build:**

- **Solid world geometry** — zero camera-angle disappearing roads/bridges/props across 25+ minute sessions
- **Clean 8 GB VRAM headroom** — `6.36–6.88 / 7.20 GB` VRAM, `0.83–1.13 GB` shared RAM (down from `7.06 GB`), `0` WDDM warnings
- **Sharp `1280×720 → 1920×1080` XeSS Quality** with working per-scale mip bias + linear-HDR AMD RCAS sharpening + XeSS-FG 2×
- **18–23 real base FPS (`~36–46 FPS` shown with XeSS-FG 2×)** on a mid-range **Ryzen 5 5600 + Arc A750 8 GB**
- **100% `Cache: NONE` ports on top of SEEO** — cherry-picked improvements stay compatible with your warmed pipeline cache

---

## Verified Arc A750 8 GB Benchmarks

**Test Rig:** Intel Arc A750 8 GB (`0x8086:0x56a1`, driver `32.0.101.9261`) · AMD Ryzen 5 5600 (6C/12T) · 32 GB DDR4 · Windows 11 (`26300`) · `1920×1080` borderless · `--console series-s` · Lite RT (`LARP_RT=gi`) · XeSS 2.0.2 Quality (`1280×720` internal) · XeSS-FG 1.3.1 (2×).

| Metric | Early Baseline (`run 17:06`) | **AlchemistVI (`run 12:59`)** | Improvement |
| --- | ---: | ---: | --- |
| **Internal Render** | `960×544` (Performance) | **`1280×720` (Quality)** | **+78% more pixels** |
| **Base FPS (avg / best min)** | `15.1` / `17.0 FPS` | **`18.0` / `23.0 FPS`** | **+19% to +35% faster** |
| **XeSS-FG 2× Shown FPS** | `~30–34 FPS` | **`~36–46 FPS`** (`2.00 shown/f`, `0` errors) | Smooth frame pacing |
| **Card VRAM Headroom** | `6.51–6.64 GB` (`839/839` over target) | **`6.36–6.88 / 7.20 GB`** (`313–835 MB` free) | **0 WDDM warnings** |
| **PC Shared System RAM** | `7.06 GB` | **`0.83–1.13 GB`** | **-84% shared spill** |
| **Missing Objects (Fault 2)** | Fixed (SEEO `intel_forms=7`) | **0 disappearing objects** | Solid geometry |
| **Crashes / TDRs** | `0` | **`0`** | Rock solid |

### Matched-Draw FPS Uplift (`LARP_CULL_WAIT=off` A/B + `LARP_COPY_SLAB_REUSE=1`)

| Scene Load (draws/frame) | `cull_wait=chain` (`184815`) | `cull_wait=off` (`190737`) | **AlchemistVI (`125931`, +slab reuse)** | Total Gain |
| --- | ---: | ---: | ---: | ---: |
| **2,000–3,500 draws** | `16.3 FPS` (`61.5 ms`) | `20.1 FPS` (`49.7 ms`) | **`21.7 FPS` (`46.1 ms`)** | **+33%** |
| **4,500–5,500 draws** | `16.0 FPS` (`62.6 ms`) | `17.8 FPS` (`56.3 ms`) | **`19.7 FPS` (`50.8 ms`)** | **+23%** |
| **5,500–7,000 draws** | `15.1 FPS` (`66.4 ms`) | `16.1 FPS` (`62.2 ms`) | **`16.8 FPS` (`59.6 ms`)** | **+11%** |

*(Removing `LARP_CULL_WAIT=chain`'s ~345 `FULL` GPU barriers/frame also knocked `CS_DrawBatch` (`4.35 ms`) completely out of the Top-15 GPU passes.)*

---

## What AlchemistVI Fuses Together

### 1. Original AlchemistVI Engineering (Arc A750 8 GB, Visuals & Launchers)
| Feature | Where | Impact |
| --- | --- | --- |
| **Xe-HPG Geometry Offload to PC RAM** | `crates/larp-gpu/src/sparse.rs` (`geometry_tile_heap_kind`) | Routes `Class::Geometry` sparse tiles to `Kind::Shared` on Alchemist (`~540–780 MB` VRAM saved; `LARP_GEOMETRY_IN_PC=0` forces VRAM). |
| **Small-Card Spare Heap Retention** | `crates/larp-gpu/src/heaps.rs` (`spare_heap_limit`) | Retains 8 spare empty heaps for `Shared`/`CardStreamed` under target (`4` shared over target), eliminating heap-creation churn. |
| **Expanded Culling-Chain Guard List** | `crates/larp-gpu/src/cullfirst.rs` | Covers `MeshletCull`, `CountVisibleMeshlets`, `PackInstances`, `CS_Visibility`, `ComputeTerrainVisibility`, indirect resets, `CullWaterPatches`, `DrawBatch`, and `InstanceRotationFixup`. |
| **Fixed Per-Scale Texture Mip Bias** | `a750-scale.ps1` + `run-a750-seeo.cmd` | Fixes the load-order bug where `LARP_MIP_BIAS=auto-soft` applied to **`0 of 82`** samplers (created before first XeSS dispatch); sets exact `log2(render/display)` (`-0.585` at Quality) on larp's 16-pixel grid. |
| **De-Washed Contrast & Moving Clarity** | `run-a750-seeo.cmd` | Linear-HDR AMD RCAS sharpening (`LARP_SHARPENING=0.45`), tuned Lite RT specular (`LARP_AMBIENT_SPECULAR=0.4,0.05` vs washed-out `0.8,0.15`), and `LARP_NO_AIM_VIGNETTE=1` (removes sprint/aim desaturation & vignette). |
| **Windows DXGI Budget Override** | `run-a750-seeo.cmd` (`--card-budget 16384`) | Stops stale `6100`/`6144` caps (including hidden `menu_style.ini` overrides) from keeping the pager in permanent panic eviction (`839/839` over target → textures promote back into VRAM). |
| **Barrier-Free Default & Safe Launchers** | `run-a750-seeo.cmd` | Defaults to `LARP_CULL_WAIT=off` (`--cull-chain` to restore), `LARP_SAFE_MODE=0` (prevents crash markers from bypassing your main pipeline cache), `LARP_PERF_OVERLAY=medium` (`F9`), and `--dred` crash breadcrumb toggle. |

### 2. Cherry-Picked from `VODKA 0.8.1` (`skuza-oss/vodka`, GPL-3.0-or-later, `Cache: NONE`)
| Feature | Where | Impact |
| --- | --- | --- |
| **Slot-Reusing 4 MiB Copy Slabs (`LARP_COPY_SLAB_REUSE=1`)** | `crates/larp-gpu/src/ownedslab.rs`, `cardmem.rs`, `shadow.rs`, `host.rs` | Replaces bump-only 16 MiB heaps with 4 MiB producer-segregated reusable slabs, COM `SlotTag` deferred recycling, copy-queue zero-fills (`flush_slab_zeros` + `SLAB_ZEROS_UNWAITED` barrier guard), and `over_budget()` spare release. |
| **Direct Compute `65,535`-Group Clamp** | `crates/larp-gpu/src/draw.rs` (`clamp_direct_dispatch`) | Bounds `x`/`y`/`z` dispatches cleanly to D3D12's `65,535` per-axis limit to prevent undefined GPU behavior and hangs. |
| **Live Crowd & Traffic Density Sliders** | `crates/larp-hle/src/population.rs`, `apps/larp/src/hooks.rs`, `locales/*.json` | 5 verified x64 naked detours exposing live **0%–150% Crowd & Traffic Density** sliders in **F10 → Picture** (or `--crowd` / `--traffic`). |

### 3. Core Foundation from `larp-on-arc` (`seeo-branch` / Arc VI / LarpCity, GPL-3.0-or-later)
- **`intel_forms=7` (`INTEL_TABLE_ATOMICS` + `INTEL_LDS_WAVE_FENCE` + `INTEL_COMMITTED_GUARD`):** Fixes descriptor-table typed atomics in culling/compaction, adds explicit SIMD16-half LDS fences for Alchemist, and guards DXR `Committed*` getters.
- **Wave32 CS Unpinning (`LARP_WAVE_UNPIN_CS32=1`, `LARP_WAVE_NO_S32_CS=2`) & `LARP_HOST_FLOAT=63`:** Eliminates Alchemist Wave32→SIMD16/8 translation bugs and high-spill codegen in heavy compute shaders.
- **`LARP_BARY_FALLBACK=approx`, `LARP_TYPED_ATOMIC64=1` + `LARP_INTEL_MESH_SKIP=0`, `LARP_LIVE_QUADS=export`:** Unblocks Alchemist without hardware barycentrics or native typed 64-bit atomics (`0` dropped alpha/mesh draws).
- **Unified Root Signatures, Enhanced Barrier Narrowing/Coalescing & 217 Replacement Shaders** (`shaders/replace/`).
- **Intel XeSS 2.0.2 (XMX) + XeSS-FG 1.3.1 (2×) + XeLL 1.3.2** (place SDK DLLs in `target\release\xess\`).

---

## Quick Start (Windows)

### Plug & Play (Recommended — Prebuilt Release)
1. Download and extract **`AlchemistVI-v0.3.0-win64.zip`** from **Releases** — all redistributable runtime DLLs are already included in the folder.
2. Double-click **`AlchemistVI.exe`**.
3. On first run, select your `game_scarlett_master.exe` in the Windows file picker (saved to `game-path.local.cmd` so you won't be asked again; run `AlchemistVI.exe --pick-game` anytime to change it).
4. The game launches directly with the **shader compilation progress screen** visible and all Intel Arc A750 defaults preconfigured. Press **F10** in-game to change any setting live (resolution, upscaler, frame gen, RT, Crowd/Traffic density) and **F9** for the performance overlay.

*(Tip: on first launch, wait for the shader compilation progress bar to finish before expecting smooth FPS — subsequent launches reuse your compiled cache.)*

### Build from Source (Manual Runtime Links)
Requirements:
- Rust toolchain (pinned in `rust-toolchain.toml`)
- Visual Studio 2022 Build Tools (MSVC C++ x64) + Windows 10/11 SDK (`dxc.exe`)

```bat
cargo build --release --locked -p larp
```
Output: `target\release\AlchemistVI.exe`. When building from source, place these x64 runtime files alongside `target\release\AlchemistVI.exe`:

| Component | Official Download Link | Target Path |
| --- | --- | --- |
| **DirectX 12 Agility SDK 1.620+** | [Microsoft.Direct3D.D3D12 (NuGet)](https://www.nuget.org/packages/Microsoft.Direct3D.D3D12) | `D3D12\D3D12Core.dll`, `D3D12\d3d12SDKLayers.dll` |
| **DirectX Shader Compiler (DXC)** | [DirectXShaderCompiler Releases](https://github.com/microsoft/DirectXShaderCompiler/releases/latest) | `dxil.dll`, `dxcompiler.dll` |
| **SDL3 Runtime** | [libsdl-org/SDL Releases](https://github.com/libsdl-org/SDL/releases/latest) | `SDL3.dll` |
| **Intel XeSS SDK 3.0+** | [intel/xess Releases](https://github.com/intel/xess/releases/latest) | `xess\libxess.dll`, `xess\libxess_fg.dll`, `xess\libxell.dll` |
| **AMD FidelityFX FSR *(Optional)*** | [FidelityFX-SDK Releases](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/releases) | `fsr\amd_fidelityfx_*.dll` |

### Recommended One-Time GPU Timeout Fix (Prevents `0x887A0006` TDR Spikes)
Windows defaults to a 2-second GPU timeout (`TdrDelay`). Run once in an **Administrator** terminal, then reboot:
```bat
AlchemistVI.exe tdr --delay 10
```

### CLI Launch
```bat
:: Standard daily play (1280x720 -> 1920x1080 XeSS Quality, XeSS-FG 2x, Lite RT)
run-quality.cmd "D:\Path\To\game_scarlett_master.exe"
```
Tip: To avoid passing the path every time, create a gitignored **`game-path.local.cmd`** next to `run-quality.cmd`:
```bat
@echo off
set "LARP_GAME_DIR=D:\Path\To\game"
if not defined LARP_GAME_EXE set "LARP_GAME_EXE=D:\Path\To\game\game_scarlett_master.exe"
```

### Launcher Reference (`run-a750-seeo.cmd`)
| Script / Switch | Purpose |
| --- | --- |
| `run-quality.cmd` | Standard daily launcher (XeSS Quality, RCAS `0.45`, fixed mip bias, `cull_wait=off`) |
| `run-quality-profile.cmd` | Enables `[60F]` frame & GPU Top-15 pass profiler |
| `prebuild-a750-seeo.cmd` | 4-shard offline shader/PSO prebuilder (`--early` \| `--compute` \| `--all`) |
| `--scale MODE` | `performance`, `balanced` (`1120×624`), `quality` (`1280×720`), `ultra-quality`, `native`, or `0.33–1.0` |
| `--fg 2x\|3x\|4x` / `--no-fg` | XeSS Frame Generation multiplier |
| `--tex-detail N` | Streamed texture mip drop (`1` recommended for 8 GB VRAM) |
| `--cull-chain` | Re-enable `LARP_CULL_WAIT=chain` if you ever spot rare object flicker |
| `--no-rt` / `--lite-rt` | Switch lighting mode (default: `lite-rt`) |
| `--dred` | Enable D3D12 DRED breadcrumbs for diagnosing GPU removals |
| `--skip-hold` | Skip the startup pipeline progress hold |
| `--crowd X` / `--traffic X` | Pin Crowd / Traffic density (`0.0–1.5`) |

In-game hotkeys: **F10** settings menu · **F9** performance overlay (cycles Small / Medium / Off) · **F7** first person · **Alt+Enter** borderless/fullscreen.

### Crucial 8 GB Arc A750 `settings.ini` Tip
Keep **`draw_scale = 50%`** on 8 GB Alchemist! Raising `draw_scale` from `50% → 100%` jumped VRAM from `6.36–6.67 GB` to **`7.14 / 7.19 GB` (99.3%)**, doubled CPU `preparing` time (`6–8 ms → 11–18 ms`), and dropped base FPS by **25–35%**.

---

## Credits & Upstream Projects (GPL-3.0-or-later)

AlchemistVI stands on the shoulders of an awesome open-source community. Every upstream credit is preserved:
- **[LarpCity `larp`](https://github.com/larpcity/larp)**, CNF's original `larp`, and **[VIctory](https://github.com/Marvisak/VIctory)**
- **Arc VI / `larp-on-arc` (`seeo-branch`)** — Alchemist `intel_forms=7`, Wave32 CS unpinning, barrier narrowing/coalescing, unified root signatures, `prebuild`, and replacement shaders (plus [gamingwithhomie/larp](https://github.com/gamingwithhomie/larp), [limapalon / Victory-Arc-4-All](https://gitgud.io/limapalon/victory-intelgarcha/-/tree/larp-on-arc), and [MRSEEO/VIctory-Intel-Arc](https://github.com/MRSEEO/VIctory-Intel-Arc))
- **[VODKA (`skuza-oss/vodka`)](https://github.com/skuza-oss/vodka)** — `LARP_COPY_SLAB_REUSE` (`ownedslab.rs`), `clamp_direct_dispatch`, and live Crowd/Traffic density hooks (`population.rs`)
- Community research & fixes referenced across upstream forks (`Darner`, `PengVIn`, `tequila`, `Clancy`, `larp-more-better`, `cnf-larp-arc-b580`)

## License

Licensed under **GPL-3.0-or-later** — see [LICENSE](LICENSE).
