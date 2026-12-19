//! Interactive local Setup & Launcher web UI for AlchemistVI.
//!
//! Running `AlchemistVI.exe` with no arguments (or `AlchemistVI.exe launcher`)
//! starts a loopback-only HTTP server (`127.0.0.1`) protected by a per-session
//! token and opens the built-in setup page in the user's default browser.
//!
//! Users can:
//! - Check which runtime DLL folders/files are present or missing.
//! - Auto-download official runtime packages (DirectX 12 Agility SDK, DXC,
//!   SDL3, Intel XeSS SDK) directly from NuGet / GitHub Releases.
//! - Pick a folder, pick files/zips, or drag-and-drop `.dll` / `.zip` / `.nupkg`
//!   files onto the page; only allowlisted x64 (`AMD64`) DLLs are copied into
//!   their expected locations.
//! - Select their game executable (`game-path.local.cmd`), inspect/update
//!   Windows `TdrDelay`, and launch the game or shader prebuilder.
//!
//! Zero external crates beyond the workspace defaults, zero `unsafe`.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use walkdir::WalkDir;

const LAUNCHER_HTML: &str = include_str!("launcher.html");
const MAX_UPLOAD_BYTES: usize = 256 * 1024 * 1024;
const MAX_API_BODY_BYTES: usize = 64 * 1024;

const AGILITY_NUPKG_URL: &str =
    "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.620.2/microsoft.direct3d.d3d12.1.620.2.nupkg";
const DXC_RELEASES_API: &str =
    "https://api.github.com/repos/microsoft/DirectXShaderCompiler/releases/latest";
const SDL3_RELEASES_API: &str =
    "https://api.github.com/repos/libsdl-org/SDL/releases/latest";
const XESS_RELEASES_API: &str =
    "https://api.github.com/repos/intel/xess/releases/latest";

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub(crate) struct Layout {
    pub exe_path: PathBuf,
    pub exe_name: String,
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
        let exe_name = exe_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "AlchemistVI.exe".to_owned());
        let app_dir = exe_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));

        // If running out of `<repo>\target\<profile>\AlchemistVI.exe`, locate `<repo>`.
        let root_dir = detect_repo_root(&app_dir).unwrap_or_else(|| app_dir.clone());
        let shader_replace_dir = if app_dir.join("shader-replace").is_dir() {
            app_dir.join("shader-replace")
        } else {
            root_dir.join("target").join("shader-replace")
        };

        Self {
            exe_path,
            exe_name,
            app_dir,
            root_dir,
            shader_replace_dir,
        }
    }

    fn game_path_file(&self) -> PathBuf {
        self.root_dir.join("game-path.local.cmd")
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

#[derive(Debug, Default)]
pub(crate) struct ImportReport {
    pub imported: Vec<String>,
    pub skipped_non_x64: Vec<String>,
    pub errors: Vec<String>,
}

impl ImportReport {
    fn merge(&mut self, other: ImportReport) {
        self.imported.extend(other.imported);
        self.skipped_non_x64.extend(other.skipped_non_x64);
        self.errors.extend(other.errors);
    }

    fn to_json(&self, ok: bool, message: &str) -> String {
        let mut s = String::new();
        s.push('{');
        s.push_str(&format!("\"ok\":{}", if ok { "true" } else { "false" }));
        s.push_str(&format!(",\"message\":\"{}\"", json_escape(message)));
        s.push_str(",\"imported\":");
        push_json_string_array(&mut s, &self.imported);
        s.push_str(",\"skipped_non_x64\":");
        push_json_string_array(&mut s, &self.skipped_non_x64);
        s.push_str(",\"errors\":");
        push_json_string_array(&mut s, &self.errors);
        s.push('}');
        s
    }
}

/// Validates that a binary slice is a PE32/PE32+ image targeting AMD64 (`0x8664`).
pub(crate) fn is_pe_x64(bytes: &[u8]) -> bool {
    if bytes.len() < 0x40 {
        return false;
    }
    // DOS header magic "MZ"
    if bytes[0] != 0x4D || bytes[1] != 0x5A {
        return false;
    }
    let pe_off = u32::from_le_bytes([bytes[0x3C], bytes[0x3D], bytes[0x3E], bytes[0x3F]]) as usize;
    let Some(header) = bytes.get(pe_off..pe_off.saturating_add(6)) else {
        return false;
    };
    if &header[0..4] != b"PE\0\0" {
        return false;
    }
    let machine = u16::from_le_bytes([header[4], header[5]]);
    machine == 0x8664
}

/// Maps an allowlisted lowercase DLL basename to its destination path(s) in `layout`.
/// Rejects path separators and unknown filenames.
pub(crate) fn route_dll(filename: &str, layout: &Layout) -> Option<Vec<PathBuf>> {
    // Reject any directory traversal or path separators.
    if filename.contains('/') || filename.contains('\\') || filename.contains('\0') {
        return None;
    }
    let lower = filename.to_ascii_lowercase();
    let app = &layout.app_dir;
    let root = &layout.root_dir;

    match lower.as_str() {
        "d3d12core.dll" => Some(vec![app.join("D3D12").join("D3D12Core.dll")]),
        "d3d12sdklayers.dll" => Some(vec![app.join("D3D12").join("d3d12SDKLayers.dll")]),
        "dxil.dll" => {
            let mut dests = vec![app.join("dxil.dll")];
            if root != app {
                dests.push(root.join("dxil.dll"));
            }
            Some(dests)
        }
        "dxcompiler.dll" => {
            let mut dests = vec![app.join("dxcompiler.dll")];
            if root != app {
                dests.push(root.join("dxcompiler.dll"));
            }
            Some(dests)
        }
        "sdl3.dll" => Some(vec![app.join("SDL3.dll")]),
        "libxess.dll" => Some(vec![app.join("xess").join("libxess.dll")]),
        "libxess_fg.dll" => Some(vec![app.join("xess").join("libxess_fg.dll")]),
        "libxell.dll" => Some(vec![app.join("xess").join("libxell.dll")]),
        "amd_fidelityfx_loader_dx12.dll" => {
            Some(vec![app.join("fsr").join("amd_fidelityfx_loader_dx12.dll")])
        }
        "amd_fidelityfx_upscaler_dx12.dll" => {
            Some(vec![app.join("fsr").join("amd_fidelityfx_upscaler_dx12.dll")])
        }
        "amd_fidelityfx_framegeneration_dx12.dll" => Some(vec![
            app.join("fsr").join("amd_fidelityfx_framegeneration_dx12.dll"),
        ]),
        _ => None,
    }
}

/// Generates a unique temporary directory under `std::env::temp_dir()`.
fn make_temp_dir(tag: &str) -> Result<PathBuf> {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "alchemistvi-{tag}-{}-{nanos}-{seq}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).with_context(|| format!("create temp dir {}", dir.display()))?;
    Ok(dir)
}

fn is_archive_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip") || ext.eq_ignore_ascii_case("nupkg"))
}

