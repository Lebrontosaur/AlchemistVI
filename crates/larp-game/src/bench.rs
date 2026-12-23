//! The benchmark route runner (`LARP_BENCH_ROUTE=<file>`): moves a scripted camera along the
//! route's zones and measures the frame times. Without the variable nothing here runs.
//!
//! From battlemage-unified 0.7.0, less its screenshots, overlay and launcher parts. Reads a plain
//! zone list or a `kelvaroq-virage-tracks` file (`virage-reference.json`).

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Where the route is (`LARP_BENCH_ROUTE`) and where the report goes (`LARP_BENCH_OUT`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BenchConfig {
    pub route_path: PathBuf,
    pub out_path: Option<PathBuf>,
}

fn parse_optional_path(value: Option<&OsStr>) -> Option<PathBuf> {
    value
        .and_then(OsStr::to_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

/// The configuration, or `None` without a route.
pub fn parse_config(route: Option<&OsStr>, out_path: Option<&OsStr>) -> Option<BenchConfig> {
    Some(BenchConfig { route_path: parse_optional_path(route)?, out_path: parse_optional_path(out_path) })
}

/// [`parse_config`] of the environment.
pub fn config_from_env() -> Option<BenchConfig> {
    parse_config(
        std::env::var_os("LARP_BENCH_ROUTE").as_deref(),
        std::env::var_os("LARP_BENCH_OUT").as_deref(),
    )
}

/// Sanitizes a zone or route name for safe, deterministic filenames.
pub fn sanitize_filename_segment(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut prev_dash = false;
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() { "zone".to_owned() } else { out }
}

/// Converts Unix epoch seconds into `("YYYYMMDD-HHMMSS", "YYYY-MM-DDTHH:MM:SSZ")`.
pub fn utc_stamp_and_iso(secs: u64) -> (String, String) {
    let days = (secs / 86_400) as i64;
    let rem = (secs % 86_400) as u32;
    let hour = rem / 3_600;
    let min = (rem % 3_600) / 60;
    let sec = rem % 60;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    (
        format!("{year:04}{m:02}{d:02}-{hour:02}{min:02}{sec:02}"),
        format!("{year:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}Z"),
    )
}

/// Returns the current UTC `(compact_stamp, iso8601_utc)`.
pub fn utc_now_stamp_and_iso() -> (String, String) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    utc_stamp_and_iso(secs)
}

/// Resolves the output path for the structured benchmark JSON report.
///
/// If `out_env` is set and looks like a `.json` file (not an existing directory),
/// it is used verbatim; if it is a directory, the default filename is placed
/// inside it. Otherwise defaults to `<logs_dir>/bench-results/<stamp>-<shortsha>-<route>.json`.
pub fn resolve_report_path(
    out_env: Option<&Path>,
    logs_dir: &Path,
    stamp: &str,
    commit_sha: &str,
    route_name: &str,
) -> PathBuf {
    let short_sha: String = commit_sha
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(7)
        .collect();
    let short_sha = if short_sha.is_empty() { "unknown" } else { short_sha.as_str() };
    let fname = format!(
        "{stamp}-{short_sha}-{}.json",
        sanitize_filename_segment(route_name)
    );
    match out_env {
        Some(p) => {
            let is_json_file = !p.is_dir()
                && p.extension()
                    .and_then(OsStr::to_str)
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("json"));
            if is_json_file { p.to_path_buf() } else { p.join(fname) }
        }
        None => logs_dir.join("bench-results").join(fname),
    }
}

/// A parsed benchmark route consisting of sequential camera zones/flights.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub name: String,
    pub zones: Vec<Zone>,
}

/// One stationary or linear-flight measurement zone.
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub name: String,
    pub seconds: f64,
    pub settle_s: f64,
    pub start: [f32; 3],
    pub end: [f32; 3],
    pub rot: [f32; 3],
    pub hour: Option<i32>,
    pub hour_after_half: Option<i32>,
    pub weather: Option<u32>,
    pub weather_after_half: Option<u32>,
    pub step_ms: u32,
}

impl Zone {
    pub fn position_at(&self, t: f32) -> [f32; 3] {
        let u = t.clamp(0.0, 1.0);
        [
            self.start[0] + (self.end[0] - self.start[0]) * u,
            self.start[1] + (self.end[1] - self.start[1]) * u,
            self.start[2] + (self.end[2] - self.start[2]) * u,
        ]
    }
}

/// Summary frame-time statistics for one zone or an entire route.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameStats {
    pub samples: usize,
    pub avg_fps: f64,
    pub median_ms: f64,
    pub p99_ms: f64,
    pub low_1pct_fps: f64,
    pub min_ms: f64,
    pub max_ms: f64,
}

impl FrameStats {
    pub fn format_summary(&self, label: &str) -> String {
        format!(
            "bench: zone={label} samples={} avg_fps={:.2} low_1pct_fps={:.2} median_ms={:.3} p99_ms={:.3} min_ms={:.3} max_ms={:.3}",
            self.samples, self.avg_fps, self.low_1pct_fps, self.median_ms, self.p99_ms, self.min_ms, self.max_ms
        )
    }

