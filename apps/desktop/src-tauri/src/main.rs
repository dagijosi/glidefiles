#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clipboard;
mod drag_out;
mod system_integration;
mod thumbnails;
mod updater;
mod window_state;

use glidefiles_core::archive::list_zip_dir;
use glidefiles_core::config::{AppConfig, ThemePreset, ViewMode};
use glidefiles_core::fs_ops::{
    apply_undo, copy_item_atomic, create_job_channel, spawn_copy_or_move, spawn_create_zip,
    spawn_delete, spawn_extract_zip, spawn_folder_size, unique_dest_path, validate_entry_name,
    JobHandle, JobReceiver,
};
use glidefiles_core::loader::read_fs_dir;
use glidefiles_core::model::{sort_entries, EntryKind, FileEntry, SortColumn, SortDirection};
use glidefiles_core::search::{search_dir_sync, search_roots_streaming};
use glidefiles_core::{ConflictPolicy, JobEvent, UndoAction};
use glidefiles_core::preview::load_preview;
use glidefiles_core::system::{default_start_dir, list_drives, quick_access_items};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use system_integration::{ShortcutResult, SystemIntegrationStatus};
use tauri::{Emitter, State};
use thumbnails::ThumbnailCache;
use updater::{UpdateReleaseInfo, UpdateStatusSnapshot, UpdaterManager};
use window_state::WindowStateManager;

struct AppState {
    undo_stack: Arc<Mutex<Vec<UndoAction>>>,
    thumbs: Arc<ThumbnailCache>,
    window_state: WindowStateManager,
    updater: UpdaterManager,
    next_job_id: AtomicU64,
    active_jobs: Arc<Mutex<HashMap<u64, JobHandle>>>,
    active_search_cancel: Arc<Mutex<Option<Arc<AtomicBool>>>>,
}