fn extract_archive(archive: &Path, dest: &Path) -> Result<()> {
    let script = "Add-Type -AssemblyName System.IO.Compression.FileSystem; \
        [System.IO.Compression.ZipFile]::ExtractToDirectory($env:ALCH_ZIP, $env:ALCH_DST)";
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("ALCH_ZIP", archive)
        .env("ALCH_DST", dest)
        .output()
        .context("launch powershell to extract archive")?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        anyhow::bail!("extract failed: {}", stderr.trim());
    }
    Ok(())
}

/// Imports any allowlisted x64 DLLs from `src` (file, folder, `.zip`, or `.nupkg`).
pub(crate) fn import_from_path(src: &Path, layout: &Layout) -> ImportReport {
    let mut report = ImportReport::default();
    if !src.exists() {
        report.errors.push(format!("Path not found: {}", src.display()));
        return report;
    }

    if src.is_file() {
        if is_archive_file(src) {
            import_archive(src, layout, &mut report);
        } else {
            import_single_dll(src, layout, &mut report);
        }
        return report;
    }

    for entry in WalkDir::new(src).max_depth(8).into_iter().filter_map(Result::ok) {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if is_archive_file(path) {
            import_archive(path, layout, &mut report);
        } else {
            import_single_dll(path, layout, &mut report);
        }
    }
    report
}

fn import_archive(archive: &Path, layout: &Layout, report: &mut ImportReport) {
    let temp = match make_temp_dir("extract") {
        Ok(d) => d,
        Err(e) => {
            report.errors.push(format!("{}: {e}", archive.display()));
            return;
        }
    };
    if let Err(e) = extract_archive(archive, &temp) {
        report.errors.push(format!("{}: {e}", archive.display()));
        let _ = std::fs::remove_dir_all(&temp);
        return;
    }
    for entry in WalkDir::new(&temp).max_depth(10).into_iter().filter_map(Result::ok) {
        let path = entry.path();
        if path.is_file() {
            import_single_dll(path, layout, report);
        }
    }
    let _ = std::fs::remove_dir_all(&temp);
}

fn import_single_dll(path: &Path, layout: &Layout, report: &mut ImportReport) {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    let Some(dests) = route_dll(name, layout) else {
        return;
    };
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            report.errors.push(format!("{name}: read failed ({e})"));
            return;
        }
    };
    if !is_pe_x64(&bytes) {
        report
            .skipped_non_x64
            .push(format!("{} (not x64 PE)", path.display()));
        return;
    }

    let mut copied_any = false;
    for dest in dests {
        if let Some(parent) = dest.parent()
            && let Err(e) = std::fs::create_dir_all(parent)
        {
            report
                .errors
                .push(format!("{name}: mkdir {} failed ({e})", parent.display()));
            continue;
        }
        // Avoid self-copy truncation if the user selected the app folder itself.
        let same_file = std::fs::canonicalize(path).ok().is_some_and(|a| {
            std::fs::canonicalize(&dest).ok().is_some_and(|b| a == b)
        });
        if same_file {
            copied_any = true;
            continue;
        }
        if let Err(e) = std::fs::write(&dest, &bytes) {
            report
                .errors
                .push(format!("{name}: write {} failed ({e})", dest.display()));
        } else {
            copied_any = true;
        }
    }
    if copied_any {
        let label = name.to_owned();
        if !report.imported.iter().any(|x| x.eq_ignore_ascii_case(&label)) {
            report.imported.push(label);
        }
    }
}

/// Reads the saved `LARP_GAME_EXE` from `<root_dir>\game-path.local.cmd` or the environment.
pub(crate) fn read_game_exe(layout: &Layout) -> Option<String> {
    if let Ok(content) = std::fs::read_to_string(layout.game_path_file()) {
        for line in content.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed
                .strip_prefix("if not defined LARP_GAME_EXE set \"LARP_GAME_EXE=")
                .or_else(|| trimmed.strip_prefix("set \"LARP_GAME_EXE="))
                && let Some(val) = rest.strip_suffix('"')
                && !val.trim().is_empty()
            {
                return Some(val.to_owned());
            }
        }
    }
    std::env::var("LARP_GAME_EXE")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

/// Writes `<root_dir>\game-path.local.cmd` using CRLF endings.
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

fn read_tdr_delay() -> Option<u32> {
    let out = Command::new("reg.exe")
        .args([
            "query",
            r"HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
            "/v",
            "TdrDelay",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if line.contains("TdrDelay") && line.contains("REG_DWORD") {
            let token = line.split_whitespace().last()?;
            if let Some(hex) = token.strip_prefix("0x").or_else(|| token.strip_prefix("0X")) {
                return u32::from_str_radix(hex, 16).ok();
            }
            return token.parse::<u32>().ok();
        }
    }
    None
}

fn shader_replace_counts(dir: &Path) -> (usize, usize) {
    if !dir.is_dir() {
        return (0, 0);
    }
    let mut total = 0usize;
    let mut dxil = 0usize;
    for entry in WalkDir::new(dir).max_depth(3).into_iter().filter_map(Result::ok) {
        if entry.path().is_file() {
            total += 1;
            if entry
                .path()
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("dxil"))
            {
                dxil += 1;
            }
        }
    }
    (dxil, total)
}

