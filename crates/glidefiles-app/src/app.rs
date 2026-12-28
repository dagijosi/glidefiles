use crate::icons::{paint_icon, quick_access_icon, Icon};
use crate::motion::{
    entrance_progress, icon_button, keycap, lerp_color, toggle_switch, toolbar_chip_button,
    toolbar_divider, with_alpha, T_HOVER, T_POPOVER, T_TOAST,
};
use crate::pane::{ContextAction, DragPayload, FilePane, PaneAction};
use crate::theme::{apply_theme, Palette, Theme, ACCENT_SWATCHES};
use crossbeam_channel::{Receiver, Sender};
use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Id, Key, Layout, Margin, Rect,
    RichText, Sense, Stroke, Vec2,
};
use glidefiles_core::fs_ops::{
    apply_undo, compute_bulk_rename_name, create_job_channel, spawn_copy_or_move, spawn_delete,
    spawn_extract_zip, spawn_folder_size, validate_entry_name,
};
use glidefiles_core::model::{format_bytes, format_bytes_with, format_timestamp_with};
use glidefiles_core::system::{default_start_dir, list_drives, quick_access_items, QuickAccessItem};
use glidefiles_core::{
    AppConfig, ConflictPolicy, DateFormat, DensityPreset, DriveInfo, EntryKind, FileEntry,
    JobEvent, JobHandle, Location, PreviewContent, PreviewLoader, SizeUnits, StartupBehavior,
    ThemePreset, UndoAction, ViewMode,
};
use std::path::PathBuf;
use std::time::{Duration, Instant};

struct ActiveJob {
    handle: JobHandle,
    done: usize,
    total: usize,
    current_item: String,
}

enum ModalState {
    None,
    NewFolder { input: String },
    Rename { entry: FileEntry, input: String },
    BulkRename {
        entries: Vec<FileEntry>,
        find: String,
        replace: String,
        prefix: String,
        suffix: String,
        add_numbering: bool,
    },
    Properties { entry: FileEntry },
    Shortcuts,
    ConfirmDelete { targets: Vec<PathBuf>, permanent: bool },
    QuickLook,
    CommandPalette { query: String, selected: usize },
    Settings,
}

struct Toast {
    message: String,
    is_error: bool,
    created_at: Instant,
    expires_at: Instant,
}

struct CommandItem {
    label: &'static str,
    shortcut: &'static str,
    icon: Icon,
}

const COMMANDS: [CommandItem; 19] = [
    CommandItem { label: "New tab", shortcut: "Ctrl+T", icon: Icon::Plus },
    CommandItem { label: "Toggle sidebar", shortcut: "Ctrl+B", icon: Icon::Sidebar },
    CommandItem { label: "Toggle dual pane", shortcut: "F3", icon: Icon::DualPane },
    CommandItem { label: "Toggle preview pane", shortcut: "", icon: Icon::PreviewPane },
    CommandItem { label: "Switch Details / Grid view", shortcut: "", icon: Icon::GridView },
    CommandItem { label: "New folder", shortcut: "Ctrl+Shift+N", icon: Icon::FolderPlus },
    CommandItem { label: "Toggle hidden files", shortcut: "", icon: Icon::Search },
    CommandItem { label: "Undo last action", shortcut: "Ctrl+Z", icon: Icon::Undo },
    CommandItem { label: "Theme: Midnight Mica", shortcut: "", icon: Icon::Settings },
    CommandItem { label: "Theme: Obsidian Dark", shortcut: "", icon: Icon::Settings },
    CommandItem { label: "Theme: Slate Frost", shortcut: "", icon: Icon::Settings },
    CommandItem { label: "Theme: Clean Light", shortcut: "", icon: Icon::Settings },
    CommandItem { label: "Refresh current folder", shortcut: "F5", icon: Icon::Refresh },
    CommandItem { label: "Keyboard shortcuts", shortcut: "F1", icon: Icon::Info },
    CommandItem { label: "Reload theme.toml", shortcut: "", icon: Icon::Refresh },
    CommandItem { label: "Open config folder", shortcut: "", icon: Icon::Folder },
    CommandItem { label: "Open current folder in terminal", shortcut: "", icon: Icon::Command },
    CommandItem { label: "Bulk rename selected", shortcut: "", icon: Icon::Edit },
    CommandItem { label: "Properties of selected", shortcut: "", icon: Icon::Info },
];

pub struct GlideFilesApp {
    cfg: AppConfig,
    theme: Theme,
    left: FilePane,
    right: FilePane,
    active_right: bool,
    sidebar_open: bool,
    quick_access: Vec<QuickAccessItem>,
    drives: Vec<DriveInfo>,
    last_drive_refresh: Instant,
    job_tx: Sender<JobEvent>,
    job_rx: Receiver<JobEvent>,
    next_job_id: u64,
    active_jobs: Vec<ActiveJob>,
    undo_stack: Vec<UndoAction>,
    preview_loader: PreviewLoader,
    active_preview_id: u64,
    preview_content: Option<PreviewContent>,
    modal: ModalState,
    modal_focus_pending: bool,
    toast: Option<Toast>,
    clipboard_paths: Vec<PathBuf>,
    clipboard_is_cut: bool,
    accent_hex_input: String,
    active_drag: Option<DragPayload>,
    drag_handled_this_frame: bool,
}