    fn write_json(&self, out: &mut String, indent: &str) {
        use std::fmt::Write;
        let _ = writeln!(out, "{{");
        let _ = writeln!(out, "{indent}  \"samples\": {},", self.samples);
        let _ = writeln!(out, "{indent}  \"avg_fps\": {:.2},", self.avg_fps);
        let _ = writeln!(out, "{indent}  \"low_1pct_fps\": {:.2},", self.low_1pct_fps);
        let _ = writeln!(out, "{indent}  \"median_ms\": {:.3},", self.median_ms);
        let _ = writeln!(out, "{indent}  \"p99_ms\": {:.3},", self.p99_ms);
        let _ = writeln!(out, "{indent}  \"min_ms\": {:.3},", self.min_ms);
        let _ = writeln!(out, "{indent}  \"max_ms\": {:.3}", self.max_ms);
        let _ = write!(out, "{indent}}}");
    }
}

/// Per-zone benchmark statistics stored in [`BenchReport`].
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneReport {
    pub name: String,
    pub stats: FrameStats,
}

/// Runtime metadata attached when serializing a completed [`BenchReport`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportMeta {
    pub timestamp_utc: String,
    pub commit_sha: String,
    pub console_profile: String,
}

/// The report of a finished route, in the form (`schema_version` 1) Battlemage's launcher reads.
#[derive(Clone, Debug, PartialEq)]
pub struct BenchReport {
    pub schema_version: u32,
    pub timestamp_utc: String,
    pub commit_sha: String,
    pub route_name: String,
    pub console_profile: String,
    pub zones: Vec<ZoneReport>,
    pub total: Option<FrameStats>,
}

fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

impl BenchReport {
    /// Serializes this report as clean, deterministic UTF-8 JSON.
    pub fn to_json(&self) -> String {
        use std::fmt::Write;
        let mut out = String::with_capacity(512 + self.zones.len() * 192);
        let _ = writeln!(out, "{{");
        let _ = writeln!(out, "  \"schema_version\": {},", self.schema_version);
        out.push_str("  \"timestamp_utc\": ");
        push_json_str(&mut out, &self.timestamp_utc);
        out.push_str(",\n  \"commit_sha\": ");
        push_json_str(&mut out, &self.commit_sha);
        out.push_str(",\n  \"route_name\": ");
        push_json_str(&mut out, &self.route_name);
        out.push_str(",\n  \"console_profile\": ");
        push_json_str(&mut out, &self.console_profile);
        // The launcher's reader requires the field; this port takes no screenshots.
        out.push_str(",\n  \"shots_enabled\": false,\n");
        out.push_str("  \"zones\": [");
        for (i, z) in self.zones.iter().enumerate() {
            if i == 0 {
                out.push('\n');
            } else {
                out.push_str(",\n");
            }
            out.push_str("    {\n      \"name\": ");
            push_json_str(&mut out, &z.name);
            let _ = writeln!(out, ",");
            let _ = writeln!(out, "      \"samples\": {},", z.stats.samples);
            let _ = writeln!(out, "      \"avg_fps\": {:.2},", z.stats.avg_fps);
            let _ = writeln!(out, "      \"low_1pct_fps\": {:.2},", z.stats.low_1pct_fps);
            let _ = writeln!(out, "      \"median_ms\": {:.3},", z.stats.median_ms);
            let _ = writeln!(out, "      \"p99_ms\": {:.3},", z.stats.p99_ms);
            let _ = writeln!(out, "      \"min_ms\": {:.3},", z.stats.min_ms);
            let _ = writeln!(out, "      \"max_ms\": {:.3}", z.stats.max_ms);
            out.push_str("    }");
        }
        if !self.zones.is_empty() {
            out.push_str("\n  ");
        }
        out.push_str("],\n  \"total\": ");
        match &self.total {
            Some(total) => total.write_json(&mut out, "  "),
            None => out.push_str("null"),
        }
        out.push_str("\n}\n");
        out
    }
}

/// Atomically writes `contents` to `path` via a sibling temporary file + rename.
pub fn write_report_atomic(path: &Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create dir {}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, contents.as_bytes())
        .map_err(|e| format!("write temp {}: {e}", tmp.display()))?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("rename {} -> {}: {e}", tmp.display(), path.display()));
    }
    Ok(())
}