fn file_status_json(rel: &str, path: &Path, required: bool) -> (bool, String) {
    let exists = path.is_file();
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let json = format!(
        "{{\"path\":\"{}\",\"exists\":{},\"required\":{},\"size\":{size}}}",
        json_escape(rel),
        if exists { "true" } else { "false" },
        if required { "true" } else { "false" }
    );
    (exists, json)
}

fn component_missing_required(id: &str, layout: &Layout) -> bool {
    let app = &layout.app_dir;
    match id {
        "agility" => !app.join("D3D12").join("D3D12Core.dll").is_file(),
        "dxc" => !app.join("dxil.dll").is_file() || !app.join("dxcompiler.dll").is_file(),
        "sdl3" => !app.join("SDL3.dll").is_file(),
        "xess" => {
            !app.join("xess").join("libxess.dll").is_file()
                || !app.join("xess").join("libxess_fg.dll").is_file()
                || !app.join("xess").join("libxell.dll").is_file()
        }
        _ => false,
    }
}

pub(crate) fn build_status_json(layout: &Layout) -> String {
    let app = &layout.app_dir;
    let (dxil_count, sr_total) = shader_replace_counts(&layout.shader_replace_dir);
    let sr_ok = dxil_count > 0;

    let (ag_core_ok, ag_core_json) =
        file_status_json(r"D3D12\D3D12Core.dll", &app.join("D3D12").join("D3D12Core.dll"), true);
    let (_, ag_layers_json) = file_status_json(
        r"D3D12\d3d12SDKLayers.dll",
        &app.join("D3D12").join("d3d12SDKLayers.dll"),
        false,
    );

    let (dxil_ok, dxil_json) = file_status_json("dxil.dll", &app.join("dxil.dll"), true);
    let (dxc_ok, dxc_json) = file_status_json("dxcompiler.dll", &app.join("dxcompiler.dll"), true);

    let (sdl_ok, sdl_json) = file_status_json("SDL3.dll", &app.join("SDL3.dll"), true);

    let (xess_ok, xess_json) =
        file_status_json(r"xess\libxess.dll", &app.join("xess").join("libxess.dll"), true);
    let (xess_fg_ok, xess_fg_json) = file_status_json(
        r"xess\libxess_fg.dll",
        &app.join("xess").join("libxess_fg.dll"),
        true,
    );
    let (xell_ok, xell_json) =
        file_status_json(r"xess\libxell.dll", &app.join("xess").join("libxell.dll"), true);

    let (fsr_loader_ok, fsr_loader_json) = file_status_json(
        r"fsr\amd_fidelityfx_loader_dx12.dll",
        &app.join("fsr").join("amd_fidelityfx_loader_dx12.dll"),
        false,
    );
    let (fsr_up_ok, fsr_up_json) = file_status_json(
        r"fsr\amd_fidelityfx_upscaler_dx12.dll",
        &app.join("fsr").join("amd_fidelityfx_upscaler_dx12.dll"),
        false,
    );
    let (fsr_fg_ok, fsr_fg_json) = file_status_json(
        r"fsr\amd_fidelityfx_framegeneration_dx12.dll",
        &app.join("fsr").join("amd_fidelityfx_framegeneration_dx12.dll"),
        false,
    );

    let dxc_all = dxil_ok && dxc_ok;
    let xess_all = xess_ok && xess_fg_ok && xell_ok;
    let fsr_all = fsr_loader_ok && fsr_up_ok && fsr_fg_ok;
    let ready = sr_ok && ag_core_ok && dxc_all && sdl_ok && xess_all;

    let game_exe = read_game_exe(layout).unwrap_or_default();
    let tdr_json = read_tdr_delay()
        .map(|v| v.to_string())
        .unwrap_or_else(|| "null".to_owned());

    let components = format!(
        "[\
        {{\"id\":\"shader_replace\",\"name\":\"Shader Replacements (Bundled)\",\"required\":true,\"ok\":{},\"detail\":\"{dxil_count} .dxil / {sr_total} files\",\"url\":\"\",\"can_auto_download\":false,\"files\":[]}},\
        {{\"id\":\"agility\",\"name\":\"DirectX 12 Agility SDK 1.620+\",\"required\":true,\"ok\":{},\"detail\":\"Microsoft.Direct3D.D3D12 1.620.2 (NuGet)\",\"url\":\"https://www.nuget.org/packages/Microsoft.Direct3D.D3D12\",\"can_auto_download\":true,\"files\":[{ag_core_json},{ag_layers_json}]}},\
        {{\"id\":\"dxc\",\"name\":\"DirectX Shader Compiler (DXC)\",\"required\":true,\"ok\":{},\"detail\":\"Microsoft DirectXShaderCompiler Releases\",\"url\":\"https://github.com/microsoft/DirectXShaderCompiler/releases/latest\",\"can_auto_download\":true,\"files\":[{dxil_json},{dxc_json}]}},\
        {{\"id\":\"sdl3\",\"name\":\"SDL3 Runtime\",\"required\":true,\"ok\":{},\"detail\":\"libsdl-org/SDL win32-x64 Release\",\"url\":\"https://github.com/libsdl-org/SDL/releases/latest\",\"can_auto_download\":true,\"files\":[{sdl_json}]}},\
        {{\"id\":\"xess\",\"name\":\"Intel XeSS SDK 3.0+\",\"required\":true,\"ok\":{},\"detail\":\"intel/xess Releases (XeSS + XeSS-FG + XeLL)\",\"url\":\"https://github.com/intel/xess/releases/latest\",\"can_auto_download\":true,\"files\":[{xess_json},{xess_fg_json},{xell_json}]}},\
        {{\"id\":\"fsr\",\"name\":\"AMD FidelityFX FSR (Optional)\",\"required\":false,\"ok\":{},\"detail\":\"Optional alternative to XeSS\",\"url\":\"https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/releases\",\"can_auto_download\":false,\"files\":[{fsr_loader_json},{fsr_up_json},{fsr_fg_json}]}}\
        ]",
        if sr_ok { "true" } else { "false" },
        if ag_core_ok { "true" } else { "false" },
        if dxc_all { "true" } else { "false" },
        if sdl_ok { "true" } else { "false" },
        if xess_all { "true" } else { "false" },
        if fsr_all { "true" } else { "false" },
    );

    format!(
        "{{\"app_dir\":\"{}\",\"root_dir\":\"{}\",\"exe_name\":\"{}\",\"game_exe\":\"{}\",\"tdr_delay\":{tdr_json},\"ready\":{},\"components\":{components}}}",
        json_escape(&layout.app_dir.display().to_string()),
        json_escape(&layout.root_dir.display().to_string()),
        json_escape(&layout.exe_name),
        json_escape(&game_exe),
        if ready { "true" } else { "false" },
    )
}