impl GlideFilesApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = AppConfig::load();
        let theme = Theme::load_or_default(cfg.theme);
        let accent_hex_input = format!(
            "#{:02X}{:02X}{:02X}",
            cfg.accent_rgb[0], cfg.accent_rgb[1], cfg.accent_rgb[2]
        );
        let home = Location::Filesystem(default_start_dir());
        let initial_locs: Vec<Location> = match cfg.startup_behavior {
            StartupBehavior::Home => vec![home.clone()],
            StartupBehavior::Custom => {
                let p = PathBuf::from(cfg.startup_path.trim());
                if !cfg.startup_path.trim().is_empty() && p.is_dir() {
                    vec![Location::Filesystem(p)]
                } else {
                    vec![home.clone()]
                }
            }
            StartupBehavior::RestoreSession => {
                let restored: Vec<Location> = cfg
                    .last_session_tabs
                    .iter()
                    .map(PathBuf::from)
                    .filter(|p| p.is_dir())
                    .take(12)
                    .map(Location::Filesystem)
                    .collect();
                if restored.is_empty() {
                    vec![home.clone()]
                } else {
                    restored
                }
            }
        };
        let mut left = FilePane::new(initial_locs[0].clone());
        for loc in initial_locs.into_iter().skip(1) {
            left.new_tab(loc);
        }
        let right = FilePane::new(home);
        let (job_tx, job_rx) = create_job_channel();

        Self {
            cfg,
            theme,
            left,
            right,
            active_right: false,
            sidebar_open: true,
            quick_access: quick_access_items(),
            drives: list_drives(),
            last_drive_refresh: Instant::now(),
            job_tx,
            job_rx,
            next_job_id: 1,
            active_jobs: Vec::new(),
            undo_stack: Vec::new(),
            preview_loader: PreviewLoader::new(),
            active_preview_id: 0,
            preview_content: None,
            modal: ModalState::None,
            modal_focus_pending: false,
            toast: None,
            clipboard_paths: Vec::new(),
            clipboard_is_cut: false,
            accent_hex_input,
            active_drag: None,
            drag_handled_this_frame: false,
        }
    }

    fn save_session(&mut self) {
        self.cfg.last_session_tabs = self
            .left
            .tabs
            .iter()
            .filter_map(|t| t.location.fs_path().map(|p| p.to_string_lossy().to_string()))
            .collect();
        if let Some(cur) = self.active_pane().tab().location.fs_path() {
            let cur_s = cur.to_string_lossy().to_string();
            self.cfg.record_recent_dir(&cur_s);
        }
        self.cfg.save();
    }

    fn active_pane(&self) -> &FilePane {
        if self.cfg.dual_pane && self.active_right {
            &self.right
        } else {
            &self.left
        }
    }

    fn active_pane_mut(&mut self) -> &mut FilePane {
        if self.cfg.dual_pane && self.active_right {
            &mut self.right
        } else {
            &mut self.left
        }
    }

    fn other_pane_fs_dir(&self) -> Option<PathBuf> {
        let other = if self.cfg.dual_pane && self.active_right {
            &self.left
        } else {
            &self.right
        };
        other.tab().location.fs_path().map(|p| p.to_path_buf())
    }

    fn show_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        let now = Instant::now();
        self.toast = Some(Toast {
            message: msg.into(),
            is_error,
            created_at: now,
            expires_at: now + Duration::from_secs(4),
        });
    }

    fn set_modal(&mut self, modal: ModalState) {
        self.modal_focus_pending = true;
        self.modal = modal;
    }

    fn clear_preview(&mut self) {
        self.preview_loader.cancel_active();
        self.active_preview_id = 0;
        self.preview_content = None;
    }

    fn request_preview(&mut self, entry: FileEntry) {
        self.active_preview_id = self.preview_loader.request(entry);
    }

    fn open_entry(&mut self, entry: FileEntry) {
        if entry.is_dir() {
            self.clear_preview();
            if let (Some(archive), Some(inner)) = (&entry.archive_root, &entry.archive_inner) {
                self.active_pane_mut().navigate(Location::Archive {
                    archive: archive.clone(),
                    inner: inner.clone(),
                });
            } else {
                self.active_pane_mut()
                    .navigate(Location::Filesystem(entry.path));
            }
        } else if entry.is_archive() && entry.archive_root.is_none() {
            self.clear_preview();
            self.active_pane_mut().navigate(Location::Archive {
                archive: entry.path,
                inner: String::new(),
            });
        } else if entry.archive_root.is_none() {
            if let Err(e) = open::that(&entry.path) {
                self.show_toast(format!("Couldn't open file: {e}"), true);
            }
        } else {
            self.request_preview(entry);
            self.set_modal(ModalState::QuickLook);
        }
    }

    fn copy_or_move_to_other(&mut self, is_move: bool) {
        if !self.cfg.dual_pane {
            self.show_toast("Enable dual pane (F3) to copy or move across panes", false);
            return;
        }
        let Some(dest_dir) = self.other_pane_fs_dir() else {
            self.show_toast("Target pane is inside a read-only archive", true);
            return;
        };
        let selected = self.active_pane().tab().selected_entries();
        let sources: Vec<PathBuf> = selected
            .into_iter()
            .filter(|e| e.archive_root.is_none())
            .map(|e| e.path)
            .collect();
        if sources.is_empty() {
            self.show_toast("Select one or more items first", false);
            return;
        }
        let id = self.next_job_id;
        self.next_job_id += 1;
        let handle = spawn_copy_or_move(
            id,
            sources,
            dest_dir,
            is_move,
            ConflictPolicy::KeepBoth,
            self.job_tx.clone(),
        );
        self.active_jobs.push(ActiveJob {
            handle,
            done: 0,
            total: 1,
            current_item: String::new(),
        });
    }

    fn handle_context_action(&mut self, entry: FileEntry, action: ContextAction) {
        match action {
            ContextAction::Open => self.open_entry(entry),
            ContextAction::Preview => {
                self.request_preview(entry);
                self.set_modal(ModalState::QuickLook);
            }
            ContextAction::Rename => {
                let name = entry.name.clone();
                self.set_modal(ModalState::Rename { entry, input: name });
            }
            ContextAction::BulkRename => {
                let selected: Vec<FileEntry> = self
                    .active_pane()
                    .tab()
                    .selected_entries()
                    .into_iter()
                    .filter(|e| e.archive_root.is_none())
                    .collect();
                if !selected.is_empty() {
                    self.set_modal(ModalState::BulkRename {
                        entries: selected,
                        find: String::new(),
                        replace: String::new(),
                        prefix: String::new(),
                        suffix: String::new(),
                        add_numbering: false,
                    });
                }
            }
            ContextAction::CopyPath => {
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    let _ = cb.set_text(entry.path.to_string_lossy().to_string());
                    self.show_toast("Path copied", false);
                }
            }
            ContextAction::OpenInTerminal => {
                let target_dir = if entry.is_dir() {
                    entry.path.clone()
                } else {
                    entry
                        .path
                        .parent()
                        .map(|p| p.to_path_buf())
                        .unwrap_or_else(|| entry.path.clone())
                };
                self.open_in_terminal(&target_dir);
            }
            ContextAction::RevealInExplorer => {
                self.reveal_in_explorer(&entry.path);
            }
            ContextAction::CalculateFolderSize => {
                if entry.is_dir() && entry.archive_root.is_none() {
                    let id = self.next_job_id;
                    self.next_job_id += 1;
                    let handle = spawn_folder_size(id, entry.path, self.job_tx.clone());
                    self.active_jobs.push(ActiveJob {
                        handle,
                        done: 0,
                        total: 1,
                        current_item: String::new(),
                    });
                }
            }
            ContextAction::Properties => {
                self.set_modal(ModalState::Properties { entry });
            }
            ContextAction::ToggleTag(tag_name) => {
                let path_key = entry.path.to_string_lossy().to_string();
                self.cfg.toggle_file_tag(&path_key, &tag_name);
                self.cfg.save();
            }
            ContextAction::CopyToOtherPane => self.copy_or_move_to_other(false),
            ContextAction::MoveToOtherPane => self.copy_or_move_to_other(true),
            ContextAction::PinBookmark => {
                let p = entry.path.to_string_lossy().to_string();
                if !self.cfg.bookmarks.contains(&p) {
                    self.cfg.bookmarks.push(p);
                    self.cfg.save();
                    self.show_toast(format!("Pinned {}", entry.name), false);
                }
            }
            ContextAction::ExtractZipHere => {
                if let Some(parent) = entry.path.parent() {
                    let folder_name = entry
                        .path
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "extracted".to_string());
                    let dest = parent.join(folder_name);
                    let id = self.next_job_id;
                    self.next_job_id += 1;
                    let handle = spawn_extract_zip(id, entry.path, dest, self.job_tx.clone());
                    self.active_jobs.push(ActiveJob {
                        handle,
                        done: 0,
                        total: 1,
                        current_item: String::new(),
                    });
                }
            }
            ContextAction::DeleteTrash => {
                let targets: Vec<PathBuf> = self
                    .active_pane()
                    .tab()
                    .selected_entries()
                    .into_iter()
                    .filter(|e| e.archive_root.is_none())
                    .map(|e| e.path)
                    .collect();
                if !targets.is_empty() {
                    if self.cfg.confirm_delete {
                        self.modal = ModalState::ConfirmDelete {
                            targets,
                            permanent: false,
                        };
                    } else {
                        self.start_delete(targets, false);
                    }
                }
            }
        }
    }

    fn start_delete(&mut self, targets: Vec<PathBuf>, permanent: bool) {
        self.clear_preview();
        let id = self.next_job_id;
        self.next_job_id += 1;
        let handle = spawn_delete(id, targets, permanent, self.job_tx.clone());
        self.active_jobs.push(ActiveJob {
            handle,
            done: 0,
            total: 1,
            current_item: String::new(),
        });
    }

    fn perform_undo(&mut self) {
        let Some(action) = self.undo_stack.pop() else {
            self.show_toast("Nothing to undo", false);
            return;
        };
        match apply_undo(action) {
            Ok(msg) => {
                self.show_toast(format!("Undone: {msg}"), false);
                self.left.reload_active();
                if self.cfg.dual_pane {
                    self.right.reload_active();
                }
            }
            Err(e) => self.show_toast(format!("Undo failed: {e}"), true),
        }
    }

    fn open_in_terminal(&mut self, dir: &std::path::Path) {
        #[cfg(windows)]
        {
            let res = std::process::Command::new("wt.exe")
                .args(["-d", &dir.to_string_lossy()])
                .spawn()
                .or_else(|_| {
                    std::process::Command::new("powershell.exe")
                        .current_dir(dir)
                        .spawn()
                });
            if let Err(e) = res {
                self.show_toast(format!("Couldn't open terminal: {e}"), true);
            }
        }
        #[cfg(not(windows))]
        {
            let res = std::process::Command::new("x-terminal-emulator")
                .current_dir(dir)
                .spawn();
            if let Err(e) = res {
                self.show_toast(format!("Couldn't open terminal: {e}"), true);
            }
        }
    }

    fn reveal_in_explorer(&mut self, path: &std::path::Path) {
        #[cfg(windows)]
        {
            let arg = format!("/select,{}", path.to_string_lossy());
            if let Err(e) = std::process::Command::new("explorer.exe").arg(arg).spawn() {
                self.show_toast(format!("Couldn't reveal item: {e}"), true);
            }
        }
        #[cfg(not(windows))]
        {
            let target = path.parent().unwrap_or(path);
            if let Err(e) = open::that(target) {
                self.show_toast(format!("Couldn't reveal item: {e}"), true);
            }
        }
    }

    fn spawn_transfer(&mut self, sources: Vec<PathBuf>, dest_dir: PathBuf, is_copy: bool) {
        let filtered: Vec<PathBuf> = sources
            .into_iter()
            .filter(|s| s.parent() != Some(dest_dir.as_path()) || is_copy)
            .filter(|s| *s != dest_dir && !dest_dir.starts_with(s))
            .collect();
        if filtered.is_empty() {
            return;
        }
        let id = self.next_job_id;
        self.next_job_id += 1;
        let handle = spawn_copy_or_move(
            id,
            filtered,
            dest_dir,
            !is_copy,
            ConflictPolicy::KeepBoth,
            self.job_tx.clone(),
        );
        self.active_jobs.push(ActiveJob {
            handle,
            done: 0,
            total: 1,
            current_item: String::new(),
        });
    }

    fn paste_clipboard(&mut self) {
        if self.clipboard_paths.is_empty() {
            self.show_toast("Clipboard is empty", false);
            return;
        }
        let Some(dest_dir) = self
            .active_pane()
            .tab()
            .location
            .fs_path()
            .map(|p| p.to_path_buf())
        else {
            self.show_toast("Cannot paste inside a read-only archive", true);
            return;
        };
        let sources = self.clipboard_paths.clone();
        let is_move = self.clipboard_is_cut;
        if is_move {
            self.clipboard_paths.clear();
            self.clipboard_is_cut = false;
        }
        let id = self.next_job_id;
        self.next_job_id += 1;
        let handle = spawn_copy_or_move(
            id,
            sources,
            dest_dir,
            is_move,
            ConflictPolicy::KeepBoth,
            self.job_tx.clone(),
        );
        self.active_jobs.push(ActiveJob {
            handle,
            done: 0,
            total: 1,
            current_item: String::new(),
        });
    }

    fn execute_command(&mut self, cmd_idx: usize) {
        match cmd_idx {
            0 => {
                let loc = self.active_pane().tab().location.clone();
                self.active_pane_mut().new_tab(loc);
            }
            1 => self.sidebar_open = !self.sidebar_open,
            2 => {
                self.cfg.dual_pane = !self.cfg.dual_pane;
                self.cfg.save();
            }
            3 => {
                self.cfg.show_preview_pane = !self.cfg.show_preview_pane;
                self.cfg.save();
            }
            4 => {
                self.cfg.view_mode = match self.cfg.view_mode {
                    ViewMode::Details => ViewMode::Grid,
                    ViewMode::Grid => ViewMode::Details,
                };
                self.cfg.save();
            }
            5 => {
                self.modal = ModalState::NewFolder {
                    input: "New Folder".to_string(),
                };
            }
            6 => {
                self.cfg.show_hidden = !self.cfg.show_hidden;
                let show = self.cfg.show_hidden;
                self.left.tab_mut().recompute_filter(show);
                self.right.tab_mut().recompute_filter(show);
                self.cfg.save();
            }
            7 => self.perform_undo(),
            8 => {
                self.cfg.theme = ThemePreset::Obsidian;
                self.cfg.accent_rgb = self.cfg.theme.spec().accent;
                self.theme = Theme::from_preset(self.cfg.theme);
                self.theme.save();
                self.cfg.save();
            }
            9 => {
                self.cfg.theme = ThemePreset::ObsidianBlue;
                self.cfg.accent_rgb = self.cfg.theme.spec().accent;
                self.theme = Theme::from_preset(self.cfg.theme);
                self.theme.save();
                self.cfg.save();
            }
            10 => {
                self.cfg.theme = ThemePreset::Graphite;
                self.cfg.accent_rgb = self.cfg.theme.spec().accent;
                self.theme = Theme::from_preset(self.cfg.theme);
                self.theme.save();
                self.cfg.save();
            }
            11 => {
                self.cfg.theme = ThemePreset::Clean;
                self.cfg.accent_rgb = self.cfg.theme.spec().accent;
                self.theme = Theme::from_preset(self.cfg.theme);
                self.theme.save();
                self.cfg.save();
            }
            12 => self.active_pane_mut().reload_active(),
            13 => self.set_modal(ModalState::Shortcuts),
            14 => {
                self.theme = Theme::load_or_default(self.cfg.theme);
                self.show_toast("Reloaded theme.toml", false);
            }
            15 => {
                if let Some(cfg_path) = AppConfig::config_path() {
                    if let Some(dir) = cfg_path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                        let _ = open::that(dir);
                    }
                }
            }
            16 => {
                if let Some(dir) = self
                    .active_pane()
                    .tab()
                    .location
                    .fs_path()
                    .map(|p| p.to_path_buf())
                {
                    self.open_in_terminal(&dir);
                }
            }
            17 => {
                let selected: Vec<FileEntry> = self
                    .active_pane()
                    .tab()
                    .selected_entries()
                    .into_iter()
                    .filter(|e| e.archive_root.is_none())
                    .collect();
                if !selected.is_empty() {
                    self.set_modal(ModalState::BulkRename {
                        entries: selected,
                        find: String::new(),
                        replace: String::new(),
                        prefix: String::new(),
                        suffix: String::new(),
                        add_numbering: false,
                    });
                } else {
                    self.show_toast("Select one or more items first", false);
                }
            }
            18 => {
                if let Some(entry) = self.active_pane().tab().primary_selected() {
                    self.set_modal(ModalState::Properties { entry });
                } else {
                    self.show_toast("Select an item first", false);
                }
            }
            _ => {}
        }
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        let mut needs_repaint = false;
        if self.left.poll_events(self.cfg.show_hidden) {
            needs_repaint = true;
        }
        if self.cfg.dual_pane && self.right.poll_events(self.cfg.show_hidden) {
            needs_repaint = true;
        }

        while let Ok(ev) = self.preview_loader.rx.try_recv() {
            if ev.request_id == self.active_preview_id {
                self.preview_content = Some(ev.content);
                needs_repaint = true;
            }
        }

        while let Ok(ev) = self.job_rx.try_recv() {
            needs_repaint = true;
            match ev {
                JobEvent::Progress {
                    id,
                    done,
                    total,
                    current_item,
                    ..
                } => {
                    if let Some(job) = self.active_jobs.iter_mut().find(|j| j.handle.id == id) {
                        job.done = done;
                        job.total = total.max(1);
                        job.current_item = current_item;
                    }
                }
                JobEvent::Finished {
                    id,
                    summary,
                    undo,
                    ..
                } => {
                    self.active_jobs.retain(|j| j.handle.id != id);
                    if let Some(u) = undo {
                        self.undo_stack.push(u);
                    }
                    self.show_toast(summary, false);
                    self.left.reload_active();
                    if self.cfg.dual_pane {
                        self.right.reload_active();
                    }
                }
                JobEvent::Failed { id, error, .. } => {
                    self.active_jobs.retain(|j| j.handle.id != id);
                    self.show_toast(format!("Operation failed: {error}"), true);
                }
            }
        }

        if self.last_drive_refresh.elapsed() > Duration::from_secs(15) {
            self.drives = list_drives();
            self.last_drive_refresh = Instant::now();
        }

        if let Some(t) = &self.toast {
            if Instant::now() >= t.expires_at {
                self.toast = None;
                needs_repaint = true;
            } else {
                // Keep repainting smoothly during toast entrance/exit windows.
                let age = t.created_at.elapsed().as_secs_f32();
                let rem = (t.expires_at.saturating_duration_since(Instant::now())).as_secs_f32();
                if age < T_TOAST + 0.05 || rem < T_TOAST + 0.05 {
                    ctx.request_repaint();
                } else {
                    ctx.request_repaint_after(Duration::from_millis(120));
                }
            }
        }

        if needs_repaint
            || self.left.tab().is_loading
            || self.left.tab().is_searching
            || (self.cfg.dual_pane && (self.right.tab().is_loading || self.right.tab().is_searching))
            || !self.active_jobs.is_empty()
        {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let wants_kb = ctx.wants_keyboard_input();
        let ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let shift = ctx.input(|i| i.modifiers.shift);

        if ctrl && shift && ctx.input(|i| i.key_pressed(Key::P)) {
            self.set_modal(ModalState::CommandPalette {
                query: String::new(),
                selected: 0,
            });
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::B)) {
            self.sidebar_open = !self.sidebar_open;
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::T)) {
            let loc = self.active_pane().tab().location.clone();
            self.active_pane_mut().new_tab(loc);
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::W)) {
            let idx = self.active_pane().active_tab;
            self.active_pane_mut().close_tab(idx);
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::L)) {
            let tab = self.active_pane_mut().tab_mut();
            tab.address_edit_mode = true;
            tab.address_buffer = tab.location.display_path();
            return;
        }
        if ctrl && shift && ctx.input(|i| i.key_pressed(Key::N)) {
            self.set_modal(ModalState::NewFolder {
                input: "New Folder".to_string(),
            });
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::Z)) && !wants_kb {
            self.perform_undo();
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::A)) && !wants_kb {
            self.active_pane_mut().tab_mut().select_all_visible();
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::F1))
            || (!wants_kb && matches!(self.modal, ModalState::None) && ctx.input(|i| i.key_pressed(Key::Questionmark)))
        {
            self.set_modal(ModalState::Shortcuts);
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::Tab)) {
            let pane = self.active_pane_mut();
            if pane.tabs.len() > 1 {
                if shift {
                    pane.active_tab = (pane.active_tab + pane.tabs.len() - 1) % pane.tabs.len();
                } else {
                    pane.active_tab = (pane.active_tab + 1) % pane.tabs.len();
                }
            }
            return;
        }
        if self.cfg.dual_pane
            && !wants_kb
            && matches!(self.modal, ModalState::None)
            && ctx.input(|i| i.key_pressed(Key::Tab))
        {
            self.active_right = !self.active_right;
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::C)) && !wants_kb {
            let paths: Vec<PathBuf> = self
                .active_pane()
                .tab()
                .selected_entries()
                .into_iter()
                .filter(|e| e.archive_root.is_none())
                .map(|e| e.path)
                .collect();
            if !paths.is_empty() {
                let n = paths.len();
                self.clipboard_paths = paths;
                self.clipboard_is_cut = false;
                self.show_toast(format!("Copied {n} item(s) to clipboard"), false);
            }
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::X)) && !wants_kb {
            let paths: Vec<PathBuf> = self
                .active_pane()
                .tab()
                .selected_entries()
                .into_iter()
                .filter(|e| e.archive_root.is_none())
                .map(|e| e.path)
                .collect();
            if !paths.is_empty() {
                let n = paths.len();
                self.clipboard_paths = paths;
                self.clipboard_is_cut = true;
                self.show_toast(format!("Cut {n} item(s)"), false);
            }
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::V)) && !wants_kb {
            self.paste_clipboard();
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::F3)) {
            self.cfg.dual_pane = !self.cfg.dual_pane;
            self.cfg.save();
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::F5)) {
            if self.cfg.dual_pane && !self.active_pane().tab().selected_paths.is_empty() {
                self.copy_or_move_to_other(false);
            } else {
                self.active_pane_mut().reload_active();
            }
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::F6)) && self.cfg.dual_pane {
            self.copy_or_move_to_other(true);
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.active_drag.is_some() {
                self.active_drag = None;
                return;
            }
            if !matches!(self.modal, ModalState::None) {
                self.modal = ModalState::None;
                return;
            }
            self.active_pane_mut().tab_mut().address_edit_mode = false;
        }

        if wants_kb || !matches!(self.modal, ModalState::None) {
            return;
        }

        if ctx.input(|i| i.key_pressed(Key::Space)) {
            if let Some(entry) = self.active_pane().tab().primary_selected() {
                self.request_preview(entry);
                self.set_modal(ModalState::QuickLook);
            }
        } else if ctx.input(|i| i.key_pressed(Key::ArrowDown)) {
            if let Some(e) = self.active_pane_mut().move_selection(1) {
                if self.cfg.show_preview_pane {
                    self.request_preview(e);
                }
            }
        } else if ctx.input(|i| i.key_pressed(Key::ArrowUp)) {
            if let Some(e) = self.active_pane_mut().move_selection(-1) {
                if self.cfg.show_preview_pane {
                    self.request_preview(e);
                }
            }
        } else if ctx.input(|i| i.key_pressed(Key::Enter)) {
            if let Some(e) = self.active_pane().tab().primary_selected() {
                self.open_entry(e);
            }
        } else if ctx.input(|i| i.key_pressed(Key::Backspace)) {
            self.clear_preview();
            self.active_pane_mut().go_up();
        } else if ctx.input(|i| i.key_pressed(Key::F2)) {
            if let Some(entry) = self.active_pane().tab().primary_selected() {
                if entry.archive_root.is_none() {
                    let name = entry.name.clone();
                    self.set_modal(ModalState::Rename { entry, input: name });
                }
            }
        } else if ctx.input(|i| i.key_pressed(Key::Delete)) {
            let targets: Vec<PathBuf> = self
                .active_pane()
                .tab()
                .selected_entries()
                .into_iter()
                .filter(|e| e.archive_root.is_none())
                .map(|e| e.path)
                .collect();
            if !targets.is_empty() {
                let permanent = shift;
                if self.cfg.confirm_delete || permanent {
                    self.modal = ModalState::ConfirmDelete { targets, permanent };
                } else {
                    self.start_delete(targets, false);
                }
            }
        }
    }
}

