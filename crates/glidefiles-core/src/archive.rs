use crate::model::{is_archive_ext, EntryKind, FileEntry};
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use zip::ZipArchive;

const MAX_ARCHIVE_ENTRIES: usize = 50_000;
const MAX_EXTRACT_TOTAL_BYTES: u64 = 2 * 1024 * 1024 * 1024; // 2 GiB safety cap
const MAX_EXTRACT_SINGLE_FILE_BYTES: u64 = 1 * 1024 * 1024 * 1024; // 1 GiB per file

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

    let total = zip.len().min(MAX_ARCHIVE_ENTRIES);
    for i in 0..total {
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

/// Extracts an entire ZIP archive into `dest_dir` with progress callback and size guards.
pub fn extract_zip(
    archive_path: &Path,
    dest_dir: &Path,
    mut on_progress: impl FnMut(usize, usize, &str) -> bool,
) -> Result<()> {
    let file = File::open(archive_path)?;
    let mut zip = ZipArchive::new(file)?;
    let total = zip.len();
    if total > MAX_ARCHIVE_ENTRIES {
        anyhow::bail!(
            "Archive has too many entries ({total} > {MAX_ARCHIVE_ENTRIES})"
        );
    }
    std::fs::create_dir_all(dest_dir)?;

    let mut total_written: u64 = 0;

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
            let remaining = MAX_EXTRACT_TOTAL_BYTES.saturating_sub(total_written);
            if remaining == 0 {
                anyhow::bail!("Extraction aborted: archive exceeds 2 GiB safety limit");
            }
            let file_limit = remaining.min(MAX_EXTRACT_SINGLE_FILE_BYTES);
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut outfile = File::create(&out_path)?;
            let mut limited = (&mut entry).take(file_limit + 1);
            let written = io::copy(&mut limited, &mut outfile)?;
            if written > file_limit {
                drop(outfile);
                let _ = std::fs::remove_file(&out_path);
                anyhow::bail!(
                    "Extraction aborted: '{}' exceeds uncompressed safety limit",
                    label
                );
            }
            total_written = total_written.saturating_add(written);
        }
    }
    Ok(())
}

/// Compresses one or more files/folders into a ZIP archive with progress & cancellation.
pub fn create_zip(
    sources: &[std::path::PathBuf],
    dest_zip: &Path,
    mut on_progress: impl FnMut(usize, usize, &str) -> bool,
) -> Result<()> {
    use zip::write::SimpleFileOptions;
    use zip::CompressionMethod;

    // Collect concrete file entries first so progress is accurate.
    let mut files: Vec<(std::path::PathBuf, String)> = Vec::new();
    for src in sources {
        let Some(base_name) = src.file_name().map(|n| n.to_string_lossy().to_string()) else {
            continue;
        };
        if src.is_dir() {
            for entry in walkdir::WalkDir::new(src).follow_links(false) {
                let Ok(entry) = entry else { continue };
                if !entry.file_type().is_file() {
                    continue;
                }
                let Ok(rel) = entry.path().strip_prefix(src) else {
                    continue;
                };
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                files.push((entry.path().to_path_buf(), format!("{base_name}/{rel_str}")));
            }
        } else if src.is_file() {
            files.push((src.clone(), base_name));
        }
    }

    let part_path = dest_zip.with_extension("zip.gfpart");
    let file = File::create(&part_path)?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let total = files.len().max(1);

    let res: Result<()> = (|| {
        for (idx, (src_path, archive_name)) in files.iter().enumerate() {
            if !on_progress(idx + 1, total, archive_name) {
                anyhow::bail!("Compression cancelled");
            }
            zip.start_file(archive_name, opts)?;
            let mut input = File::open(src_path)?;
            io::copy(&mut input, &mut zip)?;
        }
        zip.finish()?;
        Ok(())
    })();

    if let Err(e) = res {
        let _ = std::fs::remove_file(&part_path);
        return Err(e);
    }

    #[cfg(windows)]
    if dest_zip.exists() {
        let _ = std::fs::remove_file(dest_zip);
    }
    if let Err(e) = std::fs::rename(&part_path, dest_zip) {
        let _ = std::fs::remove_file(&part_path);
        return Err(e.into());
    }
    Ok(())
}