#[derive(Debug, Clone, Serialize)]
struct JobProgressPayload {
    id: u64,
    label: String,
    done: usize,
    total: usize,
    current_item: String,
    bytes_done: u64,
    bytes_total: u64,
    speed_bps: u64,
    state: String, // "running" | "finished" | "failed"
    summary: Option<String>,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct EntryDto {
    name: String,
    path: String,
    kind: String,
    size: u64,
    modified_epoch_secs: Option<i64>,
    extension: String,
    is_hidden: bool,
    archive_root: Option<String>,
    archive_inner: Option<String>,
}

impl From<FileEntry> for EntryDto {
    fn from(e: FileEntry) -> Self {
        let kind = match e.kind {
            EntryKind::Directory => "dir",
            EntryKind::Symlink => "symlink",
            EntryKind::Archive => "archive",
            EntryKind::File => "file",
        }
        .to_string();
        Self {
            name: e.name,
            path: e.path.to_string_lossy().to_string(),
            kind,
            size: e.size,
            modified_epoch_secs: e.modified_epoch_secs,
            extension: e.extension,
            is_hidden: e.is_hidden,
            archive_root: e.archive_root.map(|p| p.to_string_lossy().to_string()),
            archive_inner: e.archive_inner,
        }
    }
}

#[derive(Serialize)]
struct DirResponse {
    entries: Vec<EntryDto>,
    elapsed_ms: f64,
    path: String,
    archive_inner: Option<String>,
}

#[derive(Serialize)]
struct QuickAccessDto {
    label: String,
    path: String,
}

#[derive(Serialize)]
struct DriveDto {
    name: String,
    mount_point: String,
    total_bytes: u64,
    available_bytes: u64,
    file_system: String,
    used_fraction: f32,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum PreviewDto {
    Text {
        title: String,
        body: String,
        truncated: bool,
    },
    Image {
        title: String,
        data_url: Option<String>,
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

#[derive(Serialize, Deserialize)]
struct ConfigDto {
    theme: String,
    accent_rgb: [u8; 3],
    show_hidden: bool,
    dual_pane: bool,
    show_preview_pane: bool,
    view_mode: String,
    bookmarks: Vec<String>,
    confirm_delete: bool,
}

impl From<&AppConfig> for ConfigDto {
    fn from(c: &AppConfig) -> Self {
        let theme = c.theme.id().to_string();
        let view_mode = match c.view_mode {
            ViewMode::Details => "list",
            ViewMode::Grid => "grid",
        }
        .to_string();
        Self {
            theme,
            accent_rgb: c.accent_rgb,
            show_hidden: c.show_hidden,
            dual_pane: c.dual_pane,
            show_preview_pane: c.show_preview_pane,
            view_mode,
            bookmarks: c.bookmarks.clone(),
            confirm_delete: c.confirm_delete,
        }
    }
}

#[derive(Serialize)]
struct BootstrapResponse {
    config: ConfigDto,
    config_path: Option<String>,
    default_dir: String,
    has_startup_arg: bool,
    startup_select_path: Option<String>,
    quick_access: Vec<QuickAccessDto>,
    initial_dir: DirResponse,
}

#[tauri::command]
async fn bootstrap() -> Result<BootstrapResponse, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let cfg = AppConfig::load();
        let config_dto = ConfigDto::from(&cfg);
        let config_path = AppConfig::config_path().map(|p| p.to_string_lossy().to_string());
        let startup_target = system_integration::startup_target_arg();
        let has_startup_arg = startup_target.is_some();
        let startup_select_path = startup_target
            .as_ref()
            .and_then(|t| t.select_path.as_ref())
            .map(|p| p.to_string_lossy().to_string());
        let start_dir_pb = startup_target
            .map(|t| t.dir)
            .unwrap_or_else(default_start_dir);
        let start_dir = start_dir_pb.to_string_lossy().to_string();
        let quick_access = quick_access_items()
            .into_iter()
            .map(|i| QuickAccessDto {
                label: i.label.to_string(),
                path: i.path.to_string_lossy().to_string(),
            })
            .collect();

        let start = Instant::now();
        let never = AtomicBool::new(false);
        let mut entries = read_fs_dir(&start_dir_pb, &never).unwrap_or_default();
        sort_entries(&mut entries, SortColumn::Name, SortDirection::Ascending);
        let initial_dir = DirResponse {
            entries: entries.into_iter().map(EntryDto::from).collect(),
            elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
            path: start_dir.clone(),
            archive_inner: None,
        };

        Ok(BootstrapResponse {
            config: config_dto,
            config_path,
            default_dir: start_dir,
            has_startup_arg,
            startup_select_path,
            quick_access,
            initial_dir,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_default_dir() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| default_start_dir().to_string_lossy().to_string())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_quick_access() -> Result<Vec<QuickAccessDto>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        quick_access_items()
            .into_iter()
            .map(|i| QuickAccessDto {
                label: i.label.to_string(),
                path: i.path.to_string_lossy().to_string(),
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_drives() -> Result<Vec<DriveDto>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        list_drives()
            .into_iter()
            .map(|d| {
                let used_fraction = d.used_fraction();
                DriveDto {
                    name: d.name,
                    mount_point: d.mount_point.to_string_lossy().to_string(),
                    total_bytes: d.total_bytes,
                    available_bytes: d.available_bytes,
                    file_system: d.file_system,
                    used_fraction,
                }
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_directory(
    path: String,
    archive_inner: Option<String>,
    sort_col: Option<String>,
    sort_dir: Option<String>,
) -> Result<DirResponse, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let start = Instant::now();
        let never = AtomicBool::new(false);
        let mut entries = if let Some(ref inner) = archive_inner {
            list_zip_dir(Path::new(&path), inner).map_err(|e| e.to_string())?
        } else {
            read_fs_dir(Path::new(&path), &never).map_err(|e| e.to_string())?
        };
        let col = match sort_col.as_deref() {
            Some("size") => SortColumn::Size,
            Some("type") => SortColumn::Type,
            Some("modified") => SortColumn::Modified,
            _ => SortColumn::Name,
        };
        let dir = match sort_dir.as_deref() {
            Some("desc") => SortDirection::Descending,
            _ => SortDirection::Ascending,
        };
        sort_entries(&mut entries, col, dir);
        Ok(DirResponse {
            entries: entries.into_iter().map(EntryDto::from).collect(),
            elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
            path,
            archive_inner,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn cancel_search(state: State<'_, AppState>) {
    if let Ok(mut guard) = state.active_search_cancel.lock() {
        if let Some(prev) = guard.take() {
            prev.store(true, Ordering::Relaxed);
        }
    }
}

#[tauri::command]
async fn search_directory(
    root: String,
    query: String,
    show_hidden: bool,
    state: State<'_, AppState>,
) -> Result<DirResponse, String> {
    let cancel = Arc::new(AtomicBool::new(false));
    if let Ok(mut guard) = state.active_search_cancel.lock() {
        if let Some(prev) = guard.replace(Arc::clone(&cancel)) {
            prev.store(true, Ordering::Relaxed);
        }
    }
    tauri::async_runtime::spawn_blocking(move || {
        let start = Instant::now();
        let results: Vec<EntryDto> =
            search_dir_sync(Path::new(&root), &query, show_hidden, &cancel, 2000)
                .into_iter()
                .map(EntryDto::from)
                .collect();
        Ok(DirResponse {
            entries: results,
            elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
            path: root,
            archive_inner: None,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Debug, Clone, Serialize)]
struct SearchBatchPayload {
    search_id: u64,
    entries: Vec<EntryDto>,
    elapsed_ms: f64,
}

#[derive(Debug, Clone, Serialize)]
struct SearchDonePayload {
    search_id: u64,
    total_found: usize,
    elapsed_ms: f64,
}

#[tauri::command]
fn start_search(
    search_id: u64,
    roots: Vec<String>,
    query: String,
    show_hidden: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let cancel = Arc::new(AtomicBool::new(false));
    if let Ok(mut guard) = state.active_search_cancel.lock() {
        if let Some(prev) = guard.replace(Arc::clone(&cancel)) {
            prev.store(true, Ordering::Relaxed);
        }
    }
    let root_paths: Vec<PathBuf> = roots.into_iter().map(PathBuf::from).collect();
    std::thread::Builder::new()
        .name(format!("glide-search-{search_id}"))
        .spawn(move || {
            let start = Instant::now();
            let app_batch = app.clone();
            let total_found = search_roots_streaming(
                &root_paths,
                &query,
                show_hidden,
                &cancel,
                2000,
                |batch| {
                    if cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    let _ = app_batch.emit(
                        "search-batch",
                        SearchBatchPayload {
                            search_id,
                            entries: batch.into_iter().map(EntryDto::from).collect(),
                            elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
                        },
                    );
                },
            );
            if !cancel.load(Ordering::Relaxed) {
                let _ = app.emit(
                    "search-done",
                    SearchDonePayload {
                        search_id,
                        total_found,
                        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
                    },
                );
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn search_drives(
    roots: Vec<String>,
    query: String,
    show_hidden: bool,
    state: State<'_, AppState>,
) -> Result<DirResponse, String> {
    let cancel = Arc::new(AtomicBool::new(false));
    if let Ok(mut guard) = state.active_search_cancel.lock() {
        if let Some(prev) = guard.replace(Arc::clone(&cancel)) {
            prev.store(true, Ordering::Relaxed);
        }
    }
    let root_paths: Vec<PathBuf> = roots.into_iter().map(PathBuf::from).collect();
    tauri::async_runtime::spawn_blocking(move || {
        let start = Instant::now();
        let collected = Mutex::new(Vec::new());
        search_roots_streaming(&root_paths, &query, show_hidden, &cancel, 2000, |batch| {
            if let Ok(mut guard) = collected.lock() {
                guard.extend(batch.into_iter().map(EntryDto::from));
            }
        });
        let results = collected.into_inner().unwrap_or_default();
        Ok(DirResponse {
            entries: results,
            elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
            path: "This PC".to_string(),
            archive_inner: None,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_thumbnail(
    path: String,
    size: i32,
    is_dir: bool,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let cache = Arc::clone(&state.thumbs);
    tauri::async_runtime::spawn_blocking(move || cache.get_or_load(&path, size, is_dir))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn open_entry(path: String) -> Result<(), String> {
    open::that(path).map_err(|e| e.to_string())
}

#[tauri::command]
fn reveal_in_explorer(path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(format!("/select,{path}"))
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-R", &path])
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        if let Some(p) = Path::new(&path).parent() {
            open::that(p).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

#[tauri::command]
fn open_with_dialog(path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("rundll32.exe")
            .args(["shell32.dll,OpenAs_RunDLL", &path])
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        open::that(path).map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn open_terminal_here(path: String) -> Result<(), String> {
    let pb = PathBuf::from(&path);
    let dir = if pb.is_dir() {
        pb
    } else {
        pb.parent().map(|p| p.to_path_buf()).unwrap_or(pb)
    };
    #[cfg(windows)]
    {
        if std::process::Command::new("wt.exe")
            .arg("-d")
            .arg(&dir)
            .spawn()
            .is_ok()
        {
            return Ok(());
        }
        // Use current_dir directly instead of interpolating path into PowerShell -Command.
        std::process::Command::new("powershell.exe")
            .arg("-NoExit")
            .current_dir(&dir)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        open::that(dir).map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn show_properties(path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_INVOKEIDLIST, SHELLEXECUTEINFOW};

        let verb: Vec<u16> = OsStr::new("properties")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let file: Vec<u16> = OsStr::new(&path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_INVOKEIDLIST,
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(file.as_ptr()),
            nShow: 5, // SW_SHOW
            ..Default::default()
        };
        unsafe {
            ShellExecuteExW(&mut info).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("Properties dialog is currently Windows-only".to_string())
    }
}

#[tauri::command]
async fn duplicate_entry(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let src = PathBuf::from(&path);
        let parent = src.parent().ok_or("No parent directory")?;
        let stem = src
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "item".to_string());
        let ext = src
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();

        let mut dst = parent.join(format!("{stem} - Copy{ext}"));
        let mut n = 2;
        while dst.exists() {
            dst = parent.join(format!("{stem} - Copy ({n}){ext}"));
            n += 1;
        }

        let cancel = AtomicBool::new(false);
        copy_item_atomic(&src, &dst, &cancel).map_err(|e| e.to_string())?;
        Ok(dst
            .file_name()
            .map(|f| f.to_string_lossy().to_string())
            .unwrap_or_default())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn create_folder(dir: String, name: String, state: State<'_, AppState>) -> Result<String, String> {
    let valid_name = validate_entry_name(&name).map_err(|e| e.to_string())?;
    let target = PathBuf::from(&dir).join(valid_name);
    if target.exists() {
        return Err("A folder or file with that name already exists".to_string());
    }
    std::fs::create_dir(&target).map_err(|e| e.to_string())?;
    if let Ok(mut stack) = state.undo_stack.lock() {
        stack.push(UndoAction::CreateDir {
            path: target.clone(),
        });
    }
    Ok(target.to_string_lossy().to_string())
}

#[tauri::command]
fn rename_entry(path: String, new_name: String, state: State<'_, AppState>) -> Result<String, String> {
    let valid_name = validate_entry_name(&new_name).map_err(|e| e.to_string())?;
    let src = PathBuf::from(&path);
    let parent = src.parent().ok_or("No parent directory")?;
    let dst = parent.join(valid_name);
    if dst == src {
        return Ok(dst.to_string_lossy().to_string());
    }
    if dst.exists() {
        return Err("An item with that name already exists".to_string());
    }
    std::fs::rename(&src, &dst).map_err(|e| e.to_string())?;
    if let Ok(mut stack) = state.undo_stack.lock() {
        stack.push(UndoAction::Rename {
            from: src,
            to: dst.clone(),
        });
    }
    Ok(dst.to_string_lossy().to_string())
}

#[derive(Deserialize)]
struct RenamePairDto {
    path: String,
    new_name: String,
}

#[tauri::command]
fn bulk_rename(pairs: Vec<RenamePairDto>, state: State<'_, AppState>) -> Result<String, String> {
    let mut ok_count = 0usize;
    let mut err_count = 0usize;
    let mut undos = Vec::new();
    for pair in pairs {
        let Ok(valid_name) = validate_entry_name(&pair.new_name) else {
            err_count += 1;
            continue;
        };
        let src = PathBuf::from(&pair.path);
        let Some(parent) = src.parent() else {
            err_count += 1;
            continue;
        };
        let dst = parent.join(valid_name);
        if dst == src {
            continue;
        }
        if dst.exists() {
            err_count += 1;
            continue;
        }
        if std::fs::rename(&src, &dst).is_ok() {
            undos.push(UndoAction::Rename { from: src, to: dst });
            ok_count += 1;
        } else {
            err_count += 1;
        }
    }
    if !undos.is_empty() {
        if let Ok(mut stack) = state.undo_stack.lock() {
            stack.extend(undos);
        }
    }
    if err_count > 0 {
        Ok(format!("Renamed {ok_count} item(s), {err_count} skipped"))
    } else {
        Ok(format!("Renamed {ok_count} item(s)"))
    }
}

#[tauri::command]
async fn calculate_folder_size(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (tx, rx) = create_job_channel();
        let _handle = spawn_folder_size(1, PathBuf::from(path), tx);
        while let Ok(ev) = rx.recv() {
            match ev {
                JobEvent::Finished { summary, .. } => return Ok(summary),
                JobEvent::Failed { error, .. } => return Err(error),
                JobEvent::Progress { .. } => {}
            }
        }
        Err("Folder size calculation cancelled".to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn open_config_folder() -> Result<(), String> {
    let path = AppConfig::config_path().ok_or("Config path unavailable")?;
    let dir = path.parent().ok_or("Config directory unavailable")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    open::that(dir).map_err(|e| e.to_string())
}

#[tauri::command]
fn cancel_job(job_id: u64, state: State<'_, AppState>) {
    if let Ok(jobs) = state.active_jobs.lock() {
        if let Some(handle) = jobs.get(&job_id) {
            handle.cancel();
        }
    }
}

fn wait_and_emit_job(
    app: &tauri::AppHandle,
    active_jobs: &Arc<Mutex<HashMap<u64, JobHandle>>>,
    undo_stack: Option<&Arc<Mutex<Vec<UndoAction>>>>,
    handle: JobHandle,
    rx: JobReceiver,
) -> Result<String, String> {
    let job_id = handle.id;
    if let Ok(mut jobs) = active_jobs.lock() {
        jobs.insert(job_id, handle);
    }
    let result = loop {
        match rx.recv() {
            Ok(JobEvent::Progress {
                id,
                label,
                done,
                total,
                current_item,
                bytes_done,
                bytes_total,
                speed_bps,
            }) => {
                let _ = app.emit(
                    "job:event",
                    JobProgressPayload {
                        id,
                        label,
                        done,
                        total,
                        current_item,
                        bytes_done,
                        bytes_total,
                        speed_bps,
                        state: "running".to_string(),
                        summary: None,
                        error: None,
                    },
                );
            }
            Ok(JobEvent::Finished {
                id,
                label,
                summary,
                undo,
            }) => {
                if let (Some(stack_arc), Some(u)) = (undo_stack, undo) {
                    if let Ok(mut st) = stack_arc.lock() {
                        st.push(u);
                    }
                }
                let _ = app.emit(
                    "job:event",
                    JobProgressPayload {
                        id,
                        label,
                        done: 1,
                        total: 1,
                        current_item: String::new(),
                        bytes_done: 0,
                        bytes_total: 0,
                        speed_bps: 0,
                        state: "finished".to_string(),
                        summary: Some(summary.clone()),
                        error: None,
                    },
                );
                break Ok(summary);
            }
            Ok(JobEvent::Failed { id, label, error }) => {
                let _ = app.emit(
                    "job:event",
                    JobProgressPayload {
                        id,
                        label,
                        done: 0,
                        total: 1,
                        current_item: String::new(),
                        bytes_done: 0,
                        bytes_total: 0,
                        speed_bps: 0,
                        state: "failed".to_string(),
                        summary: None,
                        error: Some(error.clone()),
                    },
                );
                break Err(error);
            }
            Err(_) => break Err("Operation interrupted".to_string()),
        }
    };
    if let Ok(mut jobs) = active_jobs.lock() {
        jobs.remove(&job_id);
    }
    result
}

#[tauri::command]
async fn delete_entries(
    app: tauri::AppHandle,
    paths: Vec<String>,
    permanent: bool,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let job_id = state.next_job_id.fetch_add(1, Ordering::Relaxed);
    let active_jobs = Arc::clone(&state.active_jobs);
    tauri::async_runtime::spawn_blocking(move || {
        let targets: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        let (tx, rx) = create_job_channel();
        let handle = spawn_delete(job_id, targets, permanent, tx);
        wait_and_emit_job(&app, &active_jobs, None, handle, rx)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn copy_or_move(
    app: tauri::AppHandle,
    sources: Vec<String>,
    dest_dir: String,
    is_move: bool,
    conflict_policy: Option<String>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let job_id = state.next_job_id.fetch_add(1, Ordering::Relaxed);
    let active_jobs = Arc::clone(&state.active_jobs);
    let undo_stack = Arc::clone(&state.undo_stack);
    let policy = match conflict_policy.as_deref() {
        Some("overwrite") => ConflictPolicy::Overwrite,
        Some("skip") => ConflictPolicy::Skip,
        _ => ConflictPolicy::KeepBoth,
    };
    tauri::async_runtime::spawn_blocking(move || {
        let srcs: Vec<PathBuf> = sources.into_iter().map(PathBuf::from).collect();
        let (tx, rx) = create_job_channel();
        let handle = spawn_copy_or_move(job_id, srcs, PathBuf::from(dest_dir), is_move, policy, tx);
        wait_and_emit_job(&app, &active_jobs, Some(&undo_stack), handle, rx)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn extract_zip(
    app: tauri::AppHandle,
    path: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let job_id = state.next_job_id.fetch_add(1, Ordering::Relaxed);
    let active_jobs = Arc::clone(&state.active_jobs);
    tauri::async_runtime::spawn_blocking(move || {
        let p = PathBuf::from(&path);
        let parent = p.parent().ok_or("No parent directory")?;
        let stem = p
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "extracted".to_string());
        let dest = parent.join(stem);
        let (tx, rx) = create_job_channel();
        let handle = spawn_extract_zip(job_id, p, dest, tx);
        wait_and_emit_job(&app, &active_jobs, None, handle, rx)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn compress_to_zip(
    app: tauri::AppHandle,
    sources: Vec<String>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    if sources.is_empty() {
        return Err("No items selected to compress".to_string());
    }
    let job_id = state.next_job_id.fetch_add(1, Ordering::Relaxed);
    let active_jobs = Arc::clone(&state.active_jobs);
    let undo_stack = Arc::clone(&state.undo_stack);
    tauri::async_runtime::spawn_blocking(move || {
        let srcs: Vec<PathBuf> = sources.into_iter().map(PathBuf::from).collect();
        let first = &srcs[0];
        let parent = first.parent().ok_or("No parent directory")?;
        let base_name = if srcs.len() == 1 {
            first
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "archive".to_string())
        } else {
            "Archive".to_string()
        };
        let dest_zip = unique_dest_path(parent, &format!("{base_name}.zip"));
        let (tx, rx) = create_job_channel();
        let handle = spawn_create_zip(job_id, srcs, dest_zip, tx);
        wait_and_emit_job(&app, &active_jobs, Some(&undo_stack), handle, rx)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn set_os_clipboard_files(paths: Vec<String>, is_cut: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || clipboard::set_clipboard_files(&paths, is_cut))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_os_clipboard_files() -> Result<Option<clipboard::OsClipboardFiles>, String> {
    tauri::async_runtime::spawn_blocking(clipboard::get_clipboard_files)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn start_external_drag(paths: Vec<String>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || drag_out::start_external_drag(paths))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn compute_sha256(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use sha2::{Digest, Sha256};
        use std::io::Read;

        let mut file = std::fs::File::open(&path).map_err(|e| e.to_string())?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 512 * 1024];
        loop {
            let n = file.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        let digest = hasher.finalize();
        Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn undo_last(state: State<'_, AppState>) -> Result<String, String> {
    let action = {
        let mut stack = state.undo_stack.lock().map_err(|_| "Lock error")?;
        stack.pop().ok_or("Nothing to undo")?
    };
    apply_undo(action).map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_preview(path: String, is_dir: bool, size: u64, extension: String) -> Result<PreviewDto, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let pb = PathBuf::from(&path);
        let name = pb
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.clone());
        let kind = if is_dir {
            EntryKind::Directory
        } else if glidefiles_core::model::is_archive_ext(&extension) {
            EntryKind::Archive
        } else {
            EntryKind::File
        };
        let entry = FileEntry {
            name,
            path: pb,
            kind,
            size,
            modified_epoch_secs: None,
            extension,
            is_hidden: false,
            archive_root: None,
            archive_inner: None,
        };
        let content = load_preview(&entry);
        Ok(match content {
            glidefiles_core::PreviewContent::Text {
                title,
                body,
                truncated,
            } => PreviewDto::Text {
                title,
                body,
                truncated,
            },
            glidefiles_core::PreviewContent::Image {
                title,
                path,
                size_bytes,
            } => {
                use base64::Engine as _;
                let data_url = std::fs::read(&path).ok().and_then(|bytes| {
                    if bytes.len() > 8 * 1024 * 1024 {
                        return None;
                    }
                    let ext = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("png")
                        .to_ascii_lowercase();
                    let mime = match ext.as_str() {
                        "jpg" | "jpeg" => "image/jpeg",
                        "webp" => "image/webp",
                        "gif" => "image/gif",
                        "bmp" => "image/bmp",
                        "ico" => "image/x-icon",
                        _ => "image/png",
                    };
                    Some(format!(
                        "data:{mime};base64,{}",
                        base64::engine::general_purpose::STANDARD.encode(bytes)
                    ))
                });
                PreviewDto::Image {
                    title,
                    data_url,
                    size_bytes,
                }
            }
            glidefiles_core::PreviewContent::ArchiveList {
                title,
                items,
                total_items,
            } => PreviewDto::ArchiveList {
                title,
                items,
                total_items,
            },
            glidefiles_core::PreviewContent::DirectoryInfo { title, child_count } => {
                PreviewDto::DirectoryInfo { title, child_count }
            }
            glidefiles_core::PreviewContent::BinaryInfo {
                title,
                kind,
                size_bytes,
            } => PreviewDto::BinaryInfo {
                title,
                kind,
                size_bytes,
            },
            glidefiles_core::PreviewContent::Error { title, message } => {
                PreviewDto::Error { title, message }
            }
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_config() -> Result<ConfigDto, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let cfg = AppConfig::load();
        ConfigDto::from(&cfg)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn save_config(dto: ConfigDto) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut cfg = AppConfig::load();
        cfg.theme = ThemePreset::from_id(dto.theme.as_str());
        cfg.accent_rgb = dto.accent_rgb;
        cfg.show_hidden = dto.show_hidden;
        cfg.dual_pane = dto.dual_pane;
        cfg.show_preview_pane = dto.show_preview_pane;
        cfg.view_mode = if dto.view_mode == "grid" {
            ViewMode::Grid
        } else {
            ViewMode::Details
        };
        cfg.bookmarks = dto.bookmarks;
        cfg.confirm_delete = dto.confirm_delete;
        cfg.save();
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_config_path() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        AppConfig::config_path().map(|p| p.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
async fn get_system_integration_status() -> Result<SystemIntegrationStatus, String> {
    tauri::async_runtime::spawn_blocking(system_integration::get_status)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_default_explorer(enabled: bool) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || system_integration::set_default_explorer(enabled))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn create_shortcuts(desktop: bool, start_menu: bool) -> Result<ShortcutResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        system_integration::create_shortcuts(desktop, start_menu)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn set_app_icon(
    app: tauri::AppHandle,
    png_base64: String,
    update_shortcuts: bool,
) -> Result<(), String> {
    use tauri::Manager;
    let win = app
        .get_webview_window("main")
        .ok_or("Main window not found")?;
    tauri::async_runtime::spawn_blocking(move || {
        system_integration::apply_dynamic_app_icon(&win, &png_base64, update_shortcuts)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn check_for_updates(state: State<'_, AppState>) -> Result<UpdateReleaseInfo, String> {
    let updater = state.updater.clone();
    tauri::async_runtime::spawn_blocking(move || updater.check_for_updates())
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn start_or_resume_update(
    release: Option<UpdateReleaseInfo>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.updater.start_or_resume(release)
}

#[tauri::command]
fn pause_update(state: State<'_, AppState>) {
    state.updater.pause();
}

#[tauri::command]
fn cancel_update(state: State<'_, AppState>) {
    state.updater.cancel_and_clear();
}

#[tauri::command]
fn get_update_status(state: State<'_, AppState>) -> UpdateStatusSnapshot {
    state.updater.get_status()
}

#[tauri::command]
fn launch_update_installer(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.updater.launch_installer()?;
    app.exit(0);
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .manage(AppState {
            undo_stack: Arc::new(Mutex::new(Vec::new())),
            thumbs: Arc::new(ThumbnailCache::new()),
            window_state: WindowStateManager::new(),
            updater: UpdaterManager::new(),
            next_job_id: AtomicU64::new(1),
            active_jobs: Arc::new(Mutex::new(HashMap::new())),
            active_search_cancel: Arc::new(Mutex::new(None)),
        })
        .setup(|app| {
            use tauri::Manager;
            app.state::<AppState>()
                .updater
                .set_app_handle(app.handle().clone());
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_background_color(Some(tauri::window::Color(10, 10, 11, 255)));
                let state = app.state::<AppState>();
                state.window_state.restore(&win);
                let _ = win.show();
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            use tauri::Manager;
            if window.label() != "main" {
                return;
            }
            let Some(app_state) = window.try_state::<AppState>() else {
                return;
            };
            match event {
                tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) => {
                    if let Some(win) = window.app_handle().get_webview_window("main") {
                        app_state.window_state.capture(&win);
                    }
                }
                tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed => {
                    if let Some(win) = window.app_handle().get_webview_window("main") {
                        app_state.window_state.capture(&win);
                    }
                    app_state.window_state.flush();
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            get_default_dir,
            get_quick_access,
            get_drives,
            list_directory,
            search_directory,
            search_drives,
            start_search,
            cancel_search,
            cancel_job,
            get_thumbnail,
            open_entry,
            reveal_in_explorer,
            open_with_dialog,
            open_terminal_here,
            show_properties,
            duplicate_entry,
            create_folder,
            rename_entry,
            bulk_rename,
            calculate_folder_size,
            open_config_folder,
            delete_entries,
            copy_or_move,
            extract_zip,
            compress_to_zip,
            compute_sha256,
            set_os_clipboard_files,
            get_os_clipboard_files,
            start_external_drag,
            undo_last,
            get_preview,
            get_config,
            save_config,
            get_config_path,
            get_app_version,
            get_system_integration_status,
            set_default_explorer,
            create_shortcuts,
            set_app_icon,
            check_for_updates,
            start_or_resume_update,
            pause_update,
            cancel_update,
            get_update_status,
            launch_update_installer,
        ])
        .run(tauri::generate_context!())
        .expect("error while running GlideFiles");
}