impl eframe::App for GlideFilesApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_session();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drag_handled_this_frame = false;
        self.poll_background(ctx);
        let palette = apply_theme(ctx, &self.theme, &self.cfg);
        if self.cfg.reduced_motion {
            let mut style = (*ctx.style()).clone();
            style.animation_time = 0.0;
            ctx.set_style(style);
        }
        self.handle_shortcuts(ctx);

        let window_w = ctx.screen_rect().width();

        // Top toolbar & tab strip (separated by shade, no heavy border)
        egui::TopBottomPanel::top("top_chrome")
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_toolbar)
                    .inner_margin(Margin {
                        left: self.theme.spacing.toolbar_pad_x,
                        right: self.theme.spacing.toolbar_pad_x,
                        top: self.theme.spacing.toolbar_pad_y,
                        bottom: self.theme.spacing.toolbar_pad_y + 2,
                    }),
            )
            .show(ctx, |ui| {
                self.render_top_chrome(ui, &palette, window_w);
            });

        // Bottom status bar (fixed 28px height, vertically centered, 12px side padding)
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(self.theme.sizes.status_bar_height)
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_toolbar)
                    .inner_margin(Margin::symmetric(self.theme.spacing.status_pad_x, 0)),
            )
            .show(ctx, |ui| {
                // Very faint top divider (~7% white on dark themes)
                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        pos2(rect.left() - self.theme.spacing.status_pad_x as f32, rect.top() + 0.5),
                        pos2(rect.right() + self.theme.spacing.status_pad_x as f32, rect.top() + 0.5),
                    ],
                    Stroke::new(1.0_f32, palette.border),
                );
                self.render_status_bar(ui, &palette);
            });

        // Collapsible left navigation sidebar (separated by shade, no border)
        if self.sidebar_open {
            egui::SidePanel::left("sidebar")
                .resizable(true)
                .default_width(self.theme.sizes.sidebar_default_width)
                .width_range(180.0..=300.0)
                .frame(
                    egui::Frame::NONE
                        .fill(palette.bg_sidebar)
                        .inner_margin(Margin::symmetric(
                            self.theme.spacing.sidebar_pad_x,
                            self.theme.spacing.sidebar_pad_y,
                        )),
                )
                .show(ctx, |ui| {
                    self.render_sidebar(ui, &palette);
                });
        }

        // Optional right docked preview pane (separated by shade)
        if self.cfg.show_preview_pane {
            egui::SidePanel::right("preview_pane")
                .resizable(true)
                .default_width(300.0)
                .width_range(220.0..=500.0)
                .frame(
                    egui::Frame::NONE
                        .fill(palette.bg_sidebar)
                        .inner_margin(Margin::same(16)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Preview")
                                .color(palette.text_primary)
                                .size(13.5),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_button(
                                ui,
                                "close_preview",
                                Icon::Close,
                                &palette,
                                24.0,
                                false,
                                true,
                                "Close preview pane",
                            )
                            .clicked()
                            {
                                self.cfg.show_preview_pane = false;
                                self.cfg.save();
                            }
                        });
                    });
                    ui.add_space(10.0);
                    self.render_preview_content(ui, &palette);
                });
        }

        // Main central file viewport (borderless layered surface, no box around file area)
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_panel)
                    .inner_margin(Margin::ZERO),
            )
            .show(ctx, |ui| {
                if self.cfg.dual_pane {
                    ui.columns(2, |cols| {
                        cols[0].spacing_mut().item_spacing.x = 8.0;
                        let left_active = !self.active_right;
                        let left_action = self.render_pane_card(
                            &mut cols[0],
                            &palette,
                            false,
                            left_active,
                        );
                        if cols[0].ui_contains_pointer()
                            && cols[0].input(|i| i.pointer.any_pressed())
                        {
                            self.active_right = false;
                        }
                        self.apply_pane_action(false, left_action);

                        let right_active = self.active_right;
                        let right_action = self.render_pane_card(
                            &mut cols[1],
                            &palette,
                            true,
                            right_active,
                        );
                        if cols[1].ui_contains_pointer()
                            && cols[1].input(|i| i.pointer.any_pressed())
                        {
                            self.active_right = true;
                        }
                        self.apply_pane_action(true, right_action);
                    });
                } else {
                    let action = self.render_pane_card(ui, &palette, false, true);
                    self.apply_pane_action(false, action);
                }
            });

        self.render_modals(ctx, &palette);
        self.render_toast(ctx, &palette);
        self.handle_drag_and_external_drop(ctx, &palette);
        handle_frameless_resize(ctx, &palette);
    }
}

