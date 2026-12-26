use crate::theme::{entry_icon_and_color, Palette};
use egui::{Align, CornerRadius, Layout, RichText, Sense, Stroke, Vec2};
use egui_extras::{Column, TableBuilder};
use glidefiles_core::model::{format_timestamp, sort_entries};
use glidefiles_core::{
    AppConfig, FileEntry, FolderLoadEvent, FolderLoader, Location, SearchEngine, SearchEvent,
    SortColumn, SortDirection, ViewMode,
};
use std::collections::HashSet;
use std::path::PathBuf;

pub struct TabState {
    pub location: Location,
    pub back_stack: Vec<Location>,
    pub forward_stack: Vec<Location>,
    pub entries: Vec<FileEntry>,
    pub filtered_indices: Vec<usize>,
    pub selected_paths: HashSet<PathBuf>,
    pub last_selected_idx: Option<usize>,
    pub filter_text: String,
    pub is_searching: bool,
    pub search_active: bool,
    pub search_results: Vec<FileEntry>,
    pub search_elapsed_ms: Option<f64>,
    pub load_elapsed_ms: Option<f64>,
    pub is_loading: bool,
    pub error_message: Option<String>,
    pub sort_col: SortColumn,
    pub sort_dir: SortDirection,
    pub address_edit_mode: bool,
    pub address_buffer: String,
    pub active_load_id: u64,
    pub active_search_id: u64,
}

impl TabState {
    pub fn new(location: Location) -> Self {
        let address_buffer = location.display_path();
        Self {
            location,
            back_stack: Vec::new(),
            forward_stack: Vec::new(),
            entries: Vec::new(),
            filtered_indices: Vec::new(),
            selected_paths: HashSet::new(),
            last_selected_idx: None,
            filter_text: String::new(),
            is_searching: false,
            search_active: false,
            search_results: Vec::new(),
            search_elapsed_ms: None,
            load_elapsed_ms: None,
            is_loading: false,
            error_message: None,
            sort_col: SortColumn::Name,
            sort_dir: SortDirection::Ascending,
            address_edit_mode: false,
            address_buffer,
            active_load_id: 0,
            active_search_id: 0,
        }
    }

    pub fn active_entries(&self) -> &[FileEntry] {
        if self.search_active {
            &self.search_results
        } else {
            &self.entries
        }
    }

    pub fn recompute_filter(&mut self, show_hidden: bool) {
        let q = self.filter_text.trim().to_ascii_lowercase();
        let source = if self.search_active {
            &self.search_results
        } else {
            &self.entries
        };
        self.filtered_indices = source
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                if !show_hidden && e.is_hidden && !self.search_active {
                    return false;
                }
                if self.search_active || q.is_empty() {
                    return true;
                }
                glidefiles_core::search::matches_query(&e.name, &q)
            })
            .map(|(i, _)| i)
            .collect();
    }

    pub fn selected_entries(&self) -> Vec<FileEntry> {
        let src = self.active_entries();
        src.iter()
            .filter(|e| self.selected_paths.contains(&e.path))
            .cloned()
            .collect()
    }

    pub fn primary_selected(&self) -> Option<FileEntry> {
        let src = self.active_entries();
        if let Some(idx) = self.last_selected_idx {
            if let Some(e) = src.get(idx) {
                if self.selected_paths.contains(&e.path) {
                    return Some(e.clone());
                }
            }
        }
        src.iter()
            .find(|e| self.selected_paths.contains(&e.path))
            .cloned()
    }
}

pub enum PaneAction {
    None,
    OpenEntry(FileEntry),
    SelectionChanged(FileEntry),
    RequestContextAction { entry: FileEntry, action: ContextAction },
    Navigate(Location),
}

#[derive(Debug, Clone, Copy)]
pub enum ContextAction {
    Open,
    Preview,
    Rename,
    CopyPath,
    CopyToOtherPane,
    MoveToOtherPane,
    DeleteTrash,
    PinBookmark,
    ExtractZipHere,
}