/// Computes `median_ms`, `p99_ms`, `low_1pct_fps`, and `avg_fps` from positive finite frame times.
pub fn compute_stats(frame_times_ms: &[f64]) -> Option<FrameStats> {
    let mut vals: Vec<f64> = frame_times_ms
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .collect();
    if vals.is_empty() {
        return None;
    }
    vals.sort_by(f64::total_cmp);
    let n = vals.len();
    let sum: f64 = vals.iter().sum();
    let avg_ms = sum / n as f64;
    let median_ms = if n % 2 == 1 {
        vals[n / 2]
    } else {
        0.5 * (vals[n / 2 - 1] + vals[n / 2])
    };
    let p99_idx = ((n as f64 * 0.99).ceil() as usize).clamp(1, n) - 1;
    let p99_ms = vals[p99_idx];
    let tail_n = ((n as f64 * 0.01).ceil() as usize).clamp(1, n);
    let tail_avg_ms = vals[n - tail_n..].iter().sum::<f64>() / tail_n as f64;
    Some(FrameStats {
        samples: n,
        avg_fps: 1000.0 / avg_ms,
        median_ms,
        p99_ms,
        low_1pct_fps: 1000.0 / tail_avg_ms,
        min_ms: vals[0],
        max_ms: vals[n - 1],
    })
}

/// Computes GTA/RAGE Euler rotation `[pitch_deg, 0.0, yaw_deg]` aiming from `start` to `end`.
///
/// Matches the game's heading convention (`0° = +Y`, `+90° = -X`, `-90° = +X`, `±180° = -Y`).
/// Returns `[0.0, 0.0, 0.0]` when `start` and `end` coincide.
pub fn heading_rot(start: [f32; 3], end: [f32; 3]) -> [f32; 3] {
    let dx = end[0] - start[0];
    let dy = end[1] - start[1];
    let dz = end[2] - start[2];
    let horiz = (dx * dx + dy * dy).sqrt();
    if horiz < 1e-4 && dz.abs() < 1e-4 {
        return [0.0, 0.0, 0.0];
    }
    let pitch = dz.atan2(horiz).to_degrees();
    let yaw = (-dx).atan2(dy).to_degrees();
    [pitch, 0.0, yaw]
}

/// What the runner needs of the game.
pub trait BenchHost {
    fn is_faded_in(&mut self) -> bool;
    fn setup_zone(&mut self, zone: &Zone, pos: [f32; 3]);
    fn set_camera(&mut self, pos: [f32; 3], rot: [f32; 3]);
    /// Lightweight per-tick camera health check (re-assert / recreate if overridden).
    fn maintain_camera(&mut self, _pos: [f32; 3], _rot: [f32; 3]) {}
    fn set_env(&mut self, hour: Option<i32>, weather: Option<u32>);
    fn release_camera(&mut self);
    fn log(&mut self, line: &str);
}

#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    WaitFadeIn,
    Settle { zone: usize, elapsed_s: f64 },
    Measure { zone: usize, elapsed_s: f64, half_switched: bool },
    Done,
}

/// Deterministic settle/hold/fly benchmark state machine.
pub struct BenchRunner {
    route: Route,
    phase: Phase,
    zone_samples_ms: Vec<f64>,
    all_samples_ms: Vec<f64>,
    completed_zones: Vec<ZoneReport>,
    step_accum_ms: f64,
}

impl BenchRunner {
    pub fn new(route: Route) -> Self {
        let phase = if route.zones.is_empty() { Phase::Done } else { Phase::WaitFadeIn };
        Self {
            route,
            phase,
            zone_samples_ms: Vec::new(),
            all_samples_ms: Vec::new(),
            completed_zones: Vec::new(),
            step_accum_ms: 0.0,
        }
    }

    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    pub fn is_done(&self) -> bool {
        matches!(self.phase, Phase::Done)
    }

    pub fn route_name(&self) -> &str {
        &self.route.name
    }

    /// Builds a structured [`BenchReport`] from the completed zones and total samples.
    pub fn build_report(&self, meta: ReportMeta) -> BenchReport {
        BenchReport {
            schema_version: 1,
            timestamp_utc: meta.timestamp_utc,
            commit_sha: meta.commit_sha,
            route_name: self.route.name.clone(),
            console_profile: meta.console_profile,
            zones: self.completed_zones.clone(),
            total: compute_stats(&self.all_samples_ms),
        }
    }