impl GlideFilesApp {
    fn handle_drag_and_external_drop(&mut self, ctx: &egui::Context, palette: &Palette) {
        // Render lightweight floating ghost following the pointer 1:1 during internal drag.
        if let Some(drag) = &self.active_drag {
            let is_copy = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos())) {
                let verb = if is_copy { "Copy" } else { "Move" };
                let text = format!("{verb}: {}", drag.label);
                egui::Area::new(Id::new("drag_ghost"))
                    .order(egui::Order::Tooltip)
                    .interactable(false)
                    .fixed_pos(pos + vec2(14.0, 14.0))
                    .show(ctx, |ui| {
                        egui::Frame::NONE
                            .fill(with_alpha(palette.bg_raised, 240))
                            .stroke(Stroke::new(1.2_f32, palette.accent))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(Margin::symmetric(10, 6))
                            .shadow(egui::epaint::Shadow {
                                offset: [0, 6],
                                blur: 16,
                                spread: 0,
                                color: Color32::from_rgba_unmultiplied(0, 0, 0, 90),
                            })
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (ir, _) =
                                        ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                    paint_icon(
                                        ui.painter(),
                                        ir.center(),
                                        13.0,
                                        if is_copy { Icon::Copy } else { Icon::Folder },
                                        palette.accent,
                                    );
                                    ui.label(
                                        RichText::new(text)
                                            .color(palette.text_primary)
                                            .size(12.0),
                                    );
                                });
                            });
                    });
            }
            if ctx.input(|i| i.pointer.any_released()) {
                self.active_drag = None;
            } else {
                ctx.set_cursor_icon(if is_copy {
                    egui::CursorIcon::Copy
                } else {
                    egui::CursorIcon::Grabbing
                });
            }
        }

        // External OS drag-and-drop (e.g., dragging files from Windows Explorer into GlideFiles).
        let hovered_external = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovered_external {
            let screen = ctx.screen_rect().shrink(10.0);
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                Id::new("os_drop_overlay"),
            ))
            .rect(
                screen,
                CornerRadius::same(12),
                with_alpha(palette.accent, 22),
                Stroke::new(2.0_f32, palette.accent),
                egui::StrokeKind::Inside,
            );
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                Id::new("os_drop_label"),
            ))
            .text(
                screen.center(),
                Align2::CENTER_CENTER,
                "Drop files to copy into current folder",
                FontId::proportional(16.0),
                palette.text_primary,
            );
        }

        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            if let Some(dest_dir) = self
                .active_pane()
                .tab()
                .location
                .fs_path()
                .map(|p| p.to_path_buf())
            {
                let n = dropped.len();
                self.spawn_transfer(dropped, dest_dir, true);
                self.show_toast(format!("Copying {n} dropped item(s)"), false);
            } else {
                self.show_toast("Cannot drop files into a read-only archive", true);
            }
        }
    }

    fn apply_pane_action(&mut self, is_right: bool, action: PaneAction) {
        if matches!(action, PaneAction::None) {
            return;
        }
        match action {
            PaneAction::None => {}
            PaneAction::StartDrag(payload) => {
                self.active_right = is_right;
                self.active_drag = Some(payload);
            }
            PaneAction::DropOnto {
                sources,
                dest_dir,
                is_copy,
            } => {
                self.drag_handled_this_frame = true;
                self.active_drag = None;
                self.spawn_transfer(sources, dest_dir, is_copy);
            }
            PaneAction::OpenEntry(entry) => {
                self.active_right = is_right;
                self.open_entry(entry);
            }
            PaneAction::SelectionChanged(entry) => {
                self.active_right = is_right;
                if self.cfg.show_preview_pane {
                    self.request_preview(entry);
                }
            }
            PaneAction::RequestContextAction { entry, action } => {
                self.active_right = is_right;
                self.handle_context_action(entry, action);
            }
            PaneAction::Navigate(loc) => {
                self.active_right = is_right;
                self.clear_preview();
                self.active_pane_mut().navigate(loc);
            }
        }
    }

    fn render_pane_card(
        &mut self,
        ui: &mut egui::Ui,
        palette: &Palette,
        is_right: bool,
        is_active: bool,
    ) -> PaneAction {
        let dual = self.cfg.dual_pane;
        let cfg = &self.cfg;
        let theme = &self.theme;
        let drag_ref = self.active_drag.as_ref();
        let pane_rect = ui.available_rect_before_wrap();
        let pointer_pos = ui.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()));
        let pointer_released = ui.input(|i| i.pointer.any_released());
        let is_copy = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let pane_id = if is_right { "right" } else { "left" };
        let pane = if is_right {
            &mut self.right
        } else {
            &mut self.left
        };
        let pane_drop_dest = pane.tab().location.fs_path().map(|p| p.to_path_buf());
        let pane_drop_hover = dual
            && drag_ref.is_some()
            && pane_drop_dest.is_some()
            && pointer_pos.map(|p| pane_rect.contains(p)).unwrap_or(false);

        let border = if pane_drop_hover {
            Stroke::new(2.0_f32, palette.accent)
        } else if dual && is_active {
            Stroke::new(1.0_f32, with_alpha(palette.accent, 110))
        } else {
            Stroke::NONE
        };
        let rad = if dual {
            CornerRadius::same(theme.radius.md.round().clamp(4.0, 12.0) as u8)
        } else {
            CornerRadius::ZERO
        };

        let mut out = PaneAction::None;
        egui::Frame::NONE
            .fill(palette.bg_panel)
            .stroke(border)
            .corner_radius(rad)
            .inner_margin(if dual { Margin::same(6) } else { Margin::ZERO })
            .show(ui, |ui| {
                if dual {
                    ui.horizontal(|ui| {
                        let title = pane.tab().location.title();
                        let dot_col = if is_active {
                            palette.accent
                        } else {
                            palette.border_strong
                        };
                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter().circle_filled(dr.center(), 3.0, dot_col);
                        ui.label(
                            RichText::new(title)
                                .color(if is_active {
                                    palette.text_primary
                                } else {
                                    palette.text_secondary
                                })
                                .size(12.5),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if pane.tab().is_loading || pane.tab().is_searching {
                                ui.spinner();
                            }
                        });
                    });
                    ui.add_space(4.0);
                }
                out = pane.render_body(ui, palette, theme, cfg, dual, pane_id, drag_ref);
            });
        // If user dropped on the empty area of a pane in Dual Pane mode, transfer there.
        if matches!(out, PaneAction::None) && pane_drop_hover && pointer_released && !self.drag_handled_this_frame {
            if let (Some(drag), Some(dest_dir)) = (drag_ref, pane_drop_dest) {
                out = PaneAction::DropOnto {
                    sources: drag.paths.clone(),
                    dest_dir,
                    is_copy,
                };
            }
        }
        out
    }

    fn render_top_chrome(&mut self, ui: &mut egui::Ui, palette: &Palette, window_w: f32) {
        let show_labels = window_w >= 980.0;

        // Row 1: Tab strip + quiet view/pane controls
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;

            // Minimal geometric brand mark
            let (mr, _) = ui.allocate_exact_size(vec2(20.0, 28.0), Sense::hover());
            paint_icon(ui.painter(), mr.center(), 17.0, Icon::BrandMark, palette.accent);
            ui.add_space(2.0);

            let tab_titles: Vec<String> = self
                .active_pane()
                .tabs
                .iter()
                .map(|t| t.location.title())
                .collect();
            let active_idx = self.active_pane().active_tab;
            let mut switch_to = None;
            let mut close_idx = None;
            let can_close = tab_titles.len() > 1;

            for (i, title) in tab_titles.iter().enumerate() {
                let is_cur = i == active_idx;
                let id = ui.id().with(("tab", i));
                let title_disp = if title.chars().count() > 20 {
                    let s: String = title.chars().take(18).collect();
                    format!("{s}…")
                } else {
                    title.clone()
                };
                let font = FontId::proportional(12.5);
                let galley = ui
                    .painter()
                    .layout_no_wrap(title_disp, font, palette.text_primary);
                let close_w = if can_close { 20.0 } else { 0.0 };
                let tab_w = (12.0 + galley.size().x + close_w + 10.0).clamp(76.0, 196.0);
                let (rect, resp) = ui.allocate_exact_size(vec2(tab_w, 28.0), Sense::click());

                let hover_t = ui
                    .ctx()
                    .animate_bool_with_time(id.with("h"), resp.hovered(), T_HOVER);
                let act_t = ui
                    .ctx()
                    .animate_bool_with_time(id.with("a"), is_cur, T_HOVER);

                let fill = lerp_color(
                    lerp_color(Color32::TRANSPARENT, palette.bg_hover, hover_t),
                    palette.bg_card,
                    act_t,
                );
                let stroke = if is_cur {
                    Stroke::new(1.0_f32, palette.border_strong)
                } else {
                    Stroke::NONE
                };
                ui.painter()
                    .rect(rect, CornerRadius::same(7), fill, stroke, egui::StrokeKind::Inside);

                if act_t > 0.05 {
                    let ind = Rect::from_min_max(
                        pos2(rect.left() + 10.0, rect.bottom() - 2.0),
                        pos2(rect.right() - 10.0, rect.bottom()),
                    );
                    ui.painter().rect_filled(
                        ind,
                        CornerRadius::same(1),
                        with_alpha(palette.accent, (220.0 * act_t) as u8),
                    );
                }

                let text_col = if is_cur {
                    palette.text_primary
                } else {
                    lerp_color(palette.text_muted, palette.text_secondary, hover_t)
                };
                let text_pos = pos2(rect.left() + 12.0, rect.center().y - galley.size().y * 0.5);
                ui.painter().galley(text_pos, galley, text_col);

                let mut close_clicked = false;
                if can_close {
                    let cr = Rect::from_center_size(
                        pos2(rect.right() - 12.0, rect.center().y),
                        Vec2::splat(16.0),
                    );
                    let cresp = ui.interact(cr, id.with("x"), Sense::click());
                    if cresp.hovered() {
                        ui.painter()
                            .rect_filled(cr, CornerRadius::same(4), palette.bg_raised);
                    }
                    let show_x = is_cur || resp.hovered() || cresp.hovered();
                    if show_x {
                        paint_icon(
                            ui.painter(),
                            cr.center(),
                            10.0,
                            Icon::Close,
                            if cresp.hovered() {
                                palette.text_primary
                            } else {
                                palette.text_muted
                            },
                        );
                    }
                    if cresp.clicked() {
                        close_clicked = true;
                        close_idx = Some(i);
                    }
                }
                if resp.clicked() && !close_clicked {
                    switch_to = Some(i);
                }
            }

            if icon_button(
                ui,
                "new_tab",
                Icon::Plus,
                palette,
                26.0,
                false,
                true,
                "New tab (Ctrl+T)",
            )
            .clicked()
            {
                let loc = self.active_pane().tab().location.clone();
                self.active_pane_mut().new_tab(loc);
            }

            if let Some(i) = switch_to {
                self.active_pane_mut().active_tab = i;
            }
            if let Some(i) = close_idx {
                self.active_pane_mut().close_tab(i);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;

                // Integrated window controls (Close, Maximize/Restore, Minimize)
                let is_maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
                if win_control_button(ui, "win_close", Icon::Close, palette, true, "Close").clicked()
                {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
                let max_icon = if is_maximized {
                    Icon::WinRestore
                } else {
                    Icon::WinMaximize
                };
                let max_tip = if is_maximized { "Restore" } else { "Maximize" };
                if win_control_button(ui, "win_max", max_icon, palette, false, max_tip).clicked() {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                }
                if win_control_button(ui, "win_min", Icon::WinMinimize, palette, false, "Minimize")
                    .clicked()
                {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }

                toolbar_divider(ui, palette, 22.0);
                ui.spacing_mut().item_spacing.x = 4.0;

                if icon_button(
                    ui,
                    "btn_settings",
                    Icon::Settings,
                    palette,
                    28.0,
                    matches!(self.modal, ModalState::Settings),
                    true,
                    "Appearance & settings",
                )
                .clicked()
                {
                    self.set_modal(ModalState::Settings);
                }
                if icon_button(
                    ui,
                    "btn_cmd",
                    Icon::Command,
                    palette,
                    28.0,
                    matches!(self.modal, ModalState::CommandPalette { .. }),
                    true,
                    "Command palette (Ctrl+Shift+P)",
                )
                .clicked()
                {
                    self.set_modal(ModalState::CommandPalette {
                        query: String::new(),
                        selected: 0,
                    });
                }

                toolbar_divider(ui, palette, 24.0);

                if toolbar_chip_button(
                    ui,
                    "btn_preview",
                    Icon::PreviewPane,
                    "Preview",
                    palette,
                    self.cfg.show_preview_pane,
                    show_labels,
                    "Toggle preview pane",
                )
                .clicked()
                {
                    self.cfg.show_preview_pane = !self.cfg.show_preview_pane;
                    self.cfg.save();
                }

                if toolbar_chip_button(
                    ui,
                    "btn_dual",
                    Icon::DualPane,
                    "Dual",
                    palette,
                    self.cfg.dual_pane,
                    show_labels,
                    "Toggle dual pane (F3)",
                )
                .clicked()
                {
                    self.cfg.dual_pane = !self.cfg.dual_pane;
                    self.cfg.save();
                }

                // Two-option List | Grid segmented switch
                if let Some(new_mode) = view_mode_switch(ui, self.cfg.view_mode, palette) {
                    self.cfg.view_mode = new_mode;
                    self.cfg.save();
                }

                // Remaining empty space in tab strip acts as draggable title bar
                let drag_w = ui.available_width();
                if drag_w > 12.0 {
                    let (_, drag_resp) =
                        ui.allocate_exact_size(vec2(drag_w, 28.0), Sense::click_and_drag());
                    if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    if drag_resp.double_clicked() {
                        ui.ctx()
                            .send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                    }
                }
            });
        });

        ui.add_space(6.0);

        // Row 2: Navigation controls + interactive Breadcrumbs + New Folder + Search
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;

            if icon_button(
                ui,
                "btn_sidebar",
                Icon::Sidebar,
                palette,
                28.0,
                self.sidebar_open,
                true,
                "Toggle sidebar (Ctrl+B)",
            )
            .clicked()
            {
                self.sidebar_open = !self.sidebar_open;
            }

            toolbar_divider(ui, palette, 24.0);

            let can_back = !self.active_pane().tab().back_stack.is_empty();
            let can_fwd = !self.active_pane().tab().forward_stack.is_empty();

            if icon_button(ui, "nav_back", Icon::ArrowLeft, palette, 28.0, false, can_back, "Back")
                .clicked()
            {
                self.active_pane_mut().go_back();
            }
            if icon_button(ui, "nav_fwd", Icon::ArrowRight, palette, 28.0, false, can_fwd, "Forward")
                .clicked()
            {
                self.active_pane_mut().go_forward();
            }
            if icon_button(
                ui,
                "nav_up",
                Icon::ArrowUp,
                palette,
                28.0,
                false,
                true,
                "Up one folder (Backspace)",
            )
            .clicked()
            {
                self.active_pane_mut().go_up();
            }
            if icon_button(
                ui,
                "nav_refresh",
                Icon::Refresh,
                palette,
                28.0,
                false,
                true,
                "Refresh (F5)",
            )
            .clicked()
            {
                self.active_pane_mut().reload_active();
            }

            ui.add_space(4.0);

            let search_w = (window_w * 0.24).clamp(210.0, 290.0);
            let folder_btn_w = if show_labels { 114.0 } else { 32.0 };
            let avail_for_addr = (ui.available_width() - search_w - folder_btn_w - 22.0).max(120.0);

            // Interactive Breadcrumb / Address Bar
            self.render_breadcrumb_bar(ui, palette, avail_for_addr);

            ui.add_space(4.0);

            // Primary quiet create action
            if toolbar_chip_button(
                ui,
                "btn_mkdir",
                Icon::FolderPlus,
                "New folder",
                palette,
                false,
                show_labels,
                "New folder (Ctrl+Shift+N)",
            )
            .clicked()
            {
                self.set_modal(ModalState::NewFolder {
                    input: "New Folder".to_string(),
                });
            }

            // Integrated Search field
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let has_query = !self.active_pane().tab().filter_text.is_empty()
                    || self.active_pane().tab().search_active;
                let show_hidden = self.cfg.show_hidden;

                let (box_rect, _) =
                    ui.allocate_exact_size(vec2(search_w, 28.0), Sense::hover());
                ui.painter().rect(
                    box_rect,
                    CornerRadius::same(7),
                    palette.bg_card,
                    Stroke::new(1.0_f32, palette.border),
                    egui::StrokeKind::Inside,
                );
                paint_icon(
                    ui.painter(),
                    pos2(box_rect.left() + 14.0, box_rect.center().y),
                    13.5,
                    Icon::Search,
                    palette.text_muted,
                );

                let text_rect = Rect::from_min_max(
                    pos2(box_rect.left() + 26.0, box_rect.top() + 3.0),
                    pos2(box_rect.right() - if has_query { 24.0 } else { 8.0 }, box_rect.bottom() - 3.0),
                );
                let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
                let resp = child_ui.add(
                    egui::TextEdit::singleline(&mut self.active_pane_mut().tab_mut().filter_text)
                        .frame(false)
                        .desired_width(text_rect.width())
                        .hint_text(
                            RichText::new("Filter folder (Enter searches subfolders)")
                                .color(palette.text_muted)
                                .size(12.0),
                        ),
                );
                if resp.changed() {
                    let pane = self.active_pane_mut();
                    if !pane.tab().search_active {
                        pane.tab_mut().recompute_filter(show_hidden);
                    }
                }
                if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    self.active_pane_mut().trigger_deep_search(show_hidden);
                }

                if has_query {
                    let cr = Rect::from_center_size(
                        pos2(box_rect.right() - 12.0, box_rect.center().y),
                        Vec2::splat(18.0),
                    );
                    let cresp = ui.interact(cr, ui.id().with("clr_search"), Sense::click());
                    if cresp.hovered() {
                        ui.painter()
                            .rect_filled(cr, CornerRadius::same(4), palette.bg_raised);
                    }
                    paint_icon(
                        ui.painter(),
                        cr.center(),
                        10.5,
                        Icon::Close,
                        if cresp.hovered() {
                            palette.text_primary
                        } else {
                            palette.text_muted
                        },
                    );
                    if cresp.on_hover_text("Clear filter").clicked() {
                        self.active_pane_mut().clear_search(show_hidden);
                    }
                }
            });
        });
    }

    fn render_breadcrumb_bar(&mut self, ui: &mut egui::Ui, palette: &Palette, width: f32) {
        let edit_mode = self.active_pane().tab().address_edit_mode;
        let (bar_rect, bar_resp) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());

        ui.painter().rect(
            bar_rect,
            CornerRadius::same(7),
            palette.bg_card,
            Stroke::new(
                1.0_f32,
                if edit_mode {
                    palette.accent
                } else {
                    palette.border
                },
            ),
            egui::StrokeKind::Inside,
        );

        if edit_mode {
            let inner = bar_rect.shrink2(vec2(10.0, 3.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
            let resp = child.add(
                egui::TextEdit::singleline(&mut self.active_pane_mut().tab_mut().address_buffer)
                    .frame(false)
                    .desired_width(inner.width())
                    .hint_text("Go to path"),
            );
            if !resp.has_focus() && !resp.lost_focus() {
                resp.request_focus();
            }
            if resp.lost_focus() {
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    let target = self.active_pane().tab().address_buffer.trim().to_string();
                    let pb = PathBuf::from(&target);
                    if pb.exists() {
                        self.clear_preview();
                        self.active_pane_mut().navigate(Location::Filesystem(pb));
                    } else {
                        self.show_toast(format!("Path does not exist: {target}"), true);
                    }
                }
                self.active_pane_mut().tab_mut().address_edit_mode = false;
            }
            return;
        }

        let loc = self.active_pane().tab().location.clone();
        let segments = build_breadcrumbs(&loc);
        let mut nav_target: Option<Location> = None;

        // Render clickable segments from the right if path is too long.
        let inner = bar_rect.shrink2(vec2(8.0, 0.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
        child.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let total = segments.len();
            // Skip earliest segments gracefully if very narrow
            let start_idx = if width < 260.0 && total > 3 {
                total - 3
            } else if width < 400.0 && total > 5 {
                total - 5
            } else {
                0
            };
            if start_idx > 0 {
                ui.label(RichText::new("…").color(palette.text_muted).size(12.0));
                let (cr, _) = ui.allocate_exact_size(vec2(12.0, 14.0), Sense::hover());
                paint_icon(ui.painter(), cr.center(), 10.0, Icon::ChevronRight, palette.text_muted);
            }
            for (idx, (label, target_loc)) in segments.iter().enumerate().skip(start_idx) {
                let is_last = idx + 1 == total;
                let font = FontId::proportional(12.5);
                let galley = ui
                    .painter()
                    .layout_no_wrap(label.clone(), font, palette.text_primary);
                let sz = vec2((galley.size().x + 10.0).min(160.0), 22.0);
                let (sr, sresp) = ui.allocate_exact_size(sz, Sense::click());
                if sresp.hovered() {
                    ui.painter()
                        .rect_filled(sr, CornerRadius::same(5), palette.bg_raised);
                }
                let text_col = if is_last || sresp.hovered() {
                    palette.text_primary
                } else {
                    palette.text_secondary
                };
                let clip = sr.shrink2(vec2(5.0, 0.0));
                ui.painter().with_clip_rect(clip).text(
                    pos2(clip.left(), sr.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(12.5),
                    text_col,
                );
                if sresp.clicked() && !is_last {
                    nav_target = Some(target_loc.clone());
                }
                if !is_last {
                    let (cr, _) = ui.allocate_exact_size(vec2(12.0, 14.0), Sense::hover());
                    paint_icon(
                        ui.painter(),
                        cr.center(),
                        10.0,
                        Icon::ChevronRight,
                        palette.text_muted,
                    );
                }
            }
        });

        if let Some(target) = nav_target {
            self.active_pane_mut().navigate(target);
        } else if bar_resp.clicked() {
            let tab = self.active_pane_mut().tab_mut();
            tab.address_edit_mode = true;
            tab.address_buffer = tab.location.display_path();
        }
        bar_resp.on_hover_text("Click path or press Ctrl+L to edit");
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let cur_loc = self.active_pane().tab().location.clone();
                let mut nav_target: Option<Location> = None;
                let mut drop_target: Option<PathBuf> = None;
                let pointer_pos = ui.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()));
                let pointer_released = ui.input(|i| i.pointer.any_released());
                let is_copy = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
                let dragging = self.active_drag.is_some();

                // Quick access
                if self.cfg.show_quick_access {
                    sidebar_section_header(ui, "Quick access", palette);
                    ui.add_space(4.0);

                    for item in &self.quick_access {
                        let is_active = cur_loc.fs_path() == Some(item.path.as_path());
                        let icon = quick_access_icon(item.label);
                        let resp =
                            sidebar_nav_row(ui, ("qa", item.label), icon, item.label, is_active, palette);
                        let hover_drop = dragging
                            && pointer_pos.map(|p| resp.rect.contains(p)).unwrap_or(false);
                        if hover_drop {
                            ui.painter().rect_stroke(
                                resp.rect,
                                CornerRadius::same(7),
                                Stroke::new(1.5_f32, palette.accent),
                                egui::StrokeKind::Inside,
                            );
                            if pointer_released {
                                drop_target = Some(item.path.clone());
                            }
                        } else if resp.clicked() {
                            nav_target = Some(Location::Filesystem(item.path.clone()));
                        }
                        ui.add_space(2.0);
                    }
                }

                // Pinned bookmarks
                if self.cfg.show_pinned && !self.cfg.bookmarks.is_empty() {
                    if self.cfg.show_quick_access {
                        sidebar_divider(ui, palette);
                    }
                    sidebar_section_header(ui, "Pinned", palette);
                    ui.add_space(4.0);
                    let mut remove_idx = None;
                    for (idx, bm) in self.cfg.bookmarks.iter().enumerate() {
                        let pb = PathBuf::from(bm);
                        let label = pb
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| bm.clone());
                        let is_active = cur_loc.fs_path() == Some(pb.as_path());

                        let (rect, resp) = ui.allocate_exact_size(
                            vec2(ui.available_width(), 30.0),
                            Sense::click(),
                        );
                        let id = ui.id().with(("bm", idx));
                        let hover_t = ui
                            .ctx()
                            .animate_bool_with_time(id.with("h"), resp.hovered(), T_HOVER);
                        let act_t = ui
                            .ctx()
                            .animate_bool_with_time(id.with("a"), is_active, T_HOVER);

                        let bg = lerp_color(
                            lerp_color(Color32::TRANSPARENT, palette.bg_hover, hover_t),
                            palette.bg_raised,
                            act_t,
                        );
                        if bg.a() > 0 {
                            ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
                        }
                        if act_t > 0.05 {
                            let bar = Rect::from_min_max(
                                pos2(rect.left() + 4.0, rect.center().y - 7.0),
                                pos2(rect.left() + 6.5, rect.center().y + 7.0),
                            );
                            ui.painter().rect_filled(
                                bar,
                                CornerRadius::same(2),
                                with_alpha(palette.accent, (255.0 * act_t) as u8),
                            );
                        }
                        paint_icon(
                            ui.painter(),
                            pos2(rect.left() + 20.0, rect.center().y),
                            14.0,
                            Icon::Pin,
                            if is_active {
                                palette.accent
                            } else {
                                palette.text_muted
                            },
                        );
                        let text_clip = Rect::from_min_max(
                            pos2(rect.left() + 38.0, rect.top()),
                            pos2(rect.right() - 26.0, rect.bottom()),
                        );
                        ui.painter().with_clip_rect(text_clip).text(
                            pos2(text_clip.left(), rect.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(13.0),
                            if is_active {
                                palette.text_primary
                            } else {
                                palette.text_secondary
                            },
                        );

                        let xr = Rect::from_center_size(
                            pos2(rect.right() - 14.0, rect.center().y),
                            Vec2::splat(18.0),
                        );
                        let xresp = ui.interact(xr, id.with("x"), Sense::click());
                        let mut x_clicked = false;
                        if resp.hovered() || xresp.hovered() {
                            if xresp.hovered() {
                                ui.painter()
                                    .rect_filled(xr, CornerRadius::same(4), palette.bg_card);
                            }
                            paint_icon(
                                ui.painter(),
                                xr.center(),
                                10.0,
                                Icon::Close,
                                if xresp.hovered() {
                                    palette.text_primary
                                } else {
                                    palette.text_muted
                                },
                            );
                        }
                        if xresp.on_hover_text("Unpin").clicked() {
                            x_clicked = true;
                            remove_idx = Some(idx);
                        }
                        let hover_drop =
                            dragging && pointer_pos.map(|p| rect.contains(p)).unwrap_or(false);
                        if hover_drop {
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(7),
                                Stroke::new(1.5_f32, palette.accent),
                                egui::StrokeKind::Inside,
                            );
                            if pointer_released {
                                drop_target = Some(pb.clone());
                            }
                        } else if resp.clicked() && !x_clicked {
                            nav_target = Some(Location::Filesystem(pb));
                        }
                        ui.add_space(2.0);
                    }
                    if let Some(i) = remove_idx {
                        self.cfg.bookmarks.remove(i);
                        self.cfg.save();
                    }
                }

                // Drives (clean borderless rows aligned to the exact same grid)
                if self.cfg.show_drives {
                    if self.cfg.show_quick_access || (self.cfg.show_pinned && !self.cfg.bookmarks.is_empty()) {
                        sidebar_divider(ui, palette);
                    }
                    sidebar_section_header(ui, "Drives", palette);
                    ui.add_space(4.0);

                    for (i, drive) in self.drives.iter().enumerate() {
                    let used = drive.used_fraction();
                    let pct = (used * 100.0).round() as u32;
                    let is_low = used > 0.88;
                    let is_active = cur_loc
                        .fs_path()
                        .map(|p| p == drive.mount_point.as_path())
                        .unwrap_or(false);
                    let id = ui.id().with(("drv", i));
                    let (rect, resp) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click());
                    let hover_t = ui
                        .ctx()
                        .animate_bool_with_time(id.with("h"), resp.hovered(), T_HOVER);
                    let act_t = ui
                        .ctx()
                        .animate_bool_with_time(id.with("a"), is_active, T_HOVER);

                    let fill = lerp_color(
                        lerp_color(Color32::TRANSPARENT, palette.bg_hover, hover_t),
                        palette.bg_raised,
                        act_t,
                    );
                    if fill.a() > 0 {
                        ui.painter().rect_filled(rect, CornerRadius::same(7), fill);
                    }
                    if act_t > 0.05 {
                        let bar = Rect::from_min_max(
                            pos2(rect.left() + 4.0, rect.top() + 10.0),
                            pos2(rect.left() + 6.5, rect.bottom() - 10.0),
                        );
                        ui.painter().rect_filled(
                            bar,
                            CornerRadius::same(2),
                            with_alpha(palette.accent, (255.0 * act_t) as u8),
                        );
                    }

                    // Icon aligned on exact same column as Quick access
                    paint_icon(
                        ui.painter(),
                        pos2(rect.left() + 20.0, rect.top() + 16.0),
                        14.5,
                        Icon::Drive,
                        if is_active {
                            palette.accent
                        } else {
                            lerp_color(palette.text_muted, palette.text_secondary, hover_t)
                        },
                    );

                    // Percentage right-aligned in quiet monospace
                    let pct_color = if is_low {
                        palette.danger
                    } else {
                        palette.text_muted
                    };
                    let pct_galley = ui.painter().layout_no_wrap(
                        format!("{pct}%"),
                        FontId::monospace(12.0),
                        pct_color,
                    );
                    let pct_x = rect.right() - 10.0 - pct_galley.size().x;
                    ui.painter().galley(
                        pos2(pct_x, rect.top() + 16.0 - pct_galley.size().y * 0.5),
                        pct_galley,
                        pct_color,
                    );

                    // Drive name aligned with nav labels
                    let name_clip = Rect::from_min_max(
                        pos2(rect.left() + 38.0, rect.top() + 6.0),
                        pos2(pct_x - 6.0, rect.top() + 26.0),
                    );
                    ui.painter().with_clip_rect(name_clip).text(
                        pos2(name_clip.left(), rect.top() + 16.0),
                        Align2::LEFT_CENTER,
                        &drive.name,
                        FontId::proportional(12.5),
                        if is_active {
                            palette.text_primary
                        } else {
                            lerp_color(palette.text_secondary, palette.text_primary, hover_t)
                        },
                    );

                    // Ultra-slim 3px usage track aligned under the label
                    let bar_bg = Rect::from_min_max(
                        pos2(rect.left() + 38.0, rect.top() + 29.0),
                        pos2(rect.right() - 10.0, rect.top() + 32.0),
                    );
                    ui.painter().rect_filled(
                        bar_bg,
                        CornerRadius::same(2),
                        with_alpha(palette.text_primary, 20),
                    );
                    let bar_fill_w = bar_bg.width() * used.clamp(0.02, 1.0);
                    let bar_fg = Rect::from_min_size(bar_bg.min, vec2(bar_fill_w, bar_bg.height()));
                    ui.painter().rect_filled(
                        bar_fg,
                        CornerRadius::same(2),
                        if is_low {
                            palette.danger_muted
                        } else {
                            palette.accent
                        },
                    );

                    // Crisp free-space caption aligned under the bar
                    ui.painter().text(
                        pos2(rect.left() + 38.0, rect.top() + 42.5),
                        Align2::LEFT_CENTER,
                        format!(
                            "{} free of {}",
                            format_bytes(drive.available_bytes),
                            format_bytes(drive.total_bytes)
                        ),
                        FontId::proportional(12.0),
                        palette.text_secondary,
                    );

                    let hover_drop =
                        dragging && pointer_pos.map(|p| rect.contains(p)).unwrap_or(false);
                    if hover_drop {
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(7),
                            Stroke::new(1.5_f32, palette.accent),
                            egui::StrokeKind::Inside,
                        );
                        if pointer_released {
                            drop_target = Some(drive.mount_point.clone());
                        }
                    } else if resp.clicked() {
                        nav_target = Some(Location::Filesystem(drive.mount_point.clone()));
                    }
                    ui.add_space(4.0);
                    }
                }

                if let Some(dest_dir) = drop_target {
                    if let Some(drag) = self.active_drag.take() {
                        self.drag_handled_this_frame = true;
                        self.spawn_transfer(drag.paths, dest_dir, is_copy);
                    }
                } else if let Some(loc) = nav_target {
                    self.clear_preview();
                    self.active_pane_mut().navigate(loc);
                }
            });
    }

    fn render_status_bar(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        let bar_h = self.theme.sizes.status_bar_height;
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), bar_h),
            Layout::left_to_right(Align::Center),
            |ui| {
            let tab = self.active_pane().tab();
            let count = tab.filtered_indices.len();
            let sel_count = tab.selected_paths.len();
            let sel_bytes: u64 = tab
                .active_entries()
                .iter()
                .filter(|e| tab.selected_paths.contains(&e.path) && !e.is_dir())
                .map(|e| e.size)
                .sum();

            let mut parts = vec![format!("{count} items")];
            if sel_count > 0 {
                parts.push(format!("{sel_count} selected ({})", format_bytes(sel_bytes)));
            }
            if let Some(ms) = if tab.search_active {
                tab.search_elapsed_ms
            } else {
                tab.load_elapsed_ms
            } {
                parts.push(format!("{ms:.1} ms"));
            }

            ui.label(
                RichText::new(parts.join("   ·   "))
                    .monospace()
                    .color(palette.text_secondary)
                    .size(11.5),
            );

            if tab.is_searching {
                ui.add_space(8.0);
                ui.spinner();
                ui.label(
                    RichText::new("Searching subfolders")
                        .color(palette.accent)
                        .size(11.5),
                );
            }

            // Active background job indicator
            let mut cancel_job_idx = None;
            if let Some((idx, job)) = self.active_jobs.iter().enumerate().next() {
                toolbar_divider(ui, palette, 16.0);
                let frac = (job.done as f32 / job.total.max(1) as f32).clamp(0.0, 1.0);
                ui.add(
                    egui::ProgressBar::new(frac)
                        .desired_width(120.0)
                        .desired_height(6.0)
                        .fill(palette.accent),
                );
                ui.label(
                    RichText::new(format!("{}  {}/{}", job.handle.label, job.done, job.total))
                        .monospace()
                        .size(11.5)
                        .color(palette.text_primary),
                );
                if ui.small_button("Cancel").clicked() {
                    cancel_job_idx = Some(idx);
                }
            }
            if let Some(idx) = cancel_job_idx {
                self.active_jobs[idx].handle.cancel();
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(2.0);
                ui.label(
                    RichText::new(self.cfg.theme.label())
                        .color(palette.text_secondary)
                        .size(self.theme.sizes.font_meta.max(12.0)),
                );
                if !self.undo_stack.is_empty() {
                    ui.add_space(6.0);
                    if icon_button(
                        ui,
                        "status_undo",
                        Icon::Undo,
                        palette,
                        22.0,
                        false,
                        true,
                        "Undo last action (Ctrl+Z)",
                    )
                    .clicked()
                    {
                        self.perform_undo();
                    }
                }
            });
        },
        );
    }

    fn render_preview_content(&self, ui: &mut egui::Ui, palette: &Palette) {
        let Some(content) = &self.preview_content else {
            ui.vertical_centered(|ui| {
                ui.add_space(48.0);
                let (r, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                ui.painter()
                    .rect_filled(r, CornerRadius::same(10), palette.bg_card);
                paint_icon(ui.painter(), r.center(), 20.0, Icon::PreviewPane, palette.text_muted);
                ui.add_space(12.0);
                ui.label(
                    RichText::new("Select a file to preview")
                        .color(palette.text_secondary)
                        .size(13.0),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() - 120.0).max(0.0) * 0.5);
                    keycap(ui, "Space", palette);
                    ui.label(
                        RichText::new("for Quick Look")
                            .color(palette.text_muted)
                            .size(11.5),
                    );
                });
            });
            return;
        };

        match content {
            PreviewContent::Text {
                title,
                body,
                truncated,
            } => {
                preview_header(ui, Icon::TextDoc, title, if *truncated { "First 64 KB" } else { "Text" }, palette);
                ui.add_space(10.0);
                egui::Frame::NONE
                    .fill(palette.bg_window)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        egui::ScrollArea::both().show(ui, |ui| {
                            let mut text_view = body.as_str();
                            ui.add(
                                egui::TextEdit::multiline(&mut text_view)
                                    .frame(false)
                                    .font(egui::TextStyle::Monospace)
                                    .text_color(palette.text_primary)
                                    .desired_width(ui.available_width().max(240.0))
                                    .lock_focus(false),
                            );
                        });
                    });
            }
            PreviewContent::Image {
                title,
                path,
                size_bytes,
            } => {
                preview_header(ui, Icon::Image, title, &format_bytes(*size_bytes), palette);
                ui.add_space(10.0);
                let uri = path_to_file_uri(path);
                ui.add(
                    egui::Image::new(uri)
                        .fit_to_exact_size(Vec2::new(
                            ui.available_width().max(120.0),
                            (ui.available_height() - 12.0).max(120.0),
                        ))
                        .maintain_aspect_ratio(true)
                        .corner_radius(CornerRadius::same(8)),
                );
            }
            PreviewContent::ArchiveList {
                title,
                items,
                total_items,
            } => {
                preview_header(
                    ui,
                    Icon::Archive,
                    title,
                    &format!("{total_items} top-level items"),
                    palette,
                );
                ui.add_space(10.0);
                egui::Frame::NONE
                    .fill(palette.bg_window)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            for line in items {
                                ui.label(
                                    RichText::new(line)
                                        .monospace()
                                        .size(11.5)
                                        .color(palette.text_secondary),
                                );
                            }
                        });
                    });
            }
            PreviewContent::DirectoryInfo { title, child_count } => {
                preview_header(
                    ui,
                    Icon::Folder,
                    title,
                    &format!("{child_count} direct items"),
                    palette,
                );
            }
            PreviewContent::BinaryInfo {
                title,
                kind,
                size_bytes,
            } => {
                preview_header(ui, Icon::File, title, kind, palette);
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format_bytes(*size_bytes))
                        .monospace()
                        .color(palette.text_muted)
                        .size(12.0),
                );
            }
            PreviewContent::Error { title, message } => {
                preview_header(ui, Icon::Warning, title, "Error", palette);
                ui.add_space(8.0);
                ui.label(RichText::new(message).color(palette.danger).size(12.5));
            }
        }
    }

    fn render_modals(&mut self, ctx: &egui::Context, palette: &Palette) {
        if matches!(self.modal, ModalState::None) {
            return;
        }

        // Animated modal scrim backdrop
        let modal_key = match &self.modal {
            ModalState::None => "none",
            ModalState::NewFolder { .. } => "mkdir",
            ModalState::Rename { .. } => "rename",
            ModalState::BulkRename { .. } => "bulkrename",
            ModalState::Properties { .. } => "props",
            ModalState::Shortcuts => "shortcuts",
            ModalState::ConfirmDelete { .. } => "delete",
            ModalState::QuickLook => "quicklook",
            ModalState::CommandPalette { .. } => "cmd",
            ModalState::Settings => "settings",
        };
        let enter_t = if self.cfg.reduced_motion {
            1.0
        } else {
            entrance_progress(ctx, Id::new(("modal_enter", modal_key)), T_POPOVER)
        };
        let scrim_col = with_alpha(palette.scrim, (palette.scrim.a() as f32 * enter_t) as u8);
        let screen = ctx.screen_rect();
        egui::Area::new(Id::new("modal_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (_, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(screen, CornerRadius::ZERO, scrim_col);
                if resp.clicked() {
                    self.modal = ModalState::None;
                }
            });

        let rise = (1.0 - enter_t) * 10.0;
        let mut close_modal = false;
        let mut pending_cmd: Option<usize> = None;
        let mut do_mkdir: Option<String> = None;
        let mut do_rename: Option<(FileEntry, String)> = None;
        let mut do_bulk_rename: Option<Vec<(FileEntry, String)>> = None;
        let mut do_delete: Option<(Vec<PathBuf>, bool)> = None;
        let mut copy_path_toast: Option<String> = None;

        let card_frame = egui::Frame::NONE
            .fill(palette.bg_toolbar)
            .stroke(Stroke::new(1.0_f32, palette.border_strong))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(20))
            .shadow(egui::epaint::Shadow {
                offset: [0, 14],
                blur: 36,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, if palette.is_light { 42 } else { 130 }),
            });

        match &mut self.modal {
            ModalState::None => {}
            ModalState::NewFolder { input } => {
                egui::Window::new("New folder")
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .frame(card_frame)
                    .fixed_size(vec2(360.0, 148.0))
                    .anchor(Align2::CENTER_CENTER, vec2(0.0, -24.0 + rise))
                    .show(ctx, |ui| {
                        ui.label(RichText::new("New folder").color(palette.text_primary).size(15.0));
                        ui.add_space(12.0);
                        let resp = ui.add(
                            egui::TextEdit::singleline(input)
                                .desired_width(ui.available_width())
                                .hint_text("Folder name"),
                        );
                        if self.modal_focus_pending {
                            resp.request_focus();
                            self.modal_focus_pending = false;
                        }
                        ui.add_space(16.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if primary_button(ui, "Create", palette).clicked()
                                || ui.input(|i| i.key_pressed(Key::Enter))
                            {
                                do_mkdir = Some(input.trim().to_string());
                                close_modal = true;
                            }
                            if ui.button("Cancel").clicked() {
                                close_modal = true;
                            }
                        });
                    });
            }
            ModalState::Rename { entry, input } => {
                egui::Window::new("Rename")
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .frame(card_frame)
                    .fixed_size(vec2(380.0, 148.0))
                    .anchor(Align2::CENTER_CENTER, vec2(0.0, -24.0 + rise))
                    .show(ctx, |ui| {
                        ui.label(RichText::new("Rename item").color(palette.text_primary).size(15.0));
                        ui.add_space(12.0);
                        let out = egui::TextEdit::singleline(input)
                            .desired_width(ui.available_width())
                            .hint_text("New name")
                            .show(ui);
                        if self.modal_focus_pending {
                            out.response.request_focus();
                            // Select only the stem so extensions stay intact when typing.
                            let stem_end = if entry.is_dir() {
                                input.chars().count()
                            } else {
                                match input.rfind('.') {
                                    Some(dot) if dot > 0 => input[..dot].chars().count(),
                                    _ => input.chars().count(),
                                }
                            };
                            let mut state = out.state;
                            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(stem_end),
                            )));
                            state.store(ctx, out.response.id);
                            self.modal_focus_pending = false;
                        }
                        ui.add_space(16.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if primary_button(ui, "Rename", palette).clicked()
                                || ui.input(|i| i.key_pressed(Key::Enter))
                            {
                                do_rename = Some((entry.clone(), input.trim().to_string()));
                                close_modal = true;
                            }
                            if ui.button("Cancel").clicked() {
                                close_modal = true;
                            }
                        });
                    });
            }
            ModalState::BulkRename {
                entries,
                find,
                replace,
                prefix,
                suffix,
                add_numbering,
            } => {
                egui::Window::new("Bulk Rename")
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .frame(card_frame)
                    .default_width(480.0)
                    .min_width(480.0)
                    .max_width(480.0)
                    .anchor(Align2::CENTER_CENTER, vec2(0.0, rise))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Bulk rename ({} items)", entries.len()))
                                    .color(palette.text_primary)
                                    .size(15.0),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(
                                    ui,
                                    "br_close",
                                    Icon::Close,
                                    palette,
                                    24.0,
                                    false,
                                    true,
                                    "Close (Esc)",
                                )
                                .clicked()
                                {
                                    close_modal = true;
                                }
                            });
                        });
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Find").color(palette.text_secondary).size(12.0));
                            ui.add(egui::TextEdit::singleline(find).desired_width(140.0));
                            ui.add_space(8.0);
                            ui.label(RichText::new("Replace").color(palette.text_secondary).size(12.0));
                            ui.add(egui::TextEdit::singleline(replace).desired_width(140.0));
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Prefix").color(palette.text_secondary).size(12.0));
                            ui.add(egui::TextEdit::singleline(prefix).desired_width(134.0));
                            ui.add_space(8.0);
                            ui.label(RichText::new("Suffix").color(palette.text_secondary).size(12.0));
                            ui.add(egui::TextEdit::singleline(suffix).desired_width(144.0));
                        });
                        ui.add_space(6.0);
                        ui.checkbox(add_numbering, "Append sequential numbering (_01, _02, …)");
                        ui.add_space(10.0);
                        egui::Frame::NONE
                            .fill(palette.bg_window)
                            .stroke(Stroke::new(1.0_f32, palette.border))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                                    for (idx, e) in entries.iter().enumerate() {
                                        let new_name = compute_bulk_rename_name(
                                            &e.name,
                                            e.is_dir(),
                                            find,
                                            replace,
                                            prefix,
                                            suffix,
                                            if *add_numbering { Some(idx + 1) } else { None },
                                        );
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(&e.name)
                                                    .monospace()
                                                    .color(palette.text_muted)
                                                    .size(11.5),
                                            );
                                            ui.label(
                                                RichText::new("→")
                                                    .color(palette.text_muted)
                                                    .size(11.5),
                                            );
                                            ui.label(
                                                RichText::new(new_name)
                                                    .monospace()
                                                    .color(palette.accent)
                                                    .size(11.5),
                                            );
                                        });
                                    }
                                });
                            });
                        ui.add_space(14.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if primary_button(ui, "Apply rename", palette).clicked() {
                                let pairs = entries
                                    .iter()
                                    .enumerate()
                                    .map(|(idx, e)| {
                                        let new_name = compute_bulk_rename_name(
                                            &e.name,
                                            e.is_dir(),
                                            find,
                                            replace,
                                            prefix,
                                            suffix,
                                            if *add_numbering { Some(idx + 1) } else { None },
                                        );
                                        (e.clone(), new_name)
                                    })
                                    .collect();
                                do_bulk_rename = Some(pairs);
                                close_modal = true;
                            }
                            if ui.button("Cancel").clicked() {
                                close_modal = true;
                            }
                        });
                    });
            }
            ModalState::Properties { entry } => {
                egui::Window::new("Properties")
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .frame(card_frame)
                    .default_width(420.0)
                    .min_width(420.0)
                    .max_width(420.0)
                    .anchor(Align2::CENTER_CENTER, vec2(0.0, rise))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Properties")
                                    .color(palette.text_primary)
                                    .size(15.5),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(
                                    ui,
                                    "props_close",
                                    Icon::Close,
                                    palette,
                                    24.0,
                                    false,
                                    true,
                                    "Close (Esc)",
                                )
                                .clicked()
                                {
                                    close_modal = true;
                                }
                            });
                        });
                        ui.add_space(12.0);
                        let rows = [
                            ("Name", entry.name.clone()),
                            ("Type", entry.type_label()),
                            (
                                "Size",
                                if entry.is_dir() {
                                    "Use 'Calculate folder size' in menu".to_string()
                                } else {
                                    format!(
                                        "{} ({} bytes)",
                                        format_bytes_with(entry.size, self.cfg.size_units),
                                        entry.size
                                    )
                                },
                            ),
                            (
                                "Modified",
                                format_timestamp_with(entry.modified_epoch_secs, DateFormat::Absolute),
                            ),
                            ("Hidden", if entry.is_hidden { "Yes" } else { "No" }.to_string()),
                            ("Location", entry.path.to_string_lossy().to_string()),
                        ];
                        for (label, val) in rows {
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    vec2(84.0, 20.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(label)
                                                .color(palette.text_muted)
                                                .size(12.0),
                                        );
                                    },
                                );
                                ui.label(
                                    RichText::new(val)
                                        .color(palette.text_primary)
                                        .size(12.5),
                                );
                            });
                            ui.add_space(4.0);
                        }
                        if let Some(tag) = self.cfg.file_tags.get(entry.path.to_string_lossy().as_ref()) {
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    vec2(84.0, 20.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.label(RichText::new("Tag").color(palette.text_muted).size(12.0));
                                    },
                                );
                                ui.label(RichText::new(tag).color(palette.accent).size(12.5));
                            });
                        }
                        ui.add_space(14.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Close").clicked() {
                                close_modal = true;
                            }
                            if ui.button("Copy path").clicked() {
                                copy_path_toast = Some(entry.path.to_string_lossy().to_string());
                            }
                        });
                    });
            }
            ModalState::Shortcuts => {
                egui::Window::new("Keyboard shortcuts")
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .frame(card_frame)
                    .default_width(420.0)
                    .min_width(420.0)
                    .max_width(420.0)
                    .anchor(Align2::CENTER_CENTER, vec2(0.0, rise))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Keyboard shortcuts")
                                    .color(palette.text_primary)
                                    .size(15.5),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(
                                    ui,
                                    "sc_close",
                                    Icon::Close,
                                    palette,
                                    24.0,
                                    false,
                                    true,
                                    "Close (Esc)",
                                )
                                .clicked()
                                {
                                    close_modal = true;
                                }
                            });
                        });
                        ui.add_space(12.0);
                        let list = [
                            ("Ctrl+Shift+P", "Command palette"),
                            ("Ctrl+T / Ctrl+W", "New tab / Close tab"),
                            ("Ctrl+Tab", "Next tab"),
                            ("Ctrl+L", "Edit address bar"),
                            ("Ctrl+B", "Toggle sidebar"),
                            ("F3 / Tab", "Toggle dual pane / Switch pane"),
                            ("Ctrl+C / X / V", "Copy / Cut / Paste"),
                            ("Ctrl+Z", "Undo last action"),
                            ("Ctrl+Shift+N", "New folder"),
                            ("F2", "Rename selected"),
                            ("Space", "Quick Look preview"),
                            ("Backspace", "Parent folder"),
                            ("Delete / Shift+Del", "Trash / Permanent delete"),
                            ("F1 / ?", "Show this cheat sheet"),
                        ];
                        for (keys, desc) in list {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(desc)
                                        .color(palette.text_secondary)
                                        .size(12.5),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    keycap(ui, keys, palette);
                                });
                            });
                            ui.add_space(3.0);
                        }
                    });
            }
            ModalState::ConfirmDelete { targets, permanent } => {
                let heading = if *permanent {
                    "Delete permanently"
                } else {
                    "Move to Trash"
                };
                let desc = if *permanent {
                    format!("{} item(s) will be permanently removed. This cannot be undone.", targets.len())
                } else {
                    format!("{} item(s) will be moved to Trash.", targets.len())
                };
                egui::Window::new(heading)
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .frame(card_frame)
                    .fixed_size(vec2(380.0, 148.0))
                    .anchor(Align2::CENTER_CENTER, vec2(0.0, -24.0 + rise))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                            paint_icon(ui.painter(), ir.center(), 17.0, Icon::Trash, palette.danger);
                            ui.label(RichText::new(heading).color(palette.text_primary).size(15.0));
                        });
                        ui.add_space(8.0);
                        ui.label(RichText::new(desc).color(palette.text_secondary).size(13.0));
                        ui.add_space(16.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let btn = egui::Button::new(
                                RichText::new(if *permanent { "Delete" } else { "Move to Trash" })
                                    .color(Color32::WHITE),
                            )
                            .fill(palette.danger)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(7))
                            .min_size(vec2(96.0, 30.0));
                            if ui.add(btn).clicked() {
                                do_delete = Some((targets.clone(), *permanent));
                                close_modal = true;
                            }
                            if ui.button("Cancel").clicked() {
                                close_modal = true;
                            }
                        });
                    });
            }
            ModalState::QuickLook => {
                egui::Window::new("Quick Look")
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(true)
                    .frame(card_frame)
                    .default_size([720.0, 520.0])
                    .anchor(Align2::CENTER_CENTER, vec2(0.0, rise))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Quick Look")
                                    .color(palette.text_primary)
                                    .size(14.5),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(
                                    ui,
                                    "ql_close",
                                    Icon::Close,
                                    palette,
                                    26.0,
                                    false,
                                    true,
                                    "Close (Esc)",
                                )
                                .clicked()
                                {
                                    close_modal = true;
                                }
                                ui.add_space(6.0);
                                keycap(ui, "Esc", palette);
                            });
                        });
                        ui.add_space(12.0);
                        self.render_preview_content(ui, palette);
                    });
            }
            ModalState::CommandPalette { query, selected } => {
                let q = query.to_ascii_lowercase();
                let matches: Vec<(usize, &CommandItem)> = COMMANDS
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| q.is_empty() || c.label.to_ascii_lowercase().contains(&q))
                    .collect();

                if !matches.is_empty() {
                    if ui_key_pressed(ctx, Key::ArrowDown) {
                        *selected = (*selected + 1) % matches.len();
                    }
                    if ui_key_pressed(ctx, Key::ArrowUp) {
                        *selected = (*selected + matches.len() - 1) % matches.len();
                    }
                    if *selected >= matches.len() {
                        *selected = 0;
                    }
                    if ui_key_pressed(ctx, Key::Enter) {
                        pending_cmd = Some(matches[*selected].0);
                        close_modal = true;
                    }
                }

                egui::Window::new("Command Palette")
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .frame(
                        card_frame
                            .inner_margin(Margin::same(12))
                            .corner_radius(CornerRadius::same(12)),
                    )
                    .default_width(460.0)
                    .min_width(460.0)
                    .max_width(460.0)
                    .anchor(Align2::CENTER_TOP, vec2(0.0, 96.0 + rise))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                            paint_icon(ui.painter(), ir.center(), 15.0, Icon::Search, palette.text_muted);
                            let resp = ui.add(
                                egui::TextEdit::singleline(query)
                                    .frame(false)
                                    .desired_width(ui.available_width() - 48.0)
                                    .hint_text(
                                        RichText::new("Type a command")
                                            .color(palette.text_muted)
                                            .size(13.5),
                                    ),
                            );
                            if self.modal_focus_pending {
                                resp.request_focus();
                                self.modal_focus_pending = false;
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                keycap(ui, "Esc", palette);
                            });
                        });
                        ui.add_space(8.0);
                        ui.painter().line_segment(
                            [
                                pos2(ui.min_rect().left(), ui.cursor().top()),
                                pos2(ui.min_rect().right(), ui.cursor().top()),
                            ],
                            Stroke::new(1.0_f32, palette.border),
                        );
                        ui.add_space(6.0);

                        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                            if matches.is_empty() {
                                ui.add_space(12.0);
                                ui.label(
                                    RichText::new("No matching commands")
                                        .color(palette.text_muted)
                                        .size(12.5),
                                );
                                ui.add_space(12.0);
                            }
                            for (pos, (cmd_idx, cmd)) in matches.iter().enumerate() {
                                let is_sel = pos == *selected;
                                let (rect, resp) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 34.0),
                                    Sense::click(),
                                );
                                let fill = if is_sel {
                                    palette.accent_soft
                                } else if resp.hovered() {
                                    palette.bg_hover
                                } else {
                                    Color32::TRANSPARENT
                                };
                                if fill.a() > 0 {
                                    ui.painter().rect_filled(rect, CornerRadius::same(7), fill);
                                }
                                paint_icon(
                                    ui.painter(),
                                    pos2(rect.left() + 16.0, rect.center().y),
                                    14.5,
                                    cmd.icon,
                                    if is_sel {
                                        palette.accent
                                    } else {
                                        palette.text_muted
                                    },
                                );
                                ui.painter().text(
                                    pos2(rect.left() + 34.0, rect.center().y),
                                    Align2::LEFT_CENTER,
                                    cmd.label,
                                    FontId::proportional(13.0),
                                    if is_sel {
                                        palette.text_primary
                                    } else {
                                        palette.text_secondary
                                    },
                                );
                                if !cmd.shortcut.is_empty() {
                                    let font = FontId::monospace(10.5);
                                    let g = ui.painter().layout_no_wrap(
                                        cmd.shortcut.to_string(),
                                        font,
                                        palette.text_muted,
                                    );
                                    let ksz = g.size() + vec2(10.0, 4.0);
                                    let kr = Rect::from_min_size(
                                        pos2(rect.right() - ksz.x - 8.0, rect.center().y - ksz.y * 0.5),
                                        ksz,
                                    );
                                    ui.painter().rect(
                                        kr,
                                        CornerRadius::same(4),
                                        palette.bg_raised,
                                        Stroke::new(1.0_f32, palette.border),
                                        egui::StrokeKind::Inside,
                                    );
                                    ui.painter().galley(
                                        pos2(kr.center().x - g.size().x * 0.5, kr.center().y - g.size().y * 0.5),
                                        g,
                                        palette.text_muted,
                                    );
                                }
                                if resp.hovered() {
                                    *selected = pos;
                                }
                                if resp.clicked() {
                                    pending_cmd = Some(*cmd_idx);
                                    close_modal = true;
                                }
                            }
                        });
                    });
            }
            ModalState::Settings => {
                let mut changed = false;
                egui::Window::new("Settings")
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .frame(card_frame)
                    .default_width(440.0)
                    .min_width(440.0)
                    .max_width(440.0)
                    .anchor(Align2::CENTER_CENTER, vec2(0.0, rise))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Appearance & settings")
                                    .color(palette.text_primary)
                                    .size(15.5),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(
                                    ui,
                                    "settings_close",
                                    Icon::Close,
                                    palette,
                                    26.0,
                                    false,
                                    true,
                                    "Close (Esc)",
                                )
                                .clicked()
                                {
                                    close_modal = true;
                                }
                            });
                        });

                        ui.add_space(12.0);
                        egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                        ui.label(RichText::new("Theme").color(palette.text_muted).size(12.0));
                        ui.add_space(8.0);

                        // 2x2 visual theme preset swatch cards
                        let card_gap = 8.0;
                        let cw = (ui.available_width() - card_gap) * 0.5;
                        for pair in ThemePreset::ALL.chunks(2) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = card_gap;
                                for &preset in pair {
                                    let spec = preset.spec();
                                    let active = self.cfg.theme == preset;
                                    let bg_w = Color32::from_rgb(spec.bg[0], spec.bg[1], spec.bg[2]);
                                    let bg_s = Color32::from_rgb(spec.panel[0], spec.panel[1], spec.panel[2]);
                                    let fg = Color32::from_rgb(spec.text[0], spec.text[1], spec.text[2]);
                                    let muted = Color32::from_rgb(spec.muted[0], spec.muted[1], spec.muted[2]);
                                    let acc = Color32::from_rgb(spec.accent[0], spec.accent[1], spec.accent[2]);
                                    let (rect, resp) =
                                        ui.allocate_exact_size(vec2(cw, 62.0), Sense::click());
                                    let stroke = if active {
                                        Stroke::new(1.5_f32, acc)
                                    } else if resp.hovered() {
                                        Stroke::new(1.0_f32, palette.border_strong)
                                    } else {
                                        Stroke::new(1.0_f32, palette.border)
                                    };
                                    ui.painter().rect(
                                        rect,
                                        CornerRadius::same(8),
                                        bg_w,
                                        stroke,
                                        egui::StrokeKind::Inside,
                                    );
                                    // Mini sidebar panel strip
                                    let sb = Rect::from_min_max(
                                        rect.min + vec2(5.0, 5.0),
                                        pos2(rect.left() + 34.0, rect.bottom() - 24.0),
                                    );
                                    ui.painter().rect_filled(sb, CornerRadius::same(4), bg_s);
                                    ui.painter().rect_filled(
                                        Rect::from_min_size(sb.min + vec2(5.0, 8.0), vec2(18.0, 3.0)),
                                        CornerRadius::same(1),
                                        with_alpha(muted, 175),
                                    );
                                    ui.painter().rect_filled(
                                        Rect::from_min_size(sb.min + vec2(5.0, 15.0), vec2(14.0, 3.0)),
                                        CornerRadius::same(1),
                                        with_alpha(muted, 115),
                                    );
                                    // Mini main area with selected row (20% accent + 3px left bar)
                                    let row = Rect::from_min_max(
                                        pos2(rect.left() + 40.0, rect.top() + 8.0),
                                        pos2(rect.right() - 6.0, rect.top() + 21.0),
                                    );
                                    ui.painter().rect_filled(row, CornerRadius::same(3), with_alpha(acc, 51));
                                    ui.painter().rect_filled(
                                        Rect::from_min_size(row.min, vec2(3.0, row.height())),
                                        CornerRadius::same(1),
                                        acc,
                                    );
                                    ui.painter().rect_filled(
                                        Rect::from_min_size(row.min + vec2(8.0, 5.0), vec2(44.0, 3.0)),
                                        CornerRadius::same(1),
                                        fg,
                                    );
                                    // Inactive row using muted color
                                    ui.painter().rect_filled(
                                        Rect::from_min_size(pos2(rect.left() + 48.0, rect.top() + 27.0), vec2(30.0, 3.0)),
                                        CornerRadius::same(1),
                                        muted,
                                    );
                                    // Accent swatch dot + theme name
                                    ui.painter().circle_filled(
                                        pos2(rect.left() + 11.0, rect.bottom() - 12.0),
                                        3.5,
                                        acc,
                                    );
                                    ui.painter().text(
                                        pos2(rect.left() + 19.0, rect.bottom() - 12.0),
                                        Align2::LEFT_CENTER,
                                        preset.label(),
                                        FontId::proportional(11.5),
                                        fg,
                                    );
                                    if active {
                                        paint_icon(
                                            ui.painter(),
                                            pos2(rect.right() - 14.0, rect.bottom() - 12.0),
                                            12.0,
                                            Icon::Check,
                                            acc,
                                        );
                                    }
                                    if resp.clicked() {
                                        self.cfg.theme = preset;
                                        self.cfg.accent_rgb = spec.accent;
                                        self.theme = Theme::from_preset(preset);
                                        self.theme.save();
                                        changed = true;
                                    }
                                }
                            });
                            ui.add_space(6.0);
                        }

                        ui.add_space(12.0);
                        ui.label(RichText::new("Accent").color(palette.text_muted).size(11.5));
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            for (name, rgb) in ACCENT_SWATCHES {
                                let col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                let selected = self.cfg.accent_rgb == rgb;
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                                ui.painter().circle_filled(rect.center(), 11.0, col);
                                if selected {
                                    ui.painter().circle_stroke(
                                        rect.center(),
                                        13.5,
                                        Stroke::new(1.5_f32, palette.text_primary),
                                    );
                                    paint_icon(
                                        ui.painter(),
                                        rect.center(),
                                        11.0,
                                        Icon::Check,
                                        palette.on_accent,
                                    );
                                }
                                if resp.on_hover_text(name).clicked() {
                                    self.cfg.accent_rgb = rgb;
                                    self.accent_hex_input =
                                        format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
                                    changed = true;
                                }
                            }
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Custom hex").color(palette.text_secondary).size(12.0));
                            let hr = ui.add(
                                egui::TextEdit::singleline(&mut self.accent_hex_input)
                                    .desired_width(86.0)
                                    .hint_text("#5C9CF5"),
                            );
                            if hr.changed() {
                                if let Some(rgb) = parse_hex_rgb(&self.accent_hex_input) {
                                    self.cfg.accent_rgb = rgb;
                                    changed = true;
                                }
                            }
                        });

                        ui.add_space(14.0);
                        ui.label(RichText::new("Density preset").color(palette.text_muted).size(12.0));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            for preset in DensityPreset::ALL {
                                let active = self.cfg.density == preset;
                                if ui.selectable_label(active, preset.label()).clicked() {
                                    let (rh, fs, cr) = preset.metrics();
                                    self.cfg.density = preset;
                                    self.cfg.row_height = rh;
                                    self.cfg.font_scale = fs;
                                    self.cfg.corner_radius = cr;
                                    changed = true;
                                }
                            }
                        });

                        ui.add_space(14.0);
                        ui.label(RichText::new("Density").color(palette.text_muted).size(12.0));
                        ui.add_space(6.0);
                        if ui
                            .add(
                                egui::Slider::new(&mut self.cfg.corner_radius, 4.0..=14.0)
                                    .text("Corner radius"),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        if ui
                            .add(
                                egui::Slider::new(&mut self.cfg.font_scale, 0.85..=1.25)
                                    .text("Text scale"),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        if ui
                            .add(
                                egui::Slider::new(&mut self.cfg.row_height, 28.0..=42.0)
                                    .text("Row height"),
                            )
                            .changed()
                        {
                            changed = true;
                        }

                        ui.add_space(14.0);
                        ui.label(RichText::new("Formatting & startup").color(palette.text_muted).size(12.0));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Dates").color(palette.text_secondary).size(12.5));
                            if ui.selectable_label(self.cfg.date_format == DateFormat::Absolute, "Absolute").clicked() {
                                self.cfg.date_format = DateFormat::Absolute;
                                changed = true;
                            }
                            if ui.selectable_label(self.cfg.date_format == DateFormat::Relative, "Relative").clicked() {
                                self.cfg.date_format = DateFormat::Relative;
                                changed = true;
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Size units").color(palette.text_secondary).size(12.5));
                            if ui.selectable_label(self.cfg.size_units == SizeUnits::Binary, "Binary (1024)").clicked() {
                                self.cfg.size_units = SizeUnits::Binary;
                                changed = true;
                            }
                            if ui.selectable_label(self.cfg.size_units == SizeUnits::Decimal, "Decimal (1000)").clicked() {
                                self.cfg.size_units = SizeUnits::Decimal;
                                changed = true;
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Startup").color(palette.text_secondary).size(12.5));
                            for s in StartupBehavior::ALL {
                                if ui.selectable_label(self.cfg.startup_behavior == s, s.label()).clicked() {
                                    self.cfg.startup_behavior = s;
                                    changed = true;
                                }
                            }
                        });
                        if self.cfg.startup_behavior == StartupBehavior::Custom {
                            ui.add_space(4.0);
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.cfg.startup_path)
                                        .desired_width(ui.available_width())
                                        .hint_text("C:\\Projects"),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        }

                        ui.add_space(14.0);
                        ui.label(RichText::new("Sidebar sections").color(palette.text_muted).size(12.0));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut self.cfg.show_quick_access, "Quick access").changed() {
                                changed = true;
                            }
                            if ui.checkbox(&mut self.cfg.show_pinned, "Pinned").changed() {
                                changed = true;
                            }
                            if ui.checkbox(&mut self.cfg.show_drives, "Drives").changed() {
                                changed = true;
                            }
                        });

                        ui.add_space(14.0);
                        ui.label(RichText::new("Behavior").color(palette.text_muted).size(12.0));
                        ui.add_space(8.0);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Show hidden items")
                                    .color(palette.text_primary)
                                    .size(13.0),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if toggle_switch(ui, "sw_hidden", &mut self.cfg.show_hidden, palette)
                                    .changed()
                                {
                                    let show = self.cfg.show_hidden;
                                    self.left.tab_mut().recompute_filter(show);
                                    self.right.tab_mut().recompute_filter(show);
                                    changed = true;
                                }
                            });
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Confirm before moving to Trash")
                                    .color(palette.text_primary)
                                    .size(13.0),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if toggle_switch(
                                    ui,
                                    "sw_confirm",
                                    &mut self.cfg.confirm_delete,
                                    palette,
                                )
                                .changed()
                                {
                                    changed = true;
                                }
                            });
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Reduced motion")
                                    .color(palette.text_primary)
                                    .size(13.0),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if toggle_switch(
                                    ui,
                                    "sw_motion",
                                    &mut self.cfg.reduced_motion,
                                    palette,
                                )
                                .changed()
                                {
                                    changed = true;
                                }
                            });
                        });

                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            if ui.button("Reload theme.toml").clicked() {
                                pending_cmd = Some(14);
                            }
                            if ui.button("Open config folder").clicked() {
                                pending_cmd = Some(15);
                            }
                            if ui.button("Reset defaults").clicked() {
                                let bookmarks = self.cfg.bookmarks.clone();
                                self.cfg = AppConfig::default();
                                self.cfg.bookmarks = bookmarks;
                                self.theme = Theme::from_preset(self.cfg.theme);
                                self.theme.save();
                                self.accent_hex_input = format!(
                                    "#{:02X}{:02X}{:02X}",
                                    self.cfg.accent_rgb[0],
                                    self.cfg.accent_rgb[1],
                                    self.cfg.accent_rgb[2]
                                );
                                changed = true;
                            }
                        });

                        if let Some(path) = AppConfig::config_path() {
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(format!("{}", path.display()))
                                    .monospace()
                                    .color(palette.text_muted)
                                    .size(11.0),
                            );
                        }
                        });
                    });
                if changed {
                    self.cfg.save();
                }
            }
        }

        if close_modal {
            self.modal = ModalState::None;
        }
        if let Some(cmd_idx) = pending_cmd {
            self.execute_command(cmd_idx);
        }
        if let Some(raw_name) = do_mkdir {
            match validate_entry_name(&raw_name) {
                Ok(name) => {
                    if let Some(dir) = self
                        .active_pane()
                        .tab()
                        .location
                        .fs_path()
                        .map(|p| p.to_path_buf())
                    {
                        let target = dir.join(&name);
                        match std::fs::create_dir(&target) {
                            Ok(()) => {
                                self.undo_stack.push(UndoAction::CreateDir { path: target });
                                self.show_toast(format!("Created {name}"), false);
                                self.active_pane_mut().reload_active();
                            }
                            Err(e) => self.show_toast(format!("Couldn't create folder: {e}"), true),
                        }
                    }
                }
                Err(e) => self.show_toast(format!("Invalid folder name: {e}"), true),
            }
        }
        if let Some((entry, raw_new_name)) = do_rename {
            match validate_entry_name(&raw_new_name) {
                Ok(new_name) if new_name != entry.name => {
                    if let Some(parent) = entry.path.parent() {
                        let dst = parent.join(&new_name);
                        if dst.exists() {
                            self.show_toast(
                                format!("An item named '{new_name}' already exists"),
                                true,
                            );
                        } else {
                            match std::fs::rename(&entry.path, &dst) {
                                Ok(()) => {
                                    self.undo_stack.push(UndoAction::Rename {
                                        from: entry.path,
                                        to: dst,
                                    });
                                    self.show_toast(format!("Renamed to {new_name}"), false);
                                    self.active_pane_mut().reload_active();
                                }
                                Err(e) => self.show_toast(format!("Rename failed: {e}"), true),
                            }
                        }
                    }
                }
                Ok(_) => {}
                Err(e) => self.show_toast(format!("Invalid name: {e}"), true),
            }
        }
        if let Some(path_str) = copy_path_toast {
            if let Ok(mut cb) = arboard::Clipboard::new() {
                let _ = cb.set_text(path_str);
                self.show_toast("Path copied", false);
            }
        }
        if let Some(pairs) = do_bulk_rename {
            let mut ok_count = 0usize;
            let mut err_count = 0usize;
            for (entry, raw_new_name) in pairs {
                let Ok(new_name) = validate_entry_name(&raw_new_name) else {
                    err_count += 1;
                    continue;
                };
                if new_name == entry.name {
                    continue;
                }
                if let Some(parent) = entry.path.parent() {
                    let dst = parent.join(&new_name);
                    if dst.exists() {
                        err_count += 1;
                        continue;
                    }
                    if std::fs::rename(&entry.path, &dst).is_ok() {
                        self.undo_stack.push(UndoAction::Rename {
                            from: entry.path,
                            to: dst,
                        });
                        ok_count += 1;
                    } else {
                        err_count += 1;
                    }
                }
            }
            if ok_count > 0 {
                self.active_pane_mut().reload_active();
            }
            let msg = if err_count > 0 {
                format!("Renamed {ok_count} item(s), {err_count} skipped")
            } else {
                format!("Renamed {ok_count} item(s)")
            };
            self.show_toast(msg, err_count > 0 && ok_count == 0);
        }
        if let Some((targets, permanent)) = do_delete {
            self.start_delete(targets, permanent);
        }
        let _ = EntryKind::File;
    }

    fn render_toast(&mut self, ctx: &egui::Context, palette: &Palette) {
        let Some(toast) = &self.toast else {
            return;
        };
        let now = Instant::now();
        let age = now.saturating_duration_since(toast.created_at).as_secs_f32();
        let rem = toast.expires_at.saturating_duration_since(now).as_secs_f32();
        let (alpha_t, slide_y) = if self.cfg.reduced_motion {
            (1.0, 0.0)
        } else {
            let in_t = crate::motion::ease_out_expo((age / T_TOAST).clamp(0.0, 1.0));
            let out_t = (rem / 0.18).clamp(0.0, 1.0);
            (in_t.min(out_t), (1.0 - in_t) * 12.0 + (1.0 - out_t) * 6.0)
        };

        let msg = toast.message.clone();
        let is_err = toast.is_error;
        let accent = if is_err {
            palette.danger
        } else {
            palette.success
        };

        let mut dismiss = false;
        egui::Area::new(Id::new("floating_toast"))
            .order(egui::Order::Foreground)
            .anchor(Align2::RIGHT_BOTTOM, vec2(-20.0, -40.0 + slide_y))
            .show(ctx, |ui| {
                let frame = egui::Frame::NONE
                    .fill(with_alpha(palette.bg_raised, (248.0 * alpha_t) as u8))
                    .stroke(Stroke::new(1.0_f32, with_alpha(palette.border_strong, (255.0 * alpha_t) as u8)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 10))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, (100.0 * alpha_t) as u8),
                    });
                let inner = frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        paint_icon(
                            ui.painter(),
                            ir.center(),
                            14.5,
                            if is_err { Icon::Warning } else { Icon::Check },
                            with_alpha(accent, (255.0 * alpha_t) as u8),
                        );
                        ui.label(
                            RichText::new(msg)
                                .color(with_alpha(palette.text_primary, (255.0 * alpha_t) as u8))
                                .size(12.5),
                        );
                    });
                });
                if inner.response.interact(Sense::click()).clicked() {
                    dismiss = true;
                }
            });
        if dismiss {
            self.toast = None;
        }
    }
}

