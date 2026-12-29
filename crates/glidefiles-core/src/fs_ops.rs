use crate::archive::{create_zip, extract_zip};
use crate::model::format_bytes;
use anyhow::{Context, Result};
use crossbeam_channel::{unbounded, Receiver, Sender};
pub type JobReceiver = Receiver<JobEvent>;
use rayon::prelude::*;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sysinfo::Disks;
use walkdir::WalkDir;

const COPY_BUFFER_SIZE: usize = 1024 * 1024; // 1 MB buffer for high throughput
const LARGE_FILE_THRESHOLD: u64 = 4 * 1024 * 1024; // >= 4 MB copied sequentially to avoid thrashing
const PROGRESS_INTERVAL: Duration = Duration::from_millis(120);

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
        bytes_done: u64,
        bytes_total: u64,
        speed_bps: u64,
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

#[derive(Clone)]
struct FileCopyTask {
    src: PathBuf,
    dst: PathBuf,
    top_index: usize,
}

fn temp_part_path(dst: &Path) -> PathBuf {
    let file_name = dst
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
    let candidate = dst.with_file_name(format!(".{file_name}.gfpart"));
    if !candidate.exists() {
        return candidate;
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    dst.with_file_name(format!(".{file_name}.{stamp}.gfpart"))
}

fn check_free_space(dest_dir: &Path, required_bytes: u64) -> Result<()> {
    if required_bytes == 0 {
        return Ok(());
    }
    let dest_canon = std::fs::canonicalize(dest_dir).unwrap_or_else(|_| dest_dir.to_path_buf());
    let disks = Disks::new_with_refreshed_list();
    let mut best_match: Option<(usize, u64)> = None;
    for disk in disks.list() {
        let mount = disk.mount_point();
        let mount_canon = std::fs::canonicalize(mount).unwrap_or_else(|_| mount.to_path_buf());
        if dest_canon.starts_with(&mount_canon) {
            let len = mount_canon.as_os_str().len();
            if best_match.map(|(best_len, _)| len > best_len).unwrap_or(true) {
                best_match = Some((len, disk.available_space()));
            }
        }
    }
    if let Some((_, available)) = best_match {
        if available > 0 && required_bytes > available {
            anyhow::bail!(
                "Not enough free space on destination drive (need {}, available {})",
                format_bytes(required_bytes),
                format_bytes(available)
            );
        }
    }
    Ok(())
}

/// Copies a single file atomically via a sibling `.gfpart` temp file with 1 MB buffers,
/// instant cancellation, timestamp preservation, and throttled byte progress reporting.
pub fn copy_file_atomic<F>(
    src: &Path,
    dst: &Path,
    cancel: &AtomicBool,
    mut on_bytes: F,
) -> Result<u64>
where
    F: FnMut(u64),
{
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let src_meta = std::fs::metadata(src)?;
    let modified_time = src_meta.modified().ok();
    let mut reader = File::open(src)?;
    let part = temp_part_path(dst);
    let mut writer = match File::create(&part) {
        Ok(f) => f,
        Err(e) => return Err(e.into()),
    };

    let mut buf = vec![0u8; COPY_BUFFER_SIZE];
    let mut copied = 0u64;
    let copy_res: Result<()> = (|| {
        loop {
            if cancel.load(Ordering::Relaxed) {
                anyhow::bail!("Cancelled");
            }
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            writer.write_all(&buf[..n])?;
            copied += n as u64;
            on_bytes(n as u64);
        }
        writer.flush()?;
        Ok(())
    })();

    if let Err(e) = copy_res {
        drop(writer);
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }

    if let Some(mtime) = modified_time {
        let _ = writer.set_modified(mtime);
    }
    drop(writer);

    // On Windows, rename fails if target exists, so remove target first only when replacing.
    #[cfg(windows)]
    if dst.exists() {
        let _ = std::fs::remove_file(dst);
    }

    if let Err(e) = std::fs::rename(&part, dst) {
        let _ = std::fs::remove_file(&part);
        return Err(e.into());
    }

    Ok(copied)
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
            let mut top_pairs: Vec<(PathBuf, PathBuf)> = Vec::new();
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
                top_pairs.push((src.clone(), target));
            }

            if top_pairs.is_empty() {
                let _ = tx.send(JobEvent::Finished {
                    id,
                    label,
                    summary: "Nothing to transfer".to_string(),
                    undo: None,
                });
                return;
            }

            let start_time = Instant::now();
            let last_emit = Arc::new(Mutex::new(Instant::now() - PROGRESS_INTERVAL));
            let bytes_done_atomic = Arc::new(AtomicU64::new(0));
            let done_counter = Arc::new(AtomicUsize::new(0));

            let emit_progress = |cur: usize, total: usize, item: &str, bytes_total: u64| {
                if let Ok(mut last) = last_emit.lock() {
                    if last.elapsed() >= PROGRESS_INTERVAL || cur >= total {
                        *last = Instant::now();
                        let b_done = bytes_done_atomic.load(Ordering::Relaxed);
                        let elapsed = start_time.elapsed().as_secs_f64().max(0.05);
                        let speed = (b_done as f64 / elapsed) as u64;
                        let _ = tx.send(JobEvent::Progress {
                            id,
                            label: label.clone(),
                            done: cur,
                            total: total.max(1),
                            current_item: item.to_string(),
                            bytes_done: b_done,
                            bytes_total,
                            speed_bps: speed,
                        });
                    }
                }
            };

            let mut succeeded_top: Vec<(PathBuf, PathBuf)> = Vec::new();
            let mut failures: Vec<(String, String)> = Vec::new();

            // First pass: for moves, attempt instant same-volume rename before falling back to copy.
            let mut pending_copy_tops: Vec<(usize, PathBuf, PathBuf)> = Vec::new();
            for (idx, (src, dst)) in top_pairs.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    let _ = tx.send(JobEvent::Failed {
                        id,
                        label,
                        error: "Cancelled".to_string(),
                    });
                    return;
                }
                let item_name = src
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();

                let meta = match std::fs::symlink_metadata(src) {
                    Ok(m) => m,
                    Err(e) => {
                        failures.push((item_name, e.to_string()));
                        continue;
                    }
                };
                if meta.file_type().is_dir() && is_same_or_inside(src, dst) {
                    failures.push((
                        item_name,
                        "Cannot copy or move a folder into itself".to_string(),
                    ));
                    continue;
                }

                if is_move && std::fs::rename(src, dst).is_ok() {
                    let cur = done_counter.fetch_add(1, Ordering::Relaxed) + 1;
                    succeeded_top.push((src.clone(), dst.clone()));
                    emit_progress(cur, top_pairs.len(), &item_name, 0);
                    continue;
                }
                pending_copy_tops.push((idx, src.clone(), dst.clone()));
            }

            if !pending_copy_tops.is_empty() {
                // Expand folders into flat file tasks so large folders benefit from parallel small-file copying.
                let mut small_tasks: Vec<FileCopyTask> = Vec::new();
                let mut large_tasks: Vec<FileCopyTask> = Vec::new();
                let mut total_bytes: u64 = 0;
                let mut dirs_to_remove_after_move: Vec<PathBuf> = Vec::new();
                let mut files_to_remove_after_move: Vec<PathBuf> = Vec::new();
                let mut failed_tops: std::collections::HashSet<usize> =
                    std::collections::HashSet::new();

                for (top_idx, src, dst) in &pending_copy_tops {
                    let top_name = src
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let meta = match std::fs::symlink_metadata(src) {
                        Ok(m) => m,
                        Err(e) => {
                            failures.push((top_name, e.to_string()));
                            failed_tops.insert(*top_idx);
                            continue;
                        }
                    };
                    if meta.file_type().is_dir() {
                        if let Err(e) = std::fs::create_dir_all(dst) {
                            failures.push((top_name, e.to_string()));
                            failed_tops.insert(*top_idx);
                            continue;
                        }
                        if is_move {
                            dirs_to_remove_after_move.push(src.clone());
                        }
                        for entry in WalkDir::new(src).min_depth(1).follow_links(false) {
                            if cancel.load(Ordering::Relaxed) {
                                break;
                            }
                            let Ok(entry) = entry else { continue };
                            if entry.file_type().is_symlink() {
                                continue;
                            }
                            let Ok(rel) = entry.path().strip_prefix(src) else {
                                continue;
                            };
                            let target = dst.join(rel);
                            if entry.file_type().is_dir() {
                                let _ = std::fs::create_dir_all(&target);
                            } else {
                                let sz = entry.metadata().map(|m| m.len()).unwrap_or(0);
                                total_bytes = total_bytes.saturating_add(sz);
                                let task = FileCopyTask {
                                    src: entry.path().to_path_buf(),
                                    dst: target,
                                    top_index: *top_idx,
                                };
                                if sz >= LARGE_FILE_THRESHOLD {
                                    large_tasks.push(task);
                                } else {
                                    small_tasks.push(task);
                                }
                            }
                        }
                    } else if meta.file_type().is_symlink() {
                        if is_move {
                            files_to_remove_after_move.push(src.clone());
                        }
                    } else {
                        let sz = meta.len();
                        total_bytes = total_bytes.saturating_add(sz);
                        let task = FileCopyTask {
                            src: src.clone(),
                            dst: dst.clone(),
                            top_index: *top_idx,
                        };
                        if sz >= LARGE_FILE_THRESHOLD {
                            large_tasks.push(task);
                        } else {
                            small_tasks.push(task);
                        }
                        if is_move {
                            files_to_remove_after_move.push(src.clone());
                        }
                    }
                }

                // Pre-check available disk space on destination volume before writing.
                if let Err(e) = check_free_space(&dest_dir, total_bytes) {
                    let _ = tx.send(JobEvent::Failed {
                        id,
                        label,
                        error: e.to_string(),
                    });
                    return;
                }

                let total_files = (small_tasks.len() + large_tasks.len()).max(1);
                let files_done = Arc::new(AtomicUsize::new(0));
                let task_failures: Mutex<Vec<(usize, String, String)>> = Mutex::new(Vec::new());

                // 1) Parallel pool for small files (< 4 MB)
                small_tasks.par_iter().for_each(|task| {
                    if cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    let name = task
                        .src
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let res = copy_file_atomic(&task.src, &task.dst, &cancel, |delta| {
                        bytes_done_atomic.fetch_add(delta, Ordering::Relaxed);
                    });
                    let cur = files_done.fetch_add(1, Ordering::Relaxed) + 1;
                    emit_progress(cur, total_files, &name, total_bytes);
                    if let Err(e) = res {
                        if let Ok(mut f) = task_failures.lock() {
                            f.push((task.top_index, name, e.to_string()));
                        }
                    }
                });

                // 2) Sequential stream for large files (>= 4 MB) to avoid disk thrashing
                for task in &large_tasks {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let name = task
                        .src
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    emit_progress(
                        files_done.load(Ordering::Relaxed) + 1,
                        total_files,
                        &name,
                        total_bytes,
                    );
                    let res = copy_file_atomic(&task.src, &task.dst, &cancel, |delta| {
                        bytes_done_atomic.fetch_add(delta, Ordering::Relaxed);
                        emit_progress(
                            files_done.load(Ordering::Relaxed) + 1,
                            total_files,
                            &name,
                            total_bytes,
                        );
                    });
                    let cur = files_done.fetch_add(1, Ordering::Relaxed) + 1;
                    emit_progress(cur, total_files, &name, total_bytes);
                    if let Err(e) = res {
                        if let Ok(mut f) = task_failures.lock() {
                            f.push((task.top_index, name, e.to_string()));
                        }
                    }
                }

                if cancel.load(Ordering::Relaxed) {
                    let _ = tx.send(JobEvent::Failed {
                        id,
                        label,
                        error: "Cancelled".to_string(),
                    });
                    return;
                }

                if let Ok(f_list) = task_failures.into_inner() {
                    for (top_idx, name, err) in f_list {
                        failed_tops.insert(top_idx);
                        failures.push((name, err));
                    }
                }

                // Clean up sources only for top-level items whose copy succeeded completely.
                if is_move {
                    for (top_idx, src, _) in &pending_copy_tops {
                        if failed_tops.contains(top_idx) {
                            continue;
                        }
                        if dirs_to_remove_after_move.contains(src) {
                            let _ = std::fs::remove_dir_all(src);
                        } else if files_to_remove_after_move.contains(src) {
                            let _ = std::fs::remove_file(src);
                        }
                    }
                }

                for (top_idx, src, dst) in pending_copy_tops {
                    if !failed_tops.contains(&top_idx) {
                        succeeded_top.push((src, dst));
                    }
                }
            }

            if succeeded_top.is_empty() && !failures.is_empty() {
                let (name, err) = &failures[0];
                let msg = if failures.len() == 1 {
                    format!("{name}: {err}")
                } else {
                    format!("{} item(s) failed (first: {name}: {err})", failures.len())
                };
                let _ = tx.send(JobEvent::Failed {
                    id,
                    label,
                    error: msg,
                });
            } else {
                let undo = if succeeded_top.is_empty() {
                    None
                } else if is_move {
                    Some(UndoAction::Move {
                        pairs: succeeded_top.clone(),
                    })
                } else {
                    Some(UndoAction::Copy {
                        created: succeeded_top.iter().map(|(_, dst)| dst.clone()).collect(),
                    })
                };
                let verb = if is_move { "Moved" } else { "Copied" };
                let summary = if failures.is_empty() {
                    format!("{verb} {} item(s)", succeeded_top.len())
                } else {
                    format!(
                        "{verb} {} item(s), {} failed (first: {})",
                        succeeded_top.len(),
                        failures.len(),
                        failures[0].0
                    )
                };
                let _ = tx.send(JobEvent::Finished {
                    id,
                    label,
                    summary,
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
                    bytes_done: 0,
                    bytes_total: 0,
                    speed_bps: 0,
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
                    bytes_done: 0,
                    bytes_total: 0,
                    speed_bps: 0,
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

pub fn spawn_create_zip(
    id: u64,
    sources: Vec<PathBuf>,
    dest_zip: PathBuf,
    tx: Sender<JobEvent>,
) -> JobHandle {
    let cancel = Arc::new(AtomicBool::new(false));
    let zip_name = dest_zip
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "archive.zip".to_string());
    let label = format!("Compressing to {zip_name}");
    let handle = JobHandle {
        id,
        label: label.clone(),
        cancel: cancel.clone(),
    };

    std::thread::Builder::new()
        .name(format!("glide-zipc-{id}"))
        .spawn(move || {
            let res = create_zip(&sources, &dest_zip, |done, total, item| {
                if cancel.load(Ordering::Relaxed) {
                    return false;
                }
                let _ = tx.send(JobEvent::Progress {
                    id,
                    label: label.clone(),
                    done,
                    total: total.max(1),
                    current_item: item.to_string(),
                    bytes_done: 0,
                    bytes_total: 0,
                    speed_bps: 0,
                });
                true
            });
            match res {
                Ok(()) => {
                    let _ = tx.send(JobEvent::Finished {
                        id,
                        label,
                        summary: format!("Created {zip_name}"),
                        undo: Some(UndoAction::Copy {
                            created: vec![dest_zip],
                        }),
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
                            bytes_done: total_bytes,
                            bytes_total: 0,
                            speed_bps: 0,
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

pub fn copy_item_atomic(src: &Path, dst: &Path, cancel: &AtomicBool) -> Result<()> {
    copy_item(src, dst, cancel)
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
                copy_file_atomic(entry.path(), &target, cancel, |_| {})?;
            }
        }
    } else {
        copy_file_atomic(src, dst, cancel, |_| {})?;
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