fn download_direct(url: &str, dest: &Path) -> Result<()> {
    let script = "$ErrorActionPreference='Stop'; \
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
        Invoke-WebRequest -Uri $env:ALCH_URL -OutFile $env:ALCH_DST -UseBasicParsing -Headers @{ 'User-Agent' = 'AlchemistVI' }";
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("ALCH_URL", url)
        .env("ALCH_DST", dest)
        .output()
        .context("launch powershell downloader")?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        anyhow::bail!("download failed: {}", stderr.trim());
    }
    Ok(())
}

fn download_github_release_zip(api_url: &str, pattern: &str, dest: &Path) -> Result<()> {
    let script = "$ErrorActionPreference='Stop'; \
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
        $headers = @{ 'User-Agent' = 'AlchemistVI'; 'Accept' = 'application/vnd.github+json' }; \
        $rel = Invoke-RestMethod -Uri $env:ALCH_API -Headers $headers -UseBasicParsing; \
        $asset = $rel.assets | Where-Object { $_.name -match $env:ALCH_PAT } | Select-Object -First 1; \
        if (-not $asset) { $asset = $rel.assets | Where-Object { $_.name -like '*.zip' } | Select-Object -First 1 }; \
        if (-not $asset) { throw 'No matching .zip asset found in latest release.' }; \
        Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $env:ALCH_DST -UseBasicParsing -Headers @{ 'User-Agent' = 'AlchemistVI' }";
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("ALCH_API", api_url)
        .env("ALCH_PAT", pattern)
        .env("ALCH_DST", dest)
        .output()
        .context("launch powershell github release downloader")?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        anyhow::bail!("GitHub download failed: {}", stderr.trim());
    }
    Ok(())
}

fn download_one(id: &str, layout: &Layout) -> ImportReport {
    let mut report = ImportReport::default();
    let temp = match make_temp_dir(&format!("dl-{id}")) {
        Ok(d) => d,
        Err(e) => {
            report.errors.push(format!("{id}: {e}"));
            return report;
        }
    };
    let archive = temp.join(if id == "agility" {
        "package.nupkg"
    } else {
        "package.zip"
    });
    let res = match id {
        "agility" => download_direct(AGILITY_NUPKG_URL, &archive),
        "dxc" => download_github_release_zip(DXC_RELEASES_API, r"^dxc_.*\.zip$", &archive),
        "sdl3" => {
            download_github_release_zip(SDL3_RELEASES_API, r"^SDL3-.*-win32-x64\.zip$", &archive)
        }
        "xess" => download_github_release_zip(XESS_RELEASES_API, r"^XeSS_SDK_.*\.zip$", &archive),
        other => Err(anyhow::anyhow!("auto-download not supported for '{other}'")),
    };
    match res {
        Ok(()) => report.merge(import_from_path(&archive, layout)),
        Err(e) => report.errors.push(format!("{id}: {e}")),
    }
    let _ = std::fs::remove_dir_all(&temp);
    report
}

fn auto_download(component: &str, layout: &Layout) -> (bool, String, ImportReport) {
    let mut combined = ImportReport::default();
    let targets: Vec<&str> = match component {
        "agility" | "dxc" | "sdl3" | "xess" => vec![component],
        "all" => ["agility", "dxc", "sdl3", "xess"]
            .into_iter()
            .filter(|id| component_missing_required(id, layout))
            .collect(),
        _ => {
            return (
                false,
                format!("Unknown component: {component}"),
                combined,
            );
        }
    };
    if targets.is_empty() {
        return (true, "All required runtime files are already installed.".to_owned(), combined);
    }
    for id in &targets {
        combined.merge(download_one(id, layout));
    }
    let ok = combined.errors.is_empty();
    let msg = if ok {
        format!(
            "Downloaded {} component(s); imported {} DLL(s).",
            targets.len(),
            combined.imported.len()
        )
    } else {
        format!(
            "Finished with {} error(s); imported {} DLL(s).",
            combined.errors.len(),
            combined.imported.len()
        )
    };
    (ok, msg, combined)
}

fn pick_folder_dialog() -> Result<Option<PathBuf>> {
    let script = "Add-Type -AssemblyName System.Windows.Forms; \
        $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
        $d.Description = 'Select a folder containing runtime DLLs or SDK zips'; \
        $d.ShowNewFolderButton = $false; \
        if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $d.SelectedPath }";
    let out = Command::new("powershell.exe")
        .args(["-STA", "-NoProfile", "-Command", script])
        .output()
        .context("open folder dialog")?;
    let line = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    Ok((!line.is_empty()).then(|| PathBuf::from(line)))
}

