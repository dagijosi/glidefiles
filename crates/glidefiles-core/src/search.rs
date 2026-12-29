use crate::model::{is_archive_ext, EntryKind, FileEntry};
use crossbeam_channel::{unbounded, Receiver, Sender};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Instant, UNIX_EPOCH};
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

/// Synchronous, cancellable, pruned recursive search matching inline while walking.
/// Skips `node_modules`, `.git`, and hidden directories when `show_hidden` is false.
pub fn search_dir_sync(
    root: &std::path::Path,
    query: &str,
    show_hidden: bool,
    cancel: &AtomicBool,
    max_results: usize,
) -> Vec<FileEntry> {
    let parsed = SmartQuery::parse(query);
    let mut results = Vec::new();
    let limit = max_results.max(1);

    for item in WalkDir::new(root)
        .min_depth(1)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            if name == "node_modules" || name == ".git" {
                return false;
            }
            if !show_hidden && name.starts_with('.') {
                return false;
            }
            true
        })
    {
        if cancel.load(Ordering::Relaxed) || results.len() >= limit {
            break;
        }
        let Ok(entry) = item else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().to_string();
        if !parsed.matches_name_fast(&name) {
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
        let extension = if is_dir {
            String::new()
        } else {
            path.extension()
                .map(|e| e.to_string_lossy().to_string())
                .unwrap_or_default()
        };
        if !parsed.matches_entry(&name, &extension, is_dir, size) {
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

        results.push(FileEntry {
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
    }

    results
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
pub fn matches_query(name: &str, query_lower: &str) -> bool {
    if query_lower.is_empty() {
        return true;
    }
    let name_lower = name.to_ascii_lowercase();
    if !query_lower.contains('*') {
        return name_lower.contains(query_lower);
    }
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
