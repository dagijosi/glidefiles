use crate::archive::list_zip_dir;
use crate::model::{is_archive_ext, sort_entries, EntryKind, FileEntry, Location, SortColumn, SortDirection};
use crossbeam_channel::{unbounded, Receiver, Sender};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Instant, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub enum FolderLoadEvent {
    Loaded {
        request_id: u64,
        location: Location,
        entries: Vec<FileEntry>,
        elapsed_ms: f64,
    },
    Error {
        request_id: u64,
        location: Location,
        message: String,
    },
}

/// Asynchronous, cancellable directory loader.
/// All filesystem I/O runs on a worker thread so the UI thread never freezes.
pub struct FolderLoader {
    next_id: AtomicU64,
    active_cancel: Option<Arc<AtomicBool>>,
    tx: Sender<FolderLoadEvent>,
    pub rx: Receiver<FolderLoadEvent>,
}

impl Default for FolderLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl FolderLoader {
    pub fn new() -> Self {
        let (tx, rx) = unbounded();
        Self {
            next_id: AtomicU64::new(1),
            active_cancel: None,
            tx,
            rx,
        }
    }

    pub fn request_load(
        &mut self,
        location: Location,
        sort_col: SortColumn,
        sort_dir: SortDirection,
    ) -> u64 {
        // Cancel any in-flight load immediately so slow network drives never stall navigation.
        if let Some(prev) = self.active_cancel.take() {
            prev.store(true, Ordering::Relaxed);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.active_cancel = Some(cancel.clone());

        let request_id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let tx = self.tx.clone();

        std::thread::Builder::new()
            .name(format!("glide-load-{request_id}"))
            .spawn(move || {
                let start = Instant::now();
                let result = match &location {
                    Location::Filesystem(path) => read_fs_dir(path, &cancel),
                    Location::Archive { archive, inner } => list_zip_dir(archive, inner),
                };
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                match result {
                    Ok(mut entries) => {
                        sort_entries(&mut entries, sort_col, sort_dir);
                        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
                        let _ = tx.send(FolderLoadEvent::Loaded {
                            request_id,
                            location,
                            entries,
                            elapsed_ms,
                        });
                    }
                    Err(e) => {
                        let _ = tx.send(FolderLoadEvent::Error {
                            request_id,
                            location,
                            message: e.to_string(),
                        });
                    }
                }
            })
            .ok();

        request_id
    }
}

pub fn read_fs_dir(path: &Path, cancel: &AtomicBool) -> anyhow::Result<Vec<FileEntry>> {
    let read_dir = std::fs::read_dir(path)?;
    let mut entries = Vec::with_capacity(256);

    for item in read_dir {
        if cancel.load(Ordering::Relaxed) {
            return Ok(Vec::new());
        }
        let Ok(dir_entry) = item else {
            continue;
        };
        let entry_path = dir_entry.path();
        let name = dir_entry.file_name().to_string_lossy().to_string();
        let file_type = dir_entry.file_type().ok();
        let is_symlink = file_type.map(|ft| ft.is_symlink()).unwrap_or(false);
        let is_dir = file_type.map(|ft| ft.is_dir()).unwrap_or(false);

        let meta = dir_entry.metadata().ok();
        let is_hidden = is_hidden_entry(&name, &entry_path, is_symlink, meta.as_ref());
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
            entry_path
                .extension()
                .map(|e| e.to_string_lossy().to_string())
                .unwrap_or_default()
        };

        let kind = if is_symlink {
            EntryKind::Symlink
        } else if is_dir {
            EntryKind::Directory
        } else if is_archive_ext(&extension) {
            EntryKind::Archive
        } else {
            EntryKind::File
        };

        entries.push(FileEntry {
            name,
            path: entry_path,
            kind,
            size,
            modified_epoch_secs,
            extension,
            is_hidden,
            archive_root: None,
            archive_inner: None,
        });
    }

    Ok(entries)
}

#[cfg(windows)]
fn is_hidden_entry(
    name: &str,
    path: &Path,
    is_symlink: bool,
    meta: Option<&std::fs::Metadata>,
) -> bool {
    use std::os::windows::fs::MetadataExt;
    if name.starts_with('.') {
        return true;
    }
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
    const MASK: u32 = FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM;

    // On Windows, legacy junctions (Application Data, Local Settings, NetHood, etc.)
    // have HIDDEN/SYSTEM on the reparse point itself, so check symlink_metadata for links.
    if !is_symlink {
        if let Some(m) = meta {
            if (m.file_attributes() & MASK) != 0 {
                return true;
            }
            return false;
        }
    }
    std::fs::symlink_metadata(path)
        .map(|m| (m.file_attributes() & MASK) != 0)
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn is_hidden_entry(
    name: &str,
    _path: &Path,
    _is_symlink: bool,
    _meta: Option<&std::fs::Metadata>,
) -> bool {
    name.starts_with('.')
}
