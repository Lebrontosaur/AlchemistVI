//! Direct plug-and-play launch support when `AlchemistVI.exe` is run with no
//! subcommand (e.g. double-clicked in Explorer).
//!
//! - Verifies required runtime DLLs exist beside the executable.
//! - Uses `LARP_GAME_EXE` or `<root>\game-path.local.cmd`; on first run (or
//!   with `--pick-game`) opens a native Windows file picker for
//!   `game_scarlett_master.exe` and saves the choice.
//! - Applies proven Intel Arc Alchemist defaults (preserving the startup
//!   shader-compilation progress screen and leaving any explicitly set env var
//!   untouched). All in-game settings remain editable live with `F10`.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};

#[derive(Debug, Clone)]
pub(crate) struct Layout {
    pub app_dir: PathBuf,
    pub root_dir: PathBuf,
    pub shader_replace_dir: PathBuf,
}

impl Layout {
    fn detect() -> Result<Self> {
        let exe_path = std::env::current_exe().context("locate current executable")?;
        Ok(Self::from_exe_path(exe_path))
    }

    pub(crate) fn from_exe_path(exe_path: PathBuf) -> Self {
        let app_dir = exe_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let root_dir = detect_repo_root(&app_dir).unwrap_or_else(|| app_dir.clone());
        let shader_replace_dir = if app_dir.join("shader-replace").is_dir() {
            app_dir.join("shader-replace")
        } else {
            root_dir.join("target").join("shader-replace")
        };
        Self {
            app_dir,
            root_dir,
            shader_replace_dir,
        }
    }

    fn game_path_file(&self) -> PathBuf {
        self.root_dir.join("game-path.local.cmd")
    }

    fn resolve_root_or_app(&self, name: &str) -> PathBuf {
        let in_app = self.app_dir.join(name);
        if in_app.is_file() {
            in_app
        } else {
            self.root_dir.join(name)
        }
    }
}

fn detect_repo_root(app_dir: &Path) -> Option<PathBuf> {
    let profile = app_dir.file_name()?.to_str()?.to_ascii_lowercase();
    if !matches!(profile.as_str(), "release" | "debug" | "diag" | "tracy") {
        return None;
    }
    let target = app_dir.parent()?;
    if !target
        .file_name()?
        .to_str()?
        .eq_ignore_ascii_case("target")
    {
        return None;
    }
    let repo = target.parent()?;
    repo.join("run-a750-seeo.cmd")
        .is_file()
        .then(|| repo.to_path_buf())
}

pub(crate) fn missing_runtime_files(layout: &Layout) -> Vec<&'static str> {
    let mut missing = Vec::new();
    let app = &layout.app_dir;
    if !app.join("D3D12").join("D3D12Core.dll").is_file() {
        missing.push(r"D3D12\D3D12Core.dll");
    }
    if !layout.resolve_root_or_app("dxil.dll").is_file() {
        missing.push("dxil.dll");
    }
    if !layout.resolve_root_or_app("dxcompiler.dll").is_file() {
        missing.push("dxcompiler.dll");
    }
    if !app.join("SDL3.dll").is_file() {
        missing.push("SDL3.dll");
    }
    if !app.join("xess").join("libxess.dll").is_file() {
        missing.push(r"xess\libxess.dll");
    }
    if !app.join("xess").join("libxess_fg.dll").is_file() {
        missing.push(r"xess\libxess_fg.dll");
    }
    if !app.join("xess").join("libxell.dll").is_file() {
        missing.push(r"xess\libxell.dll");
    }
    missing
}

fn show_error_box(message: &str) {
    #[cfg(windows)]
    {
        let script = "Add-Type -AssemblyName System.Windows.Forms; \
            [void][System.Windows.Forms.MessageBox]::Show(\
                $env:ALCH_MSG, 'AlchemistVI', \
                [System.Windows.Forms.MessageBoxButtons]::OK, \
                [System.Windows.Forms.MessageBoxIcon]::Warning)";
        let _ = Command::new("powershell.exe")
            .args(["-STA", "-NoProfile", "-Command", script])
            .env("ALCH_MSG", message)
            .status();
    }
    eprintln!("{message}");
}

