use crate::pane::{ContextAction, FilePane, PaneAction};
use crate::theme::{apply_theme, Palette, ACCENT_SWATCHES};
use crossbeam_channel::{Receiver, Sender};
use egui::{Align, CornerRadius, Key, Layout, Margin, RichText, Stroke, Vec2};
use glidefiles_core::fs_ops::{
    apply_undo, create_job_channel, spawn_copy_or_move, spawn_delete, spawn_extract_zip,
};
use glidefiles_core::model::format_bytes;
use glidefiles_core::system::{default_start_dir, list_drives, quick_access_items, QuickAccessItem};
use glidefiles_core::{
    AppConfig, ConflictPolicy, DriveInfo, EntryKind, FileEntry, JobEvent, JobHandle, Location,
    PreviewContent, PreviewLoader, ThemePreset, UndoAction, ViewMode,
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
    ConfirmDelete { targets: Vec<PathBuf>, permanent: bool },
    QuickLook,
    CommandPalette { query: String },
    Settings,
}

struct Toast {
    message: String,
    is_error: bool,
    expires_at: Instant,
}

pub struct GlideFilesApp {
    cfg: AppConfig,
    left: FilePane,
    right: FilePane,
    active_right: bool,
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
    toast: Option<Toast>,
}

impl GlideFilesApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = AppConfig::load();
        let start = Location::Filesystem(default_start_dir());
        let (job_tx, job_rx) = create_job_channel();

        Self {
            cfg,
            left: FilePane::new(start.clone()),
            right: FilePane::new(start),
            active_right: false,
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
            toast: None,
        }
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
        self.toast = Some(Toast {
            message: msg.into(),
            is_error,
            expires_at: Instant::now() + Duration::from_secs(4),
        });
    }

    fn request_preview(&mut self, entry: FileEntry) {
        self.active_preview_id = self.preview_loader.request(entry);
    }

    fn open_entry(&mut self, entry: FileEntry) {
        if entry.is_dir() {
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
            self.modal = ModalState::QuickLook;
        }
    }

    fn copy_or_move_to_other(&mut self, is_move: bool) {
        if !self.cfg.dual_pane {
            self.show_toast("Enable Dual Pane (F3) first to copy/move between panes", false);
            return;
        }
        let Some(dest_dir) = self.other_pane_fs_dir() else {
            self.show_toast("Target pane is inside an archive (read-only)", true);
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
                self.modal = ModalState::QuickLook;
            }
            ContextAction::Rename => {
                let name = entry.name.clone();
                self.modal = ModalState::Rename { entry, input: name };
            }
            ContextAction::CopyPath => {
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    let _ = cb.set_text(entry.path.to_string_lossy().to_string());
                    self.show_toast("Path copied to clipboard", false);
                }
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
                self.show_toast(format!("Undo: {msg}"), false);
                self.left.reload_active();
                if self.cfg.dual_pane {
                    self.right.reload_active();
                }
            }
            Err(e) => self.show_toast(format!("Undo failed: {e}"), true),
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
            self.modal = ModalState::CommandPalette {
                query: String::new(),
            };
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
            self.modal = ModalState::NewFolder {
                input: "New Folder".to_string(),
            };
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::Z)) && !wants_kb {
            self.perform_undo();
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
                self.modal = ModalState::QuickLook;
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
            self.active_pane_mut().go_up();
        } else if ctx.input(|i| i.key_pressed(Key::F2)) {
            if let Some(entry) = self.active_pane().tab().primary_selected() {
                if entry.archive_root.is_none() {
                    let name = entry.name.clone();
                    self.modal = ModalState::Rename { entry, input: name };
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
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background(ctx);
        let palette = apply_theme(ctx, &self.cfg);
        self.handle_shortcuts(ctx);

        // Top toolbar & tab bar
        egui::TopBottomPanel::top("top_chrome")
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_toolbar)
                    .inner_margin(Margin::symmetric(10, 6))
                    .stroke(Stroke::new(1.0_f32, palette.border)),
            )
            .show(ctx, |ui| {
                self.render_top_chrome(ui, &palette);
            });

        // Bottom status bar
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_toolbar)
                    .inner_margin(Margin::symmetric(12, 5))
                    .stroke(Stroke::new(1.0_f32, palette.border)),
            )
            .show(ctx, |ui| {
                self.render_status_bar(ui, &palette);
            });

        // Left navigation sidebar
        egui::SidePanel::left("sidebar")
            .resizable(true)
            .default_width(210.0)
            .width_range(160.0..=300.0)
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_sidebar)
                    .inner_margin(Margin::same(10))
                    .stroke(Stroke::new(1.0_f32, palette.border)),
            )
            .show(ctx, |ui| {
                self.render_sidebar(ui, &palette);
            });

        // Optional right docked Preview Pane
        if self.cfg.show_preview_pane {
            egui::SidePanel::right("preview_pane")
                .resizable(true)
                .default_width(280.0)
                .width_range(200.0..=480.0)
                .frame(
                    egui::Frame::NONE
                        .fill(palette.bg_sidebar)
                        .inner_margin(Margin::same(12))
                        .stroke(Stroke::new(1.0_f32, palette.border)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Preview")
                                .strong()
                                .color(palette.text_primary),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("×").clicked() {
                                self.cfg.show_preview_pane = false;
                                self.cfg.save();
                            }
                        });
                    });
                    ui.separator();
                    self.render_preview_content(ui, &palette);
                });
        }

        // Main central file viewport (single or dual pane)
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_window)
                    .inner_margin(Margin::same(8)),
            )
            .show(ctx, |ui| {
                if self.cfg.dual_pane {
                    ui.columns(2, |cols| {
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
    }
}

impl GlideFilesApp {
    fn apply_pane_action(&mut self, is_right: bool, action: PaneAction) {
        if matches!(action, PaneAction::None) {
            return;
        }
        self.active_right = is_right;
        match action {
            PaneAction::None => {}
            PaneAction::OpenEntry(entry) => self.open_entry(entry),
            PaneAction::SelectionChanged(entry) => {
                if self.cfg.show_preview_pane {
                    self.request_preview(entry);
                }
            }
            PaneAction::RequestContextAction { entry, action } => {
                self.handle_context_action(entry, action);
            }
            PaneAction::Navigate(loc) => self.active_pane_mut().navigate(loc),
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
        let cfg_clone = self.cfg.clone();
        let border = if dual && is_active {
            Stroke::new(1.5_f32, palette.accent)
        } else {
            Stroke::new(1.0_f32, palette.border)
        };
        let rad = CornerRadius::same(self.cfg.corner_radius.round().clamp(4.0, 14.0) as u8);
        let pane_id = if is_right { "right" } else { "left" };
        let pane = if is_right {
            &mut self.right
        } else {
            &mut self.left
        };

        let mut out = PaneAction::None;
        egui::Frame::NONE
            .fill(palette.bg_panel)
            .stroke(border)
            .corner_radius(rad)
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                // In dual pane mode, show a subtle path header per pane.
                if dual {
                    ui.horizontal(|ui| {
                        let title = pane.tab().location.title();
                        ui.label(
                            RichText::new(format!("📂 {title}"))
                                .strong()
                                .color(if is_active {
                                    palette.accent
                                } else {
                                    palette.text_secondary
                                })
                                .small(),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if pane.tab().is_loading || pane.tab().is_searching {
                                ui.spinner();
                            }
                        });
                    });
                    ui.add_space(4.0);
                }
                out = pane.render_body(ui, palette, &cfg_clone, dual, pane_id);
            });
        out
    }

    fn render_top_chrome(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        // Row 1: Tab strip + quick actions
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("✦ GlideFiles")
                    .strong()
                    .color(palette.accent)
                    .size(14.0),
            );
            ui.add_space(8.0);

            let tab_titles: Vec<String> = self
                .active_pane()
                .tabs
                .iter()
                .map(|t| t.location.title())
                .collect();
            let active_idx = self.active_pane().active_tab;
            let mut switch_to = None;
            let mut close_idx = None;

            for (i, title) in tab_titles.iter().enumerate() {
                let is_cur = i == active_idx;
                let fill = if is_cur {
                    palette.bg_panel
                } else {
                    palette.bg_card
                };
                let stroke = if is_cur {
                    Stroke::new(1.0_f32, palette.accent)
                } else {
                    Stroke::new(1.0_f32, palette.border)
                };
                egui::Frame::NONE
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(9, 3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let label = RichText::new(title).color(if is_cur {
                                palette.text_primary
                            } else {
                                palette.text_secondary
                            });
                            if ui
                                .add(egui::Label::new(label).sense(egui::Sense::click()))
                                .clicked()
                            {
                                switch_to = Some(i);
                            }
                            if tab_titles.len() > 1 && ui.small_button("×").clicked() {
                                close_idx = Some(i);
                            }
                        });
                    });
            }

            if ui.small_button("+").on_hover_text("New tab (Ctrl+T)").clicked() {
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
                if ui
                    .button("⚙")
                    .on_hover_text("Customize Theme & Settings")
                    .clicked()
                {
                    self.modal = ModalState::Settings;
                }
                if ui
                    .button("⌘")
                    .on_hover_text("Command Palette (Ctrl+Shift+P)")
                    .clicked()
                {
                    self.modal = ModalState::CommandPalette {
                        query: String::new(),
                    };
                }
                if ui
                    .selectable_label(self.cfg.show_preview_pane, "◫ Preview")
                    .on_hover_text("Toggle Preview Pane")
                    .clicked()
                {
                    self.cfg.show_preview_pane = !self.cfg.show_preview_pane;
                    self.cfg.save();
                }
                if ui
                    .selectable_label(self.cfg.dual_pane, "▥ Dual")
                    .on_hover_text("Toggle Dual Pane (F3)")
                    .clicked()
                {
                    self.cfg.dual_pane = !self.cfg.dual_pane;
                    self.cfg.save();
                }
                let view_label = match self.cfg.view_mode {
                    ViewMode::Details => "⊞ Grid",
                    ViewMode::Grid => "☰ List",
                };
                if ui.button(view_label).on_hover_text("Switch view mode").clicked() {
                    self.cfg.view_mode = match self.cfg.view_mode {
                        ViewMode::Details => ViewMode::Grid,
                        ViewMode::Grid => ViewMode::Details,
                    };
                    self.cfg.save();
                }
            });
        });

        ui.add_space(5.0);

        // Row 2: Navigation + Breadcrumb/Address bar + Instant Filter / Deep Search
        ui.horizontal(|ui| {
            let can_back = !self.active_pane().tab().back_stack.is_empty();
            let can_fwd = !self.active_pane().tab().forward_stack.is_empty();
            if ui
                .add_enabled(can_back, egui::Button::new("←"))
                .on_hover_text("Back")
                .clicked()
            {
                self.active_pane_mut().go_back();
            }
            if ui
                .add_enabled(can_fwd, egui::Button::new("→"))
                .on_hover_text("Forward")
                .clicked()
            {
                self.active_pane_mut().go_forward();
            }
            if ui.button("↑").on_hover_text("Up one folder (Backspace)").clicked() {
                self.active_pane_mut().go_up();
            }
            if ui.button("↻").on_hover_text("Refresh (F5)").clicked() {
                self.active_pane_mut().reload_active();
            }
            if ui
                .button("+ Folder")
                .on_hover_text("New Folder (Ctrl+Shift+N)")
                .clicked()
            {
                self.modal = ModalState::NewFolder {
                    input: "New Folder".to_string(),
                };
            }

            // Address bar / Breadcrumbs
            let avail_for_addr = (ui.available_width() - 250.0).max(160.0);
            let edit_mode = self.active_pane().tab().address_edit_mode;
            if edit_mode {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.active_pane_mut().tab_mut().address_buffer)
                        .desired_width(avail_for_addr)
                        .hint_text("Enter folder path..."),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    let target = self.active_pane().tab().address_buffer.trim().to_string();
                    let pb = PathBuf::from(&target);
                    if pb.exists() {
                        self.active_pane_mut().navigate(Location::Filesystem(pb));
                    } else {
                        self.show_toast(format!("Path does not exist: {target}"), true);
                    }
                    self.active_pane_mut().tab_mut().address_edit_mode = false;
                }
            } else {
                let display = self.active_pane().tab().location.display_path();
                let resp = ui.add(
                    egui::Button::new(
                        RichText::new(display)
                            .color(palette.text_secondary)
                            .small(),
                    )
                    .fill(palette.bg_card)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .truncate()
                    .min_size(Vec2::new(avail_for_addr, 24.0)),
                );
                if resp.clicked() {
                    let tab = self.active_pane_mut().tab_mut();
                    tab.address_edit_mode = true;
                    tab.address_buffer = tab.location.display_path();
                }
                resp.on_hover_text("Click or press Ctrl+L to edit path");
            }

            // Filter / Deep Search input
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let has_query = !self.active_pane().tab().filter_text.is_empty()
                    || self.active_pane().tab().search_active;
                if has_query && ui.small_button("×").on_hover_text("Clear filter/search").clicked() {
                    let show_hidden = self.cfg.show_hidden;
                    self.active_pane_mut().clear_search(show_hidden);
                }
                let show_hidden = self.cfg.show_hidden;
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.active_pane_mut().tab_mut().filter_text)
                        .desired_width(190.0)
                        .hint_text("Filter (Enter = deep search)"),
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
            });
        });
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(
                RichText::new("QUICK ACCESS")
                    .color(palette.text_muted)
                    .size(10.5)
                    .strong(),
            );
            ui.add_space(4.0);
            let cur_loc = self.active_pane().tab().location.clone();
            let mut nav_target: Option<Location> = None;

            for item in &self.quick_access {
                let is_active = cur_loc.fs_path() == Some(item.path.as_path());
                let resp = ui.add(
                    egui::Button::new(
                        RichText::new(format!("{}  {}", item.icon, item.label)).color(
                            if is_active {
                                palette.accent
                            } else {
                                palette.text_primary
                            },
                        ),
                    )
                    .fill(if is_active {
                        palette.accent_soft
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::new(ui.available_width(), 26.0)),
                );
                if resp.clicked() {
                    nav_target = Some(Location::Filesystem(item.path.clone()));
                }
            }

            if !self.cfg.bookmarks.is_empty() {
                ui.add_space(12.0);
                ui.label(
                    RichText::new("PINNED")
                        .color(palette.text_muted)
                        .size(10.5)
                        .strong(),
                );
                ui.add_space(4.0);
                let mut remove_idx = None;
                for (idx, bm) in self.cfg.bookmarks.iter().enumerate() {
                    let pb = PathBuf::from(bm);
                    let label = pb
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| bm.clone());
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!("📌  {label}"))
                                        .color(palette.text_primary),
                                )
                                .fill(egui::Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .truncate(),
                            )
                            .clicked()
                        {
                            nav_target = Some(Location::Filesystem(pb));
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("×").clicked() {
                                remove_idx = Some(idx);
                            }
                        });
                    });
                }
                if let Some(i) = remove_idx {
                    self.cfg.bookmarks.remove(i);
                    self.cfg.save();
                }
            }

            ui.add_space(12.0);
            ui.label(
                RichText::new("DRIVES")
                    .color(palette.text_muted)
                    .size(10.5)
                    .strong(),
            );
            ui.add_space(4.0);
            for drive in &self.drives {
                let used = drive.used_fraction();
                let resp = ui.add(
                    egui::Button::new(
                        RichText::new(format!("💾  {}", drive.name))
                            .color(palette.text_primary)
                            .small(),
                    )
                    .fill(palette.bg_card)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .truncate()
                    .min_size(Vec2::new(ui.available_width(), 24.0)),
                );
                if resp.clicked() {
                    nav_target = Some(Location::Filesystem(drive.mount_point.clone()));
                }
                ui.add(
                    egui::ProgressBar::new(used)
                        .desired_height(4.0)
                        .fill(if used > 0.88 {
                            palette.danger
                        } else {
                            palette.accent
                        }),
                );
                ui.label(
                    RichText::new(format!(
                        "{} free of {}",
                        format_bytes(drive.available_bytes),
                        format_bytes(drive.total_bytes)
                    ))
                    .color(palette.text_muted)
                    .size(10.0),
                );
                ui.add_space(6.0);
            }

            if let Some(loc) = nav_target {
                self.active_pane_mut().navigate(loc);
            }
        });
    }

    fn render_status_bar(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        ui.horizontal(|ui| {
            let tab = self.active_pane().tab();
            let count = tab.filtered_indices.len();
            let sel_count = tab.selected_paths.len();
            let sel_bytes: u64 = tab
                .active_entries()
                .iter()
                .filter(|e| tab.selected_paths.contains(&e.path) && !e.is_dir())
                .map(|e| e.size)
                .sum();

            let mut info = format!("{count} items");
            if sel_count > 0 {
                info.push_str(&format!(
                    "  •  {sel_count} selected ({})",
                    format_bytes(sel_bytes)
                ));
            }
            if let Some(ms) = if tab.search_active {
                tab.search_elapsed_ms
            } else {
                tab.load_elapsed_ms
            } {
                info.push_str(&format!("  •  {ms:.1} ms"));
            }
            ui.label(RichText::new(info).color(palette.text_secondary).small());

            if tab.is_searching {
                ui.spinner();
                ui.label(
                    RichText::new("Searching subfolders...")
                        .color(palette.accent)
                        .small(),
                );
            }

            // Active background job pill
            let mut cancel_job_idx = None;
            if let Some((idx, job)) = self.active_jobs.iter().enumerate().next() {
                ui.separator();
                let frac = (job.done as f32 / job.total.max(1) as f32).clamp(0.0, 1.0);
                ui.add(
                    egui::ProgressBar::new(frac)
                        .desired_width(120.0)
                        .desired_height(12.0)
                        .text(format!("{}/{}", job.done, job.total)),
                );
                ui.label(RichText::new(&job.handle.label).small().color(palette.text_primary));
                if ui.small_button("Cancel").clicked() {
                    cancel_job_idx = Some(idx);
                }
            }
            if let Some(idx) = cancel_job_idx {
                self.active_jobs[idx].handle.cancel();
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(toast) = &self.toast {
                    ui.label(
                        RichText::new(&toast.message)
                            .color(if toast.is_error {
                                palette.danger
                            } else {
                                palette.success
                            })
                            .small(),
                    );
                } else {
                    if !self.undo_stack.is_empty() && ui.small_button("↶ Undo (Ctrl+Z)").clicked() {
                        self.perform_undo();
                    }
                    ui.label(
                        RichText::new(self.cfg.theme.label())
                            .color(palette.text_muted)
                            .small(),
                    );
                }
            });
        });
    }

    fn render_preview_content(&self, ui: &mut egui::Ui, palette: &Palette) {
        let Some(content) = &self.preview_content else {
            ui.label(
                RichText::new("Select a file to preview.\nPress Space for Quick Look.")
                    .color(palette.text_muted),
            );
            return;
        };
        match content {
            PreviewContent::Text {
                title,
                body,
                truncated,
            } => {
                ui.label(RichText::new(title).strong().color(palette.text_primary));
                if *truncated {
                    ui.label(
                        RichText::new("Showing first 64 KB")
                            .color(palette.text_muted)
                            .small(),
                    );
                }
                ui.add_space(4.0);
                egui::ScrollArea::both().show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(body)
                                .monospace()
                                .size(12.0)
                                .color(palette.text_primary),
                        )
                        .wrap(),
                    );
                });
            }
            PreviewContent::Image {
                title,
                path,
                size_bytes,
            } => {
                ui.label(
                    RichText::new(format!("{title}  ({})", format_bytes(*size_bytes)))
                        .strong()
                        .color(palette.text_primary),
                );
                ui.add_space(6.0);
                let uri = format!("file://{}", path.to_string_lossy());
                ui.add(
                    egui::Image::new(uri)
                        .fit_to_exact_size(Vec2::new(
                            ui.available_width().max(120.0),
                            (ui.available_height() - 24.0).max(120.0),
                        ))
                        .maintain_aspect_ratio(true),
                );
            }
            PreviewContent::ArchiveList {
                title,
                items,
                total_items,
            } => {
                ui.label(
                    RichText::new(format!("🗜 {title}  ({total_items} top-level items)"))
                        .strong()
                        .color(palette.text_primary),
                );
                ui.add_space(4.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for line in items {
                        ui.label(RichText::new(line).small().color(palette.text_secondary));
                    }
                });
            }
            PreviewContent::DirectoryInfo { title, child_count } => {
                ui.label(RichText::new(format!("📁 {title}")).strong());
                ui.label(
                    RichText::new(format!("{child_count} direct item(s)"))
                        .color(palette.text_secondary),
                );
            }
            PreviewContent::BinaryInfo {
                title,
                kind,
                size_bytes,
            } => {
                ui.label(RichText::new(title).strong());
                ui.label(RichText::new(kind).color(palette.text_secondary));
                ui.label(
                    RichText::new(format_bytes(*size_bytes)).color(palette.text_muted),
                );
            }
            PreviewContent::Error { title, message } => {
                ui.label(RichText::new(title).strong());
                ui.label(RichText::new(message).color(palette.danger));
            }
        }
    }

    fn render_modals(&mut self, ctx: &egui::Context, palette: &Palette) {
        let mut close_modal = false;
        let mut pending_cmd: Option<usize> = None;
        let mut do_mkdir: Option<String> = None;
        let mut do_rename: Option<(FileEntry, String)> = None;
        let mut do_delete: Option<(Vec<PathBuf>, bool)> = None;

        match &mut self.modal {
            ModalState::None => {}
            ModalState::NewFolder { input } => {
                egui::Window::new("New Folder")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .show(ctx, |ui| {
                        let resp = ui.text_edit_singleline(input);
                        resp.request_focus();
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.button("Create").clicked()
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
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .show(ctx, |ui| {
                        let resp = ui.text_edit_singleline(input);
                        resp.request_focus();
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.button("Rename").clicked()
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
            ModalState::ConfirmDelete { targets, permanent } => {
                let heading = if *permanent {
                    "Delete Permanently?"
                } else {
                    "Move to Recycle Bin / Trash?"
                };
                egui::Window::new(heading)
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .show(ctx, |ui| {
                        ui.label(format!(
                            "{} item(s) will be {}.",
                            targets.len(),
                            if *permanent {
                                "permanently removed"
                            } else {
                                "moved to Trash"
                            }
                        ));
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui
                                .button(RichText::new("Confirm").color(palette.danger))
                                .clicked()
                            {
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
                let mut open = true;
                egui::Window::new("Quick Look Preview  (Esc / Space to close)")
                    .open(&mut open)
                    .default_size([700.0, 500.0])
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .show(ctx, |ui| {
                        self.render_preview_content(ui, palette);
                    });
                if !open {
                    close_modal = true;
                }
            }
            ModalState::CommandPalette { query } => {
                let commands = [
                    "New Tab",
                    "Toggle Dual Pane",
                    "Toggle Preview Pane",
                    "Switch Details / Grid View",
                    "New Folder",
                    "Toggle Hidden Files",
                    "Undo Last Action",
                    "Theme: Midnight Mica",
                    "Theme: Obsidian Dark",
                    "Theme: Slate Frost",
                    "Theme: Clean Light",
                    "Refresh Current Folder",
                ];
                egui::Window::new("Command Palette")
                    .collapsible(false)
                    .resizable(false)
                    .default_width(420.0)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, -100.0))
                    .show(ctx, |ui| {
                        let resp = ui.add(
                            egui::TextEdit::singleline(query)
                                .desired_width(ui.available_width())
                                .hint_text("Type a command..."),
                        );
                        resp.request_focus();
                        ui.add_space(6.0);
                        let q = query.to_ascii_lowercase();
                        for (idx, cmd) in commands.iter().enumerate() {
                            if !q.is_empty() && !cmd.to_ascii_lowercase().contains(&q) {
                                continue;
                            }
                            if ui
                                .add(
                                    egui::Button::new(*cmd)
                                        .fill(palette.bg_card)
                                        .min_size(Vec2::new(ui.available_width(), 28.0)),
                                )
                                .clicked()
                            {
                                pending_cmd = Some(idx);
                                close_modal = true;
                            }
                        }
                    });
            }
            ModalState::Settings => {
                let mut open = true;
                let mut changed = false;
                egui::Window::new("Customize GlideFiles")
                    .open(&mut open)
                    .resizable(false)
                    .default_width(380.0)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .show(ctx, |ui| {
                        ui.label(RichText::new("Theme Preset").strong());
                        ui.horizontal_wrapped(|ui| {
                            for preset in ThemePreset::ALL {
                                if ui
                                    .selectable_label(self.cfg.theme == preset, preset.label())
                                    .clicked()
                                {
                                    self.cfg.theme = preset;
                                    changed = true;
                                }
                            }
                        });

                        ui.add_space(10.0);
                        ui.label(RichText::new("Accent Color").strong());
                        ui.horizontal(|ui| {
                            for (name, rgb) in ACCENT_SWATCHES {
                                let col = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(26.0, 26.0),
                                    egui::Sense::click(),
                                );
                                let stroke = if self.cfg.accent_rgb == rgb {
                                    Stroke::new(2.0_f32, palette.text_primary)
                                } else {
                                    Stroke::NONE
                                };
                                ui.painter().rect(
                                    rect,
                                    CornerRadius::same(13),
                                    col,
                                    stroke,
                                    egui::StrokeKind::Inside,
                                );
                                if resp.on_hover_text(name).clicked() {
                                    self.cfg.accent_rgb = rgb;
                                    changed = true;
                                }
                            }
                        });

                        ui.add_space(10.0);
                        ui.label(RichText::new("Layout & Feel").strong());
                        if ui
                            .add(
                                egui::Slider::new(&mut self.cfg.corner_radius, 2.0..=14.0)
                                    .text("Corner radius"),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        if ui
                            .add(
                                egui::Slider::new(&mut self.cfg.font_scale, 0.85..=1.3)
                                    .text("Font scale"),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        if ui
                            .add(
                                egui::Slider::new(&mut self.cfg.row_height, 22.0..=40.0)
                                    .text("Row height"),
                            )
                            .changed()
                        {
                            changed = true;
                        }

                        ui.add_space(8.0);
                        if ui
                            .checkbox(&mut self.cfg.show_hidden, "Show hidden files")
                            .changed()
                        {
                            let show = self.cfg.show_hidden;
                            self.left.tab_mut().recompute_filter(show);
                            self.right.tab_mut().recompute_filter(show);
                            changed = true;
                        }
                        if ui
                            .checkbox(&mut self.cfg.confirm_delete, "Confirm before moving to Trash")
                            .changed()
                        {
                            changed = true;
                        }

                        ui.add_space(8.0);
                        if let Some(path) = glidefiles_core::AppConfig::config_path() {
                            ui.label(
                                RichText::new(format!("Config saved to: {}", path.display()))
                                    .color(palette.text_muted)
                                    .size(10.5),
                            );
                        }
                    });
                if changed {
                    self.cfg.save();
                }
                if !open {
                    close_modal = true;
                }
            }
        }

        if close_modal {
            self.modal = ModalState::None;
        }

        if let Some(cmd_idx) = pending_cmd {
            match cmd_idx {
                0 => {
                    let loc = self.active_pane().tab().location.clone();
                    self.active_pane_mut().new_tab(loc);
                }
                1 => {
                    self.cfg.dual_pane = !self.cfg.dual_pane;
                    self.cfg.save();
                }
                2 => {
                    self.cfg.show_preview_pane = !self.cfg.show_preview_pane;
                    self.cfg.save();
                }
                3 => {
                    self.cfg.view_mode = match self.cfg.view_mode {
                        ViewMode::Details => ViewMode::Grid,
                        ViewMode::Grid => ViewMode::Details,
                    };
                    self.cfg.save();
                }
                4 => {
                    self.modal = ModalState::NewFolder {
                        input: "New Folder".to_string(),
                    };
                }
                5 => {
                    self.cfg.show_hidden = !self.cfg.show_hidden;
                    let show = self.cfg.show_hidden;
                    self.left.tab_mut().recompute_filter(show);
                    self.right.tab_mut().recompute_filter(show);
                    self.cfg.save();
                }
                6 => self.perform_undo(),
                7 => {
                    self.cfg.theme = ThemePreset::MidnightMica;
                    self.cfg.save();
                }
                8 => {
                    self.cfg.theme = ThemePreset::Obsidian;
                    self.cfg.save();
                }
                9 => {
                    self.cfg.theme = ThemePreset::SlateFrost;
                    self.cfg.save();
                }
                10 => {
                    self.cfg.theme = ThemePreset::CleanLight;
                    self.cfg.save();
                }
                11 => self.active_pane_mut().reload_active(),
                _ => {}
            }
        }

        if let Some(name) = do_mkdir {
            if !name.is_empty() {
                if let Some(dir) = self.active_pane().tab().location.fs_path().map(|p| p.to_path_buf()) {
                    let target = dir.join(&name);
                    match std::fs::create_dir(&target) {
                        Ok(()) => {
                            self.undo_stack.push(UndoAction::CreateDir { path: target });
                            self.show_toast(format!("Created folder '{name}'"), false);
                            self.active_pane_mut().reload_active();
                        }
                        Err(e) => self.show_toast(format!("Couldn't create folder: {e}"), true),
                    }
                }
            }
        }

        if let Some((entry, new_name)) = do_rename {
            if !new_name.is_empty() && new_name != entry.name {
                if let Some(parent) = entry.path.parent() {
                    let dst = parent.join(&new_name);
                    match std::fs::rename(&entry.path, &dst) {
                        Ok(()) => {
                            self.undo_stack.push(UndoAction::Rename {
                                from: entry.path,
                                to: dst,
                            });
                            self.show_toast(format!("Renamed to '{new_name}'"), false);
                            self.active_pane_mut().reload_active();
                        }
                        Err(e) => self.show_toast(format!("Rename failed: {e}"), true),
                    }
                }
            }
        }

        if let Some((targets, permanent)) = do_delete {
            self.start_delete(targets, permanent);
        }

        let _ = EntryKind::File;
    }
}
