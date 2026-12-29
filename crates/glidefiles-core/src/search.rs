use crate::model::{is_archive_ext, EntryKind, FileEntry};
use crossbeam_channel::{unbounded, Receiver, Sender};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub enum SearchEvent {
    Batch {
        request_id: u64,
        entries: Vec<FileEntry>,
    },
    Done {
        request_id: u64,
        total_found: usize,
        elapsed_ms: f64,
    },
}

/// Background recursive search engine with instant cancellation.
pub struct SearchEngine {
    next_id: AtomicU64,
    active_cancel: Option<Arc<AtomicBool>>,
    tx: Sender<SearchEvent>,
    pub rx: Receiver<SearchEvent>,
}

impl Default for SearchEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchEngine {
    pub fn new() -> Self {
        let (tx, rx) = unbounded();
        Self {
            next_id: AtomicU64::new(1),
            active_cancel: None,
            tx,
            rx,
        }
    }

    pub fn cancel_active(&mut self) {
        if let Some(prev) = self.active_cancel.take() {
            prev.store(true, Ordering::Relaxed);
        }
    }

    pub fn start_search(&mut self, root: PathBuf, query: String, show_hidden: bool) -> u64 {
        self.cancel_active();
        let cancel = Arc::new(AtomicBool::new(false));
        self.active_cancel = Some(cancel.clone());
        let request_id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let tx = self.tx.clone();
        let q_lower = query.trim().to_ascii_lowercase();

        std::thread::Builder::new()
            .name(format!("glide-search-{request_id}"))
            .spawn(move || {
                let start = Instant::now();
                let mut batch = Vec::with_capacity(64);
                let mut total_found = 0usize;
                const MAX_RESULTS: usize = 2000;

                for item in WalkDir::new(&root)
                    .min_depth(1)
                    .follow_links(false)
                    .into_iter()
                    .filter_entry(|e| {
                        if show_hidden {
                            true
                        } else {
                            let name = e.file_name().to_string_lossy();
                            !name.starts_with('.')
                                && name != "node_modules"
                                && name != ".git"
                        }
                    })
                {
                    if cancel.load(Ordering::Relaxed) || total_found >= MAX_RESULTS {
                        break;
                    }
                    let Ok(entry) = item else {
                        continue;
                    };
                    let name = entry.file_name().to_string_lossy().to_string();
                    if !matches_query(&name, &q_lower) {
                        continue;
                    }

                    let path = entry.path().to_path_buf();
                    let is_dir = entry.file_type().is_dir();
                    let meta = entry.metadata().ok();
                    let size = if is_dir {
                        0
                    } else {
                        meta.as_ref().map(|m| m.len()).unwrap_or(0)
                    };
                    let modified_epoch_secs = meta
                        .as_ref()
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_secs() as i64);
                    let extension = if is_dir {
                        String::new()
                    } else {
                        path.extension()
                            .map(|e| e.to_string_lossy().to_string())
                            .unwrap_or_default()
                    };
                    let kind = if is_dir {
                        EntryKind::Directory
                    } else if is_archive_ext(&extension) {
                        EntryKind::Archive
                    } else {
                        EntryKind::File
                    };

                    batch.push(FileEntry {
                        name,
                        path,
                        kind,
                        size,
                        modified_epoch_secs,
                        extension,
                        is_hidden: false,
                        archive_root: None,
                        archive_inner: None,
                    });
                    total_found += 1;

                    if batch.len() >= 64 {
                        let _ = tx.send(SearchEvent::Batch {
                            request_id,
                            entries: std::mem::take(&mut batch),
                        });
                    }
                }

                if !batch.is_empty() && !cancel.load(Ordering::Relaxed) {
                    let _ = tx.send(SearchEvent::Batch {
                        request_id,
                        entries: batch,
                    });
                }
                if !cancel.load(Ordering::Relaxed) {
                    let _ = tx.send(SearchEvent::Done {
                        request_id,
                        total_found,
                        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
                    });
                }
            })
            .ok();

        request_id
    }
}

