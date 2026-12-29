use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::Emitter;

const GITHUB_REPO: &str = "dagijosi/glidefiles";
const USER_AGENT: &str = concat!("GlideFiles/", env!("CARGO_PKG_VERSION"));
const MAX_AUTO_RETRIES: u32 = 3;
const CHUNK_SIZE: usize = 512 * 1024; // 512 KB read buffer
const WRITER_BUF_SIZE: usize = 1024 * 1024; // 1 MB write buffer
const META_FLUSH_INTERVAL: Duration = Duration::from_secs(4);
const EMIT_INTERVAL: Duration = Duration::from_millis(150);
const PARALLEL_THRESHOLD: u64 = 4 * 1024 * 1024; // >= 4 MB uses segmented download
const PARALLEL_SEGMENTS: usize = 4;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateReleaseInfo {
    pub version: String,
    pub current_version: String,
    pub has_update: bool,
    pub asset_name: String,
    pub download_url: String,
    pub sha256_url: Option<String>,
    pub total_bytes: u64,
    pub release_notes: String,
    pub html_url: String,
    pub is_installer: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadMeta {
    pub version: String,
    pub asset_name: String,
    pub download_url: String,
    pub sha256_url: Option<String>,
    pub expected_sha256: Option<String>,
    pub total_bytes: u64,
    pub etag: Option<String>,
    pub downloaded_bytes: u64,
    pub is_installer: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateStatusSnapshot {
    /// "idle" | "checking" | "available" | "up_to_date" | "downloading" | "paused" | "verifying" | "ready" | "error"
    pub state: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_bps: u64,
    pub version: Option<String>,
    pub asset_name: Option<String>,
    pub message: Option<String>,
    pub error: Option<String>,
    pub installer_path: Option<String>,
    pub has_partial: bool,
    pub is_installer: bool,
}

impl Default for UpdateStatusSnapshot {
    fn default() -> Self {
        Self {
            state: "idle".to_string(),
            downloaded_bytes: 0,
            total_bytes: 0,
            speed_bps: 0,
            version: None,
            asset_name: None,
            message: None,
            error: None,
            installer_path: None,
            has_partial: false,
            is_installer: true,
        }
    }
}

#[derive(Clone)]
pub struct UpdaterManager {
    status: Arc<Mutex<UpdateStatusSnapshot>>,
    pause_flag: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
    running_flag: Arc<AtomicBool>,
    latest_release: Arc<Mutex<Option<UpdateReleaseInfo>>>,
    release_etag: Arc<Mutex<Option<String>>>,
    http_client: Arc<Mutex<Option<reqwest::blocking::Client>>>,
    app_handle: Arc<Mutex<Option<tauri::AppHandle>>>,
}

impl Default for UpdaterManager {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdaterManager {
    pub fn new() -> Self {
        let mut initial = UpdateStatusSnapshot::default();
        if let Some((meta, part_size)) = find_resumable_download() {
            initial.state = "paused".to_string();
            initial.version = Some(meta.version);
            initial.asset_name = Some(meta.asset_name);
            initial.downloaded_bytes = part_size;
            initial.total_bytes = meta.total_bytes;
            initial.has_partial = part_size > 0;
            initial.is_installer = meta.is_installer;
            initial.message = Some("Previous download paused. Resume to continue.".to_string());
        }
        Self {
            status: Arc::new(Mutex::new(initial)),
            pause_flag: Arc::new(AtomicBool::new(false)),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            running_flag: Arc::new(AtomicBool::new(false)),
            latest_release: Arc::new(Mutex::new(None)),
            release_etag: Arc::new(Mutex::new(None)),
            http_client: Arc::new(Mutex::new(None)),
            app_handle: Arc::new(Mutex::new(None)),
        }
    }

    pub fn set_app_handle(&self, handle: tauri::AppHandle) {
        if let Ok(mut guard) = self.app_handle.lock() {
            *guard = Some(handle);
        }
    }

    fn client(&self) -> Result<reqwest::blocking::Client, String> {
        if let Ok(mut guard) = self.http_client.lock() {
            if let Some(ref c) = *guard {
                return Ok(c.clone());
            }
            let c = build_client(Duration::from_secs(20))?;
            *guard = Some(c.clone());
            return Ok(c);
        }
        build_client(Duration::from_secs(20))
    }

    fn emit_current(&self) {
        emit_snapshot(&self.app_handle, &self.status);
    }

    pub fn get_status(&self) -> UpdateStatusSnapshot {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    pub fn check_for_updates(&self) -> Result<UpdateReleaseInfo, String> {
        if let Ok(mut s) = self.status.lock() {
            if !self.running_flag.load(Ordering::SeqCst) {
                s.state = "checking".to_string();
                s.error = None;
                s.message = Some("Checking GitHub releases…".to_string());
            }
        }
        self.emit_current();

        let client = self.client()?;
        let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
        let mut req = client
            .get(&url)
            .header("Accept", "application/vnd.github+json");

        if let Ok(etag_guard) = self.release_etag.lock() {
            if let Some(ref etag) = *etag_guard {
                req = req.header("If-None-Match", etag);
            }
        }

        let resp = req.send().map_err(|e| {
            let msg = format!("Could not reach GitHub: {e}");
            self.set_error(&msg);
            msg
        })?;

        // Respect HTTP 304 Not Modified to stay well under GitHub API rate limits.
        if resp.status().as_u16() == 304 {
            if let Ok(lr) = self.latest_release.lock() {
                if let Some(cached) = lr.clone() {
                    if let Ok(mut s) = self.status.lock() {
                        if !self.running_flag.load(Ordering::SeqCst) {
                            s.version = Some(cached.version.clone());
                            s.asset_name = Some(cached.asset_name.clone());
                            s.total_bytes = cached.total_bytes;
                            s.is_installer = cached.is_installer;
                            s.error = None;
                            if cached.has_update {
                                s.state = "available".to_string();
                                s.message = Some("Update ready to download.".to_string());
                            } else {
                                s.state = "up_to_date".to_string();
                                s.message = Some("You are on the latest version.".to_string());
                            }
                        }
                    }
                    self.emit_current();
                    return Ok(cached);
                }
            }
        }

        if resp.status().as_u16() == 404 {
            let info = UpdateReleaseInfo {
                version: env!("CARGO_PKG_VERSION").to_string(),
                current_version: env!("CARGO_PKG_VERSION").to_string(),
                has_update: false,
                asset_name: String::new(),
                download_url: String::new(),
                sha256_url: None,
                total_bytes: 0,
                release_notes:
                    "No published GitHub releases yet. You are on the latest local build."
                        .to_string(),
                html_url: format!("https://github.com/{GITHUB_REPO}/releases"),
                is_installer: true,
            };
            if let Ok(mut s) = self.status.lock() {
                s.state = "up_to_date".to_string();
                s.version = Some(info.version.clone());
                s.message = Some("No published releases found yet.".to_string());
                s.error = None;
            }
            self.emit_current();
            return Ok(info);
        }

        if !resp.status().is_success() {
            let msg = format!("GitHub returned HTTP {}", resp.status().as_u16());
            self.set_error(&msg);
            return Err(msg);
        }

        if let Some(etag) = resp
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string())
        {
            if let Ok(mut g) = self.release_etag.lock() {
                *g = Some(etag);
            }
        }

        let json: serde_json::Value = resp.json().map_err(|e| {
            let msg = format!("Invalid release response from GitHub: {e}");
            self.set_error(&msg);
            msg
        })?;

        let raw_tag = json["tag_name"].as_str().unwrap_or("0.0.0").trim();
        let remote_ver = raw_tag.trim_start_matches(['v', 'V']).to_string();
        let current_ver = env!("CARGO_PKG_VERSION").to_string();
        let has_update = is_newer_version(&remote_ver, &current_ver);
        let release_notes = json["body"].as_str().unwrap_or("").to_string();
        let html_url = json["html_url"]
            .as_str()
            .unwrap_or(&format!("https://github.com/{GITHUB_REPO}/releases"))
            .to_string();

        let assets = json["assets"].as_array().cloned().unwrap_or_default();
        let (asset_name, download_url, total_bytes, sha256_url, is_installer) =
            pick_best_asset(&assets).ok_or_else(|| {
                let msg =
                    "Latest GitHub release has no Windows installer or executable attached."
                        .to_string();
                self.set_error(&msg);
                msg
            })?;

        let info = UpdateReleaseInfo {
            version: remote_ver.clone(),
            current_version: current_ver,
            has_update,
            asset_name: asset_name.clone(),
            download_url,
            sha256_url,
            total_bytes,
            release_notes,
            html_url,
            is_installer,
        };

        if let Ok(mut lr) = self.latest_release.lock() {
            *lr = Some(info.clone());
        }

        if let Ok(mut s) = self.status.lock() {
            if !self.running_flag.load(Ordering::SeqCst) {
                s.version = Some(remote_ver);
                s.asset_name = Some(asset_name);
                s.total_bytes = total_bytes;
                s.is_installer = is_installer;
                s.error = None;
                if has_update {
                    s.state = "available".to_string();
                    s.message = Some("Update ready to download.".to_string());
                } else {
                    s.state = "up_to_date".to_string();
                    s.message = Some("You are on the latest version.".to_string());
                }
            }
        }
        self.emit_current();

        Ok(info)
    }

    pub fn start_or_resume(&self, release_override: Option<UpdateReleaseInfo>) -> Result<(), String> {
        if self
            .running_flag
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Ok(());
        }

        self.pause_flag.store(false, Ordering::SeqCst);
        self.cancel_flag.store(false, Ordering::SeqCst);

        let release = if let Some(r) = release_override {
            r
        } else if let Some(r) = self.latest_release.lock().ok().and_then(|g| g.clone()) {
            r
        } else if let Some((meta, _)) = find_resumable_download() {
            UpdateReleaseInfo {
                version: meta.version,
                current_version: env!("CARGO_PKG_VERSION").to_string(),
                has_update: true,
                asset_name: meta.asset_name,
                download_url: meta.download_url,
                sha256_url: meta.sha256_url,
                total_bytes: meta.total_bytes,
                release_notes: String::new(),
                html_url: format!("https://github.com/{GITHUB_REPO}/releases"),
                is_installer: meta.is_installer,
            }
        } else {
            self.running_flag.store(false, Ordering::SeqCst);
            return Err("No update release selected. Check for updates first.".to_string());
        };

        let client = match self.client() {
            Ok(c) => c,
            Err(e) => {
                self.running_flag.store(false, Ordering::SeqCst);
                self.set_error(&e);
                return Err(e);
            }
        };

        let status = Arc::clone(&self.status);
        let pause_flag = Arc::clone(&self.pause_flag);
        let cancel_flag = Arc::clone(&self.cancel_flag);
        let running_flag = Arc::clone(&self.running_flag);
        let app_handle = Arc::clone(&self.app_handle);

        thread::spawn(move || {
            run_download_worker(release, client, status, pause_flag, cancel_flag, app_handle);
            running_flag.store(false, Ordering::SeqCst);
        });

        Ok(())
    }

    pub fn pause(&self) {
        self.pause_flag.store(true, Ordering::SeqCst);
    }

    pub fn cancel_and_clear(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
        self.pause_flag.store(true, Ordering::SeqCst);
        if let Ok(dir) = updates_dir() {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.ends_with(".part") || name.ends_with(".meta.json") {
                        let _ = std::fs::remove_file(entry.path());
                    }
                }
            }
        }
        if let Ok(mut s) = self.status.lock() {
            *s = UpdateStatusSnapshot::default();
            s.message = Some("Download cancelled and partial file cleared.".to_string());
        }
        self.emit_current();
    }

    pub fn launch_installer(&self) -> Result<(), String> {
        let path = self
            .status
            .lock()
            .ok()
            .and_then(|s| s.installer_path.clone())
            .ok_or("No verified installer is ready to launch.")?;
        let pb = PathBuf::from(&path);
        if !pb.exists() {
            return Err("Downloaded installer file was not found.".to_string());
        }
        std::process::Command::new(&pb)
            .spawn()
            .map_err(|e| format!("Failed to start installer: {e}"))?;
        Ok(())
    }

    fn set_error(&self, msg: &str) {
        if let Ok(mut s) = self.status.lock() {
            s.state = "error".to_string();
            s.error = Some(msg.to_string());
            s.speed_bps = 0;
        }
        self.emit_current();
    }
}

