# Intel Arc (`seeo-branch`) — Code Map & Agent Quick-Reference

> **Repo:** `c:\RDPUserFiles\larp-on-arc` · **Branch:** `seeo-branch` (HEAD `cc158033`, remote `https://git.gtahub.st/ArcVI/larp-on-arc.git`)
> **Target Rig:** Intel Arc A580 8 GB (`ACM-G10`, `0x8086:0x56A2`, ReBAR ON), i5-12400F (6C/12T), 32 GB RAM, Win10 19045, Driver `32.0.101.9175`, Agility SDK `1.620`, DXC/dxil `1.9`.
> **Packaged binary playtest:** `c:\RDPUserFiles\seeo playtest` (binary-only, no source).

---

## 1. Key Source Files & Exact Locations

### `crates/larp-shader` (DXIL Translation & Wave/SIMD Optimization)
| Area | File & Lines | Key Symbols / Env Switches |
| :--- | :--- | :--- |
| **Wave32 -> SIMD8 CS unpinning** | `crates/larp-shader/src/emit/lower.rs:6718`, `:12933`, `:14338` | `wave_unpin_cs32_mode()` (`LARP_WAVE_UNPIN_CS32=0\|1\|16`), `wave_no_s32_cs_mode()` (`LARP_WAVE_NO_S32_CS=0\|1\|2`), `can_flatten_for_quads()`, `try_unpin_w32_agnostic()` (RO table readlane, GFP `host_uni`, self-waterfalls, `local_wide_exec`, `force_flat_group`). |
| **Shader struct / flat group** | `crates/larp-shader/src/emit/shader.rs:358-395` | `Shader::force_flat_group`, `Shader::flat_group()`. |
| **Host float & Intel workarounds** | `crates/larp-shader/src/emit/lower.rs:6652`, `emit/mod.rs:166`, `:743` | `LARP_HOST_FLOAT=63` (native 16-bit flag fixed for Linux Mesa ANV + Win D3D12), `set_host_doubles()`, `LARP_LIVE_QUADS=export`, `LARP_NAN_GUARD`. |
| **Bitcode optimizer (CS/PS)** | `crates/larp-shader/src/emit/bitcode/opt.rs:693`, `:7924` | `scalarize_cs_mode()` (`LARP_SHADER_SCALARIZE_CS=0`, keep `0`!), `coalesce_raw_loads_contig()` (`LARP_SHADER_OPT_CONTIG=1`, dynamic `SLOT_SHIFTS` peel), `LARP_SHADER_OPT_PS=1`, `LARP_INTEL_NO_BUF_CLAMP=1`. |
| **Translation cache keys** | `crates/larp-shader/src/lib.rs:180-205`, `crates/larp-gpu/src/pipeline/manifest.rs:84-165` | Every new shader-affecting env var MUST be listed here so PSO/shader caches stay isolated. |

