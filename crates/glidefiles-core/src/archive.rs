use crate::model::{is_archive_ext, EntryKind, FileEntry};
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use zip::ZipArchive;

/// Lists direct children inside a ZIP archive under `inner_prefix` (e.g. "" or "src/").
pub fn list_zip_dir(archive_path: &Path, inner_prefix: &str) -> Result<Vec<FileEntry>> {
    let file = File::open(archive_path)
        .with_context(|| format!("Failed to open archive {}", archive_path.display()))?;
    let mut zip = ZipArchive::new(file)
        .with_context(|| format!("Invalid or unsupported archive {}", archive_path.display()))?;

    let prefix = inner_prefix.replace('\\', "/");
    let prefix = prefix.trim_matches('/').to_string();
    let prefix_with_slash = if prefix.is_empty() {
        String::new()
    } else {
        format!("{}/", prefix)
    };

    let mut seen: BTreeMap<String, FileEntry> = BTreeMap::new();

    for i in 0..zip.len() {
        let Ok(entry) = zip.by_index_raw(i) else {
            continue;
        };
        let raw_name = entry.name().replace('\\', "/");
        if !prefix_with_slash.is_empty() && !raw_name.starts_with(&prefix_with_slash) {
            continue;
        }
        let remainder = &raw_name[prefix_with_slash.len()..];
        let remainder = remainder.trim_start_matches('/');
        if remainder.is_empty() {
            continue;
        }

        if let Some((dir_name, _rest)) = remainder.split_once('/') {
            if !seen.contains_key(dir_name) {
                let inner_path = format!("{}{}", prefix_with_slash, dir_name);
                seen.insert(
                    dir_name.to_string(),
                    FileEntry {
                        name: dir_name.to_string(),
                        path: archive_path.join(&inner_path),
                        kind: EntryKind::Directory,
                        size: 0,
                        modified_epoch_secs: None,
                        extension: String::new(),
                        is_hidden: dir_name.starts_with('.'),
                        archive_root: Some(archive_path.to_path_buf()),
                        archive_inner: Some(inner_path),
                    },
                );
            }
        } else {
            let ext = Path::new(remainder)
                .extension()
                .map(|e| e.to_string_lossy().to_string())
                .unwrap_or_default();
            let kind = if entry.is_dir() {
                EntryKind::Directory
            } else if is_archive_ext(&ext) {
                EntryKind::Archive
            } else {
                EntryKind::File
            };
            let inner_path = format!("{}{}", prefix_with_slash, remainder);
            seen.insert(
                remainder.to_string(),
                FileEntry {
                    name: remainder.to_string(),
                    path: archive_path.join(&inner_path),
                    kind,
                    size: entry.size(),
                    modified_epoch_secs: None,
                    extension: ext,
                    is_hidden: remainder.starts_with('.'),
                    archive_root: Some(archive_path.to_path_buf()),
                    archive_inner: Some(inner_path),
                },
            );
        }
    }

    Ok(seen.into_values().collect())
}

/// Reads up to `max_bytes` of a text/preview entry directly from a ZIP archive.
pub fn read_zip_entry_prefix(
    archive_path: &Path,
    inner_path: &str,
    max_bytes: usize,
) -> Result<Vec<u8>> {
    let file = File::open(archive_path)?;
    let mut zip = ZipArchive::new(file)?;
    let mut entry = zip.by_name(inner_path)?;
    let mut buf = Vec::with_capacity(max_bytes.min(entry.size() as usize));
    let mut limited = (&mut entry).take(max_bytes as u64);
    limited.read_to_end(&mut buf)?;
    Ok(buf)
}

/// Extracts an entire ZIP archive into `dest_dir` with progress callback.
pub fn extract_zip(
    archive_path: &Path,
    dest_dir: &Path,
    mut on_progress: impl FnMut(usize, usize, &str) -> bool,
) -> Result<()> {
    let file = File::open(archive_path)?;
    let mut zip = ZipArchive::new(file)?;
    let total = zip.len();
    std::fs::create_dir_all(dest_dir)?;

    for i in 0..total {
        let mut entry = zip.by_index(i)?;
        let Some(rel_path) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let label = rel_path.to_string_lossy().to_string();
        if !on_progress(i + 1, total, &label) {
            anyhow::bail!("Extraction cancelled");
        }
        let out_path = dest_dir.join(rel_path);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path)?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut outfile = File::create(&out_path)?;
            io::copy(&mut entry, &mut outfile)?;
        }
    }
    Ok(())
}
