use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntryKind {
    Directory,
    File,
    Archive,
    Symlink,
}

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub name: String,
    pub path: PathBuf,
    pub kind: EntryKind,
    pub size: u64,
    pub modified_epoch_secs: Option<i64>,
    pub extension: String,
    pub is_hidden: bool,
    /// When browsing inside a ZIP archive, stores the archive file path.
    pub archive_root: Option<PathBuf>,
    /// When browsing inside a ZIP archive, stores the inner entry path.
    pub archive_inner: Option<String>,
}

impl FileEntry {
    pub fn is_dir(&self) -> bool {
        self.kind == EntryKind::Directory
    }

    pub fn is_archive(&self) -> bool {
        self.kind == EntryKind::Archive
    }

    pub fn type_label(&self) -> String {
        match self.kind {
            EntryKind::Directory => "Folder".to_string(),
            EntryKind::Symlink => "Shortcut".to_string(),
            EntryKind::Archive => {
                if self.extension.is_empty() {
                    "Archive".to_string()
                } else {
                    format!("{} Archive", self.extension.to_uppercase())
                }
            }
            EntryKind::File => {
                if self.extension.is_empty() {
                    "File".to_string()
                } else {
                    format!("{} File", self.extension.to_uppercase())
                }
            }
        }
    }

    pub fn human_size_with(&self, units: SizeUnits) -> String {
        if self.kind == EntryKind::Directory {
            return "—".to_string();
        }
        format_bytes_with(self.size, units)
    }