fn pick_files_dialog(filter: &str, multi: bool, title: &str) -> Result<Vec<PathBuf>> {
    let multi_str = if multi { "$true" } else { "$false" };
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; \
        $d = New-Object System.Windows.Forms.OpenFileDialog; \
        $d.Title = $env:ALCH_TITLE; \
        $d.Filter = $env:ALCH_FILTER; \
        $d.Multiselect = {multi_str}; \
        if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ \
            foreach ($f in $d.FileNames) {{ Write-Output $f }} \
        }}"
    );
    let out = Command::new("powershell.exe")
        .args(["-STA", "-NoProfile", "-Command", &script])
        .env("ALCH_TITLE", title)
        .env("ALCH_FILTER", filter)
        .output()
        .context("open file dialog")?;
    let paths = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(PathBuf::from)
        .collect();
    Ok(paths)
}

fn open_in_browser(url: &str) {
    let _ = Command::new("cmd.exe")
        .args(["/C", "start", "", url])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn generate_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seed = format!(
        "{}-{}-{nanos}-{}",
        std::process::id(),
        TEMP_SEQ.fetch_add(1, Ordering::Relaxed),
        std::env::var("USERNAME").unwrap_or_default()
    );
    let hash = blake3::hash(seed.as_bytes());
    let hex = hash.to_hex();
    hex[..32].to_owned()
}

pub(crate) fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn push_json_string_array(out: &mut String, items: &[String]) {
    out.push('[');
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('"');
        out.push_str(&json_escape(item));
        out.push('"');
    }
    out.push(']');
}

fn parse_query(query: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        map.insert(percent_decode(k), percent_decode(v));
    }
    map
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let (Some(h), Some(l)) = (from_hex(bytes[i + 1]), from_hex(bytes[i + 2])) {
                    out.push((h << 4) | l);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn from_hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn sanitize_upload_filename(raw: &str) -> Option<String> {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw).trim();
    if base.is_empty() || base == "." || base == ".." {
        return None;
    }
    let clean: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
        .collect();
    if clean.is_empty() {
        return None;
    }
    let lower = clean.to_ascii_lowercase();
    if !(lower.ends_with(".dll") || lower.ends_with(".zip") || lower.ends_with(".nupkg")) {
        return None;
    }
    Some(clean)
}

fn write_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn write_json(stream: &mut TcpStream, status: &str, json: &str) {
    write_response(stream, status, "application/json; charset=utf-8", json.as_bytes());
}

fn read_http_request(stream: &mut TcpStream) -> Result<(String, String, HashMap<String, String>, Vec<u8>)> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut req_line = String::new();
    let n = reader.read_line(&mut req_line)?;
    if n == 0 {
        anyhow::bail!("empty request");
    }
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_owned();
    let target = parts.next().unwrap_or("/").to_owned();

    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        let bytes = reader.read_line(&mut line)?;
        if bytes == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }

    let content_len = headers
        .get("content-length")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    let max_len = if target.starts_with("/api/upload") {
        MAX_UPLOAD_BYTES
    } else {
        MAX_API_BODY_BYTES
    };
    if content_len > max_len {
        anyhow::bail!("request body too large ({content_len} > {max_len})");
    }
    let mut body = vec![0u8; content_len];
    if content_len > 0 {
        reader.read_exact(&mut body)?;
    }
    Ok((method, target, headers, body))
}