/// Fast parallel BFS directory search across one or more roots.
/// Streams batches via `on_batch` as soon as matches are found (first flush is immediate).
pub fn search_roots_streaming<F>(
    roots: &[PathBuf],
    query: &str,
    show_hidden: bool,
    cancel: &AtomicBool,
    max_results: usize,
    on_batch: F,
) -> usize
where
    F: Fn(Vec<FileEntry>) + Send + Sync,
{
    if roots.is_empty() || cancel.load(Ordering::Relaxed) {
        return 0;
    }

    let parsed = Arc::new(SmartQuery::parse(query));
    let limit = max_results.max(1);
    let total_found = AtomicUsize::new(0);

    struct WorkQueue {
        dirs: VecDeque<PathBuf>,
        active_workers: usize,
        done: bool,
    }

    let initial: VecDeque<PathBuf> = roots.iter().cloned().collect();
    let state = (
        Mutex::new(WorkQueue {
            dirs: initial,
            active_workers: 0,
            done: false,
        }),
        Condvar::new(),
    );

    let worker_count = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(4, 10)
        .min((roots.len() * 4).max(4));

    std::thread::scope(|s| {
        for _ in 0..worker_count {
            let state = &state;
            let parsed = &parsed;
            let total_found = &total_found;
            let on_batch = &on_batch;

            s.spawn(move || {
                let mut local_dirs: Vec<PathBuf> = Vec::with_capacity(64);
                let mut batch: Vec<FileEntry> = Vec::with_capacity(64);
                let mut last_flush = Instant::now();
                let mut flushed_first = false;

                'outer: loop {
                    if cancel.load(Ordering::Relaxed)
                        || total_found.load(Ordering::Relaxed) >= limit
                    {
                        let (lock, cv) = state;
                        if let Ok(mut q) = lock.lock() {
                            q.done = true;
                            cv.notify_all();
                        }
                        break 'outer;
                    }

                    let dir = {
                        let (lock, cv) = state;
                        let mut q = match lock.lock() {
                            Ok(g) => g,
                            Err(_) => break 'outer,
                        };
                        loop {
                            if cancel.load(Ordering::Relaxed)
                                || q.done
                                || total_found.load(Ordering::Relaxed) >= limit
                            {
                                q.done = true;
                                cv.notify_all();
                                break 'outer;
                            }
                            if let Some(next) = q.dirs.pop_front() {
                                q.active_workers += 1;
                                break next;
                            }
                            if q.active_workers == 0 {
                                q.done = true;
                                cv.notify_all();
                                break 'outer;
                            }
                            q = match cv.wait_timeout(q, Duration::from_millis(25)) {
                                Ok((g, _)) => g,
                                Err(_) => break 'outer,
                            };
                        }
                    };

                    if let Ok(rd) = std::fs::read_dir(&dir) {
                        for entry in rd.flatten() {
                            if cancel.load(Ordering::Relaxed) {
                                break;
                            }
                            let ft = match entry.file_type() {
                                Ok(t) => t,
                                Err(_) => continue,
                            };
                            let is_dir = ft.is_dir();
                            let is_symlink = ft.is_symlink();
                            let os_name = entry.file_name();
                            let name_cow = os_name.to_string_lossy();
                            let name = name_cow.as_ref();

                            if is_dir && !is_symlink && !should_skip_dir(name, show_hidden) {
                                local_dirs.push(entry.path());
                            }

                            if !parsed.matches_name_fast(name) {
                                continue;
                            }

                            let prev = total_found.fetch_add(1, Ordering::Relaxed);
                            if prev >= limit {
                                total_found.store(limit, Ordering::Relaxed);
                                break;
                            }

                            let path = entry.path();
                            let meta = entry.metadata().ok();
                            let size = if is_dir {
                                0
                            } else {
                                meta.as_ref().map(|m| m.len()).unwrap_or(0)
                            };
                            let extension = if is_dir {
                                String::new()
                            } else {
                                path.extension()
                                    .map(|e| e.to_string_lossy().to_string())
                                    .unwrap_or_default()
                            };
                            if !parsed.matches_entry(name, &extension, is_dir, size) {
                                total_found.fetch_sub(1, Ordering::Relaxed);
                                continue;
                            }
                            let modified_epoch_secs = meta
                                .as_ref()
                                .and_then(|m| m.modified().ok())
                                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                                .map(|d| d.as_secs() as i64);
                            let kind = if is_dir {
                                EntryKind::Directory
                            } else if is_archive_ext(&extension) {
                                EntryKind::Archive
                            } else {
                                EntryKind::File
                            };

                            batch.push(FileEntry {
                                name: name.to_string(),
                                path,
                                kind,
                                size,
                                modified_epoch_secs,
                                extension,
                                is_hidden: name.starts_with('.'),
                                archive_root: None,
                                archive_inner: None,
                            });

                            let flush_threshold = if flushed_first { 64 } else { 8 };
                            let elapsed_ok = last_flush.elapsed() >= Duration::from_millis(35);
                            if batch.len() >= flush_threshold || (elapsed_ok && !batch.is_empty()) {
                                on_batch(std::mem::take(&mut batch));
                                last_flush = Instant::now();
                                flushed_first = true;
                            }
                        }
                    }

                    // Flush any accumulated matches promptly if idle window elapsed.
                    if !batch.is_empty()
                        && (!flushed_first || last_flush.elapsed() >= Duration::from_millis(40))
                    {
                        on_batch(std::mem::take(&mut batch));
                        last_flush = Instant::now();
                        flushed_first = true;
                    }

                    // Push discovered subdirs back to the shared BFS queue and decrement active.
                    {
                        let (lock, cv) = state;
                        if let Ok(mut q) = lock.lock() {
                            if !local_dirs.is_empty() && !q.done {
                                let had_items = !q.dirs.is_empty();
                                for d in local_dirs.drain(..) {
                                    q.dirs.push_back(d);
                                }
                                if !had_items {
                                    cv.notify_all();
                                } else {
                                    cv.notify_one();
                                }
                            } else {
                                local_dirs.clear();
                            }
                            q.active_workers = q.active_workers.saturating_sub(1);
                            if q.dirs.is_empty() && q.active_workers == 0 {
                                q.done = true;
                                cv.notify_all();
                            }
                        }
                    }
                }

                if !batch.is_empty() && !cancel.load(Ordering::Relaxed) {
                    on_batch(batch);
                }
            });
        }
    });

    total_found.load(Ordering::Relaxed).min(limit)
}