pub struct FilePane {
    pub tabs: Vec<TabState>,
    pub active_tab: usize,
    pub loader: FolderLoader,
    pub search: SearchEngine,
}

impl FilePane {
    pub fn new(start_location: Location) -> Self {
        let mut pane = Self {
            tabs: vec![TabState::new(start_location.clone())],
            active_tab: 0,
            loader: FolderLoader::new(),
            search: SearchEngine::new(),
        };
        pane.reload_active();
        pane
    }

    pub fn tab(&self) -> &TabState {
        &self.tabs[self.active_tab]
    }

    pub fn tab_mut(&mut self) -> &mut TabState {
        &mut self.tabs[self.active_tab]
    }

    pub fn new_tab(&mut self, location: Location) {
        self.tabs.push(TabState::new(location));
        self.active_tab = self.tabs.len() - 1;
        self.reload_active();
    }

    pub fn close_tab(&mut self, idx: usize) {
        if self.tabs.len() <= 1 || idx >= self.tabs.len() {
            return;
        }
        self.tabs.remove(idx);
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
    }

    pub fn navigate(&mut self, location: Location) {
        self.search.cancel_active();
        let tab = self.tab_mut();
        if tab.location != location {
            let prev = tab.location.clone();
            tab.back_stack.push(prev);
            tab.forward_stack.clear();
            tab.location = location;
        }
        tab.search_active = false;
        tab.is_searching = false;
        tab.search_results.clear();
        tab.search_elapsed_ms = None;
        tab.filter_text.clear();
        tab.selected_paths.clear();
        tab.last_selected_idx = None;
        tab.address_edit_mode = false;
        tab.address_buffer = tab.location.display_path();
        self.reload_active();
    }

    pub fn go_back(&mut self) {
        if let Some(prev) = self.tab_mut().back_stack.pop() {
            let cur = self.tab().location.clone();
            self.tab_mut().forward_stack.push(cur);
            self.tab_mut().location = prev;
            self.tab_mut().search_active = false;
            self.tab_mut().is_searching = false;
            self.tab_mut().address_buffer = self.tab().location.display_path();
            self.reload_active();
        }
    }

    pub fn go_forward(&mut self) {
        if let Some(next) = self.tab_mut().forward_stack.pop() {
            let cur = self.tab().location.clone();
            self.tab_mut().back_stack.push(cur);
            self.tab_mut().location = next;
            self.tab_mut().search_active = false;
            self.tab_mut().is_searching = false;
            self.tab_mut().address_buffer = self.tab().location.display_path();
            self.reload_active();
        }
    }

    pub fn go_up(&mut self) {
        if let Some(parent) = self.tab().location.parent() {
            self.navigate(parent);
        }
    }

    pub fn reload_active(&mut self) {
        let loc = self.tab().location.clone();
        let col = self.tab().sort_col;
        let dir = self.tab().sort_dir;
        let req_id = self.loader.request_load(loc, col, dir);
        let tab = self.tab_mut();
        tab.active_load_id = req_id;
        tab.is_loading = true;
        tab.error_message = None;
    }

    pub fn trigger_deep_search(&mut self, show_hidden: bool) {
        let Some(root) = self.tab().location.fs_path().map(|p| p.to_path_buf()) else {
            return;
        };
        let query = self.tab().filter_text.trim().to_string();
        if query.is_empty() {
            self.clear_search(show_hidden);
            return;
        }
        let req_id = self.search.start_search(root, query, show_hidden);
        let tab = self.tab_mut();
        tab.active_search_id = req_id;
        tab.search_active = true;
        tab.is_searching = true;
        tab.search_results.clear();
        tab.search_elapsed_ms = None;
        tab.selected_paths.clear();
        tab.recompute_filter(show_hidden);
    }

    pub fn clear_search(&mut self, show_hidden: bool) {
        self.search.cancel_active();
        let tab = self.tab_mut();
        tab.search_active = false;
        tab.is_searching = false;
        tab.search_results.clear();
        tab.search_elapsed_ms = None;
        tab.filter_text.clear();
        tab.recompute_filter(show_hidden);
    }