fn handle_client(
    mut stream: TcpStream,
    layout: &Layout,
    token: &str,
    shutdown: &AtomicBool,
    bound_addr: SocketAddr,
) {
    let (method, target, headers, body) = match read_http_request(&mut stream) {
        Ok(r) => r,
        Err(e) => {
            write_json(
                &mut stream,
                "400 Bad Request",
                &format!("{{\"ok\":false,\"message\":\"{}\"}}", json_escape(&e.to_string())),
            );
            return;
        }
    };

    let (path, query_str) = target.split_once('?').unwrap_or((&target, ""));
    let query = parse_query(query_str);
    let header_token = headers.get("x-alchemist-token").map(String::as_str);
    let query_token = query.get("token").map(String::as_str);
    let authorized = header_token == Some(token) || query_token == Some(token);

    match (method.as_str(), path) {
        ("GET", "/") | ("GET", "/index.html") => {
            write_response(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                LAUNCHER_HTML.as_bytes(),
            );
        }
        ("GET", "/api/status") => {
            if !authorized {
                write_json(&mut stream, "403 Forbidden", "{\"ok\":false,\"message\":\"Invalid session token.\"}");
                return;
            }
            let json = build_status_json(layout);
            write_json(&mut stream, "200 OK", &json);
        }
        ("POST", "/api/download") => {
            if header_token != Some(token) {
                write_json(&mut stream, "403 Forbidden", "{\"ok\":false,\"message\":\"Invalid session token.\"}");
                return;
            }
            let component = query.get("component").map(String::as_str).unwrap_or("all");
            let (ok, msg, report) = auto_download(component, layout);
            write_json(&mut stream, "200 OK", &report.to_json(ok, &msg));
        }
        ("POST", "/api/pick-folder") => {
            if header_token != Some(token) {
                write_json(&mut stream, "403 Forbidden", "{\"ok\":false,\"message\":\"Invalid session token.\"}");
                return;
            }
            match pick_folder_dialog() {
                Ok(Some(dir)) => {
                    let report = import_from_path(&dir, layout);
                    let ok = report.errors.is_empty();
                    let msg = if report.imported.is_empty() && report.errors.is_empty() {
                        format!("No matching x64 runtime DLLs found in {}.", dir.display())
                    } else {
                        format!(
                            "Imported {} DLL(s) from {}.",
                            report.imported.len(),
                            dir.display()
                        )
                    };
                    write_json(&mut stream, "200 OK", &report.to_json(ok, &msg));
                }
                Ok(None) => write_json(
                    &mut stream,
                    "200 OK",
                    "{\"ok\":true,\"message\":\"Folder selection cancelled.\",\"imported\":[],\"skipped_non_x64\":[],\"errors\":[]}",
                ),
                Err(e) => write_json(
                    &mut stream,
                    "500 Internal Server Error",
                    &format!("{{\"ok\":false,\"message\":\"{}\"}}", json_escape(&e.to_string())),
                ),
            }
        }
        ("POST", "/api/pick-files") => {
            if header_token != Some(token) {
                write_json(&mut stream, "403 Forbidden", "{\"ok\":false,\"message\":\"Invalid session token.\"}");
                return;
            }
            match pick_files_dialog(
                "DLLs & Archives (*.dll;*.zip;*.nupkg)|*.dll;*.zip;*.nupkg|All Files (*.*)|*.*",
                true,
                "Select runtime DLLs, SDK zips, or Agility SDK .nupkg",
            ) {
                Ok(files) if !files.is_empty() => {
                    let mut combined = ImportReport::default();
                    for f in &files {
                        combined.merge(import_from_path(f, layout));
                    }
                    let ok = combined.errors.is_empty();
                    let msg = format!(
                        "Processed {} file(s); imported {} DLL(s).",
                        files.len(),
                        combined.imported.len()
                    );
                    write_json(&mut stream, "200 OK", &combined.to_json(ok, &msg));
                }
                Ok(_) => write_json(
                    &mut stream,
                    "200 OK",
                    "{\"ok\":true,\"message\":\"File selection cancelled.\",\"imported\":[],\"skipped_non_x64\":[],\"errors\":[]}",
                ),
                Err(e) => write_json(
                    &mut stream,
                    "500 Internal Server Error",
                    &format!("{{\"ok\":false,\"message\":\"{}\"}}", json_escape(&e.to_string())),
                ),
            }
        }
        ("POST", "/api/upload") => {
            if header_token != Some(token) {
                write_json(&mut stream, "403 Forbidden", "{\"ok\":false,\"message\":\"Invalid session token.\"}");
                return;
            }
            let Some(filename) = query
                .get("filename")
                .and_then(|f| sanitize_upload_filename(f))
            else {
                write_json(
                    &mut stream,
                    "400 Bad Request",
                    "{\"ok\":false,\"message\":\"Unsupported filename (use .dll, .zip, or .nupkg).\"}",
                );
                return;
            };
            let temp = match make_temp_dir("upload") {
                Ok(d) => d,
                Err(e) => {
                    write_json(
                        &mut stream,
                        "500 Internal Server Error",
                        &format!("{{\"ok\":false,\"message\":\"{}\"}}", json_escape(&e.to_string())),
                    );
                    return;
                }
            };
            let staged = temp.join(&filename);
            if let Err(e) = std::fs::write(&staged, &body) {
                let _ = std::fs::remove_dir_all(&temp);
                write_json(
                    &mut stream,
                    "500 Internal Server Error",
                    &format!("{{\"ok\":false,\"message\":\"{}\"}}", json_escape(&e.to_string())),
                );
                return;
            }
            let report = import_from_path(&staged, layout);
            let _ = std::fs::remove_dir_all(&temp);
            let ok = report.errors.is_empty();
            let msg = if !report.imported.is_empty() {
                format!("Imported {} DLL(s) from {filename}.", report.imported.len())
            } else if !report.skipped_non_x64.is_empty() {
                format!("Skipped non-x64 file(s) from {filename}.")
            } else if !report.errors.is_empty() {
                format!("Failed to import {filename}.")
            } else {
                format!("No matching runtime DLLs found in {filename}.")
            };
            write_json(&mut stream, "200 OK", &report.to_json(ok, &msg));
        }
        ("POST", "/api/pick-game") => {
            if header_token != Some(token) {
                write_json(&mut stream, "403 Forbidden", "{\"ok\":false,\"message\":\"Invalid session token.\"}");
                return;
            }
            match pick_files_dialog(
                "Game Executable (*.exe)|*.exe",
                false,
                "Select game_scarlett_master.exe",
            ) {
                Ok(files) if !files.is_empty() => {
                    let chosen = &files[0];
                    match save_game_exe(layout, chosen) {
                        Ok(()) => write_json(
                            &mut stream,
                            "200 OK",
                            &format!(
                                "{{\"ok\":true,\"game_exe\":\"{}\",\"message\":\"Saved game executable.\"}}",
                                json_escape(&chosen.display().to_string())
                            ),
                        ),
                        Err(e) => write_json(
                            &mut stream,
                            "500 Internal Server Error",
                            &format!("{{\"ok\":false,\"message\":\"{}\"}}", json_escape(&e.to_string())),
                        ),
                    }
                }
                Ok(_) => write_json(
                    &mut stream,
                    "200 OK",
                    "{\"ok\":true,\"message\":\"Cancelled.\"}",
                ),
                Err(e) => write_json(
                    &mut stream,
                    "500 Internal Server Error",
                    &format!("{{\"ok\":false,\"message\":\"{}\"}}", json_escape(&e.to_string())),
                ),
            }
        }
        ("POST", "/api/set-game") => {
            if header_token != Some(token) {
                write_json(&mut stream, "403 Forbidden", "{\"ok\":false,\"message\":\"Invalid session token.\"}");
                return;
            }
            let text = String::from_utf8_lossy(&body).trim().trim_matches('"').to_owned();
            let path = PathBuf::from(&text);
            let is_exe = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
            if !is_exe || !path.is_file() {
                write_json(
                    &mut stream,
                    "400 Bad Request",
                    "{\"ok\":false,\"message\":\"Path must point to an existing .exe file.\"}",
                );
                return;
            }
            match save_game_exe(layout, &path) {
                Ok(()) => write_json(
                    &mut stream,
                    "200 OK",
                    &format!(
                        "{{\"ok\":true,\"game_exe\":\"{}\",\"message\":\"Saved game executable.\"}}",
                        json_escape(&text)
                    ),
                ),
                Err(e) => write_json(
                    &mut stream,
                    "500 Internal Server Error",
                    &format!("{{\"ok\":false,\"message\":\"{}\"}}", json_escape(&e.to_string())),
                ),
            }
        }
        ("POST", "/api/open-folder") => {
            if header_token != Some(token) {
                write_json(&mut stream, "403 Forbidden", "{\"ok\":false,\"message\":\"Invalid session token.\"}");
                return;
            }
            let _ = Command::new("explorer.exe").arg(&layout.app_dir).spawn();
            write_json(&mut stream, "200 OK", "{\"ok\":true,\"message\":\"Opened app folder.\"}");
        }
        ("POST", "/api/fix-tdr") => {
            if header_token != Some(token) {
                write_json(&mut stream, "403 Forbidden", "{\"ok\":false,\"message\":\"Invalid session token.\"}");
                return;
            }
            let res = Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-Command",
                    "Start-Process -FilePath $env:ALCH_EXE -ArgumentList 'tdr','--delay','10' -Verb RunAs",
                ])
                .env("ALCH_EXE", &layout.exe_path)
                .spawn();
            match res {
                Ok(_) => write_json(
                    &mut stream,
                    "200 OK",
                    "{\"ok\":true,\"message\":\"Requested Administrator prompt to set TdrDelay=10. Reboot once after applying.\"}",
                ),
                Err(e) => write_json(
                    &mut stream,
                    "500 Internal Server Error",
                    &format!("{{\"ok\":false,\"message\":\"{}\"}}", json_escape(&e.to_string())),
                ),
            }
        }
        ("POST", "/api/launch") => {
            if header_token != Some(token) {
                write_json(&mut stream, "403 Forbidden", "{\"ok\":false,\"message\":\"Invalid session token.\"}");
                return;
            }
            let body_str = String::from_utf8_lossy(&body);
            let mut params = parse_query(&body_str);
            for (k, v) in query {
                params.entry(k).or_insert(v);
            }
            let mut flags: Vec<String> = Vec::new();
            if let Some(scale) = params.get("scale").map(String::as_str)
                && matches!(
                    scale,
                    "native" | "ultra-quality" | "quality" | "balanced" | "performance" | "ultra-performance"
                )
            {
                flags.push("--scale".to_owned());
                flags.push(scale.to_owned());
            }
            if let Some(fg) = params.get("fg").map(String::as_str) {
                match fg {
                    "off" => flags.push("--no-fg".to_owned()),
                    "2x" | "3x" | "4x" => {
                        flags.push("--fg".to_owned());
                        flags.push(fg.to_owned());
                    }
                    _ => {}
                }
            }
            if let Some(mode) = params.get("mode").map(String::as_str) {
                match mode {
                    "nort" => flags.push("--no-rt".to_owned()),
                    "litert" => flags.push("--lite-rt".to_owned()),
                    _ => {}
                }
            }
            if params.get("profile").map(String::as_str) == Some("1") {
                flags.push("--profile".to_owned());
            }
            if params.get("dred").map(String::as_str) == Some("1") {
                flags.push("--dred".to_owned());
            }

            let launcher_cmd = layout.root_dir.join("run-a750-seeo.cmd");
            if !launcher_cmd.is_file() {
                write_json(
                    &mut stream,
                    "400 Bad Request",
                    "{\"ok\":false,\"message\":\"run-a750-seeo.cmd not found in app folder.\"}",
                );
                return;
            }
            let mut cmd = Command::new("cmd.exe");
            cmd.args(["/C", "start", "AlchemistVI"]).arg(&launcher_cmd);
            for f in &flags {
                cmd.arg(f);
            }
            match cmd.current_dir(&layout.root_dir).spawn() {
                Ok(_) => write_json(
                    &mut stream,
                    "200 OK",
                    &format!(
                        "{{\"ok\":true,\"message\":\"Launched AlchemistVI ({}).\"}}",
                        json_escape(&flags.join(" "))
                    ),
                ),
                Err(e) => write_json(
                    &mut stream,
                    "500 Internal Server Error",
                    &format!("{{\"ok\":false,\"message\":\"{}\"}}", json_escape(&e.to_string())),
                ),
            }
        }
        ("POST", "/api/prebuild") => {
            if header_token != Some(token) {
                write_json(&mut stream, "403 Forbidden", "{\"ok\":false,\"message\":\"Invalid session token.\"}");
                return;
            }
            let prebuild_cmd = layout.root_dir.join("prebuild-a750-seeo.cmd");
            if !prebuild_cmd.is_file() {
                write_json(
                    &mut stream,
                    "400 Bad Request",
                    "{\"ok\":false,\"message\":\"prebuild-a750-seeo.cmd not found in app folder.\"}",
                );
                return;
            }
            match Command::new("cmd.exe")
                .args(["/C", "start", "AlchemistVI Shader Prebuild"])
                .arg(&prebuild_cmd)
                .current_dir(&layout.root_dir)
                .spawn()
            {
                Ok(_) => write_json(
                    &mut stream,
                    "200 OK",
                    "{\"ok\":true,\"message\":\"Started shader prebuild window.\"}",
                ),
                Err(e) => write_json(
                    &mut stream,
                    "500 Internal Server Error",
                    &format!("{{\"ok\":false,\"message\":\"{}\"}}", json_escape(&e.to_string())),
                ),
            }
        }
        ("POST", "/api/quit") => {
            if header_token != Some(token) {
                write_json(&mut stream, "403 Forbidden", "{\"ok\":false,\"message\":\"Invalid session token.\"}");
                return;
            }
            shutdown.store(true, Ordering::SeqCst);
            write_json(&mut stream, "200 OK", "{\"ok\":true,\"message\":\"Launcher closed.\"}");
            // Wake the blocking `accept()` loop cleanly.
            let _ = TcpStream::connect(bound_addr);
        }
        _ => {
            write_json(&mut stream, "404 Not Found", "{\"ok\":false,\"message\":\"Not found.\"}");
        }
    }
}