fn sidebar_section_header(ui: &mut egui::Ui, label: &str, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    ui.painter().text(
        pos2(rect.left() + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        palette.text_muted,
    );
}

fn view_mode_switch(ui: &mut egui::Ui, current: ViewMode, palette: &Palette) -> Option<ViewMode> {
    let mut picked = None;
    let h = 28.0;
    let seg_w = 56.0;
    let total_w = seg_w * 2.0 + 4.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total_w, h), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(7), palette.bg_card);

    let items = [
        (ViewMode::Grid, Icon::GridView, "Grid", rect.left() + 2.0),
        (
            ViewMode::Details,
            Icon::ListView,
            "List",
            rect.left() + 2.0 + seg_w,
        ),
    ];

    for (mode, icon, label, x) in items {
        let seg = Rect::from_min_size(pos2(x, rect.top() + 2.0), vec2(seg_w, h - 4.0));
        let resp = ui.interact(seg, ui.id().with(("vm", label)), Sense::click());
        let active = current == mode;
        if active {
            ui.painter()
                .rect_filled(seg, CornerRadius::same(5), palette.bg_raised);
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(seg, CornerRadius::same(5), palette.bg_hover);
        }
        if resp.has_focus() {
            ui.painter().rect_stroke(
                seg,
                CornerRadius::same(5),
                Stroke::new(1.5_f32, palette.accent),
                egui::StrokeKind::Inside,
            );
        }
        let fg = if active {
            palette.text_primary
        } else {
            palette.text_secondary
        };
        paint_icon(ui.painter(), pos2(seg.left() + 13.0, seg.center().y), 13.0, icon, fg);
        ui.painter().text(
            pos2(seg.left() + 24.0, seg.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.0),
            fg,
        );
        if resp.clicked() && !active {
            picked = Some(mode);
        }
    }
    picked
}