    pub fn poll_events(&mut self, show_hidden: bool) -> bool {
        let mut changed = false;
        while let Ok(ev) = self.loader.rx.try_recv() {
            match ev {
                FolderLoadEvent::Loaded {
                    request_id,
                    location,
                    entries,
                    elapsed_ms,
                } => {
                    let tab = self.tab_mut();
                    if tab.active_load_id == request_id {
                        tab.location = location;
                        tab.address_buffer = tab.location.display_path();
                        tab.entries = entries;
                        tab.load_elapsed_ms = Some(elapsed_ms);
                        tab.is_loading = false;
                        tab.error_message = None;
                        tab.recompute_filter(show_hidden);
                        changed = true;
                    }
                }
                FolderLoadEvent::Error {
                    request_id,
                    message,
                    ..
                } => {
                    let tab = self.tab_mut();
                    if tab.active_load_id == request_id {
                        tab.is_loading = false;
                        tab.error_message = Some(message);
                        changed = true;
                    }
                }
            }
        }

        while let Ok(ev) = self.search.rx.try_recv() {
            match ev {
                SearchEvent::Batch {
                    request_id,
                    mut entries,
                } => {
                    let tab = self.tab_mut();
                    if tab.active_search_id == request_id {
                        tab.search_results.append(&mut entries);
                        tab.recompute_filter(show_hidden);
                        changed = true;
                    }
                }
                SearchEvent::Done {
                    request_id,
                    elapsed_ms,
                    ..
                } => {
                    let tab = self.tab_mut();
                    if tab.active_search_id == request_id {
                        tab.is_searching = false;
                        tab.search_elapsed_ms = Some(elapsed_ms);
                        changed = true;
                    }
                }
            }
        }

        changed
    }

    pub fn sort_by(&mut self, col: SortColumn, show_hidden: bool) {
        let tab = self.tab_mut();
        if tab.sort_col == col {
            tab.sort_dir = tab.sort_dir.toggled();
        } else {
            tab.sort_col = col;
            tab.sort_dir = SortDirection::Ascending;
        }
        let sort_col = tab.sort_col;
        let sort_dir = tab.sort_dir;
        sort_entries(&mut tab.entries, sort_col, sort_dir);
        tab.recompute_filter(show_hidden);
    }

    pub fn move_selection(&mut self, delta: isize) -> Option<FileEntry> {
        let tab = self.tab_mut();
        let count = tab.filtered_indices.len();
        if count == 0 {
            return None;
        }
        let current_pos = tab
            .last_selected_idx
            .and_then(|idx| tab.filtered_indices.iter().position(|&x| x == idx))
            .unwrap_or(0);
        let next_pos = (current_pos as isize + delta).clamp(0, count as isize - 1) as usize;
        let real_idx = tab.filtered_indices[next_pos];
        let entry = tab.active_entries().get(real_idx)?.clone();
        tab.selected_paths.clear();
        tab.selected_paths.insert(entry.path.clone());
        tab.last_selected_idx = Some(real_idx);
        Some(entry)
    }