fn emit_snapshot(
    app_handle: &Arc<Mutex<Option<tauri::AppHandle>>>,
    status: &Arc<Mutex<UpdateStatusSnapshot>>,
) {
    let snap = match status.lock() {
        Ok(s) => s.clone(),
        Err(_) => return,
    };
    if let Ok(guard) = app_handle.lock() {
        if let Some(ref app) = *guard {
            let _ = app.emit("update:status", snap);
        }
    }
}

fn build_client(connect_timeout: Duration) -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(connect_timeout)
        .pool_max_idle_per_host(8)
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))
}

fn updates_dir() -> Result<PathBuf, String> {
    let base = dirs::data_local_dir()
        .or_else(dirs::cache_dir)
        .ok_or("Could not resolve local data directory")?;
    let dir = base.join("GlideFiles").join("updates");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create updates folder: {e}"))?;
    Ok(dir)
}

fn safe_filename(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect()
}

fn meta_path_for(dir: &Path, asset_name: &str) -> PathBuf {
    dir.join(format!("{asset_name}.meta.json"))
}

fn part_path_for(dir: &Path, asset_name: &str) -> PathBuf {
    dir.join(format!("{asset_name}.part"))
}

fn find_resumable_download() -> Option<(DownloadMeta, u64)> {
    let dir = updates_dir().ok()?;
    let entries = std::fs::read_dir(&dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name()?.to_string_lossy().to_string();
        if !name.ends_with(".meta.json") {
            continue;
        }
        let raw = std::fs::read_to_string(&path).ok()?;
        let meta: DownloadMeta = serde_json::from_str(&raw).ok()?;
        let part_path = part_path_for(&dir, &meta.asset_name);
        let part_size = std::fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
        if part_size > 0 {
            return Some((meta, part_size));
        }
    }
    None
}