    pub fn human_size(&self) -> String {
        self.human_size_with(SizeUnits::Binary)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SizeUnits {
    #[default]
    Binary,
    Decimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DateFormat {
    #[default]
    Absolute,
    Relative,
}

pub fn format_bytes(bytes: u64) -> String {
    format_bytes_with(bytes, SizeUnits::Binary)
}

pub fn format_bytes_with(bytes: u64, units: SizeUnits) -> String {
    let (base, labels): (f64, [&str; 5]) = match units {
        SizeUnits::Binary => (1024.0, ["B", "KB", "MB", "GB", "TB"]),
        SizeUnits::Decimal => (1000.0, ["B", "KB", "MB", "GB", "TB"]),
    };
    if (bytes as f64) < base {
        return format!("{} B", bytes);
    }
    let mut value = bytes as f64;
    let mut unit_idx = 0;
    while value >= base && unit_idx < labels.len() - 1 {
        value /= base;
        unit_idx += 1;
    }
    if value >= 100.0 {
        format!("{:.0} {}", value, labels[unit_idx])
    } else if value >= 10.0 {
        format!("{:.1} {}", value, labels[unit_idx])
    } else {
        format!("{:.2} {}", value, labels[unit_idx])
    }
}

pub fn format_timestamp(epoch_secs: Option<i64>) -> String {
    format_timestamp_with(epoch_secs, DateFormat::Absolute)
}

pub fn format_timestamp_with(epoch_secs: Option<i64>, fmt: DateFormat) -> String {
    let Some(secs) = epoch_secs else {
        return "—".to_string();
    };
    let Some(dt) = chrono::DateTime::from_timestamp(secs, 0) else {
        return "—".to_string();
    };
    if fmt == DateFormat::Relative {
        let now = chrono::Utc::now().timestamp();
        let diff = now.saturating_sub(secs);
        if diff < 0 {
            return "in future".to_string();
        }
        if diff < 60 {
            return "just now".to_string();
        }
        if diff < 3600 {
            return format!("{}m ago", diff / 60);
        }
        if diff < 86_400 {
            return format!("{}h ago", diff / 3600);
        }
        if diff < 86_400 * 7 {
            let days = diff / 86_400;
            return if days == 1 {
                "Yesterday".to_string()
            } else {
                format!("{days}d ago")
            };
        }
    }
    let local: chrono::DateTime<chrono::Local> = dt.into();
    local.format("%Y-%m-%d  %H:%M").to_string()
}

pub fn is_archive_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "zip" | "jar" | "whl" | "epub" | "docx" | "xlsx"
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortColumn {
    Name,
    Size,
    Type,
    Modified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortDirection {
    Ascending,
    Descending,
}

impl SortDirection {
    pub fn toggled(self) -> Self {
        match self {
            SortDirection::Ascending => SortDirection::Descending,
            SortDirection::Descending => SortDirection::Ascending,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    Filesystem(PathBuf),
    Archive { archive: PathBuf, inner: String },
}

impl Location {
    pub fn display_path(&self) -> String {
        match self {
            Location::Filesystem(p) => p.to_string_lossy().to_string(),
            Location::Archive { archive, inner } => {
                if inner.is_empty() {
                    archive.to_string_lossy().to_string()
                } else {
                    format!("{} › {}", archive.to_string_lossy(), inner)
                }
            }
        }
    }

    pub fn title(&self) -> String {
        match self {
            Location::Filesystem(p) => p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| p.to_string_lossy().to_string()),
            Location::Archive { archive, inner } => {
                if inner.is_empty() {
                    archive
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "Archive".to_string())
                } else {
                    inner
                        .trim_end_matches('/')
                        .rsplit('/')
                        .next()
                        .unwrap_or(inner)
                        .to_string()
                }
            }
        }
    }

    pub fn parent(&self) -> Option<Location> {
        match self {
            Location::Filesystem(p) => p.parent().map(|pp| Location::Filesystem(pp.to_path_buf())),
            Location::Archive { archive, inner } => {
                if inner.is_empty() {
                    archive
                        .parent()
                        .map(|pp| Location::Filesystem(pp.to_path_buf()))
                } else {
                    let trimmed = inner.trim_end_matches('/');
                    let new_inner = trimmed
                        .rsplit_once('/')
                        .map(|(head, _)| head.to_string())
                        .unwrap_or_default();
                    Some(Location::Archive {
                        archive: archive.clone(),
                        inner: new_inner,
                    })
                }
            }
        }
    }

    pub fn fs_path(&self) -> Option<&Path> {
        match self {
            Location::Filesystem(p) => Some(p.as_path()),
            Location::Archive { .. } => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DriveInfo {
    pub name: String,
    pub mount_point: PathBuf,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub file_system: String,
}

impl DriveInfo {
    pub fn used_fraction(&self) -> f32 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        let used = self.total_bytes.saturating_sub(self.available_bytes);
        (used as f64 / self.total_bytes as f64).clamp(0.0, 1.0) as f32
    }
}

/// Natural case-insensitive comparison (`file2.txt` < `file10.txt`).
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let mut ai = a.bytes().peekable();
    let mut bi = b.bytes().peekable();

    while let (Some(&ac), Some(&bc)) = (ai.peek(), bi.peek()) {
        if ac.is_ascii_digit() && bc.is_ascii_digit() {
            // Skip leading zeros for numeric value comparison while counting them as tie-breaker.
            let mut a_zeros = 0usize;
            while ai.peek() == Some(&b'0') {
                ai.next();
                a_zeros += 1;
            }
            let mut b_zeros = 0usize;
            while bi.peek() == Some(&b'0') {
                bi.next();
                b_zeros += 1;
            }

            let mut a_digits = Vec::new();
            while let Some(&d) = ai.peek() {
                if d.is_ascii_digit() {
                    a_digits.push(d);
                    ai.next();
                } else {
                    break;
                }
            }
            let mut b_digits = Vec::new();
            while let Some(&d) = bi.peek() {
                if d.is_ascii_digit() {
                    b_digits.push(d);
                    bi.next();
                } else {
                    break;
                }
            }

            let len_ord = a_digits.len().cmp(&b_digits.len());
            if len_ord != std::cmp::Ordering::Equal {
                return len_ord;
            }
            let val_ord = a_digits.cmp(&b_digits);
            if val_ord != std::cmp::Ordering::Equal {
                return val_ord;
            }
            let z_ord = b_zeros.cmp(&a_zeros);
            if z_ord != std::cmp::Ordering::Equal {
                return z_ord;
            }
        } else {
            let ord = ac.to_ascii_lowercase().cmp(&bc.to_ascii_lowercase());
            if ord != std::cmp::Ordering::Equal {
                return ord;
            }
            ai.next();
            bi.next();
        }
    }
    ai.count().cmp(&bi.count())
}

pub fn sort_entries(entries: &mut [FileEntry], column: SortColumn, direction: SortDirection) {
    entries.sort_by(|a, b| {
        // Folders always stay grouped at the top, just like File Explorer / RustyFiles.
        let dir_ord = b.is_dir().cmp(&a.is_dir());
        if dir_ord != std::cmp::Ordering::Equal {
            return dir_ord;
        }
        let ord = match column {
            SortColumn::Name => natural_cmp(&a.name, &b.name),
            SortColumn::Size => a.size.cmp(&b.size),
            SortColumn::Type => a
                .extension
                .to_ascii_lowercase()
                .cmp(&b.extension.to_ascii_lowercase())
                .then_with(|| natural_cmp(&a.name, &b.name)),
            SortColumn::Modified => a
                .modified_epoch_secs
                .unwrap_or(0)
                .cmp(&b.modified_epoch_secs.unwrap_or(0)),
        };
        match direction {
            SortDirection::Ascending => ord,
            SortDirection::Descending => ord.reverse(),
        }
    });
}