    pub fn render_body(
        &mut self,
        ui: &mut egui::Ui,
        palette: &Palette,
        cfg: &AppConfig,
        dual_pane_active: bool,
        pane_id: &str,
    ) -> PaneAction {
        let mut action = PaneAction::None;

        // Show archive banner when browsing inside a ZIP archive.
        if let Location::Archive { archive, .. } = &self.tab().location {
            let archive_clone = archive.clone();
            egui::Frame::NONE
                .fill(palette.accent_soft)
                .inner_margin(egui::Margin::symmetric(10, 5))
                .stroke(Stroke::new(1.0_f32, palette.accent))
                .corner_radius(CornerRadius::same(6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("🗜 Browsing archive (read-only)")
                                .color(palette.text_primary)
                                .small(),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("Exit Archive").clicked() {
                                if let Some(parent) = archive_clone.parent() {
                                    action = PaneAction::Navigate(Location::Filesystem(
                                        parent.to_path_buf(),
                                    ));
                                }
                            }
                        });
                    });
                });
            ui.add_space(4.0);
        }

        if let Some(err) = self.tab().error_message.clone() {
            egui::Frame::NONE
                .fill(palette.bg_card)
                .stroke(Stroke::new(1.0_f32, palette.danger))
                .inner_margin(egui::Margin::same(10))
                .corner_radius(CornerRadius::same(8))
                .show(ui, |ui| {
                    ui.label(RichText::new(format!("⚠ {err}")).color(palette.danger));
                });
            return action;
        }

        if self.tab().filtered_indices.is_empty() {
            ui.centered_and_justified(|ui| {
                if self.tab().is_loading || self.tab().is_searching {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("Loading...").color(palette.text_muted));
                    });
                } else if !self.tab().filter_text.is_empty() {
                    ui.label(
                        RichText::new("No matching items found.")
                            .color(palette.text_muted)
                            .size(14.0),
                    );
                } else {
                    ui.label(
                        RichText::new("This folder is empty.")
                            .color(palette.text_muted)
                            .size(14.0),
                    );
                }
            });
            return action;
        }

        match cfg.view_mode {
            ViewMode::Details => {
                self.render_details_table(ui, palette, cfg, dual_pane_active, pane_id, &mut action);
            }
            ViewMode::Grid => {
                self.render_grid_view(ui, palette, cfg, dual_pane_active, pane_id, &mut action);
            }
        }

        action
    }

    fn render_details_table(
        &mut self,
        ui: &mut egui::Ui,
        palette: &Palette,
        cfg: &AppConfig,
        dual_pane_active: bool,
        pane_id: &str,
        action: &mut PaneAction,
    ) {
        let mut sort_request: Option<SortColumn> = None;
        let sort_col = self.tab().sort_col;
        let sort_dir = self.tab().sort_dir;
        let row_count = self.tab().filtered_indices.len();
        let row_height = cfg.row_height.clamp(22.0, 44.0);
        let arrow = |c: SortColumn| -> &'static str {
            if sort_col == c {
                match sort_dir {
                    SortDirection::Ascending => " ▲",
                    SortDirection::Descending => " ▼",
                }
            } else {
                ""
            }
        };

        let ctrl_pressed = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let table_id = ui.make_persistent_id(format!("tbl-{pane_id}"));
        ui.push_id(table_id, |ui| {
            TableBuilder::new(ui)
                .striped(false)
                .resizable(true)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::remainder().at_least(220.0))
                .column(Column::initial(95.0).at_least(65.0))
                .column(Column::initial(115.0).at_least(75.0))
                .column(Column::initial(138.0).at_least(100.0))
                .header(26.0, |mut header| {
                    header.col(|ui| {
                        if ui
                            .selectable_label(false, format!("Name{}", arrow(SortColumn::Name)))
                            .clicked()
                        {
                            sort_request = Some(SortColumn::Name);
                        }
                    });
                    header.col(|ui| {
                        if ui
                            .selectable_label(false, format!("Size{}", arrow(SortColumn::Size)))
                            .clicked()
                        {
                            sort_request = Some(SortColumn::Size);
                        }
                    });
                    header.col(|ui| {
                        if ui
                            .selectable_label(false, format!("Type{}", arrow(SortColumn::Type)))
                            .clicked()
                        {
                            sort_request = Some(SortColumn::Type);
                        }
                    });
                    header.col(|ui| {
                        if ui
                            .selectable_label(
                                false,
                                format!("Modified{}", arrow(SortColumn::Modified)),
                            )
                            .clicked()
                        {
                            sort_request = Some(SortColumn::Modified);
                        }
                    });
                })
                .body(|body| {
                    body.rows(row_height, row_count, |mut row| {
                        let visible_idx = row.index();
                        let real_idx = self.tab().filtered_indices[visible_idx];
                        let entry = if self.tab().search_active {
                            self.tab().search_results[real_idx].clone()
                        } else {
                            self.tab().entries[real_idx].clone()
                        };
                        let is_selected = self.tab().selected_paths.contains(&entry.path);
                        let (icon, icon_color) = entry_icon_and_color(&entry, palette);

                        row.set_selected(is_selected);

                        let mut clicked = false;
                        let mut double_clicked = false;
                        let mut row_ctx: Option<ContextAction> = None;

                        row.col(|ui| {
                            let resp = ui.add(
                                egui::Button::new(
                                    RichText::new(format!("{icon}  {}", entry.name))
                                        .color(if entry.is_hidden {
                                            palette.text_muted
                                        } else {
                                            palette.text_primary
                                        }),
                                )
                                .fill(if is_selected {
                                    palette.bg_selected
                                } else {
                                    egui::Color32::TRANSPARENT
                                })
                                .stroke(Stroke::NONE)
                                .truncate()
                                .min_size(Vec2::new(ui.available_width(), row_height - 2.0)),
                            );
                            if resp.clicked() {
                                clicked = true;
                            }
                            if resp.double_clicked() {
                                double_clicked = true;
                            }
                            resp.context_menu(|ui| {
                                row_ctx = show_context_menu(ui, &entry, dual_pane_active);
                            });
                            let _ = icon_color;
                        });
                        row.col(|ui| {
                            let resp = ui.label(
                                RichText::new(entry.human_size())
                                    .color(palette.text_secondary)
                                    .small(),
                            );
                            if resp.clicked() {
                                clicked = true;
                            }
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(entry.type_label())
                                    .color(palette.text_muted)
                                    .small(),
                            );
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(format_timestamp(entry.modified_epoch_secs))
                                    .color(palette.text_muted)
                                    .small(),
                            );
                        });

                        if clicked {
                            let tab = self.tab_mut();
                            if ctrl_pressed {
                                if !tab.selected_paths.remove(&entry.path) {
                                    tab.selected_paths.insert(entry.path.clone());
                                }
                            } else {
                                tab.selected_paths.clear();
                                tab.selected_paths.insert(entry.path.clone());
                            }
                            tab.last_selected_idx = Some(real_idx);
                            *action = PaneAction::SelectionChanged(entry.clone());
                        }
                        if double_clicked {
                            *action = PaneAction::OpenEntry(entry.clone());
                        }
                        if let Some(ctx_action) = row_ctx {
                            self.tab_mut().selected_paths.clear();
                            self.tab_mut().selected_paths.insert(entry.path.clone());
                            self.tab_mut().last_selected_idx = Some(real_idx);
                            *action = PaneAction::RequestContextAction {
                                entry,
                                action: ctx_action,
                            };
                        }
                    });
                });
        });

        if let Some(col) = sort_request {
            self.sort_by(col, cfg.show_hidden);
        }
    }

    fn render_grid_view(
        &mut self,
        ui: &mut egui::Ui,
        palette: &Palette,
        cfg: &AppConfig,
        dual_pane_active: bool,
        pane_id: &str,
        action: &mut PaneAction,
    ) {
        let card_w = 132.0;
        let card_h = 104.0;
        let avail_w = ui.available_width().max(card_w);
        let cols = ((avail_w / (card_w + 10.0)).floor() as usize).max(1);
        let indices = self.tab().filtered_indices.clone();

        egui::ScrollArea::vertical()
            .id_salt(format!("grid-{pane_id}"))
            .show(ui, |ui| {
                for chunk in indices.chunks(cols) {
                    ui.horizontal(|ui| {
                        for &real_idx in chunk {
                            let entry = if self.tab().search_active {
                                self.tab().search_results[real_idx].clone()
                            } else {
                                self.tab().entries[real_idx].clone()
                            };
                            let is_selected = self.tab().selected_paths.contains(&entry.path);
                            let (icon, icon_color) = entry_icon_and_color(&entry, palette);

                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(card_w, card_h),
                                Sense::click(),
                            );
                            let fill = if is_selected {
                                palette.bg_selected
                            } else if resp.hovered() {
                                palette.bg_hover
                            } else {
                                palette.bg_card
                            };
                            let stroke = if is_selected {
                                Stroke::new(1.5_f32, palette.accent)
                            } else {
                                Stroke::new(1.0_f32, palette.border)
                            };
                            let rad = CornerRadius::same(cfg.corner_radius.round().clamp(4.0, 14.0) as u8);
                            ui.painter().rect(rect, rad, fill, stroke, egui::StrokeKind::Inside);

                            let icon_pos = egui::pos2(rect.center().x, rect.top() + 34.0);
                            ui.painter().text(
                                icon_pos,
                                egui::Align2::CENTER_CENTER,
                                icon,
                                egui::FontId::proportional(30.0),
                                icon_color,
                            );

                            let display_name = truncate_middle(&entry.name, 17);
                            let name_pos = egui::pos2(rect.center().x, rect.top() + 72.0);
                            ui.painter().text(
                                name_pos,
                                egui::Align2::CENTER_CENTER,
                                display_name,
                                egui::FontId::proportional(12.0),
                                palette.text_primary,
                            );

                            let sub_pos = egui::pos2(rect.center().x, rect.top() + 89.0);
                            ui.painter().text(
                                sub_pos,
                                egui::Align2::CENTER_CENTER,
                                entry.human_size(),
                                egui::FontId::proportional(10.5),
                                palette.text_muted,
                            );

                            if resp.clicked() {
                                let tab = self.tab_mut();
                                tab.selected_paths.clear();
                                tab.selected_paths.insert(entry.path.clone());
                                tab.last_selected_idx = Some(real_idx);
                                *action = PaneAction::SelectionChanged(entry.clone());
                            }
                            if resp.double_clicked() {
                                *action = PaneAction::OpenEntry(entry.clone());
                            }
                            resp.context_menu(|ui| {
                                if let Some(ctx_action) =
                                    show_context_menu(ui, &entry, dual_pane_active)
                                {
                                    self.tab_mut().selected_paths.clear();
                                    self.tab_mut().selected_paths.insert(entry.path.clone());
                                    self.tab_mut().last_selected_idx = Some(real_idx);
                                    *action = PaneAction::RequestContextAction {
                                        entry: entry.clone(),
                                        action: ctx_action,
                                    };
                                }
                            });
                        }
                    });
                    ui.add_space(6.0);
                }
            });
    }
}