fn pick_best_asset(
    assets: &[serde_json::Value],
) -> Option<(String, String, u64, Option<String>, bool)> {
    let find_by = |predicate: &dyn Fn(&str) -> bool| {
        assets.iter().find(|a| {
            a["name"]
                .as_str()
                .map(|n| predicate(&n.to_ascii_lowercase()))
                .unwrap_or(false)
        })
    };

    let chosen = find_by(&|n| n.ends_with("-setup.exe") || n == "glidefiles-setup.exe")
        .or_else(|| find_by(&|n| n.ends_with(".exe") && n.contains("setup")))
        .or_else(|| find_by(&|n| n == "glidefiles.exe"))?;

    let name = chosen["name"].as_str()?.to_string();
    let url = chosen["browser_download_url"].as_str()?.to_string();
    let size = chosen["size"].as_u64().unwrap_or(0);
    let lower_name = name.to_ascii_lowercase();
    let is_installer = lower_name.contains("setup");

    let sha_name = format!("{lower_name}.sha256");
    let sha_url = assets
        .iter()
        .find(|a| {
            a["name"]
                .as_str()
                .map(|n| n.to_ascii_lowercase() == sha_name)
                .unwrap_or(false)
        })
        .and_then(|a| a["browser_download_url"].as_str())
        .map(|s| s.to_string());

    Some((name, url, size, sha_url, is_installer))
}

