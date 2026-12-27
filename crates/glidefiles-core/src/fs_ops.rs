use crate::archive::extract_zip;
use anyhow::{Context, Result};
use crossbeam_channel::{unbounded, Receiver, Sender};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use walkdir::WalkDir;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPolicy {
    KeepBoth,
    Overwrite,
    Skip,
}

#[derive(Debug, Clone)]
pub enum JobKind {
    Copy,
    Move,
    DeleteTrash,
    DeletePermanent,
    ExtractZip,
}

#[derive(Debug, Clone)]
pub enum UndoAction {
    Rename { from: PathBuf, to: PathBuf },
    CreateDir { path: PathBuf },
    Move { pairs: Vec<(PathBuf, PathBuf)> },
    Copy { created: Vec<PathBuf> },
}

#[derive(Debug, Clone)]
pub enum JobEvent {
    Progress {
        id: u64,
        label: String,
        done: usize,
        total: usize,
        current_item: String,
    },
    Finished {
        id: u64,
        label: String,
        summary: String,
        undo: Option<UndoAction>,
    },
    Failed {
        id: u64,
        label: String,
        error: String,
    },
}

#[derive(Clone)]
pub struct JobHandle {
    pub id: u64,
    pub label: String,
    pub cancel: Arc<AtomicBool>,
}

impl JobHandle {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

pub fn create_job_channel() -> (Sender<JobEvent>, Receiver<JobEvent>) {
    unbounded()
}

/// Validates a single folder or file name (no separators, traversal, NUL, or reserved Windows names).
pub fn validate_entry_name(name: &str) -> Result<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        anyhow::bail!("Name cannot be empty");
    }
    if trimmed == "." || trimmed == ".." {
        anyhow::bail!("Name cannot be '.' or '..'");
    }
    if trimmed.ends_with('.') || trimmed.ends_with(' ') {
        anyhow::bail!("Name cannot end with a dot or space");
    }
    if trimmed
        .chars()
        .any(|c| matches!(c, '/' | '\\' | '\0' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
    {
        anyhow::bail!("Name contains invalid characters");
    }
    let stem = trimmed
        .split('.')
        .next()
        .unwrap_or(trimmed)
        .to_ascii_uppercase();
    let is_reserved = matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    );
    if is_reserved {
        anyhow::bail!("'{}' is a reserved system name", stem);
    }
    Ok(trimmed.to_string())
}

fn is_same_or_inside(src: &Path, dst: &Path) -> bool {
    let src_canon = std::fs::canonicalize(src).unwrap_or_else(|_| src.to_path_buf());
    let dst_parent = dst.parent().unwrap_or(dst);
    let dst_canon = std::fs::canonicalize(dst_parent)
        .map(|p| {
            if let Some(name) = dst.file_name() {
                p.join(name)
            } else {
                p
            }
        })
        .unwrap_or_else(|_| dst.to_path_buf());
    dst_canon == src_canon || dst_canon.starts_with(&src_canon)
}

pub fn unique_dest_path(dest_dir: &Path, file_name: &str) -> PathBuf {
    let candidate = dest_dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| file_name.to_string());
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();

    for n in 1..=9999 {
        let name = format!("{stem} ({n}){ext}");
        let next = dest_dir.join(name);
        if !next.exists() {
            return next;
        }
    }
    dest_dir.join(format!("{stem}_copy{ext}"))
}

