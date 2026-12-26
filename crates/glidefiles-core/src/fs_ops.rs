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
                        move_item(src, dst)?;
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
                    if path.is_dir() {
                        std::fs::remove_dir_all(path)
                    } else {
                        std::fs::remove_file(path)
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
            for (src, dst) in &pairs {
                move_item(dst, src)?;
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
    if src.is_dir() {
        std::fs::create_dir_all(dst)?;
        for entry in WalkDir::new(src).min_depth(1) {
            if cancel.load(Ordering::Relaxed) {
                anyhow::bail!("Cancelled");
            }
            let entry = entry?;
            let rel = entry.path().strip_prefix(src)?;
            let target = dst.join(rel);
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

fn move_item(src: &Path, dst: &Path) -> Result<()> {
    if std::fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    // Cross-device fallback: copy then delete.
    let never = AtomicBool::new(false);
    copy_item(src, dst, &never)?;
    if src.is_dir() {
        std::fs::remove_dir_all(src)?;
    } else {
        std::fs::remove_file(src)?;
    }
    Ok(())
}