fn sidebar_divider(ui: &mut egui::Ui, palette: &Palette) {
    ui.add_space(10.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            pos2(rect.left() + 10.0, rect.center().y),
            pos2(rect.right() - 10.0, rect.center().y),
        ],
        Stroke::new(1.0_f32, palette.border),
    );
    ui.add_space(10.0);
}

fn sidebar_nav_row(
    ui: &mut egui::Ui,
    id_seed: impl std::hash::Hash,
    icon: Icon,
    label: &str,
    is_active: bool,
    palette: &Palette,
) -> egui::Response {
    let id = ui.make_persistent_id(id_seed);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(id.with("h"), resp.hovered(), T_HOVER);
    let act_t = ui
        .ctx()
        .animate_bool_with_time(id.with("a"), is_active, T_HOVER);

    let bg = lerp_color(
        lerp_color(Color32::TRANSPARENT, palette.bg_hover, hover_t),
        palette.bg_raised,
        act_t,
    );
    if bg.a() > 0 {
        ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
    }
    if act_t > 0.05 {
        let bar = Rect::from_min_max(
            pos2(rect.left() + 4.0, rect.center().y - 7.0),
            pos2(rect.left() + 6.5, rect.center().y + 7.0),
        );
        ui.painter().rect_filled(
            bar,
            CornerRadius::same(2),
            with_alpha(palette.accent, (255.0 * act_t) as u8),
        );
    }

    paint_icon(
        ui.painter(),
        pos2(rect.left() + 20.0, rect.center().y),
        14.5,
        icon,
        if is_active {
            palette.accent
        } else {
            lerp_color(palette.text_muted, palette.text_secondary, hover_t)
        },
    );
    ui.painter().text(
        pos2(rect.left() + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        if is_active {
            palette.text_primary
        } else {
            lerp_color(palette.text_secondary, palette.text_primary, hover_t)
        },
    );
    resp
}

fn preview_header(ui: &mut egui::Ui, icon: Icon, title: &str, meta: &str, palette: &Palette) {
    egui::Frame::NONE
        .fill(palette.bg_card)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (well, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                ui.painter()
                    .rect_filled(well, CornerRadius::same(8), palette.bg_raised);
                paint_icon(ui.painter(), well.center(), 18.0, icon, palette.accent);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(title)
                            .color(palette.text_primary)
                            .size(13.0),
                    );
                    ui.label(
                        RichText::new(meta)
                            .monospace()
                            .color(palette.text_muted)
                            .size(11.0),
                    );
                });
            });
        });
}