    /// Advances the runner by one frame (`dt_s` in seconds).
    pub fn tick(&mut self, dt_s: f64, host: &mut impl BenchHost) {
        let dt = if dt_s.is_finite() && dt_s > 0.0 { dt_s } else { 0.0 };
        match self.phase.clone() {
            Phase::Done => {}
            Phase::WaitFadeIn => {
                if host.is_faded_in() {
                    let zone = &self.route.zones[0];
                    host.setup_zone(zone, zone.start);
                    host.set_env(zone.hour, zone.weather);
                    host.set_camera(zone.start, zone.rot);
                    host.log(&format!("bench: route={} started zones={}", self.route.name, self.route.zones.len()));
                    self.step_accum_ms = 0.0;
                    self.phase = Phase::Settle { zone: 0, elapsed_s: 0.0 };
                }
            }
            Phase::Settle { zone: idx, elapsed_s } => {
                let zone = &self.route.zones[idx];
                host.maintain_camera(zone.start, zone.rot);
                let next_s = elapsed_s + dt;
                let settle_s = zone.settle_s.max(0.0);
                if next_s >= settle_s {
                    self.zone_samples_ms.clear();
                    self.step_accum_ms = 0.0;
                    self.phase = Phase::Measure {
                        zone: idx,
                        elapsed_s: 0.0,
                        half_switched: false,
                    };
                } else {
                    self.phase = Phase::Settle { zone: idx, elapsed_s: next_s };
                }
            }
            Phase::Measure { zone: idx, elapsed_s, mut half_switched } => {
                let zone = self.route.zones[idx].clone();
                if dt > 0.0 {
                    let ms = dt * 1000.0;
                    self.zone_samples_ms.push(ms);
                    self.all_samples_ms.push(ms);
                }
                let next_s = elapsed_s + dt;
                if !half_switched
                    && next_s >= zone.seconds * 0.5
                    && (zone.hour_after_half.is_some() || zone.weather_after_half.is_some())
                {
                    host.set_env(zone.hour_after_half.or(zone.hour), zone.weather_after_half.or(zone.weather));
                    half_switched = true;
                }
                let frac = if zone.seconds > 0.0 { (next_s / zone.seconds).clamp(0.0, 1.0) } else { 1.0 };
                let pos = zone.position_at(frac as f32);
                self.step_accum_ms += dt * 1000.0;
                if zone.step_ms == 0 || self.step_accum_ms >= zone.step_ms as f64 || next_s >= zone.seconds {
                    host.set_camera(pos, zone.rot);
                    self.step_accum_ms = 0.0;
                } else {
                    host.maintain_camera(pos, zone.rot);
                }
                if next_s >= zone.seconds {
                    if let Some(stats) = compute_stats(&self.zone_samples_ms) {
                        host.log(&stats.format_summary(&zone.name));
                        self.completed_zones.push(ZoneReport {
                            name: zone.name.clone(),
                            stats,
                        });
                    }
                    let next_idx = idx + 1;
                    if next_idx < self.route.zones.len() {
                        let next_zone = &self.route.zones[next_idx];
                        host.setup_zone(next_zone, next_zone.start);
                        host.set_env(next_zone.hour, next_zone.weather);
                        host.set_camera(next_zone.start, next_zone.rot);
                        self.step_accum_ms = 0.0;
                        self.phase = Phase::Settle { zone: next_idx, elapsed_s: 0.0 };
                    } else {
                        if let Some(total) = compute_stats(&self.all_samples_ms) {
                            host.log(&total.format_summary("TOTAL"));
                        }
                        host.release_camera();
                        host.log(&format!("bench: route={} finished", self.route.name));
                        self.phase = Phase::Done;
                    }
                } else {
                    self.phase = Phase::Measure { zone: idx, elapsed_s: next_s, half_switched };
                }
            }
        }
    }
}

/// Tracks which script thread runs most consistently across 60 distinct frames,
/// matching `larc-linux`'s single-tick-per-frame election rule.
#[derive(Clone, Debug, Default)]
pub struct ScriptElection {
    last_frame: Option<u32>,
    start_frame: Option<u32>,
    votes: BTreeMap<i32, (u32, u32)>,
    elected: Option<(i32, u32)>,
    serviced_frame: Option<u32>,
}

impl ScriptElection {
    pub fn admits(&mut self, frame: u32, thread_id: i32) -> bool {
        if self.last_frame.is_some_and(|last| frame < last || frame.saturating_sub(last) > 90)
            || self.elected.is_some_and(|(_, seen)| frame.saturating_sub(seen) > 90)
        {
            *self = Self::default();
        }
        self.last_frame = Some(frame);
        if thread_id <= 0 || self.serviced_frame == Some(frame) {
            return false;
        }
        if self.elected.is_none() {
            let start = *self.start_frame.get_or_insert(frame);
            if frame.saturating_sub(start) < 60 {
                let vote = self.votes.entry(thread_id).or_insert((0, frame));
                if vote.0 == 0 || vote.1 != frame {
                    *vote = (vote.0 + 1, frame);
                }
                return false;
            }
            let Some((&winner, &(_, last))) = self
                .votes
                .iter()
                .max_by_key(|&(id, (count, _))| (*count, std::cmp::Reverse(*id)))
            else {
                return false;
            };
            self.elected = Some((winner, last));
            self.votes.clear();
        }
        if self.elected.map(|e| e.0) != Some(thread_id) {
            return false;
        }
        self.elected = Some((thread_id, frame));
        self.serviced_frame = Some(frame);
        true
    }
}

/// Loads and parses a route JSON file from disk.
pub fn load_route_file(path: &Path) -> Result<Route, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_route_json(&text)
}