pub fn spawn_copy_or_move(
    id: u64,
    sources: Vec<PathBuf>,
    dest_dir: PathBuf,
    is_move: bool,
    policy: ConflictPolicy,
    tx: Sender<JobEvent>,
) -> JobHandle {
    let cancel = Arc::new(AtomicBool::new(false));
    let label = if is_move {
        format!("Moving {} item(s)", sources.len())
    } else {
        format!("Copying {} item(s)", sources.len())
    };
    let handle = JobHandle {
        id,
        label: label.clone(),
        cancel: cancel.clone(),
    };

    std::thread::Builder::new()
        .name(format!("glide-job-{id}"))
        .spawn(move || {
            let mut pairs: Vec<(PathBuf, PathBuf)> = Vec::new();
            for src in &sources {
                let Some(name) = src.file_name().map(|n| n.to_string_lossy().to_string()) else {
                    continue;
                };
                let target = match policy {
                    ConflictPolicy::KeepBoth => unique_dest_path(&dest_dir, &name),
                    ConflictPolicy::Overwrite | ConflictPolicy::Skip => dest_dir.join(&name),
                };
                if policy == ConflictPolicy::Skip && target.exists() {
                    continue;
                }
                pairs.push((src.clone(), target));
            }

            let total = pairs.len().max(1);
            let done_counter = AtomicUsize::new(0);

            // Fast parallel execution for multiple small files, just like RustyFiles' engine.
            let results: Vec<Result<(PathBuf, PathBuf)>> = pairs
                .par_iter()
                .map(|(src, dst)| {
                    if cancel.load(Ordering::Relaxed) {
                        anyhow::bail!("Cancelled");
                    }
                    let item_name = src
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let cur = done_counter.fetch_add(1, Ordering::Relaxed) + 1;
                    let _ = tx.send(JobEvent::Progress {
                        id,
                        label: label.clone(),
                        done: cur,
                        total,
                        current_item: item_name,
                    });

                    if is_move {
                        move_item(src, dst, &cancel)?;
                    } else {
                        copy_item(src, dst, &cancel)?;
                    }
                    Ok((src.clone(), dst.clone()))
                })
                .collect();

            let mut succeeded = Vec::new();
            let mut first_err: Option<String> = None;
            for res in results {
                match res {
                    Ok(pair) => succeeded.push(pair),
                    Err(e) => {
                        if first_err.is_none() {
                            first_err = Some(e.to_string());
                        }
                    }
                }
            }

            if let Some(err) = first_err {
                let _ = tx.send(JobEvent::Failed {
                    id,
                    label,
                    error: err,
                });
            } else {
                let undo = if succeeded.is_empty() {
                    None
                } else if is_move {
                    Some(UndoAction::Move { pairs: succeeded.clone() })
                } else {
                    Some(UndoAction::Copy {
                        created: succeeded.iter().map(|(_, dst)| dst.clone()).collect(),
                    })
                };
                let verb = if is_move { "Moved" } else { "Copied" };
                let _ = tx.send(JobEvent::Finished {
                    id,
                    label,
                    summary: format!("{verb} {} item(s)", succeeded.len()),
                    undo,
                });
            }
        })
        .ok();

    handle
}

pub fn spawn_delete(
    id: u64,
    targets: Vec<PathBuf>,
    permanent: bool,
    tx: Sender<JobEvent>,
) -> JobHandle {
    let cancel = Arc::new(AtomicBool::new(false));
    let label = if permanent {
        format!("Permanently deleting {} item(s)", targets.len())
    } else {
        format!("Moving {} item(s) to Trash", targets.len())
    };
    let handle = JobHandle {
        id,
        label: label.clone(),
        cancel: cancel.clone(),
    };

    std::thread::Builder::new()
        .name(format!("glide-del-{id}"))
        .spawn(move || {
            let total = targets.len().max(1);
            let mut count = 0usize;
            for (idx, path) in targets.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    let _ = tx.send(JobEvent::Failed {
                        id,
                        label,
                        error: "Cancelled".to_string(),
                    });
                    return;
                }
                let item_name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                let _ = tx.send(JobEvent::Progress {
                    id,
                    label: label.clone(),
                    done: idx + 1,
                    total,
                    current_item: item_name,
                });
                let res = if permanent {
                    let meta = std::fs::symlink_metadata(path);
                    match meta {
                        Ok(m) if m.file_type().is_symlink() => {
                            // Remove the symlink/junction itself without recursing into target.
                            #[cfg(windows)]
                            {
                                std::fs::remove_dir(path)
                                    .or_else(|_| std::fs::remove_file(path))
                            }
                            #[cfg(not(windows))]
                            {
                                std::fs::remove_file(path)
                            }
                        }
                        Ok(m) if m.file_type().is_dir() => std::fs::remove_dir_all(path),
                        Ok(_) => std::fs::remove_file(path),
                        Err(e) => Err(e),
                    }
                    .map_err(|e| anyhow::anyhow!(e))
                } else {
                    trash::delete(path).map_err(|e| anyhow::anyhow!(e))
                };
                if let Err(e) = res {
                    let _ = tx.send(JobEvent::Failed {
                        id,
                        label,
                        error: e.to_string(),
                    });
                    return;
                }
                count += 1;
            }
            let _ = tx.send(JobEvent::Finished {
                id,
                label,
                summary: if permanent {
                    format!("Deleted {count} item(s)")
                } else {
                    format!("Sent {count} item(s) to Trash")
                },
                undo: None,
            });
        })
        .ok();

    handle
}