pub fn run(port: u16, no_browser: bool) -> Result<()> {
    let layout = Arc::new(Layout::detect()?);
    let token = Arc::new(generate_token());
    let shutdown = Arc::new(AtomicBool::new(false));

    let listener = TcpListener::bind(("127.0.0.1", port))
        .with_context(|| format!("bind loopback port {port}"))?;
    let bound_addr = listener.local_addr()?;
    let url = format!("http://127.0.0.1:{}/?token={token}", bound_addr.port());

    let mut stdout = std::io::stdout().lock();
    let _ = writeln!(stdout, "AlchemistVI Setup & Launcher running at:");
    let _ = writeln!(stdout, "  {url}");
    let _ = writeln!(stdout, "App folder: {}", layout.app_dir.display());
    let _ = writeln!(stdout, "Close this window or click 'Quit Launcher' in the browser to exit.");
    let _ = stdout.flush();
    drop(stdout);

    if !no_browser {
        open_in_browser(&url);
    }

    for incoming in listener.incoming() {
        if shutdown.load(Ordering::SeqCst) {
            break;
        }
        let Ok(stream) = incoming else {
            continue;
        };
        if shutdown.load(Ordering::SeqCst) {
            break;
        }
        let layout = Arc::clone(&layout);
        let token = Arc::clone(&token);
        let shutdown = Arc::clone(&shutdown);
        thread::spawn(move || {
            handle_client(stream, &layout, &token, &shutdown, bound_addr);
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_pe(machine: u16) -> Vec<u8> {
        let mut buf = vec![0u8; 0x100];
        buf[0] = 0x4D;
        buf[1] = 0x5A;
        let pe_off: u32 = 0x80;
        buf[0x3C..0x40].copy_from_slice(&pe_off.to_le_bytes());
        buf[0x80..0x84].copy_from_slice(b"PE\0\0");
        buf[0x84..0x86].copy_from_slice(&machine.to_le_bytes());
        buf
    }

    #[test]
    fn pe_x64_detection_accepts_amd64_and_rejects_x86_and_garbage() {
        assert!(is_pe_x64(&synthetic_pe(0x8664)));
        assert!(!is_pe_x64(&synthetic_pe(0x014C)));
        assert!(!is_pe_x64(&synthetic_pe(0xAA64)));
        assert!(!is_pe_x64(b"not a pe file"));
        assert!(!is_pe_x64(&[]));
    }

    #[test]
    fn dll_routing_maps_known_files_and_rejects_unknown_and_traversal() {
        let layout = Layout::from_exe_path(PathBuf::from(r"C:\app\AlchemistVI.exe"));
        assert_eq!(
            route_dll("D3D12Core.dll", &layout),
            Some(vec![PathBuf::from(r"C:\app\D3D12\D3D12Core.dll")])
        );
        assert_eq!(
            route_dll("libxess_fg.dll", &layout),
            Some(vec![PathBuf::from(r"C:\app\xess\libxess_fg.dll")])
        );
        assert_eq!(
            route_dll("SDL3.dll", &layout),
            Some(vec![PathBuf::from(r"C:\app\SDL3.dll")])
        );
        assert_eq!(
            route_dll("dxil.dll", &layout),
            Some(vec![PathBuf::from(r"C:\app\dxil.dll")])
        );
        assert!(route_dll("unknown.dll", &layout).is_none());
        assert!(route_dll(r"..\SDL3.dll", &layout).is_none());
        assert!(route_dll("sub/SDL3.dll", &layout).is_none());
    }

    #[test]
    fn import_from_folder_copies_only_x64_known_dlls_into_subfolders() {
        let root = make_temp_dir("test-import").unwrap();
        let app = root.join("app");
        let src = root.join("src");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::create_dir_all(src.join("nested")).unwrap();

        std::fs::write(src.join("SDL3.dll"), synthetic_pe(0x8664)).unwrap();
        std::fs::write(src.join("nested").join("libxess.dll"), synthetic_pe(0x8664)).unwrap();
        std::fs::write(src.join("nested").join("dxil.dll"), synthetic_pe(0x014C)).unwrap(); // x86!
        std::fs::write(src.join("random.dll"), synthetic_pe(0x8664)).unwrap();

        let layout = Layout::from_exe_path(app.join("AlchemistVI.exe"));
        let report = import_from_path(&src, &layout);

        assert!(app.join("SDL3.dll").is_file());
        assert!(app.join("xess").join("libxess.dll").is_file());
        assert!(!app.join("dxil.dll").exists());
        assert!(!app.join("random.dll").exists());
        assert_eq!(report.imported.len(), 2);
        assert_eq!(report.skipped_non_x64.len(), 1);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn game_path_local_cmd_roundtrips_cleanly() {
        let root = make_temp_dir("test-game-path").unwrap();
        let layout = Layout::from_exe_path(root.join("AlchemistVI.exe"));
        let exe = PathBuf::from(r"D:\Games\Sample\game_scarlett_master.exe");
        save_game_exe(&layout, &exe).unwrap();
        assert_eq!(
            read_game_exe(&layout).as_deref(),
            Some(r"D:\Games\Sample\game_scarlett_master.exe")
        );
        let raw = std::fs::read_to_string(layout.game_path_file()).unwrap();
        assert!(raw.contains("\r\n"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn json_escape_handles_windows_backslashes_and_quotes() {
        assert_eq!(
            json_escape("C:\\a\\b\"c\n"),
            "C:\\\\a\\\\b\\\"c\\n"
        );
    }
}