fn show_context_menu(
    ui: &mut egui::Ui,
    entry: &FileEntry,
    dual_pane_active: bool,
) -> Option<ContextAction> {
    let mut picked = None;
    if ui.button("Open").clicked() {
        picked = Some(ContextAction::Open);
        ui.close_menu();
    }
    if ui.button("Quick Look Preview  (Space)").clicked() {
        picked = Some(ContextAction::Preview);
        ui.close_menu();
    }
    ui.separator();
    if entry.archive_root.is_none() {
        if ui.button("Rename  (F2)").clicked() {
            picked = Some(ContextAction::Rename);
            ui.close_menu();
        }
        if ui.button("Copy Path").clicked() {
            picked = Some(ContextAction::CopyPath);
            ui.close_menu();
        }
        if dual_pane_active {
            if ui.button("Copy to Other Pane  (F5)").clicked() {
                picked = Some(ContextAction::CopyToOtherPane);
                ui.close_menu();
            }
            if ui.button("Move to Other Pane  (F6)").clicked() {
                picked = Some(ContextAction::MoveToOtherPane);
                ui.close_menu();
            }
        }
        if entry.is_dir() && ui.button("Pin to Sidebar").clicked() {
            picked = Some(ContextAction::PinBookmark);
            ui.close_menu();
        }
        if entry.is_archive() && ui.button("Extract Here").clicked() {
            picked = Some(ContextAction::ExtractZipHere);
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Move to Trash  (Del)").clicked() {
            picked = Some(ContextAction::DeleteTrash);
            ui.close_menu();
        }
    }
    picked
}

fn truncate_middle(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    let head = max_chars.saturating_sub(5);
    let tail = 4;
    let start: String = s.chars().take(head).collect();
    let end: String = s.chars().skip(count.saturating_sub(tail)).collect();
    format!("{start}…{end}")
}