### `crates/larp-gpu` (Barriers, Queues, VRAM, Pipelines, Profiler)
| Area | File & Lines | Key Symbols / Env Switches |
| :--- | :--- | :--- |
| **Barriers & CS sync narrowing** | `crates/larp-gpu/src/barriers.rs:916-995`, `:1429-1470`, `:1867`, `:1929-2090`, `:2473` | `LARP_OPT_NARROW_INDIRECT=1`, `LARP_OPT_BUFFER_BARRIERS=1`, `LARP_OPT_NARROW_CS_SYNC=1`, `LARP_OPT_BARRIER_COALESCE=1`, `exposure_flushes()`, `taken()` (water fringe zeroing). |
| **Async Compute (`CCS0`)** | `crates/larp-gpu/src/queues.rs:84` | `LARP_ASYNC_COMPUTE_QUEUE=1\|auto`, `LARP_ONE_QUEUE=0`, `hang_summary`. |
| **Command lists & allocators** | `crates/larp-gpu/src/list.rs:380-475`, `allocators.rs:34-75` | `LARP_LIST_CUT` (default `0` on A-series, `256` on B580!), `LARP_ALLOCATOR_PER_LIST` (default `0` on A-series, `1` on B580!). |
| **Unified root signatures** | `crates/larp-gpu/src/pipeline/host.rs:1842-1865`, `descriptor/host.rs:1710` | `LARP_OPT_UNIFIED_CS_ROOTSIG=1`, `LARP_OPT_UNIFIED_GFX_ROOTSIG=1`, `static_sampler_table()`. |
| **Intel device & blend/mesh guards** | `crates/larp-gpu/src/host.rs:57`, `:111-125`, `:5070-5165`; `pipeline/host.rs:150-190`, `:755-890` | `is_intel_xe_hpg()` (`true` A580/A750/A770, `false` B580 `0xe20b`), `host_blend_for()` (B-series write-mask-0 workaround), `LARP_INTEL_MESH_SKIP`. |
| **VRAM: cold textures & eviction** | `crates/larp-gpu/src/resource.rs:1625`, `residency.rs` | `demote_cold_textures()` (`LARP_OPT_VRAM_EVICT=1`, fast over-target evict 180f, layout-safe). |
| **VRAM: alias pool / texheaps / slabs** | `crates/larp-gpu/src/poolheap.rs`, `texheap.rs`, `cardmem.rs:100-645`, `mips.rs` | `LARP_ALIAS_SHARE=uav` (2D UAV sharing, excludes `TEXTURE3D`), 4 MiB empty texheap cap (`16 MiB`), `ownedslab` tightening, `LARP_KEPT_MIPS_MB=64`, `LARP_KEPT_SWEEP=1`. |
| **RT BLAS / scratch pool** | `crates/larp-gpu/src/rt.rs:3046`, `bvh.rs:131` | RT scratch pool reuse, `LARP_RT_FAST_TRACE=1`. |
| **Shader replacements (RT & Wave)** | `crates/larp-gpu/src/shader_replace.rs:375-420`, `:750-816`, `:1100-1450`; `shaders/replace/` | `intel/` (16-lane + `LARP_COMMITTED_GUARD`), `battlemage/` (32-lane, opt-in `LARP_BATTLEMAGE_RT_COPIES=1`), `heap-2097152/`, `2561af9577c47289.compute.hlsl` (wave-agnostic), `host_wave.hlsli` (`LARP_GROUP32_*`/`LARP_GROUP64_*`). |
| **Offline sharded prebuild** | `crates/larp-gpu/src/pipeline/prebuild.rs:97-120`, `blobs.rs:1406`, `scripts/prebuild_shards.ps1` | `larp.exe prebuild --jobs N --shard I/T [--compute-only \| --early-only] --igc-timeout S`. |
| **GPU/Frame Profiler & Intel Ext** | `crates/larp-gpu/src/profiler.rs`, `igdext.rs` | `LARP_FRAME_PROF=0`, `LARP_GPU_PROF=0` (opt-in via `--profile`), `_INTC_D3D12_GetCurrentShaderHeapUsage`. |

---

## 2. Standard Commands (Always Run From `c:\RDPUserFiles\larp-on-arc`)

