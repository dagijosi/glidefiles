use crate::archive::{list_zip_dir, read_zip_entry_prefix};
use crate::model::{format_bytes, FileEntry};
use crossbeam_channel::{unbounded, Receiver, Sender};
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

const MAX_TEXT_PREVIEW_BYTES: usize = 64 * 1024;
const MAX_IMAGE_PREVIEW_BYTES: u64 = 25 * 1024 * 1024; // 25 MiB guard against image OOM/DoS

#[derive(Debug, Clone)]
pub enum PreviewContent {
    Text {
        title: String,
        body: String,
        truncated: bool,
    },
    Image {
        title: String,
        path: PathBuf,
        size_bytes: u64,
    },
    ArchiveList {
        title: String,
        items: Vec<String>,
        total_items: usize,
    },
    DirectoryInfo {
        title: String,
        child_count: usize,
    },
    BinaryInfo {
        title: String,
        kind: String,
        size_bytes: u64,
    },
    Error {
        title: String,
        message: String,
    },
}

pub struct PreviewEvent {
    pub request_id: u64,
    pub content: PreviewContent,
}

/// Off-thread loader for Spacebar / DirectLook previews.
pub struct PreviewLoader {
    next_id: AtomicU64,
    active_cancel: Option<Arc<AtomicBool>>,
    tx: Sender<PreviewEvent>,
    pub rx: Receiver<PreviewEvent>,
}

impl Default for PreviewLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl PreviewLoader {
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

    pub fn request(&mut self, entry: FileEntry) -> u64 {
        self.cancel_active();
        let cancel = Arc::new(AtomicBool::new(false));
        self.active_cancel = Some(cancel.clone());
        let request_id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let tx = self.tx.clone();
        std::thread::Builder::new()
            .name(format!("glide-prev-{request_id}"))
            .spawn(move || {
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                let content = load_preview(&entry);
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                let _ = tx.send(PreviewEvent { request_id, content });
            })
            .ok();
        request_id
    }
}

pub fn load_preview(entry: &FileEntry) -> PreviewContent {
    let title = entry.name.clone();

    if let (Some(archive), Some(inner)) = (&entry.archive_root, &entry.archive_inner) {
        if entry.is_dir() {
            return match list_zip_dir(archive, inner) {
                Ok(items) => PreviewContent::DirectoryInfo {
                    title,
                    child_count: items.len(),
                },
                Err(e) => PreviewContent::Error {
                    title,
                    message: e.to_string(),
                },
            };
        }
        return match read_zip_entry_prefix(archive, inner, MAX_TEXT_PREVIEW_BYTES) {
            Ok(bytes) => {
                if bytes.iter().take(512).any(|b| *b == 0) {
                    PreviewContent::BinaryInfo {
                        title,
                        kind: entry.type_label(),
                        size_bytes: entry.size,
                    }
                } else {
                    PreviewContent::Text {
                        title,
                        body: String::from_utf8_lossy(&bytes).to_string(),
                        truncated: entry.size as usize > MAX_TEXT_PREVIEW_BYTES,
                    }
                }
            }
            Err(e) => PreviewContent::Error {
                title,
                message: e.to_string(),
            },
        };
    }

    if entry.is_dir() {
        let count = std::fs::read_dir(&entry.path)
            .map(|rd| rd.count())
            .unwrap_or(0);
        return PreviewContent::DirectoryInfo {
            title,
            child_count: count,
        };
    }

    if entry.is_archive() {
        return match list_zip_dir(&entry.path, "") {
            Ok(items) => {
                let total_items = items.len();
                let names = items
                    .into_iter()
                    .take(80)
                    .map(|it| {
                        if it.is_dir() {
                            format!("📁 {}/", it.name)
                        } else {
                            format!("📄 {}  ({})", it.name, format_bytes(it.size))
                        }
                    })
                    .collect();
                PreviewContent::ArchiveList {
                    title,
                    items: names,
                    total_items,
                }
            }
            Err(e) => PreviewContent::Error {
                title,
                message: e.to_string(),
            },
        };
    }

    let ext = entry.extension.to_ascii_lowercase();
    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico") {
        if entry.size > MAX_IMAGE_PREVIEW_BYTES {
            return PreviewContent::BinaryInfo {
                title,
                kind: format!("Image too large to preview ({})", format_bytes(entry.size)),
                size_bytes: entry.size,
            };
        }
        return PreviewContent::Image {
            title,
            path: entry.path.clone(),
            size_bytes: entry.size,
        };
    }

    match File::open(&entry.path) {
        Ok(mut f) => {
            let mut buf = vec![0u8; MAX_TEXT_PREVIEW_BYTES.min(entry.size as usize).max(1)];
            match f.read(&mut buf) {
                Ok(n) => {
                    buf.truncate(n);
                    let looks_binary = buf.iter().take(512).any(|b| *b == 0);
                    if looks_binary && entry.size > 0 {
                        PreviewContent::BinaryInfo {
                            title,
                            kind: entry.type_label(),
                            size_bytes: entry.size,
                        }
                    } else {
                        PreviewContent::Text {
                            title,
                            body: String::from_utf8_lossy(&buf).to_string(),
                            truncated: entry.size as usize > MAX_TEXT_PREVIEW_BYTES,
                        }
                    }
                }
                Err(e) => PreviewContent::Error {
                    title,
                    message: e.to_string(),
                },
            }
        }
        Err(e) => PreviewContent::Error {
            title,
            message: e.to_string(),
        },
    }
}
