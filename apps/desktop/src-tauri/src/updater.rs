use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const GITHUB_REPO: &str = "dagijosi/glidefiles";
const USER_AGENT: &str = concat!("GlideFiles/", env!("CARGO_PKG_VERSION"));
const MAX_AUTO_RETRIES: u32 = 3;
const CHUNK_SIZE: usize = 64 * 1024;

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
}

impl Default for UpdaterManager {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdaterManager {
    pub fn new() -> Self {
        let mut initial = UpdateStatusSnapshot::default();
        // Detect any interrupted download from a previous session so the user can resume seamlessly.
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
        }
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

        let client = build_client(Duration::from_secs(20))?;
        let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
        let resp = client
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .send()
            .map_err(|e| {
                let msg = format!("Could not reach GitHub: {e}");
                self.set_error(&msg);
                msg
            })?;

        if resp.status().as_u16() == 404 {
            let info = UpdateReleaseInfo {
                version: env!("CARGO_PKG_VERSION").to_string(),
                current_version: env!("CARGO_PKG_VERSION").to_string(),
                has_update: false,
                asset_name: String::new(),
                download_url: String::new(),
                sha256_url: None,
                total_bytes: 0,
                release_notes: "No published GitHub releases yet. You are on the latest local build.".to_string(),
                html_url: format!("https://github.com/{GITHUB_REPO}/releases"),
                is_installer: true,
            };
            if let Ok(mut s) = self.status.lock() {
                s.state = "up_to_date".to_string();
                s.version = Some(info.version.clone());
                s.message = Some("No published releases found yet.".to_string());
                s.error = None;
            }
            return Ok(info);
        }

        if !resp.status().is_success() {
            let msg = format!("GitHub returned HTTP {}", resp.status().as_u16());
            self.set_error(&msg);
            return Err(msg);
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
                let msg = "Latest GitHub release has no Windows installer or executable attached.".to_string();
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

        let status = Arc::clone(&self.status);
        let pause_flag = Arc::clone(&self.pause_flag);
        let cancel_flag = Arc::clone(&self.cancel_flag);
        let running_flag = Arc::clone(&self.running_flag);

        thread::spawn(move || {
            run_download_worker(release, status, pause_flag, cancel_flag);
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
    }
}

fn build_client(connect_timeout: Duration) -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(connect_timeout)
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
    let mut file = File::open(path).map_err(|e| format!("Could not open file for verification: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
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

fn run_download_worker(
    release: UpdateReleaseInfo,
    status: Arc<Mutex<UpdateStatusSnapshot>>,
    pause_flag: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
) {
    let dir = match updates_dir() {
        Ok(d) => d,
        Err(e) => {
            if let Ok(mut s) = status.lock() {
                s.state = "error".to_string();
                s.error = Some(e);
            }
            return;
        }
    };

    let clean_name = safe_filename(&release.asset_name);
    if clean_name.is_empty() {
        if let Ok(mut s) = status.lock() {
            s.state = "error".to_string();
            s.error = Some("Invalid asset filename from GitHub release.".to_string());
        }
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

    let client = match build_client(Duration::from_secs(20)) {
        Ok(c) => c,
        Err(e) => {
            if let Ok(mut s) = status.lock() {
                s.state = "error".to_string();
                s.error = Some(e);
            }
            return;
        }
    };

    // Fetch SHA-256 hash upfront if the release publishes a .sha256 file.
    if meta.expected_sha256.is_none() {
        if let Some(ref sha_url) = meta.sha256_url {
            meta.expected_sha256 = fetch_expected_sha256(&client, sha_url);
            save_meta(&meta_path, &meta);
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
                    thread::sleep(Duration::from_secs(u64::from(attempt) * 2));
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
                return;
            }
        };

        let code = resp.status().as_u16();
        let etag = resp
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        let (mut file, mut downloaded) = if code == 206 {
            let mut f = match OpenOptions::new().create(true).append(true).open(&part_path) {
                Ok(f) => f,
                Err(e) => {
                    if let Ok(mut s) = status.lock() {
                        s.state = "error".to_string();
                        s.error = Some(format!("Could not open partial file: {e}"));
                    }
                    return;
                }
            };
            let _ = f.seek(SeekFrom::End(0));
            (f, existing_len)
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
                    return;
                }
            };
            (f, 0u64)
        } else if code == 416 && existing_len > 0 && meta.total_bytes > 0 && existing_len >= meta.total_bytes {
            // Already completely downloaded! Proceed straight to integrity verification.
            break;
        } else {
            if let Ok(mut s) = status.lock() {
                s.state = "paused".to_string();
                s.has_partial = existing_len > 0;
                s.error = Some(format!("Server returned HTTP {code}. You can resume later."));
            }
            return;
        };

        if let Some(ref e) = etag {
            meta.etag = Some(e.clone());
        }
        save_meta(&meta_path, &meta);

        let mut reader = resp;
        let mut buf = vec![0u8; CHUNK_SIZE];
        let mut last_tick = Instant::now();
        let mut bytes_since_tick = 0u64;
        let mut flush_counter = 0u32;
        let mut stream_err = None;

        loop {
            if pause_flag.load(Ordering::SeqCst) || cancel_flag.load(Ordering::SeqCst) {
                let _ = file.flush();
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
                }
                return;
            }

            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if let Err(e) = file.write_all(&buf[..n]) {
                        stream_err = Some(format!("Disk write error: {e}"));
                        break;
                    }
                    downloaded += n as u64;
                    bytes_since_tick += n as u64;
                    flush_counter += 1;
                    attempt = 0;

                    if flush_counter >= 16 {
                        let _ = file.flush();
                        flush_counter = 0;
                    }

                    let elapsed = last_tick.elapsed();
                    if elapsed >= Duration::from_millis(200) {
                        let bps = (bytes_since_tick as f64 / elapsed.as_secs_f64()) as u64;
                        last_tick = Instant::now();
                        bytes_since_tick = 0;
                        if let Ok(mut s) = status.lock() {
                            s.downloaded_bytes = downloaded;
                            s.total_bytes = meta.total_bytes;
                            s.speed_bps = bps;
                            s.has_partial = true;
                        }
                    }
                }
                Err(e) => {
                    stream_err = Some(e.to_string());
                    break;
                }
            }
        }