pub(crate) fn read_game_exe(layout: &Layout) -> Option<PathBuf> {
    if let Ok(env_val) = std::env::var("LARP_GAME_EXE") {
        let p = PathBuf::from(env_val.trim().trim_matches('"'));
        if p.is_file() {
            return Some(p);
        }
    }
    let content = std::fs::read_to_string(layout.game_path_file()).ok()?;
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed
            .strip_prefix("if not defined LARP_GAME_EXE set \"LARP_GAME_EXE=")
            .or_else(|| trimmed.strip_prefix("set \"LARP_GAME_EXE="))
            && let Some(val) = rest.strip_suffix('"')
        {
            let p = PathBuf::from(val.trim());
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub(crate) fn save_game_exe(layout: &Layout, exe: &Path) -> Result<()> {
    let exe_str = exe.to_string_lossy();
    let dir_str = exe
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let content = format!(
        "@echo off\r\nset \"LARP_GAME_DIR={dir_str}\"\r\nif not defined LARP_GAME_EXE set \"LARP_GAME_EXE={exe_str}\"\r\n"
    );
    std::fs::write(layout.game_path_file(), content)
        .with_context(|| format!("write {}", layout.game_path_file().display()))
}

fn pick_game_dialog() -> Result<Option<PathBuf>> {
    let script = "Add-Type -AssemblyName System.Windows.Forms; \
        $d = New-Object System.Windows.Forms.OpenFileDialog; \
        $d.Title = 'AlchemistVI - Select game_scarlett_master.exe'; \
        $d.Filter = 'Game Executable (*.exe)|*.exe|All Files (*.*)|*.*'; \
        if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $d.FileName }";
    let out = Command::new("powershell.exe")
        .args(["-STA", "-NoProfile", "-Command", script])
        .output()
        .context("open game executable picker")?;
    let line = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if line.is_empty() {
        return Ok(None);
    }
    let path = PathBuf::from(line);
    Ok(path.is_file().then_some(path))
}

fn resolve_game_exe(layout: &Layout, force_pick: bool) -> Result<Option<PathBuf>> {
    if !force_pick
        && let Some(existing) = read_game_exe(layout)
    {
        return Ok(Some(existing));
    }
    let Some(chosen) = pick_game_dialog()? else {
        return Ok(None);
    };
    save_game_exe(layout, &chosen)?;
    Ok(Some(chosen))
}

/// Sets an environment variable only if the caller did not already provide it.
/// Must only be called before spawning worker threads (at the start of `main`).
fn set_default(key: &str, val: impl AsRef<OsStr>) {
    if std::env::var_os(key).is_none() {
        // Safety: single-threaded startup before any worker threads or title code run.
        unsafe {
            std::env::set_var(key, val);
        }
    }
}

fn apply_defaults(layout: &Layout, game_exe: &Path) {
    if let Some(game_dir) = game_exe.parent() {
        set_default("LARP_GAME_DIR", game_dir);
    }
    set_default("LARP_SHADER_REPLACE", &layout.shader_replace_dir);
    set_default("LARP_DXIL", layout.resolve_root_or_app("dxil.dll"));
    set_default("LARP_XESS_PATH", layout.app_dir.join("xess"));
    set_default("LARP_FSR_PATH", layout.app_dir.join("fsr"));
    set_default("LARP_SDL_PATH", &layout.app_dir);

    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let base = PathBuf::from(local).join("larp");
        let cache = base.join("cache");
        let data = base.join("data");
        let _ = std::fs::create_dir_all(&cache);
        let _ = std::fs::create_dir_all(&data);
        set_default("LARP_CACHE_DIR", cache);
        set_default("LARP_DATA_DIR", data);
    }

    // Lighting & Lite RT defaults (tuned for Intel Arc A750 8 GB).
    set_default("LARP_CONSOLE", "series-s");
    set_default("LARP_RT", "gi");
    set_default("LARP_RT_FAST_TRACE", "1");
    set_default("LARP_AMBIENT_SPECULAR", "0.4,0.05");
    set_default("LARP_AMBIENT_SPECULAR_BOUND", "1");
    set_default("LARP_RAYMISS_ESTIMATED", "1");

    // SEEO Alchemist compute/barrier/queue optimizations.
    set_default("LARP_ASYNC_COMPUTE_QUEUE", "auto");
    set_default("LARP_ONE_QUEUE", "0");
    set_default("LARP_SUBRENDER_WORKERS", "8");
    set_default("LARP_TEXTURE_AT_CACHE", "1");
    set_default("LARP_OPT_UNIFIED_CS_ROOTSIG", "1");
    set_default("LARP_OPT_UNIFIED_GFX_ROOTSIG", "1");
    set_default("LARP_OPT_NARROW_INDIRECT", "1");
    set_default("LARP_OPT_BUFFER_BARRIERS", "1");
    set_default("LARP_OPT_NARROW_CS_SYNC", "1");
    set_default("LARP_OPT_BARRIER_COALESCE", "1");
    set_default("LARP_OPT_VRAM_EVICT", "1");
    set_default("LARP_OPT_COPY_REPACK", "1");
    set_default("LARP_OPT_COPY_REPACK_MAX_GAP", "4096");
    set_default("LARP_TEXTURES_ASIDE", "1");
    set_default("LARP_ALIAS_SHARE", "uav");
    set_default("LARP_INTEL_DEPTH16_AS_32", "1");

    // SEEO Alchemist shader & wave optimizations.
    // Every float form but the med3 clamp (4), which is not the baseline's for a denormal on the A750.
    set_default("LARP_HOST_FLOAT", "59");
    set_default("LARP_INTEL_NO_BUF_CLAMP", "1");
    set_default("LARP_SHADER_OPT_CONTIG", "1");
    set_default("LARP_SHADER_OPT_PS", "1");
    set_default("LARP_SHADER_SCALARIZE_CS", "0");
    set_default("LARP_WAVE_UNPIN_CS32", "1");
    set_default("LARP_WAVE_NO_S32_CS", "2");
    set_default("LARP_LIVE_QUADS", "export");
    set_default("LARP_TABLE_ATOMICS", "1");
    set_default("LARP_LDS_WAVE_FENCE", "1");
    set_default("LARP_COMMITTED_GUARD", "1");

    // Stability, visible shader compilation progress screen, and picture defaults.
    // Note: LARP_RESOLUTION is intentionally omitted so it matches the user's monitor.
    set_default("LARP_SAFE_MODE", "0");
    set_default("LARP_COPY_SLAB_REUSE", "1");
    set_default("LARP_TYPED_ATOMIC64", "1");
    set_default("LARP_INTEL_MESH_SKIP", "0");
    set_default("LARP_MESH_REST", "0");
    set_default("LARP_CULL_WAIT", "off");
    set_default("LARP_CARD_COPIES_MB", "0");
    set_default("LARP_KEPT_MIPS_MB", "192");
    set_default("LARP_KEPT_FLOOR_MB", "192");
    set_default("LARP_STREAM_RATE", "1");
    set_default("LARP_KEPT_SWEEP", "1");
    set_default("LARP_D3D12_BACKGROUND", "0");
    set_default("LARP_KEEP_DRAWN_PIPELINES", "0");
    set_default("LARP_KEEP_WORLD_LOAD", "0");
    set_default("LARP_SKIP_MENU_HOLD", "0");
    set_default("LARP_ON_DEMAND_PIPELINES", "0");
    set_default("LARP_PRELOAD_THREADS", "4");
    set_default("LARP_PERF_OVERLAY", "medium");
    set_default("LARP_TITLE_WATCHDOG", "0");
    set_default("LARP_SESSION_WATCH", "1");
    set_default("LARP_NO_ADVISOR", "1");
    set_default("LARP_NO_AIM_VIGNETTE", "1");
    set_default("LARP_SKIP_INTRO", "1");
    set_default("LARP_CONTROLS", "auto");
    set_default("LARP_PATCH_CLZERO", "1");
    set_default("LARP_PATCH_WAITS", "1");
    set_default("LARP_PIPELINE_WAIT_MS", "2");
    set_default("LARP_UPSCALER", "xess");
    set_default("LARP_UPSCALER_SCALE", "quality");
    set_default("LARP_MIP_BIAS", "-0.585");
    set_default("LARP_SHARPENING", "0.45");
    set_default("LARP_FRAME_GENERATION", "4x");
    set_default("LARP_FRAME_GENERATOR", "xess");
    set_default("LARP_XESS_FG_SCENE_CHANGE", "0.95");
    set_default("LARP_DISPLAY_MODE", "borderless");
    set_default("LARP_FRAME_RATE", "60");
    set_default("LARP_TEXTURE_DETAIL", "0");
}

/// Validates runtime files, resolves (or picks) the game executable, and applies
/// default Arc A750 Alchemist environment variables before handing off to `Command::Run`.
pub fn prepare(force_pick: bool) -> Result<Option<PathBuf>> {
    let layout = Layout::detect()?;
    let missing = missing_runtime_files(&layout);
    if !missing.is_empty() {
        let msg = format!(
            "Missing required runtime files in:\n{}\n\nMissing:\n- {}\n\nExtract the full AlchemistVI release zip, or see README.md for official download links.",
            layout.app_dir.display(),
            missing.join("\n- ")
        );
        show_error_box(&msg);
        anyhow::bail!("missing required runtime files: {}", missing.join(", "));
    }

    let Some(game_exe) = resolve_game_exe(&layout, force_pick)? else {
        return Ok(None);
    };

    apply_defaults(&layout, &game_exe);
    eprintln!(
        "AlchemistVI: launching {} (shader progress screen enabled; press F10 for settings, F9 for overlay)",
        game_exe.display()
    );
    Ok(Some(game_exe))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "alchemistvi-direct-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn missing_runtime_files_detects_missing_and_present_dlls() {
        let root = temp_dir("runtime");
        let layout = Layout::from_exe_path(root.join("AlchemistVI.exe"));
        assert_eq!(missing_runtime_files(&layout).len(), 7);

        for rel in [
            r"D3D12\D3D12Core.dll",
            "dxil.dll",
            "dxcompiler.dll",
            "SDL3.dll",
            r"xess\libxess.dll",
            r"xess\libxess_fg.dll",
            r"xess\libxell.dll",
        ] {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, b"ok").unwrap();
        }
        assert!(missing_runtime_files(&layout).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn game_path_local_cmd_roundtrips_with_crlf() {
        let root = temp_dir("gamepath");
        let fake_game = root.join("game_scarlett_master.exe");
        std::fs::write(&fake_game, b"exe").unwrap();
        let layout = Layout::from_exe_path(root.join("AlchemistVI.exe"));

        save_game_exe(&layout, &fake_game).unwrap();
        let raw = std::fs::read_to_string(layout.game_path_file()).unwrap();
        assert!(raw.contains("\r\n"));
        // Clear env override for deterministic test.
        if std::env::var_os("LARP_GAME_EXE").is_none() {
            assert_eq!(read_game_exe(&layout).as_deref(), Some(fake_game.as_path()));
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn layout_detects_flat_and_repo_build_directories() {
        let root = temp_dir("layout");
        let flat = Layout::from_exe_path(root.join("AlchemistVI.exe"));
        assert_eq!(flat.root_dir, root);
        assert_eq!(flat.app_dir, root);

        let repo = root.join("repo");
        let rel = repo.join("target").join("release");
        std::fs::create_dir_all(&rel).unwrap();
        std::fs::write(repo.join("run-a750-seeo.cmd"), b"@echo off\r\n").unwrap();
        let dev = Layout::from_exe_path(rel.join("AlchemistVI.exe"));
        assert_eq!(dev.root_dir, repo);
        assert_eq!(dev.app_dir, rel);
        assert_eq!(dev.shader_replace_dir, repo.join("target").join("shader-replace"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