fn primary_button(ui: &mut egui::Ui, label: &str, palette: &Palette) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(palette.on_accent))
            .fill(palette.accent)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(7))
            .min_size(vec2(84.0, 30.0)),
    )
}

fn win_control_button(
    ui: &mut egui::Ui,
    id_seed: &str,
    icon: Icon,
    palette: &Palette,
    is_close: bool,
    tooltip: &str,
) -> egui::Response {
    let id = ui.make_persistent_id(id_seed);
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 28.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(id.with("h"), resp.hovered(), T_HOVER);

    let target_bg = if is_close {
        Color32::from_rgb(196, 43, 28)
    } else {
        palette.bg_hover
    };
    let bg = lerp_color(Color32::TRANSPARENT, target_bg, hover_t);
    if bg.a() > 0 {
        ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
    }

    let fg = if is_close && hover_t > 0.3 {
        Color32::WHITE
    } else {
        lerp_color(palette.text_secondary, palette.text_primary, hover_t)
    };
    paint_icon(ui.painter(), rect.center(), 11.5, icon, fg);
    resp.on_hover_text(tooltip)
}

/// Handles edge and corner resizing for our frameless window so it feels native.
fn handle_frameless_resize(ctx: &egui::Context, palette: &Palette) {
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if is_maximized {
        return;
    }
    let screen = ctx.screen_rect();
    // Subtle outer hairline border separating the frameless window from desktop.
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        Id::new("window_border"),
    ))
    .rect_stroke(
        screen,
        CornerRadius::ZERO,
        Stroke::new(1.0_f32, palette.border_strong),
        egui::StrokeKind::Inside,
    );

    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let m = 5.0;
    let left = pos.x - screen.left() < m;
    let right = screen.right() - pos.x < m;
    let top = pos.y - screen.top() < m;
    let bottom = screen.bottom() - pos.y < m;

    use egui::viewport::ResizeDirection as Dir;
    let dir = match (left, right, top, bottom) {
        (true, false, true, false) => Some(Dir::NorthWest),
        (false, true, true, false) => Some(Dir::NorthEast),
        (true, false, false, true) => Some(Dir::SouthWest),
        (false, true, false, true) => Some(Dir::SouthEast),
        (true, false, false, false) => Some(Dir::West),
        (false, true, false, false) => Some(Dir::East),
        (false, false, true, false) => Some(Dir::North),
        (false, false, false, true) => Some(Dir::South),
        _ => None,
    };

    if let Some(d) = dir {
        let cursor = match d {
            Dir::North | Dir::South => egui::CursorIcon::ResizeVertical,
            Dir::East | Dir::West => egui::CursorIcon::ResizeHorizontal,
            Dir::NorthWest | Dir::SouthEast => egui::CursorIcon::ResizeNwSe,
            Dir::NorthEast | Dir::SouthWest => egui::CursorIcon::ResizeNeSw,
        };
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
        }
    }
}