/// Parses either a simple zone/path route JSON or `kelvaroq-virage-tracks` v1 JSON.
pub fn parse_route_json(text: &str) -> Result<Route, String> {
    let root = Json::parse(text)?;
    let obj = root.as_obj().ok_or("route root must be a JSON object")?;
    if obj.get("format").and_then(Json::as_str) == Some("kelvaroq-virage-tracks") {
        let routes = obj.get("routes").and_then(Json::as_arr).ok_or("missing routes array")?;
        let first = routes.first().and_then(Json::as_obj).ok_or("routes array is empty")?;
        let name = first.get("name").and_then(Json::as_str).unwrap_or("virage-reference").to_owned();
        let zones_json = first.get("zones").and_then(Json::as_arr).ok_or("missing route.zones array")?;
        let mut zones = Vec::with_capacity(zones_json.len());
        for (i, z) in zones_json.iter().enumerate() {
            let zo = z.as_obj().ok_or_else(|| format!("zone[{i}] must be an object"))?;
            let settings = zo.get("settings").and_then(Json::as_obj);
            let sget = |k: &str| settings.and_then(|s| s.get(k)).and_then(Json::as_str);
            let start = sget("FLIGHT_START")
                .ok_or_else(|| format!("zone[{i}] missing FLIGHT_START"))
                .and_then(parse_vec3_str)?;
            let end = sget("FLIGHT_END").map(parse_vec3_str).transpose()?.unwrap_or(start);
            let seconds = zo
                .get("seconds")
                .and_then(Json::as_f64)
                .or_else(|| sget("SCENARIO_SECONDS").and_then(|s| s.parse().ok()))
                .ok_or_else(|| format!("zone[{i}] missing seconds"))?;
            zones.push(Zone {
                name: zo.get("part").and_then(Json::as_str).unwrap_or("zone").to_owned(),
                seconds,
                settle_s: 2.0,
                start,
                end,
                rot: heading_rot(start, end),
                hour: sget("FLIGHT_HOUR").and_then(|s| s.parse().ok()),
                hour_after_half: sget("FLIGHT_HOUR_AFTER_HALF").and_then(|s| s.parse().ok()),
                weather: sget("FLIGHT_WEATHER").and_then(|s| s.parse().ok()),
                weather_after_half: sget("FLIGHT_WEATHER_AFTER_HALF").and_then(|s| s.parse().ok()),
                step_ms: sget("FLIGHT_STEP_MS").and_then(|s| s.parse().ok()).unwrap_or(50),
            });
        }
        return Ok(Route { name, zones });
    }

    let name = obj.get("name").and_then(Json::as_str).unwrap_or("custom").to_owned();
    let default_settle = obj.get("settle_s").and_then(Json::as_f64).unwrap_or(2.0);
    let zones_json = obj.get("zones").and_then(Json::as_arr).ok_or("missing zones array")?;
    let mut zones = Vec::with_capacity(zones_json.len());
    for (i, z) in zones_json.iter().enumerate() {
        let zo = z.as_obj().ok_or_else(|| format!("zone[{i}] must be an object"))?;
        let start = parse_vec3_json(zo.get("start").ok_or_else(|| format!("zone[{i}] missing start"))?)?;
        let end = zo.get("end").map(parse_vec3_json).transpose()?.unwrap_or(start);
        let rot = zo.get("rot").map(parse_vec3_json).transpose()?.unwrap_or([0.0, 0.0, 0.0]);
        let seconds = zo.get("seconds").and_then(Json::as_f64).ok_or_else(|| format!("zone[{i}] missing seconds"))?;
        zones.push(Zone {
            name: zo.get("name").and_then(Json::as_str).unwrap_or("zone").to_owned(),
            seconds,
            settle_s: zo.get("settle_s").and_then(Json::as_f64).unwrap_or(default_settle),
            start,
            end,
            rot,
            hour: zo.get("hour").and_then(Json::as_f64).map(|v| v as i32),
            hour_after_half: zo.get("hour_after_half").and_then(Json::as_f64).map(|v| v as i32),
            weather: zo.get("weather").and_then(Json::as_f64).map(|v| v as u32),
            weather_after_half: zo.get("weather_after_half").and_then(Json::as_f64).map(|v| v as u32),
            step_ms: zo.get("step_ms").and_then(Json::as_f64).map_or(50, |v| v.max(0.0) as u32),
        });
    }
    Ok(Route { name, zones })
}

fn parse_vec3_str(s: &str) -> Result<[f32; 3], String> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() != 3 {
        return Err(format!("expected 3 floats in {s:?}"));
    }
    Ok([
        parts[0].parse::<f32>().map_err(|e| format!("{s:?}: {e}"))?,
        parts[1].parse::<f32>().map_err(|e| format!("{s:?}: {e}"))?,
        parts[2].parse::<f32>().map_err(|e| format!("{s:?}: {e}"))?,
    ])
}

fn parse_vec3_json(v: &Json) -> Result<[f32; 3], String> {
    let arr = v.as_arr().ok_or("vec3 must be a 3-element array")?;
    if arr.len() != 3 {
        return Err("vec3 must have exactly 3 elements".to_owned());
    }
    let get = |idx: usize| arr[idx].as_f64().ok_or("vec3 element must be a number").map(|n| n as f32);
    Ok([get(0)?, get(1)?, get(2)?])
}

#[derive(Debug)]
enum Json {
    Null,
    Bool,
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(BTreeMap<String, Json>),
}