pub fn spawn_extract_zip(
    id: u64,
    archive_path: PathBuf,
    dest_dir: PathBuf,
    tx: Sender<JobEvent>,
) -> JobHandle {
    let cancel = Arc::new(AtomicBool::new(false));
    let label = format!(
        "Extracting {}",
        archive_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "archive".to_string())
    );
    let handle = JobHandle {
        id,
        label: label.clone(),
        cancel: cancel.clone(),
    };

    std::thread::Builder::new()
        .name(format!("glide-zip-{id}"))
        .spawn(move || {
            let res = extract_zip(&archive_path, &dest_dir, |done, total, item| {
                if cancel.load(Ordering::Relaxed) {
                    return false;
                }
                let _ = tx.send(JobEvent::Progress {
                    id,
                    label: label.clone(),
                    done,
                    total: total.max(1),
                    current_item: item.to_string(),
                });
                true
            });
            match res {
                Ok(()) => {
                    let _ = tx.send(JobEvent::Finished {
                        id,
                        label,
                        summary: format!("Extracted to {}", dest_dir.display()),
                        undo: None,
                    });
                }
                Err(e) => {
                    let _ = tx.send(JobEvent::Failed {
                        id,
                        label,
                        error: e.to_string(),
                    });
                }
            }
        })
        .ok();

    handle
}

/// Computes a single transformed filename for bulk rename (preserving extension).
pub fn compute_bulk_rename_name(
    original: &str,
    is_dir: bool,
    find: &str,
    replace: &str,
    prefix: &str,
    suffix: &str,
    number_index: Option<usize>,
) -> String {
    let (stem, ext) = if is_dir {
        (original, "")
    } else if let Some(dot) = original.rfind('.') {
        if dot > 0 {
            (&original[..dot], &original[dot..])
        } else {
            (original, "")
        }
    } else {
        (original, "")
    };

    let replaced = if find.is_empty() {
        stem.to_string()
    } else {
        stem.replace(find, replace)
    };

    if let Some(idx) = number_index {
        format!("{prefix}{replaced}{suffix}_{idx:02}{ext}")
    } else {
        format!("{prefix}{replaced}{suffix}{ext}")
    }
}