        let _ = file.flush();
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
                thread::sleep(Duration::from_secs(u64::from(attempt) * 2));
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
            return;
        }

        break;
    }

    // Verify integrity before marking ready so a corrupted file is never launched.
    if let Ok(mut s) = status.lock() {
        s.state = "verifying".to_string();
        s.speed_bps = 0;
        s.message = Some("Verifying file integrity (SHA-256)…".to_string());
    }

    let final_size = std::fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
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
        return;
    }

    if let Some(ref expected) = meta.expected_sha256 {
        match compute_file_sha256(&part_path) {
            Ok(actual) if actual.eq_ignore_ascii_case(expected) => {}
            Ok(_) => {
                let _ = std::fs::remove_file(&part_path);
                let _ = std::fs::remove_file(&meta_path);
                if let Ok(mut s) = status.lock() {
                    s.state = "error".to_string();
                    s.has_partial = false;
                    s.downloaded_bytes = 0;
                    s.error = Some(
                        "Integrity check failed (SHA-256 mismatch). Corrupted file was removed. Please try downloading again."
                            .to_string(),
                    );
                }
                return;
            }
            Err(e) => {
                if let Ok(mut s) = status.lock() {
                    s.state = "error".to_string();
                    s.error = Some(e);
                }
                return;
            }
        }
    }

    if final_path.exists() {
        let _ = std::fs::remove_file(&final_path);
    }
    if let Err(e) = std::fs::rename(&part_path, &final_path) {
        if let Ok(mut s) = status.lock() {
            s.state = "error".to_string();
            s.error = Some(format!("Could not finalize downloaded file: {e}"));
        }
        return;
    }
    let _ = std::fs::remove_file(&meta_path);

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
}