fn parse_version(v: &str) -> (u64, u64, u64) {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split(['.', '-', '+']);
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (major, minor, patch)
}

fn is_newer_version(remote: &str, current: &str) -> bool {
    parse_version(remote) > parse_version(current)
}

fn fetch_expected_sha256(client: &reqwest::blocking::Client, sha_url: &str) -> Option<String> {
    let resp = client.get(sha_url).send().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let text = resp.text().ok()?;
    let token = text.split_whitespace().next()?.trim().to_ascii_lowercase();
    if token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(token)
    } else {
        None
    }
}

fn compute_file_sha256(path: &Path) -> Result<String, String> {
    let mut file =
        File::open(path).map_err(|e| format!("Could not open file for verification: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; CHUNK_SIZE];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Read error during checksum verification: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn save_meta(path: &Path, meta: &DownloadMeta) {
    if let Ok(json) = serde_json::to_string_pretty(meta) {
        let _ = std::fs::write(path, json);
    }
}

fn retry_delay(attempt: u32) -> Duration {
    let base_ms = 1000u64.saturating_mul(1u64 << attempt.min(4));
    let jitter_ms = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_millis())
        .unwrap_or(0) as u64)
        % 400;
    Duration::from_millis(base_ms + jitter_ms)
}

/// Attempts a 4-way HTTP Range segmented download for fresh files >= 4 MB.
/// Returns `Ok(true)` if all segments finished cleanly, `Ok(false)` to fall back to single stream.
fn try_segmented_download(
    client: &reqwest::blocking::Client,
    url: &str,
    part_path: &Path,
    total_bytes: u64,
    status: &Arc<Mutex<UpdateStatusSnapshot>>,
    pause_flag: &Arc<AtomicBool>,
    cancel_flag: &Arc<AtomicBool>,
    app_handle: &Arc<Mutex<Option<tauri::AppHandle>>>,
) -> Result<bool, String> {
    if total_bytes < PARALLEL_THRESHOLD {
        return Ok(false);
    }

    // Quick HEAD probe to confirm server supports Range requests cleanly.
    let head = match client.head(url).send() {
        Ok(r) if r.status().is_success() => r,
        _ => return Ok(false),
    };
    let accepts_ranges = head
        .headers()
        .get("accept-ranges")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.eq_ignore_ascii_case("bytes"))
        .unwrap_or(false);
    if !accepts_ranges {
        return Ok(false);
    }

    // Pre-allocate destination file so segment workers write straight to disjoint byte offsets.
    let prealloc = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(part_path)
        .map_err(|e| format!("Could not pre-allocate download file: {e}"))?;
    if prealloc.set_len(total_bytes).is_err() {
        drop(prealloc);
        let _ = std::fs::remove_file(part_path);
        return Ok(false);
    }
    drop(prealloc);

    let seg_size = total_bytes.div_ceil(PARALLEL_SEGMENTS as u64);
    let downloaded_atomic = Arc::new(AtomicU64::new(0));
    let failed_flag = Arc::new(AtomicBool::new(false));
    let start_time = Instant::now();
    let last_emit = Arc::new(Mutex::new(Instant::now() - EMIT_INTERVAL));

    let mut handles = Vec::with_capacity(PARALLEL_SEGMENTS);
    for seg_idx in 0..PARALLEL_SEGMENTS {
        let start = seg_idx as u64 * seg_size;
        if start >= total_bytes {
            break;
        }
        let end = (start + seg_size - 1).min(total_bytes - 1);
        let client_c = client.clone();
        let url_c = url.to_string();
        let part_c = part_path.to_path_buf();
        let downloaded_c = Arc::clone(&downloaded_atomic);
        let failed_c = Arc::clone(&failed_flag);
        let pause_c = Arc::clone(pause_flag);
        let cancel_c = Arc::clone(cancel_flag);
        let status_c = Arc::clone(status);
        let app_c = Arc::clone(app_handle);
        let last_emit_c = Arc::clone(&last_emit);

        handles.push(thread::spawn(move || -> Result<(), String> {
            let mut resp = client_c
                .get(&url_c)
                .header("Range", format!("bytes={start}-{end}"))
                .send()
                .map_err(|e| e.to_string())?;
            if resp.status().as_u16() != 206 {
                return Err(format!("Unexpected status {}", resp.status().as_u16()));
            }

            let mut file = OpenOptions::new()
                .write(true)
                .open(&part_c)
                .map_err(|e| e.to_string())?;
            file.seek(SeekFrom::Start(start))
                .map_err(|e| e.to_string())?;

            let mut writer = BufWriter::with_capacity(WRITER_BUF_SIZE, file);
            let mut buf = vec![0u8; CHUNK_SIZE];
            let mut written = 0u64;
            let expected = end - start + 1;

            loop {
                if pause_c.load(Ordering::SeqCst)
                    || cancel_c.load(Ordering::SeqCst)
                    || failed_c.load(Ordering::SeqCst)
                {
                    let _ = writer.flush();
                    return Err("Interrupted".to_string());
                }
                let n = resp.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                writer.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                written += n as u64;
                let total_dl = downloaded_c.fetch_add(n as u64, Ordering::Relaxed) + n as u64;

                if let Ok(mut last) = last_emit_c.lock() {
                    if last.elapsed() >= EMIT_INTERVAL {
                        *last = Instant::now();
                        let elapsed = start_time.elapsed().as_secs_f64().max(0.05);
                        let bps = (total_dl as f64 / elapsed) as u64;
                        if let Ok(mut s) = status_c.lock() {
                            s.downloaded_bytes = total_dl;
                            s.total_bytes = total_bytes;
                            s.speed_bps = bps;
                            s.has_partial = false;
                        }
                        emit_snapshot(&app_c, &status_c);
                    }
                }
            }
            writer.flush().map_err(|e| e.to_string())?;
            if written != expected {
                return Err(format!("Segment incomplete ({written}/{expected})"));
            }
            Ok(())
        }));
    }

    let mut all_ok = true;
    for h in handles {
        match h.join() {
            Ok(Ok(())) => {}
            _ => {
                failed_flag.store(true, Ordering::SeqCst);
                all_ok = false;
            }
        }
    }

    if !all_ok {
        // Remove incomplete sparse file so fallback single-stream starts cleanly.
        let _ = std::fs::remove_file(part_path);
        return Ok(false);
    }

    Ok(true)
}