#[inline]
fn should_skip_dir(name: &str, show_hidden: bool) -> bool {
    if name.eq_ignore_ascii_case("node_modules")
        || name.eq_ignore_ascii_case(".git")
        || name.eq_ignore_ascii_case("$Recycle.Bin")
        || name.eq_ignore_ascii_case("System Volume Information")
        || name.eq_ignore_ascii_case("$WinREAgent")
        || name.eq_ignore_ascii_case("WinSxS")
    {
        return true;
    }
    if !show_hidden {
        if name.starts_with('.') {
            return true;
        }
        if name.eq_ignore_ascii_case("target")
            || name.eq_ignore_ascii_case("__pycache__")
            || name.eq_ignore_ascii_case("venv")
            || name.eq_ignore_ascii_case("MSOCache")
            || name.eq_ignore_ascii_case("Config.Msi")
            || name.eq_ignore_ascii_case("Recovery")
            || name.eq_ignore_ascii_case("Installer")
        {
            return true;
        }
    }
    false
}

/// Fast parallel recursive search matching inline while walking.
/// Uses multi-threaded BFS and prunes heavy OS/cache/build directories.
pub fn search_dir_sync(
    root: &Path,
    query: &str,
    show_hidden: bool,
    cancel: &AtomicBool,
    max_results: usize,
) -> Vec<FileEntry> {
    let collected = Mutex::new(Vec::new());
    search_roots_streaming(
        &[root.to_path_buf()],
        query,
        show_hidden,
        cancel,
        max_results,
        |mut batch| {
            if let Ok(mut guard) = collected.lock() {
                guard.append(&mut batch);
            }
        },
    );
    collected.into_inner().unwrap_or_default()
}

struct SmartQuery {
    text_terms: Vec<String>,
    exts: Vec<String>,
    kind: Option<String>,
    min_size: Option<u64>,
    max_size: Option<u64>,
}

impl SmartQuery {
    fn parse(raw: &str) -> Self {
        let mut text_terms = Vec::new();
        let mut exts = Vec::new();
        let mut kind = None;
        let mut min_size = None;
        let mut max_size = None;

        for token in raw.split_whitespace() {
            let lower = token.to_ascii_lowercase();
            if let Some(rest) = lower.strip_prefix("ext:") {
                for ext in rest.split(',') {
                    let clean = ext.trim().trim_start_matches('.');
                    if !clean.is_empty() {
                        exts.push(clean.to_string());
                    }
                }
            } else if let Some(rest) = lower.strip_prefix("kind:") {
                if !rest.is_empty() {
                    kind = Some(rest.to_string());
                }
            } else if let Some(rest) = lower.strip_prefix("size:") {
                if let Some(val) = rest.strip_prefix(">=").or_else(|| rest.strip_prefix('>')) {
                    min_size = parse_size_token(val);
                } else if let Some(val) = rest.strip_prefix("<=").or_else(|| rest.strip_prefix('<')) {
                    max_size = parse_size_token(val);
                }
            } else {
                text_terms.push(lower);
            }
        }

        Self {
            text_terms,
            exts,
            kind,
            min_size,
            max_size,
        }
    }

