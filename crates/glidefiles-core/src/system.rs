use crate::model::DriveInfo;
use std::path::PathBuf;
use sysinfo::Disks;

pub struct QuickAccessItem {
    pub label: &'static str,
    pub icon: &'static str,
    pub path: PathBuf,
}

pub fn quick_access_items() -> Vec<QuickAccessItem> {
    let mut items = Vec::new();
    if let Some(p) = dirs::home_dir() {
        items.push(QuickAccessItem {
            label: "Home",
            icon: "🏠",
            path: p,
        });
    }
    if let Some(p) = dirs::desktop_dir() {
        items.push(QuickAccessItem {
            label: "Desktop",
            icon: "🖥",
            path: p,
        });
    }
    if let Some(p) = dirs::download_dir() {
        items.push(QuickAccessItem {
            label: "Downloads",
            icon: "⬇",
            path: p,
        });
    }
    if let Some(p) = dirs::document_dir() {
        items.push(QuickAccessItem {
            label: "Documents",
            icon: "📄",
            path: p,
        });
    }
    if let Some(p) = dirs::picture_dir() {
        items.push(QuickAccessItem {
            label: "Pictures",
            icon: "🖼",
            path: p,
        });
    }
    if let Some(p) = dirs::video_dir() {
        items.push(QuickAccessItem {
            label: "Videos",
            icon: "🎬",
            path: p,
        });
    }
    items
}

pub fn list_drives() -> Vec<DriveInfo> {
    let disks = Disks::new_with_refreshed_list();
    let mut result = Vec::new();
    for disk in disks.list() {
        let mount = disk.mount_point().to_path_buf();
        let raw_name = disk.name().to_string_lossy().trim().to_string();
        let name = if raw_name.is_empty() {
            mount.to_string_lossy().to_string()
        } else {
            format!("{} ({})", raw_name, mount.to_string_lossy())
        };
        result.push(DriveInfo {
            name,
            mount_point: mount,
            total_bytes: disk.total_space(),
            available_bytes: disk.available_space(),
            file_system: disk.file_system().to_string_lossy().to_string(),
        });
    }
    result.sort_by(|a, b| a.mount_point.cmp(&b.mount_point));
    result
}

pub fn default_start_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}