fn run_download_worker(
    release: UpdateReleaseInfo,
    client: reqwest::blocking::Client,
    status: Arc<Mutex<UpdateStatusSnapshot>>,
    pause_flag: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
    app_handle: Arc<Mutex<Option<tauri::AppHandle>>>,
) {
    let dir = match updates_dir() {
        Ok(d) => d,
        Err(e) => {
            if let Ok(mut s) = status.lock() {
                s.state = "error".to_string();
                s.error = Some(e);
            }
            emit_snapshot(&app_handle, &status);
            return;
        }
    };

    let clean_name = safe_filename(&release.asset_name);
    if clean_name.is_empty() {
        if let Ok(mut s) = status.lock() {
            s.state = "error".to_string();
            s.error = Some("Invalid asset filename from GitHub release.".to_string());
        }
        emit_snapshot(&app_handle, &status);
        return;
    }

    let part_path = part_path_for(&dir, &clean_name);
    let meta_path = meta_path_for(&dir, &clean_name);
    let final_path = dir.join(&clean_name);

    let mut meta = std::fs::read_to_string(&meta_path)
        .ok()
        .and_then(|s| serde_json::from_str::<DownloadMeta>(&s).ok())
        .filter(|m| m.download_url == release.download_url)
        .unwrap_or(DownloadMeta {
            version: release.version.clone(),
            asset_name: clean_name.clone(),
            download_url: release.download_url.clone(),
            sha256_url: release.sha256_url.clone(),
            expected_sha256: None,
            total_bytes: release.total_bytes,
            etag: None,
            downloaded_bytes: 0,
            is_installer: release.is_installer,
        });

    // Fetch SHA-256 hash upfront if the release publishes a .sha256 file.
    if meta.expected_sha256.is_none() {
        if let Some(ref sha_url) = meta.sha256_url {
            meta.expected_sha256 = fetch_expected_sha256(&client, sha_url);
            save_meta(&meta_path, &meta);
        }
    }

    // Track inline SHA-256 hash for fresh single-stream downloads to avoid re-reading disk.
    let mut inline_sha_hex: Option<String> = None;

    let initial_existing = std::fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
    if initial_existing == 0 && meta.total_bytes >= PARALLEL_THRESHOLD {
        if let Ok(mut s) = status.lock() {
            s.state = "downloading".to_string();
            s.version = Some(meta.version.clone());
            s.asset_name = Some(clean_name.clone());
            s.downloaded_bytes = 0;
            s.total_bytes = meta.total_bytes;
            s.has_partial = false;
            s.is_installer = meta.is_installer;
            s.error = None;
            s.message = Some("Downloading update (accelerated)…".to_string());
        }
        emit_snapshot(&app_handle, &status);

        if let Ok(true) = try_segmented_download(
            &client,
            &meta.download_url,
            &part_path,
            meta.total_bytes,
            &status,
            &pause_flag,
            &cancel_flag,
            &app_handle,
        ) {
            meta.downloaded_bytes = meta.total_bytes;
            save_meta(&meta_path, &meta);
            finalize_and_verify(
                &part_path,
                &meta_path,
                &final_path,
                &meta,
                inline_sha_hex.as_deref(),
                &status,
                &app_handle,
            );
            return;
        }
    }

    let mut attempt = 0u32;

    loop {
        if pause_flag.load(Ordering::SeqCst) || cancel_flag.load(Ordering::SeqCst) {
            if !cancel_flag.load(Ordering::SeqCst) {
                let offset = std::fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
                meta.downloaded_bytes = offset;
                save_meta(&meta_path, &meta);
                if let Ok(mut s) = status.lock() {
                    s.state = "paused".to_string();
                    s.downloaded_bytes = offset;
                    s.total_bytes = meta.total_bytes;
                    s.speed_bps = 0;
                    s.has_partial = offset > 0;
                    s.message = Some("Paused. Your progress is saved.".to_string());
                }
                emit_snapshot(&app_handle, &status);
            }
            return;
        }

        let existing_len = std::fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);

        if let Ok(mut s) = status.lock() {
            s.state = "downloading".to_string();
            s.version = Some(meta.version.clone());
            s.asset_name = Some(clean_name.clone());
            s.downloaded_bytes = existing_len;
            s.total_bytes = meta.total_bytes;
            s.has_partial = existing_len > 0;
            s.is_installer = meta.is_installer;
            s.error = None;
            s.message = if existing_len > 0 {
                Some("Resuming download…".to_string())
            } else {
                Some("Downloading update…".to_string())
            };
        }
        emit_snapshot(&app_handle, &status);

        let mut req = client.get(&meta.download_url);
        if existing_len > 0 {
            req = req.header("Range", format!("bytes={existing_len}-"));
            if let Some(ref etag) = meta.etag {
                req = req.header("If-Range", etag);
            }
        }

        let resp = match req.send() {
            Ok(r) => r,
            Err(e) => {
                attempt += 1;
                if attempt <= MAX_AUTO_RETRIES && !pause_flag.load(Ordering::SeqCst) {
                    if let Ok(mut s) = status.lock() {
                        s.message = Some(format!(
                            "Network issue ({e}). Retrying ({attempt}/{MAX_AUTO_RETRIES})…"
                        ));
                    }
                    emit_snapshot(&app_handle, &status);
                    thread::sleep(retry_delay(attempt));
                    continue;
                }
                let offset = std::fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
                if let Ok(mut s) = status.lock() {
                    s.state = "paused".to_string();
                    s.downloaded_bytes = offset;
                    s.total_bytes = meta.total_bytes;
                    s.speed_bps = 0;
                    s.has_partial = offset > 0;
                    s.error = Some(format!(
                        "Network paused download: {e}. Progress is saved — click Resume to continue."
                    ));
                }
                emit_snapshot(&app_handle, &status);
                return;
            }
        };

        let code = resp.status().as_u16();
        let etag = resp
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        let (file, mut downloaded, mut inline_hasher) = if code == 206 {
            let mut f = match OpenOptions::new().create(true).append(true).open(&part_path) {
                Ok(f) => f,
                Err(e) => {
                    if let Ok(mut s) = status.lock() {
                        s.state = "error".to_string();
                        s.error = Some(format!("Could not open partial file: {e}"));
                    }
                    emit_snapshot(&app_handle, &status);
                    return;
                }
            };
            let _ = f.seek(SeekFrom::End(0));
            (f, existing_len, None)
        } else if code == 200 {
            if let Some(cl) = resp.content_length() {
                meta.total_bytes = cl;
            }
            if let Some(ref e) = etag {
                meta.etag = Some(e.clone());
            }
            let f = match File::create(&part_path) {
                Ok(f) => f,
                Err(e) => {
                    if let Ok(mut s) = status.lock() {
                        s.state = "error".to_string();
                        s.error = Some(format!("Could not create download file: {e}"));
                    }
                    emit_snapshot(&app_handle, &status);
                    return;
                }
            };
            (f, 0u64, Some(Sha256::new()))
        } else if code == 416
            && existing_len > 0
            && meta.total_bytes > 0
            && existing_len >= meta.total_bytes
        {
            break;
        } else {
            if let Ok(mut s) = status.lock() {
                s.state = "paused".to_string();
                s.has_partial = existing_len > 0;
                s.error = Some(format!("Server returned HTTP {code}. You can resume later."));
            }
            emit_snapshot(&app_handle, &status);
            return;
        };

        if let Some(ref e) = etag {
            meta.etag = Some(e.clone());
        }
        save_meta(&meta_path, &meta);

        let mut writer = BufWriter::with_capacity(WRITER_BUF_SIZE, file);
        let mut reader = resp;
        let mut buf = vec![0u8; CHUNK_SIZE];
        let mut last_tick = Instant::now();
        let mut last_meta_save = Instant::now();
        let mut bytes_since_tick = 0u64;
        let mut stream_err = None;

        loop {
            if pause_flag.load(Ordering::SeqCst) || cancel_flag.load(Ordering::SeqCst) {
                let _ = writer.flush();
                meta.downloaded_bytes = downloaded;
                save_meta(&meta_path, &meta);
                if !cancel_flag.load(Ordering::SeqCst) {
                    if let Ok(mut s) = status.lock() {
                        s.state = "paused".to_string();
                        s.downloaded_bytes = downloaded;
                        s.total_bytes = meta.total_bytes;
                        s.speed_bps = 0;
                        s.has_partial = downloaded > 0;
                        s.message = Some("Paused. Your progress is saved.".to_string());
                    }
                    emit_snapshot(&app_handle, &status);
                }
                return;
            }

            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if let Err(e) = writer.write_all(&buf[..n]) {
                        stream_err = Some(format!("Disk write error: {e}"));
                        break;
                    }
                    if let Some(ref mut hasher) = inline_hasher {
                        hasher.update(&buf[..n]);
                    }
                    downloaded += n as u64;
                    bytes_since_tick += n as u64;
                    attempt = 0;

                    if last_meta_save.elapsed() >= META_FLUSH_INTERVAL {
                        let _ = writer.flush();
                        meta.downloaded_bytes = downloaded;
                        save_meta(&meta_path, &meta);
                        last_meta_save = Instant::now();
                    }

                    let elapsed = last_tick.elapsed();
                    if elapsed >= EMIT_INTERVAL {
                        let bps = (bytes_since_tick as f64 / elapsed.as_secs_f64()) as u64;
                        last_tick = Instant::now();
                        bytes_since_tick = 0;
                        if let Ok(mut s) = status.lock() {
                            s.downloaded_bytes = downloaded;
                            s.total_bytes = meta.total_bytes;
                            s.speed_bps = bps;
                            s.has_partial = true;
                        }
                        emit_snapshot(&app_handle, &status);
                    }
                }
                Err(e) => {
                    stream_err = Some(e.to_string());
                    break;
                }
            }
        }

        let _ = writer.flush();
        meta.downloaded_bytes = downloaded;
        save_meta(&meta_path, &meta);

        if let Some(err) = stream_err {
            attempt += 1;
            if attempt <= MAX_AUTO_RETRIES && !pause_flag.load(Ordering::SeqCst) {
                if let Ok(mut s) = status.lock() {
                    s.downloaded_bytes = downloaded;
                    s.message = Some(format!(
                        "Connection interrupted. Resuming ({attempt}/{MAX_AUTO_RETRIES})…"
                    ));
                }
                emit_snapshot(&app_handle, &status);
                thread::sleep(retry_delay(attempt));
                continue;
            }
            if let Ok(mut s) = status.lock() {
                s.state = "paused".to_string();
                s.downloaded_bytes = downloaded;
                s.total_bytes = meta.total_bytes;
                s.speed_bps = 0;
                s.has_partial = downloaded > 0;
                s.error = Some(format!(
                    "Download paused due to network error: {err}. Click Resume to continue from where it stopped."
                ));
            }
            emit_snapshot(&app_handle, &status);
            return;
        }

        if let Some(hasher) = inline_hasher {
            let digest = hasher.finalize();
            inline_sha_hex = Some(digest.iter().map(|b| format!("{b:02x}")).collect());
        }
        break;
    }

    finalize_and_verify(
        &part_path,
        &meta_path,
        &final_path,
        &meta,
        inline_sha_hex.as_deref(),
        &status,
        &app_handle,
    );
}