impl Json {
    fn parse(input: &str) -> Result<Self, String> {
        let mut p = Parser { bytes: input.as_bytes(), pos: 0 };
        p.ws();
        let val = p.value()?;
        p.ws();
        if p.pos != p.bytes.len() {
            return Err(format!("trailing bytes at offset {}", p.pos));
        }
        Ok(val)
    }
    fn as_str(&self) -> Option<&str> {
        match self { Self::Str(s) => Some(s), _ => None }
    }
    fn as_f64(&self) -> Option<f64> {
        match self { Self::Num(n) => Some(*n), _ => None }
    }
    fn as_arr(&self) -> Option<&[Json]> {
        match self { Self::Arr(a) => Some(a), _ => None }
    }
    fn as_obj(&self) -> Option<&BTreeMap<String, Json>> {
        match self { Self::Obj(o) => Some(o), _ => None }
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn ws(&mut self) {
        while self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\r' | b'\n') {
            self.pos += 1;
        }
    }
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }
    fn expect(&mut self, b: u8) -> Result<(), String> {
        if self.peek() == Some(b) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!("expected '{}' at offset {}", b as char, self.pos))
        }
    }
    fn value(&mut self) -> Result<Json, String> {
        self.ws();
        match self.peek().ok_or("unexpected EOF")? {
            b'"' => self.string().map(Json::Str),
            b'[' => self.array(),
            b'{' => self.object(),
            b't' => self.lit(b"true", Json::Bool),
            b'f' => self.lit(b"false", Json::Bool),
            b'n' => self.lit(b"null", Json::Null),
            b'-' | b'0'..=b'9' => self.number(),
            c => Err(format!("unexpected byte 0x{c:02x} at offset {}", self.pos)),
        }
    }
    fn lit(&mut self, word: &[u8], val: Json) -> Result<Json, String> {
        if self.bytes[self.pos..].starts_with(word) {
            self.pos += word.len();
            Ok(val)
        } else {
            Err(format!("invalid literal at offset {}", self.pos))
        }
    }
    fn string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = Vec::new();
        while let Some(b) = self.peek() {
            self.pos += 1;
            match b {
                b'"' => return String::from_utf8(out).map_err(|e| e.to_string()),
                b'\\' => {
                    let esc = self.peek().ok_or("unterminated escape")?;
                    self.pos += 1;
                    match esc {
                        b'"' | b'\\' | b'/' => out.push(esc),
                        b'b' => out.push(0x08),
                        b'f' => out.push(0x0c),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            if self.pos + 4 > self.bytes.len() {
                                return Err("truncated \\u escape".to_owned());
                            }
                            let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4]).map_err(|e| e.to_string())?;
                            let code = u16::from_str_radix(hex, 16).map_err(|e| e.to_string())?;
                            self.pos += 4;
                            let ch = char::from_u32(code as u32).ok_or("invalid unicode escape")?;
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        _ => return Err(format!("invalid escape at offset {}", self.pos)),
                    }
                }
                _ => out.push(b),
            }
        }
        Err("unterminated string".to_owned())
    }
    fn number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while self.peek().is_some_and(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-')) {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|e| e.to_string())?;
        let n = s.parse::<f64>().map_err(|e| format!("invalid number {s:?}: {e}"))?;
        if !n.is_finite() {
            return Err(format!("non-finite number {s:?}"));
        }
        Ok(Json::Num(n))
    }
    fn array(&mut self) -> Result<Json, String> {
        self.expect(b'[')?;
        let mut out = Vec::new();
        self.ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Arr(out));
        }
        loop {
            out.push(self.value()?);
            self.ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Arr(out));
                }
                _ => return Err(format!("expected ',' or ']' at offset {}", self.pos)),
            }
        }
    }
    fn object(&mut self) -> Result<Json, String> {
        self.expect(b'{')?;
        let mut out = BTreeMap::new();
        self.ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Obj(out));
        }
        loop {
            self.ws();
            let k = self.string()?;
            self.ws();
            self.expect(b':')?;
            let v = self.value()?;
            out.insert(k, v);
            self.ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Obj(out));
                }
                _ => return Err(format!("expected ',' or '}}' at offset {}", self.pos)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_route_is_no_benchmark() {
        assert_eq!(parse_config(None, Some(OsStr::new("out.json"))), None);
        assert_eq!(parse_config(Some(OsStr::new("  ")), None), None);
        assert_eq!(
            parse_config(Some(OsStr::new("route.json")), Some(OsStr::new(" "))),
            Some(BenchConfig { route_path: "route.json".into(), out_path: None })
        );
    }

    #[test]
    fn report_is_json_with_every_zone_and_lands_in_one_piece() {
        let stats = compute_stats(&[10.0, 20.0, 15.0, 15.0]).expect("stats");
        let report = BenchReport {
            schema_version: 1,
            timestamp_utc: "2026-12-19T12:00:00Z".to_owned(),
            commit_sha: "d0ccde035729".to_owned(),
            route_name: "a \"quoted\" route".to_owned(),
            console_profile: "series-s".to_owned(),
            zones: vec![ZoneReport { name: "road".to_owned(), stats: stats.clone() }],
            total: Some(stats),
        };
        let json = report.to_json();
        let root = Json::parse(&json).expect("valid JSON");
        let root = root.as_obj().expect("object");
        assert_eq!(root["route_name"].as_str(), Some("a \"quoted\" route"));
        let zone = root["zones"].as_arr().expect("zones")[0].as_obj().expect("zone");
        assert_eq!(zone["samples"].as_f64(), Some(4.0));
        assert_eq!(root["total"].as_obj().expect("total")["median_ms"].as_f64(), Some(15.0));

        assert_eq!(utc_stamp_and_iso(0), ("19700101-000000".to_owned(), "1970-01-01T00:00:00Z".to_owned()));
        let dir = std::env::temp_dir().join(format!("larp-bench-report-test-{}", std::process::id()));
        let default = resolve_report_path(None, &dir, "20261219-120000", "d0ccde035729", "Coast Run");
        assert!(default.ends_with("bench-results/20261219-120000-d0ccde0-coast-run.json"));
        let file = dir.join("custom.json");
        assert_eq!(resolve_report_path(Some(&file), &dir, "s", "abc", "r"), file);
        write_report_atomic(&file, &json).expect("written");
        assert_eq!(std::fs::read_to_string(&file).expect("read back"), json);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_simple_and_virage_route_json() {
        let simple = r#"{
            "name": "smoke",
            "settle_s": 1.5,
            "zones": [
                {
                    "name": "downtown",
                    "seconds": 10,
                    "start": [-765.25, -810.5, 15.8],
                    "end": [-710.0, -515.5, 15.8],
                    "hour": 12,
                    "hour_after_half": 22,
                    "weather": 1632247697,
                    "step_ms": 50
                }
            ]
        }"#;
        let r = parse_route_json(simple).expect("simple route");
        assert_eq!(r.name, "smoke");
        assert_eq!(r.zones.len(), 1);
        assert_eq!(r.zones[0].settle_s, 1.5);
        assert_eq!(r.zones[0].hour_after_half, Some(22));
        assert_eq!(r.zones[0].weather, Some(1632247697));

        let virage = r#"{
            "format": "kelvaroq-virage-tracks",
            "version": 1,
            "routes": [{
                "name": "virage-reference",
                "zones": [{
                    "part": "island-road",
                    "seconds": 60,
                    "settings": {
                        "FLIGHT_START": "-6322.322 -6898.066 17.42",
                        "FLIGHT_END": "-6031.066 -6969.968 17.01",
                        "FLIGHT_HOUR": "12",
                        "FLIGHT_HOUR_AFTER_HALF": "22",
                        "FLIGHT_WEATHER": "1632247697",
                        "FLIGHT_WEATHER_AFTER_HALF": "0",
                        "FLIGHT_STEP_MS": "50"
                    }
                }]
            }]
        }"#;
        let vr = parse_route_json(virage).expect("virage route");
        assert_eq!(vr.name, "virage-reference");
        assert_eq!(vr.zones[0].name, "island-road");
        assert_eq!(vr.zones[0].seconds, 60.0);
        assert_eq!(vr.zones[0].start, [-6322.322, -6898.066, 17.42]);
        assert!((vr.zones[0].rot[0] - (-0.08)).abs() < 0.02, "pitch={}", vr.zones[0].rot[0]);
        assert_eq!(vr.zones[0].rot[1], 0.0);
        assert!((vr.zones[0].rot[2] - (-103.87)).abs() < 0.05, "yaw={}", vr.zones[0].rot[2]);
        assert_eq!(vr.zones[0].weather_after_half, Some(0));
        assert!(parse_route_json("{\"zones\": []}").is_ok());
        assert!(parse_route_json("{bad").is_err());
    }

    #[test]
    fn heading_rot_matches_rage_yaw_and_pitch_convention() {
        assert_eq!(heading_rot([1.0, 2.0, 3.0], [1.0, 2.0, 3.0]), [0.0, 0.0, 0.0]);
        assert!((heading_rot([0.0, 0.0, 0.0], [0.0, 10.0, 0.0])[2] - 0.0).abs() < 1e-4);
        assert!((heading_rot([0.0, 0.0, 0.0], [-10.0, 0.0, 0.0])[2] - 90.0).abs() < 1e-4);
        assert!((heading_rot([0.0, 0.0, 0.0], [10.0, 0.0, 0.0])[2] - (-90.0)).abs() < 1e-4);
        assert!((heading_rot([0.0, 0.0, 0.0], [0.0, -10.0, 0.0])[2].abs() - 180.0).abs() < 1e-4);
        // `virage-reference.json` fast-drive initial segment moves (+4.07, +49.82, 0).
        let fast = heading_rot([0.0, 0.0, 0.0], [4.07, 49.82, 0.0]);
        assert!((fast[2] - (-4.67)).abs() < 0.05, "fast yaw={}", fast[2]);
        let pitched = heading_rot([0.0, 0.0, 0.0], [0.0, 10.0, 10.0]);
        assert!((pitched[0] - 45.0).abs() < 1e-4);
    }

    #[test]
    fn runner_maintains_camera_every_tick_during_settle_and_throttled_measure() {
        struct MaintainHost {
            maintained: usize,
            set_calls: usize,
        }
        impl BenchHost for MaintainHost {
            fn is_faded_in(&mut self) -> bool { true }
            fn setup_zone(&mut self, _zone: &Zone, _pos: [f32; 3]) {}
            fn set_camera(&mut self, _pos: [f32; 3], _rot: [f32; 3]) { self.set_calls += 1; }
            fn maintain_camera(&mut self, _pos: [f32; 3], _rot: [f32; 3]) { self.maintained += 1; }
            fn set_env(&mut self, _hour: Option<i32>, _weather: Option<u32>) {}
            fn release_camera(&mut self) {}
            fn log(&mut self, _line: &str) {}
        }
        let route = Route {
            name: "maintain".to_owned(),
            zones: vec![Zone {
                name: "z0".to_owned(),
                seconds: 1.0,
                settle_s: 0.2,
                start: [0.0, 0.0, 0.0],
                end: [10.0, 0.0, 0.0],
                rot: [0.0, 0.0, -90.0],
                hour: None,
                hour_after_half: None,
                weather: None,
                weather_after_half: None,
                step_ms: 500,
            }],
        };
        let mut runner = BenchRunner::new(route);
        let mut host = MaintainHost { maintained: 0, set_calls: 0 };
        runner.tick(0.05, &mut host); // WaitFadeIn -> Settle (set_camera #1)
        runner.tick(0.10, &mut host); // Settle (maintain #1)
        runner.tick(0.15, &mut host); // Settle -> Measure (maintain #2)
        runner.tick(0.10, &mut host); // Measure throttled (maintain #3)
        assert_eq!(host.set_calls, 1);
        assert_eq!(host.maintained, 3);
    }

    #[test]
    fn computes_median_p99_and_low_1pct_stats() {
        let mut samples: Vec<f64> = (0..99).map(|_| 10.0).collect();
        samples.push(50.0);
        samples.push(f64::NAN);
        samples.push(-1.0);
        let s = compute_stats(&samples).expect("stats");
        assert_eq!(s.samples, 100);
        assert!((s.median_ms - 10.0).abs() < 1e-9);
        assert!((s.p99_ms - 10.0).abs() < 1e-9);
        assert!((s.low_1pct_fps - 20.0).abs() < 1e-9);
        assert!((s.max_ms - 50.0).abs() < 1e-9);
        assert!(compute_stats(&[0.0, f64::INFINITY]).is_none());
    }

    #[test]
    fn runner_settles_measures_switches_env_and_releases() {
        struct MockHost {
            faded: bool,
            envs: Vec<(Option<i32>, Option<u32>)>,
            logs: Vec<String>,
            released: bool,
            last_cam: [f32; 3],
        }
        impl BenchHost for MockHost {
            fn is_faded_in(&mut self) -> bool { self.faded }
            fn setup_zone(&mut self, _zone: &Zone, pos: [f32; 3]) { self.last_cam = pos; }
            fn set_camera(&mut self, pos: [f32; 3], _rot: [f32; 3]) { self.last_cam = pos; }
            fn set_env(&mut self, hour: Option<i32>, weather: Option<u32>) { self.envs.push((hour, weather)); }
            fn release_camera(&mut self) { self.released = true; }
            fn log(&mut self, line: &str) { self.logs.push(line.to_owned()); }
        }
        let route = Route {
            name: "test".to_owned(),
            zones: vec![Zone {
                name: "z0".to_owned(),
                seconds: 2.0,
                settle_s: 1.0,
                start: [0.0, 0.0, 0.0],
                end: [10.0, 0.0, 0.0],
                rot: [0.0, 0.0, 0.0],
                hour: Some(12),
                hour_after_half: Some(22),
                weather: Some(1),
                weather_after_half: Some(2),
                step_ms: 0,
            }],
        };
        let mut runner = BenchRunner::new(route);
        let mut host = MockHost { faded: false, envs: vec![], logs: vec![], released: false, last_cam: [0.0; 3] };
        runner.tick(0.5, &mut host);
        assert!(matches!(runner.phase(), Phase::WaitFadeIn));
        host.faded = true;
        runner.tick(0.5, &mut host); // enters Settle
        runner.tick(1.0, &mut host); // completes Settle -> Measure
        runner.tick(1.0, &mut host); // half-way -> env switch
        runner.tick(1.0, &mut host); // completes -> Done
        assert!(runner.is_done());
        assert!(host.released);
        assert_eq!(host.envs, vec![(Some(12), Some(1)), (Some(22), Some(2))]);
        assert!((host.last_cam[0] - 10.0).abs() < 1e-4);
        assert!(host.logs.iter().any(|l| l.contains("zone=z0 samples=2")));
    }
}