fn parse_hex_rgb(input: &str) -> Option<[u8; 3]> {
    let hex = input.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}

fn path_to_file_uri(path: &std::path::Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let trimmed = raw.trim_start_matches('/');
    let mut encoded = String::with_capacity(trimmed.len() + 8);
    encoded.push_str("file:///");
    for b in trimmed.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => {
                encoded.push(b as char);
            }
            _ => {
                encoded.push('%');
                encoded.push_str(&format!("{b:02X}"));
            }
        }
    }
    encoded
}

fn ui_key_pressed(ctx: &egui::Context, key: Key) -> bool {
    ctx.input(|i| i.key_pressed(key))
}

fn build_breadcrumbs(loc: &Location) -> Vec<(String, Location)> {
    match loc {
        Location::Filesystem(path) => {
            let mut out = Vec::new();
            let mut acc = PathBuf::new();
            for comp in path.components() {
                acc.push(comp);
                let label = match comp {
                    std::path::Component::Prefix(p) => p.as_os_str().to_string_lossy().to_string(),
                    std::path::Component::RootDir => {
                        if out.is_empty() {
                            "/".to_string()
                        } else {
                            continue;
                        }
                    }
                    _ => comp.as_os_str().to_string_lossy().to_string(),
                };
                out.push((label, Location::Filesystem(acc.clone())));
            }
            if out.is_empty() {
                out.push((path.to_string_lossy().to_string(), loc.clone()));
            }
            out
        }
        Location::Archive { archive, inner } => {
            let mut out = build_breadcrumbs(&Location::Filesystem(archive.clone()));
            if !inner.is_empty() {
                let mut acc = String::new();
                for part in inner.split('/').filter(|p| !p.is_empty()) {
                    if !acc.is_empty() {
                        acc.push('/');
                    }
                    acc.push_str(part);
                    out.push((
                        part.to_string(),
                        Location::Archive {
                            archive: archive.clone(),
                            inner: acc.clone(),
                        },
                    ));
                }
            }
            out
        }
    }
}