fn finalize_and_verify(
    part_path: &Path,
    meta_path: &Path,
    final_path: &Path,
    meta: &DownloadMeta,
    inline_sha_hex: Option<&str>,
    status: &Arc<Mutex<UpdateStatusSnapshot>>,
    app_handle: &Arc<Mutex<Option<tauri::AppHandle>>>,
) {
    if let Ok(mut s) = status.lock() {
        s.state = "verifying".to_string();
        s.speed_bps = 0;
        s.message = Some("Verifying file integrity (SHA-256)…".to_string());
    }
    emit_snapshot(app_handle, status);

    let final_size = std::fs::metadata(part_path).map(|m| m.len()).unwrap_or(0);
    if meta.total_bytes > 0 && final_size != meta.total_bytes {
        if let Ok(mut s) = status.lock() {
            s.state = "paused".to_string();
            s.downloaded_bytes = final_size;
            s.total_bytes = meta.total_bytes;
            s.has_partial = final_size > 0;
            s.error = Some(format!(
                "Download incomplete ({final_size} of {} bytes). Click Resume to finish.",
                meta.total_bytes
            ));
        }
        emit_snapshot(app_handle, status);
        return;
    }

    if let Some(ref expected) = meta.expected_sha256 {
        let computed = match inline_sha_hex {
            Some(hex) => Ok(hex.to_string()),
            None => compute_file_sha256(part_path),
        };
        match computed {
            Ok(actual) if actual.eq_ignore_ascii_case(expected) => {}
            Ok(_) => {
                let _ = std::fs::remove_file(part_path);
                let _ = std::fs::remove_file(meta_path);
                if let Ok(mut s) = status.lock() {
                    s.state = "error".to_string();
                    s.has_partial = false;
                    s.downloaded_bytes = 0;
                    s.error = Some(
                        "Integrity check failed (SHA-256 mismatch). Corrupted file was removed. Please try downloading again."
                            .to_string(),
                    );
                }
                emit_snapshot(app_handle, status);
                return;
            }
            Err(e) => {
                if let Ok(mut s) = status.lock() {
                    s.state = "error".to_string();
                    s.error = Some(e);
                }
                emit_snapshot(app_handle, status);
                return;
            }
        }
    }

    if final_path.exists() {
        let _ = std::fs::remove_file(final_path);
    }
    if let Err(e) = std::fs::rename(part_path, final_path) {
        if let Ok(mut s) = status.lock() {
            s.state = "error".to_string();
            s.error = Some(format!("Could not finalize downloaded file: {e}"));
        }
        emit_snapshot(app_handle, status);
        return;
    }
    let _ = std::fs::remove_file(meta_path);

    if let Ok(mut s) = status.lock() {
        s.state = "ready".to_string();
        s.downloaded_bytes = final_size;
        s.total_bytes = final_size;
        s.speed_bps = 0;
        s.has_partial = false;
        s.installer_path = Some(final_path.to_string_lossy().to_string());
        s.error = None;
        s.message = Some("Verified and ready to install.".to_string());
    }
    emit_snapshot(app_handle, status);
}