    fn matches_name_fast(&self, name: &str) -> bool {
        self.text_terms.iter().all(|t| matches_query(name, t))
    }

    fn matches_entry(&self, name: &str, ext: &str, is_dir: bool, size: u64) -> bool {
        if !self.matches_name_fast(name) {
            return false;
        }
        let ext_lower = ext.to_ascii_lowercase();
        if !self.exts.is_empty() && (is_dir || !self.exts.iter().any(|e| e == &ext_lower)) {
            return false;
        }
        if let Some(ref k) = self.kind {
            let ok = match k.as_str() {
                "dir" | "folder" => is_dir,
                "file" => !is_dir,
                "image" | "img" | "photo" => matches!(
                    ext_lower.as_str(),
                    "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "avif"
                ),
                "video" | "vid" => matches!(
                    ext_lower.as_str(),
                    "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v"
                ),
                "audio" | "music" => matches!(
                    ext_lower.as_str(),
                    "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus"
                ),
                "archive" | "zip" => is_archive_ext(&ext_lower),
                "code" => matches!(
                    ext_lower.as_str(),
                    "rs" | "ts"
                        | "tsx"
                        | "js"
                        | "jsx"
                        | "py"
                        | "go"
                        | "java"
                        | "c"
                        | "cpp"
                        | "h"
                        | "cs"
                        | "json"
                        | "toml"
                        | "yaml"
                        | "yml"
                        | "html"
                        | "css"
                        | "sql"
                        | "sh"
                ),
                "doc" | "document" => matches!(
                    ext_lower.as_str(),
                    "pdf" | "doc" | "docx" | "txt" | "md" | "rtf" | "odt" | "csv" | "xlsx" | "pptx"
                ),
                _ => true,
            };
            if !ok {
                return false;
            }
        }
        if let Some(min) = self.min_size {
            if is_dir || size < min {
                return false;
            }
        }
        if let Some(max) = self.max_size {
            if is_dir || size > max {
                return false;
            }
        }
        true
    }
}

fn parse_size_token(s: &str) -> Option<u64> {
    let trimmed = s.trim().to_ascii_lowercase();
    let (num_str, mult) = if let Some(n) = trimmed.strip_suffix("gb").or_else(|| trimmed.strip_suffix('g')) {
        (n, 1024u64 * 1024 * 1024)
    } else if let Some(n) = trimmed.strip_suffix("mb").or_else(|| trimmed.strip_suffix('m')) {
        (n, 1024u64 * 1024)
    } else if let Some(n) = trimmed.strip_suffix("kb").or_else(|| trimmed.strip_suffix('k')) {
        (n, 1024u64)
    } else if let Some(n) = trimmed.strip_suffix('b') {
        (n, 1u64)
    } else {
        (trimmed.as_str(), 1u64)
    };
    let val: f64 = num_str.trim().parse().ok()?;
    if val < 0.0 || !val.is_finite() {
        return None;
    }
    Some((val * mult as f64) as u64)
}

/// Supports simple substring matching and `*` wildcard patterns like `*.rs` or `report*pdf`.
/// Uses a zero-allocation ASCII case-insensitive fast path for normal queries.
pub fn matches_query(name: &str, query_lower: &str) -> bool {
    if query_lower.is_empty() {
        return true;
    }
    if !query_lower.contains('*') {
        if name.is_ascii() && query_lower.is_ascii() {
            return contains_ignore_ascii_case(name.as_bytes(), query_lower.as_bytes());
        }
        return name.to_lowercase().contains(query_lower);
    }
    let name_lower = name.to_ascii_lowercase();
    let mut rest = name_lower.as_str();
    let parts: Vec<&str> = query_lower.split('*').collect();
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if i == 0 {
            if !rest.starts_with(part) {
                return false;
            }
            rest = &rest[part.len()..];
        } else if i == parts.len() - 1 {
            return rest.ends_with(part);
        } else if let Some(pos) = rest.find(part) {
            rest = &rest[pos + part.len()..];
        } else {
            return false;
        }
    }
    true
}

#[inline]
fn contains_ignore_ascii_case(haystack: &[u8], needle_lower: &[u8]) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if needle_lower.len() > haystack.len() {
        return false;
    }
    let first = needle_lower[0];
    let last_start = haystack.len() - needle_lower.len();
    for i in 0..=last_start {
        if haystack[i].to_ascii_lowercase() == first {
            let mut ok = true;
            for j in 1..needle_lower.len() {
                if haystack[i + j].to_ascii_lowercase() != needle_lower[j] {
                    ok = false;
                    break;
                }
            }
            if ok {
                return true;
            }
        }
    }
    false
}