/// On-demand cancellable folder size calculation (never runs automatically during browsing).
pub fn spawn_folder_size(id: u64, dir: PathBuf, tx: Sender<JobEvent>) -> JobHandle {
    let cancel = Arc::new(AtomicBool::new(false));
    let label = format!(
        "Sizing {}",
        dir.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| dir.to_string_lossy().to_string())
    );
    let handle = JobHandle {
        id,
        label: label.clone(),
        cancel: cancel.clone(),
    };

    std::thread::Builder::new()
        .name(format!("glide-size-{id}"))
        .spawn(move || {
            let mut total_bytes: u64 = 0;
            let mut file_count: usize = 0;
            let mut dir_count: usize = 0;

            for item in WalkDir::new(&dir).min_depth(1).follow_links(false) {
                if cancel.load(Ordering::Relaxed) {
                    let _ = tx.send(JobEvent::Failed {
                        id,
                        label,
                        error: "Cancelled".to_string(),
                    });
                    return;
                }
                let Ok(entry) = item else {
                    continue;
                };
                if entry.file_type().is_dir() {
                    dir_count += 1;
                } else if entry.file_type().is_file() {
                    file_count += 1;
                    if let Ok(m) = entry.metadata() {
                        total_bytes = total_bytes.saturating_add(m.len());
                    }
                    if file_count % 500 == 0 {
                        let _ = tx.send(JobEvent::Progress {
                            id,
                            label: label.clone(),
                            done: file_count,
                            total: file_count + 500,
                            current_item: crate::model::format_bytes(total_bytes),
                        });
                    }
                }
            }

            let _ = tx.send(JobEvent::Finished {
                id,
                label,
                summary: format!(
                    "{}: {} ({} files, {} folders)",
                    dir.file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "Folder".to_string()),
                    crate::model::format_bytes(total_bytes),
                    file_count,
                    dir_count
                ),
                undo: None,
            });
        })
        .ok();

    handle
}

pub fn apply_undo(action: UndoAction) -> Result<String> {
    match action {
        UndoAction::Rename { from, to } => {
            std::fs::rename(&to, &from)
                .with_context(|| format!("Failed to undo rename of {}", to.display()))?;
            Ok(format!("Restored name to {}", from.file_name().unwrap_or_default().to_string_lossy()))
        }
        UndoAction::CreateDir { path } => {
            std::fs::remove_dir(&path)
                .with_context(|| format!("Failed to remove created folder {}", path.display()))?;
            Ok("Removed newly created folder".to_string())
        }
        UndoAction::Move { pairs } => {
            let never = AtomicBool::new(false);
            for (src, dst) in &pairs {
                move_item(dst, src, &never)?;
            }
            Ok(format!("Moved {} item(s) back", pairs.len()))
        }
        UndoAction::Copy { created } => {
            for p in &created {
                trash::delete(p)?;
            }
            Ok(format!("Removed {} copied item(s) to Trash", created.len()))
        }
    }
}

fn copy_item(src: &Path, dst: &Path, cancel: &AtomicBool) -> Result<()> {
    let meta = std::fs::symlink_metadata(src)?;
    if meta.file_type().is_dir() {
        if is_same_or_inside(src, dst) {
            anyhow::bail!("Cannot copy or move a folder into itself");
        }
        std::fs::create_dir_all(dst)?;
        for entry in WalkDir::new(src).min_depth(1).follow_links(false) {
            if cancel.load(Ordering::Relaxed) {
                anyhow::bail!("Cancelled");
            }
            let entry = entry?;
            let rel = entry.path().strip_prefix(src)?;
            let target = dst.join(rel);
            if entry.file_type().is_symlink() {
                continue;
            }
            if entry.file_type().is_dir() {
                std::fs::create_dir_all(&target)?;
            } else {
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::copy(entry.path(), &target)?;
            }
        }
    } else {
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(src, dst)?;
    }
    Ok(())
}

fn move_item(src: &Path, dst: &Path, cancel: &AtomicBool) -> Result<()> {
    let meta = std::fs::symlink_metadata(src)?;
    if meta.file_type().is_dir() && is_same_or_inside(src, dst) {
        anyhow::bail!("Cannot move a folder into itself");
    }
    if std::fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    // Cross-device fallback: cancellable copy then remove source.
    copy_item(src, dst, cancel)?;
    if meta.file_type().is_symlink() {
        #[cfg(windows)]
        {
            std::fs::remove_dir(src).or_else(|_| std::fs::remove_file(src))?;
        }
        #[cfg(not(windows))]
        {
            std::fs::remove_file(src)?;
        }
    } else if meta.file_type().is_dir() {
        std::fs::remove_dir_all(src)?;
    } else {
        std::fs::remove_file(src)?;
    }
    Ok(())
}