- **Unit tests (shader, fast, ~15s):**
  ```powershell
  $env:LARP_DXIL="dxil.dll"; $env:LARP_WAVE_UNPIN_CS32="1"; $env:LARP_WAVE_NO_S32_CS="2"; $env:LARP_HOST_FLOAT="63"
  cargo test -p larp-shader --lib -- --skip ::gpu::
  ```
  *(Note: `::gpu::` debug tests fail only because `D3D12Core.dll` isn't next to the debug test exe; validate real A580 IGC compiles via isolated `larp.exe prebuild`.)*
- **Unit tests (gpu):** `cargo test -p larp-gpu --lib -- --test-threads=1`
- **Release build:** `cargo build --release --locked -p larp`
- **Compute-only prebuild (after `larp-shader` CS changes):** `cmd /c launch_larp_arc_a580.cmd --prebuild-compute`
- **Live gameplay (standard):** `cmd /c launch_larp_arc_a580.cmd`
- **Profiling run (Full RT, no FG):** `cmd /c launch_larp_arc_a580.cmd --no-fg --profile`
- **Hardware OA counters (while in 3D world):**
  ```bat
  tools\intel\counters\oaprobe.exe run RenderBasic 10 1000
  tools\intel\counters\oaprobe.exe run ComputeOverview 10 1000
  ```
- **User cache & logs:**
  - Pipelines/shaders cache: `%LOCALAPPDATA%\larp\cache\pipelines\` (`created-pipelines.bin`, `created-shaders.bin`, `blobs-*`)
  - Settings: `%LOCALAPPDATA%\larp\data\7952987A\settings.ini`
  - Playtest logs: `logs\larp_arc_a580_*.log` (UTF-16 encoded from PowerShell `Tee-Object`!)

---

## 3. Proven Regressions / Rules — DO NOT REPEAT

- **Never enable `LARP_SHADER_SCALARIZE_CS > 0` globally** — hurts RT material ICache/occupancy (`=0` is locked in launcher).
- **Never force mass `SIMD16` on Alchemist** — regressed `57.0 → 65.4 ms`.
- **Never re-enable `LARP_OPT_PREDICATE_IND_CS=1`** (`SetPredication` on zero indirect dispatches) — regressed `+0.52 ms`.
- **Never re-enable Wave32 LDS-exchange unpinning** (`b9f14fee`) — caused volumetric sky/cloud block artifacts.
- **Never enable `TEXTURE3D` in `LARP_ALIAS_SHARE=uav`** (`bcb59421`) — caused volumetric/fog block artifacts.
- **Never enable `LARP_OPT_PSO_LRU > 0`** — caused 16k PSO eviction/reload thrash (`shader_heap` is only `3.3 MiB`!).
- **Never globally disable `LARP_INTEL_MESH_SKIP`** — 109/153 mesh pairs need typed atomic64; can TDR.
- **Cross-platform rule:** Keep `dxil.dll 1.9` validation 100% clean AND preserve Linux Mesa ANV + NVIDIA/AMD paths (especially `LARP_HOST_FLOAT=63` 16-bit shader flag!).
- **Launcher `.cmd` rule:** Always preserve `CRLF` line endings on `*.cmd`.

---

## 4. Prioritized Open Backlog (Goal: ≤33.3 ms / 30+ real FPS Full RT `--no-fg` + higher Xe-core utilization)

1. **Package 3 — Kill `XveEmpty` (~42%) in `crates/larp-gpu` (`Cache: NONE`, helps both A580 & B580):**
   - Coalesce/skip barrier-only command lists (`~64` lists/frame, `list start 1.38 ms` + `between_lists 5.6 ms`).
   - Narrow safe compute-only `SyncAfter = SYNC_ALL_SHADING` buffer barriers (`~1 164`/frame).
   - Reduce cross-queue `queue_waits` (`shr`/`unt`) between Direct (`gfx`) and `CCS0` (`cmp`).
2. **Kill remaining `XveStall` (~41%) & heavy `SIMD32` CS spillers (`crates/larp-shader`):**
   - Investigate `compute 2561af9577c47289 (cmp)` streaming spikes (`up to 25 ms`, `16 KB` spill, `458 KB` GenISA) that stall `gfx` (`wait_other gfx=13.8 ms`).
   - Unlock remaining heavy `SIMD32` compute shaders (`55679a05` 2.72 ms / 32 KB, `2fe07814` 2.30 ms / 16 KB, `804b342c` 1.27 ms / 32 KB, `6697dff1` 1.0 ms / 16 KB, `a3d1a26a` 0.91 ms / 16 KB) via systematic unpin rules (`w64 section_shape`, `w64 mask_data_div`, `cs32_dpp`).
3. **Graphics (`Mesh ~10.2 ms` + `PS ~3.0 ms`):**
   - Offline `IPLB` spill/GRF/SIMD audit of Top-20 Mesh/PS shaders; check `twin_out` frequency (`barriers.rs:448`).
4. **Arc B580 (Battlemage) launcher / defaults polish:**
   - Verified from B580 log: `xe_hpg=false` turns on `LARP_LIST_CUT=256` + `LARP_ALLOCATOR_PER_LIST=1`, causing `10–11 ms` CPU `preparing` and ~85 W GPU idle. Test `LARP_LIST_CUT=0` + `LARP_ALLOCATOR_PER_LIST=0` (and `LARP_BATTLEMAGE_RT_COPIES=1` on Win11) in a universal Arc launcher.
5. **Prebuild speed & minor polish (P2):**
   - `prebuild.rs`: shard-filter before cloning `Job`, skip confirmed `manifest` hits before `inflight` mutex, interruptible watchdog sleep.
   - Clean up `XeLL: Sleep() called for frame N expected N-1` log spam and investigate `INTCDeviceInfo1` `xe_cores=48` vs `24` offset.
