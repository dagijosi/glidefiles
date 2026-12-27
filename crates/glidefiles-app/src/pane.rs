use crate::icons::{paint_entry_icon, paint_icon, Icon};
use crate::motion::{lerp_color, with_alpha, T_HOVER};
use crate::theme::{Palette, Theme};
use egui::{pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, Rect, RichText, Sense, Stroke, Vec2};
use glidefiles_core::model::{format_timestamp_with, sort_entries};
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
    pub scroll_to_selection: bool,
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
            scroll_to_selection: false,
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

    pub fn select_all_visible(&mut self) {
        self.selected_paths.clear();
        let src = if self.search_active {
            &self.search_results
        } else {
            &self.entries
        };
        for &idx in &self.filtered_indices {
            if let Some(e) = src.get(idx) {
                self.selected_paths.insert(e.path.clone());
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct DragPayload {
    pub paths: Vec<PathBuf>,
    pub label: String,
}

pub enum PaneAction {
    None,
    OpenEntry(FileEntry),
    SelectionChanged(FileEntry),
    RequestContextAction { entry: FileEntry, action: ContextAction },
    Navigate(Location),
    StartDrag(DragPayload),
    DropOnto {
        sources: Vec<PathBuf>,
        dest_dir: PathBuf,
        is_copy: bool,
    },
}

#[derive(Debug, Clone)]
pub enum ContextAction {
    Open,
    Preview,
    Rename,
    BulkRename,
    CopyPath,
    OpenInTerminal,
    RevealInExplorer,
    CalculateFolderSize,
    Properties,
    CopyToOtherPane,
    MoveToOtherPane,
    DeleteTrash,
    PinBookmark,
    ExtractZipHere,
    ToggleTag(String),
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
            tabs: vec![TabState::new(start_location)],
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
            let tab = self.tab_mut();
            tab.forward_stack.push(cur);
            tab.location = prev;
            tab.search_active = false;
            tab.is_searching = false;
            tab.address_buffer = tab.location.display_path();
            self.reload_active();
        }
    }

    pub fn go_forward(&mut self) {
        if let Some(next) = self.tab_mut().forward_stack.pop() {
            let cur = self.tab().location.clone();
            let tab = self.tab_mut();
            tab.back_stack.push(cur);
            tab.location = next;
            tab.search_active = false;
            tab.is_searching = false;
            tab.address_buffer = tab.location.display_path();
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
        if tab.search_active {
            sort_entries(&mut tab.search_results, sort_col, sort_dir);
        } else {
            sort_entries(&mut tab.entries, sort_col, sort_dir);
        }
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
        tab.scroll_to_selection = true;
        Some(entry)
    }

    fn apply_click_selection(&mut self, real_idx: usize, entry: &FileEntry, ctrl: bool, shift: bool) {
        let tab = self.tab_mut();
        if shift {
            if let Some(anchor) = tab.last_selected_idx {
                let pos_a = tab.filtered_indices.iter().position(|&x| x == anchor);
                let pos_b = tab.filtered_indices.iter().position(|&x| x == real_idx);
                if let (Some(a), Some(b)) = (pos_a, pos_b) {
                    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                    if !ctrl {
                        tab.selected_paths.clear();
                    }
                    let range: Vec<usize> = tab.filtered_indices[lo..=hi].to_vec();
                    for idx in range {
                        if let Some(item) = tab.active_entries().get(idx) {
                            let path = item.path.clone();
                            tab.selected_paths.insert(path);
                        }
                    }
                    return;
                }
            }
        }
        if ctrl {
            if !tab.selected_paths.remove(&entry.path) {
                tab.selected_paths.insert(entry.path.clone());
            }
        } else {
            tab.selected_paths.clear();
            tab.selected_paths.insert(entry.path.clone());
        }
        tab.last_selected_idx = Some(real_idx);
    }

    pub fn render_body(
        &mut self,
        ui: &mut egui::Ui,
        palette: &Palette,
        theme: &Theme,
        cfg: &AppConfig,
        dual_pane_active: bool,
        pane_id: &str,
        active_drag: Option<&DragPayload>,
    ) -> PaneAction {
        let mut action = PaneAction::None;

        // Subtle archive read-only banner
        if let Location::Archive { archive, .. } = &self.tab().location {
            let archive_clone = archive.clone();
            egui::Frame::NONE
                .fill(palette.accent_soft)
                .inner_margin(egui::Margin::symmetric(12, 8))
                .stroke(Stroke::new(1.0_f32, with_alpha(palette.accent, 90)))
                .corner_radius(CornerRadius::same(8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        paint_icon(ui.painter(), ir.center(), 15.0, Icon::Archive, palette.accent);
                        ui.label(
                            RichText::new("Reading archive (read-only)")
                                .color(palette.text_primary)
                                .size(12.5),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("Exit archive").clicked() {
                                if let Some(parent) = archive_clone.parent() {
                                    action = PaneAction::Navigate(Location::Filesystem(
                                        parent.to_path_buf(),
                                    ));
                                }
                            }
                        });
                    });
                });
            ui.add_space(8.0);
        }

        if let Some(err) = self.tab().error_message.clone() {
            egui::Frame::NONE
                .fill(palette.bg_card)
                .stroke(Stroke::new(1.0_f32, with_alpha(palette.danger, 120)))
                .inner_margin(egui::Margin::same(16))
                .corner_radius(CornerRadius::same(8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                        paint_icon(ui.painter(), ir.center(), 16.0, Icon::Warning, palette.danger);
                        ui.label(RichText::new(err).color(palette.text_primary).size(13.0));
                    });
                });
            return action;
        }

        if self.tab().filtered_indices.is_empty() {
            render_empty_state(
                ui,
                palette,
                self.tab().is_loading || self.tab().is_searching,
                !self.tab().filter_text.is_empty(),
            );
            return action;
        }

        match cfg.view_mode {
            ViewMode::Details => {
                self.render_details_table(
                    ui,
                    palette,
                    theme,
                    cfg,
                    dual_pane_active,
                    pane_id,
                    active_drag,
                    &mut action,
                );
            }
            ViewMode::Grid => {
                self.render_grid_view(
                    ui,
                    palette,
                    theme,
                    cfg,
                    dual_pane_active,
                    pane_id,
                    active_drag,
                    &mut action,
                );
            }
        }

        action
    }

    #[allow(clippy::too_many_arguments)]
    fn render_details_table(
        &mut self,
        ui: &mut egui::Ui,
        palette: &Palette,
        theme: &Theme,
        cfg: &AppConfig,
        dual_pane_active: bool,
        pane_id: &str,
        active_drag: Option<&DragPayload>,
        action: &mut PaneAction,
    ) {
        let mut sort_request: Option<SortColumn> = None;
        let sort_col = self.tab().sort_col;
        let sort_dir = self.tab().sort_dir;
        let row_count = self.tab().filtered_indices.len();
        let row_height = cfg.row_height.clamp(28.0, 44.0);
        let avail_w = ui.available_width();
        let font_body = theme.sizes.font_body;
        let font_sec = theme.sizes.font_secondary.max(12.0);
        let font_meta = theme.sizes.font_meta.max(12.0);
        let icon_sz = theme.sizes.row_icon_size;

        // Responsive columns based on available pane width.
        let show_modified = avail_w >= 430.0;
        let show_type = avail_w >= 620.0;
        let size_w = if avail_w >= 620.0 { 96.0 } else { 82.0 };
        let type_w = if show_type { 116.0 } else { 0.0 };
        let mod_w = if show_modified { 146.0 } else { 0.0 };
        let pad_x = 12.0;
        let col_gap = 12.0;
        let extra_gaps = (if show_type { col_gap } else { 0.0 })
            + (if show_modified { col_gap } else { 0.0 })
            + col_gap;
        let name_w = (avail_w - pad_x * 2.0 - size_w - type_w - mod_w - extra_gaps).max(120.0);

        let x_name = pad_x;
        let x_size_right = x_name + name_w + col_gap + size_w;
        let x_type = x_size_right + col_gap;
        let x_mod = x_type + if show_type { type_w + col_gap } else { 0.0 };

        // Solid opaque header bar so scrolled rows never bleed into or collide with it.
        let header_h = theme.sizes.table_header_height;
        let (header_rect, _) = ui.allocate_exact_size(vec2(avail_w, header_h), Sense::hover());
        ui.painter().rect_filled(header_rect, CornerRadius::ZERO, palette.bg_header);
        ui.painter().line_segment(
            [
                pos2(header_rect.left(), header_rect.bottom() - 0.5),
                pos2(header_rect.right(), header_rect.bottom() - 0.5),
            ],
            Stroke::new(1.0_f32, palette.border),
        );

        let mut draw_header = |ui: &mut egui::Ui, rect: Rect, label: &str, col: SortColumn, align_right: bool| {
            let resp = ui.interact(rect, ui.id().with(("hdr", pane_id, label)), Sense::click());
            let active = sort_col == col;
            let text_col = if active || resp.hovered() {
                palette.text_primary
            } else {
                palette.text_secondary
            };
            let font = FontId::proportional(font_sec);
            let galley = ui.painter().layout_no_wrap(label.to_string(), font, text_col);
            let chev_space = if active { 14.0 } else { 0.0 };
            let text_x = if align_right {
                rect.right() - galley.size().x - chev_space
            } else {
                rect.left()
            };
            let text_pos = pos2(text_x, rect.center().y - galley.size().y * 0.5);
            ui.painter().galley(text_pos, galley.clone(), text_col);
            if active {
                let chev_icon = match sort_dir {
                    SortDirection::Ascending => Icon::ChevronUp,
                    SortDirection::Descending => Icon::ChevronDown,
                };
                let cx = if align_right {
                    rect.right() - 5.0
                } else {
                    text_x + galley.size().x + 8.0
                };
                paint_icon(ui.painter(), pos2(cx, rect.center().y), 11.0, chev_icon, palette.accent);
            }
            if resp.clicked() {
                sort_request = Some(col);
            }
        };

        let left_base = header_rect.left();
        draw_header(
            ui,
            Rect::from_min_size(pos2(left_base + x_name, header_rect.top()), vec2(name_w, header_h)),
            "Name",
            SortColumn::Name,
            false,
        );
        draw_header(
            ui,
            Rect::from_min_size(pos2(left_base + x_size_right - size_w, header_rect.top()), vec2(size_w, header_h)),
            "Size",
            SortColumn::Size,
            true,
        );
        if show_type {
            draw_header(
                ui,
                Rect::from_min_size(pos2(left_base + x_type, header_rect.top()), vec2(type_w, header_h)),
                "Type",
                SortColumn::Type,
                false,
            );
        }
        if show_modified {
            draw_header(
                ui,
                Rect::from_min_size(pos2(left_base + x_mod, header_rect.top()), vec2(mod_w, header_h)),
                "Modified",
                SortColumn::Modified,
                false,
            );
        }

        let ctrl_pressed = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let shift_pressed = ui.input(|i| i.modifiers.shift);
        let row_radius = CornerRadius::same(theme.radius.md.round().clamp(4.0, 10.0) as u8);

        let mut click_event: Option<(usize, FileEntry, bool, bool)> = None;
        let mut dbl_click_entry: Option<FileEntry> = None;
        let mut ctx_event: Option<(usize, FileEntry, ContextAction)> = None;
        let mut drag_start_entry: Option<(usize, FileEntry)> = None;
        let mut drop_folder: Option<PathBuf> = None;
        let pointer_released = ui.input(|i| i.pointer.any_released());
        let pointer_pos = ui.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()));
        let should_scroll = std::mem::take(&mut self.tab_mut().scroll_to_selection);
        let target_scroll_idx = if should_scroll {
            self.tab().last_selected_idx
        } else {
            None
        };

        // Strictly zero gap between solid header and scrollable rows.
        ui.spacing_mut().item_spacing.y = 0.0;
        let list_rect = ui.available_rect_before_wrap();
        ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
            ui.set_clip_rect(list_rect);
            let mut scroll_area = egui::ScrollArea::vertical()
                .id_salt(format!("list-{pane_id}"))
                .auto_shrink([false, false]);
            if let Some(target_idx) = target_scroll_idx {
                if let Some(vis_pos) = self
                    .tab()
                    .filtered_indices
                    .iter()
                    .position(|&x| x == target_idx)
                {
                    let target_y = vis_pos as f32 * row_height;
                    let view_h = list_rect.height();
                    scroll_area = scroll_area
                        .vertical_scroll_offset((target_y - view_h * 0.4).max(0.0));
                }
            }
            scroll_area.show_rows(ui, row_height, row_count, |ui, row_range| {
                    for visible_idx in row_range {
                        let real_idx = self.tab().filtered_indices[visible_idx];
                        let entry = if self.tab().search_active {
                            &self.tab().search_results[real_idx]
                        } else {
                            &self.tab().entries[real_idx]
                        };
                        let is_selected = self.tab().selected_paths.contains(&entry.path);

                        let (row_rect, resp) = ui.allocate_exact_size(
                            vec2(ui.available_width(), row_height),
                            Sense::click_and_drag(),
                        );

                        let anim_id = ui.id().with(("row", pane_id, visible_idx));
                        let hover_t = ui
                            .ctx()
                            .animate_bool_with_time(anim_id.with("h"), resp.hovered(), T_HOVER);
                        let sel_t = ui
                            .ctx()
                            .animate_bool_with_time(anim_id.with("s"), is_selected, 0.12);

                        let is_drop_target = active_drag.is_some()
                            && entry.is_dir()
                            && entry.archive_root.is_none()
                            && !active_drag
                                .map(|d| d.paths.contains(&entry.path))
                                .unwrap_or(false)
                            && pointer_pos.map(|p| row_rect.contains(p)).unwrap_or(false);

                        let base_fill = if visible_idx % 2 == 1 {
                            palette.bg_row_alt
                        } else {
                            Color32::TRANSPARENT
                        };
                        let hover_fill = lerp_color(base_fill, palette.bg_hover, hover_t);
                        let final_fill = if is_drop_target {
                            palette.accent_soft
                        } else {
                            lerp_color(hover_fill, palette.bg_selected, sel_t)
                        };

                        let paint_rect = row_rect.shrink2(vec2(4.0, 1.0));
                        if final_fill.a() > 0 {
                            ui.painter().rect_filled(paint_rect, row_radius, final_fill);
                        }
                        if is_drop_target {
                            ui.painter().rect_stroke(
                                paint_rect,
                                row_radius,
                                Stroke::new(1.5_f32, palette.accent),
                                egui::StrokeKind::Inside,
                            );
                        } else if resp.has_focus() {
                            ui.painter().rect_stroke(
                                paint_rect,
                                row_radius,
                                Stroke::new(1.5_f32, palette.accent),
                                egui::StrokeKind::Inside,
                            );
                        }
                        if sel_t > 0.05 {
                            let bar = Rect::from_min_max(
                                pos2(paint_rect.left() + 3.0, paint_rect.center().y - 7.0),
                                pos2(paint_rect.left() + 5.5, paint_rect.center().y + 7.0),
                            );
                            ui.painter().rect_filled(
                                bar,
                                CornerRadius::same(2),
                                with_alpha(palette.accent, (255.0 * sel_t) as u8),
                            );
                        }

                        let row_left = row_rect.left();
                        let cy = row_rect.center().y;

                        // Fixed icon column (two-tone folder or filled accented file)
                        paint_entry_icon(
                            ui.painter(),
                            pos2(row_left + x_name + 10.0, cy),
                            icon_sz,
                            entry,
                            palette,
                            entry.is_hidden,
                        );

                        // Name (+ subtle tag color dot if tagged)
                        let tag_rgb = cfg.tag_color(&entry.path.to_string_lossy());
                        let dot_space = if let Some([tr, tg, tb]) = tag_rgb {
                            ui.painter().circle_filled(
                                pos2(row_left + x_name + 32.0, cy),
                                3.5,
                                Color32::from_rgb(tr, tg, tb),
                            );
                            12.0
                        } else {
                            0.0
                        };
                        let name_text_x = row_left + x_name + 28.0 + dot_space;
                        let max_name_w = (name_w - 30.0 - dot_space).max(40.0);
                        let name_color = if entry.is_hidden {
                            palette.text_muted
                        } else {
                            palette.text_primary
                        };
                        let name_clip = Rect::from_min_max(
                            pos2(name_text_x, row_rect.top()),
                            pos2(name_text_x + max_name_w, row_rect.bottom()),
                        );
                        ui.painter().with_clip_rect(name_clip).text(
                            pos2(name_text_x, cy),
                            Align2::LEFT_CENTER,
                            &entry.name,
                            FontId::proportional(font_body),
                            name_color,
                        );

                        // Size (right-aligned tabular monospace, >= 12px)
                        ui.painter().text(
                            pos2(row_left + x_size_right, cy),
                            Align2::RIGHT_CENTER,
                            entry.human_size_with(cfg.size_units),
                            FontId::monospace(font_meta),
                            palette.text_secondary,
                        );

                        // Type (>= 12px)
                        if show_type {
                            let type_clip = Rect::from_min_max(
                                pos2(row_left + x_type, row_rect.top()),
                                pos2(row_left + x_type + type_w, row_rect.bottom()),
                            );
                            ui.painter().with_clip_rect(type_clip).text(
                                pos2(row_left + x_type, cy),
                                Align2::LEFT_CENTER,
                                entry.type_label(),
                                FontId::proportional(font_sec),
                                palette.text_secondary,
                            );
                        }

                        // Modified (tabular monospace, >= 12px)
                        if show_modified {
                            ui.painter().text(
                                pos2(row_left + x_mod, cy),
                                Align2::LEFT_CENTER,
                                format_timestamp_with(entry.modified_epoch_secs, cfg.date_format),
                                FontId::monospace(font_meta),
                                palette.text_secondary,
                            );
                        }

                        if resp.clicked() {
                            click_event = Some((real_idx, entry.clone(), ctrl_pressed, shift_pressed));
                        }
                        if resp.double_clicked() {
                            dbl_click_entry = Some(entry.clone());
                        }
                        if entry.archive_root.is_none()
                            && resp.drag_started_by(egui::PointerButton::Primary)
                        {
                            drag_start_entry = Some((real_idx, entry.clone()));
                        }
                        if is_drop_target && pointer_released {
                            drop_folder = Some(entry.path.clone());
                        }
                        let entry_for_ctx = entry.clone();
                        let sel_count = self.tab().selected_paths.len();
                        resp.context_menu(|ui| {
                            if let Some(ca) = show_context_menu(
                                ui,
                                &entry_for_ctx,
                                dual_pane_active,
                                sel_count,
                                cfg,
                            ) {
                                ctx_event = Some((real_idx, entry_for_ctx.clone(), ca));
                            }
                        });
                    }
                });
        });

        if let Some((real_idx, entry, ctrl, shift)) = click_event {
            self.apply_click_selection(real_idx, &entry, ctrl, shift);
            *action = PaneAction::SelectionChanged(entry);
        }
        if let Some(entry) = dbl_click_entry {
            *action = PaneAction::OpenEntry(entry);
        }
        if let Some((real_idx, entry, ca)) = ctx_event {
            self.tab_mut().selected_paths.clear();
            self.tab_mut().selected_paths.insert(entry.path.clone());
            self.tab_mut().last_selected_idx = Some(real_idx);
            *action = PaneAction::RequestContextAction { entry, action: ca };
        }
        if let Some((real_idx, entry)) = drag_start_entry {
            if !self.tab().selected_paths.contains(&entry.path) {
                self.tab_mut().selected_paths.clear();
                self.tab_mut().selected_paths.insert(entry.path.clone());
                self.tab_mut().last_selected_idx = Some(real_idx);
            }
            let paths: Vec<PathBuf> = self
                .tab()
                .selected_entries()
                .into_iter()
                .filter(|e| e.archive_root.is_none())
                .map(|e| e.path)
                .collect();
            if !paths.is_empty() {
                let label = if paths.len() == 1 {
                    entry.name.clone()
                } else {
                    format!("{} items", paths.len())
                };
                *action = PaneAction::StartDrag(DragPayload { paths, label });
            }
        }
        if let Some(dest_dir) = drop_folder {
            if let Some(drag) = active_drag {
                *action = PaneAction::DropOnto {
                    sources: drag.paths.clone(),
                    dest_dir,
                    is_copy: ctrl_pressed,
                };
            }
        }
        if let Some(col) = sort_request {
            self.sort_by(col, cfg.show_hidden);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_grid_view(
        &mut self,
        ui: &mut egui::Ui,
        palette: &Palette,
        theme: &Theme,
        cfg: &AppConfig,
        dual_pane_active: bool,
        pane_id: &str,
        active_drag: Option<&DragPayload>,
        action: &mut PaneAction,
    ) {
        let gap = theme.spacing.grid_gap;
        let pad_left = theme.spacing.grid_pad_left;
        let pad_top = theme.spacing.grid_pad_top;
        let icon_name_gap = theme.spacing.grid_icon_name_gap;
        let tile_w = theme.sizes.grid_tile_width;
        let tile_h = theme.sizes.grid_tile_height;
        let icon_sz = theme.sizes.grid_icon_size;
        let font_body = theme.sizes.font_secondary.max(12.0);

        let avail_w = (ui.available_width() - pad_left * 2.0).max(tile_w);
        let cols = ((avail_w + gap) / (tile_w + gap)).floor().max(1.0) as usize;
        let row_pitch = tile_h + gap;
        let total_items = self.tab().filtered_indices.len();
        let num_rows = total_items.div_ceil(cols);

        let ctrl_pressed = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let shift_pressed = ui.input(|i| i.modifiers.shift);
        let rad = CornerRadius::same(theme.radius.md.round().clamp(6.0, 12.0) as u8);

        let mut click_event: Option<(usize, FileEntry, bool, bool)> = None;
        let mut dbl_click_entry: Option<FileEntry> = None;
        let mut ctx_event: Option<(usize, FileEntry, ContextAction)> = None;
        let mut drag_start_entry: Option<(usize, FileEntry)> = None;
        let mut drop_folder: Option<PathBuf> = None;
        let pointer_released = ui.input(|i| i.pointer.any_released());
        let pointer_pos = ui.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()));
        let should_scroll = std::mem::take(&mut self.tab_mut().scroll_to_selection);
        let target_scroll_idx = if should_scroll {
            self.tab().last_selected_idx
        } else {
            None
        };

        let scroll_rect = ui.available_rect_before_wrap();
        ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_rect), |ui| {
            ui.set_clip_rect(scroll_rect);
            let mut scroll_area = egui::ScrollArea::vertical()
                .id_salt(format!("grid-{pane_id}"))
                .auto_shrink([false, false]);
            if let Some(target_idx) = target_scroll_idx {
                if let Some(vis_pos) = self
                    .tab()
                    .filtered_indices
                    .iter()
                    .position(|&x| x == target_idx)
                {
                    let target_row = vis_pos / cols;
                    let target_y = pad_top + target_row as f32 * row_pitch;
                    let view_h = scroll_rect.height();
                    scroll_area = scroll_area
                        .vertical_scroll_offset((target_y - view_h * 0.35).max(0.0));
                }
            }
            scroll_area.show_rows(ui, row_pitch, num_rows, |ui, row_range| {
                    if row_range.start == 0 {
                        ui.add_space(pad_top);
                    }
                    for row_idx in row_range {
                        let start = row_idx * cols;
                        let end = (start + cols).min(total_items);
                        ui.horizontal(|ui| {
                            ui.add_space(pad_left);
                            ui.spacing_mut().item_spacing.x = gap;
                            for pos in start..end {
                                let real_idx = self.tab().filtered_indices[pos];
                                let entry = if self.tab().search_active {
                                    &self.tab().search_results[real_idx]
                                } else {
                                    &self.tab().entries[real_idx]
                                };
                                let is_selected = self.tab().selected_paths.contains(&entry.path);

                                let (rect, resp) = ui.allocate_exact_size(
                                    vec2(tile_w, tile_h),
                                    Sense::click_and_drag(),
                                );

                                let is_drop_target = active_drag.is_some()
                                    && entry.is_dir()
                                    && entry.archive_root.is_none()
                                    && !active_drag
                                        .map(|d| d.paths.contains(&entry.path))
                                        .unwrap_or(false)
                                    && pointer_pos.map(|p| rect.contains(p)).unwrap_or(false);

                                let anim_id = ui.id().with(("grd", pane_id, pos));
                                let hover_t = ui
                                    .ctx()
                                    .animate_bool_with_time(anim_id.with("h"), resp.hovered(), T_HOVER);
                                let sel_t = ui
                                    .ctx()
                                    .animate_bool_with_time(anim_id.with("s"), is_selected, 0.12);

                                // Transparent by default; clear hover / selected / focus / drop states.
                                let fill = if is_drop_target {
                                    palette.accent_soft
                                } else {
                                    lerp_color(
                                        lerp_color(Color32::TRANSPARENT, palette.bg_hover, hover_t),
                                        palette.bg_selected,
                                        sel_t,
                                    )
                                };
                                if fill.a() > 0 {
                                    ui.painter().rect_filled(rect, rad, fill);
                                }
                                if is_drop_target {
                                    ui.painter().rect_stroke(
                                        rect,
                                        rad,
                                        Stroke::new(1.5_f32, palette.accent),
                                        egui::StrokeKind::Inside,
                                    );
                                } else if resp.has_focus() {
                                    ui.painter().rect_stroke(
                                        rect,
                                        rad,
                                        Stroke::new(1.5_f32, palette.accent),
                                        egui::StrokeKind::Inside,
                                    );
                                } else if is_selected {
                                    ui.painter().rect_stroke(
                                        rect,
                                        rad,
                                        Stroke::new(1.0_f32, with_alpha(palette.accent, 110)),
                                        egui::StrokeKind::Inside,
                                    );
                                }

                                // 44px sharp icon positioned near top of tile
                                let icon_top = rect.top() + 8.0;
                                let icon_center = pos2(rect.center().x, icon_top + icon_sz * 0.5);
                                paint_entry_icon(
                                    ui.painter(),
                                    icon_center,
                                    icon_sz,
                                    entry,
                                    palette,
                                    entry.is_hidden,
                                );
                                if let Some([tr, tg, tb]) = cfg.tag_color(&entry.path.to_string_lossy()) {
                                    ui.painter().circle_filled(
                                        pos2(rect.right() - 10.0, rect.top() + 10.0),
                                        4.0,
                                        Color32::from_rgb(tr, tg, tb),
                                    );
                                }

                                // 6px gap between icon and 2-line wrapped label (middle-truncated keeping ext)
                                let label_top = icon_top + icon_sz + icon_name_gap;
                                let label_w = (tile_w - 8.0).max(40.0);
                                let label_text = format_grid_name(&entry.name, 26);
                                let name_color = if entry.is_hidden {
                                    palette.text_muted
                                } else {
                                    palette.text_primary
                                };
                                let mut job = egui::text::LayoutJob::simple(
                                    label_text,
                                    FontId::proportional(font_body),
                                    name_color,
                                    label_w,
                                );
                                job.halign = Align::Center;
                                job.wrap = egui::text::TextWrapping {
                                    max_width: label_w,
                                    max_rows: 2,
                                    break_anywhere: true,
                                    overflow_character: Some('…'),
                                };
                                let galley = ui.painter().layout_job(job);
                                let text_pos = pos2(rect.center().x, label_top);
                                let text_clip = Rect::from_min_max(
                                    pos2(rect.left() + 4.0, label_top),
                                    pos2(rect.right() - 4.0, rect.bottom() - 4.0),
                                );
                                ui.painter().with_clip_rect(text_clip).galley(
                                    text_pos,
                                    galley,
                                    name_color,
                                );

                                if resp.clicked() {
                                    click_event =
                                        Some((real_idx, entry.clone(), ctrl_pressed, shift_pressed));
                                }
                                if resp.double_clicked() {
                                    dbl_click_entry = Some(entry.clone());
                                }
                                if entry.archive_root.is_none()
                                    && resp.drag_started_by(egui::PointerButton::Primary)
                                {
                                    drag_start_entry = Some((real_idx, entry.clone()));
                                }
                                if is_drop_target && pointer_released {
                                    drop_folder = Some(entry.path.clone());
                                }
                                let full_name = entry.name.clone();
                                let entry_for_ctx = entry.clone();
                                let sel_count = self.tab().selected_paths.len();
                                resp.context_menu(|ui| {
                                    if let Some(ca) = show_context_menu(
                                        ui,
                                        &entry_for_ctx,
                                        dual_pane_active,
                                        sel_count,
                                        cfg,
                                    ) {
                                        ctx_event = Some((real_idx, entry_for_ctx.clone(), ca));
                                    }
                                });
                                resp.on_hover_text(full_name);
                            }
                        });
                        ui.add_space(gap);
                    }
                });
        });

        if let Some((real_idx, entry, ctrl, shift)) = click_event {
            self.apply_click_selection(real_idx, &entry, ctrl, shift);
            *action = PaneAction::SelectionChanged(entry);
        }
        if let Some(entry) = dbl_click_entry {
            *action = PaneAction::OpenEntry(entry);
        }
        if let Some((real_idx, entry, ca)) = ctx_event {
            self.tab_mut().selected_paths.clear();
            self.tab_mut().selected_paths.insert(entry.path.clone());
            self.tab_mut().last_selected_idx = Some(real_idx);
            *action = PaneAction::RequestContextAction { entry, action: ca };
        }
        if let Some((real_idx, entry)) = drag_start_entry {
            if !self.tab().selected_paths.contains(&entry.path) {
                self.tab_mut().selected_paths.clear();
                self.tab_mut().selected_paths.insert(entry.path.clone());
                self.tab_mut().last_selected_idx = Some(real_idx);
            }
            let paths: Vec<PathBuf> = self
                .tab()
                .selected_entries()
                .into_iter()
                .filter(|e| e.archive_root.is_none())
                .map(|e| e.path)
                .collect();
            if !paths.is_empty() {
                let label = if paths.len() == 1 {
                    entry.name.clone()
                } else {
                    format!("{} items", paths.len())
                };
                *action = PaneAction::StartDrag(DragPayload { paths, label });
            }
        }
        if let Some(dest_dir) = drop_folder {
            if let Some(drag) = active_drag {
                *action = PaneAction::DropOnto {
                    sources: drag.paths.clone(),
                    dest_dir,
                    is_copy: ctrl_pressed,
                };
            }
        }
    }
}

fn render_empty_state(ui: &mut egui::Ui, palette: &Palette, loading: bool, has_filter: bool) {
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() * 0.34).max(32.0));
        if loading {
            ui.spinner();
            ui.add_space(10.0);
            ui.label(
                RichText::new("Loading folder")
                    .color(palette.text_secondary)
                    .size(13.5),
            );
        } else {
            let icon = if has_filter { Icon::Search } else { Icon::Folder };
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(10), palette.bg_card);
            paint_icon(ui.painter(), rect.center(), 20.0, icon, palette.text_muted);
            ui.add_space(12.0);
            let title = if has_filter {
                "No results found"
            } else {
                "This folder is empty"
            };
            ui.label(RichText::new(title).color(palette.text_secondary).size(13.5));
        }
    });
}

fn show_context_menu(
    ui: &mut egui::Ui,
    entry: &FileEntry,
    dual_pane_active: bool,
    selected_count: usize,
    cfg: &AppConfig,
) -> Option<ContextAction> {
    let mut picked = None;
    ui.set_min_width(196.0);
    if ui.button("Open").clicked() {
        picked = Some(ContextAction::Open);
        ui.close_menu();
    }
    if ui.button("Quick Look   Space").clicked() {
        picked = Some(ContextAction::Preview);
        ui.close_menu();
    }
    ui.separator();
    if entry.archive_root.is_none() {
        if ui.button("Rename   F2").clicked() {
            picked = Some(ContextAction::Rename);
            ui.close_menu();
        }
        if selected_count > 1 && ui.button(format!("Bulk rename ({selected_count})")).clicked() {
            picked = Some(ContextAction::BulkRename);
            ui.close_menu();
        }
        if ui.button("Copy path").clicked() {
            picked = Some(ContextAction::CopyPath);
            ui.close_menu();
        }
        if ui.button("Open in terminal").clicked() {
            picked = Some(ContextAction::OpenInTerminal);
            ui.close_menu();
        }
        if ui.button("Reveal in Explorer").clicked() {
            picked = Some(ContextAction::RevealInExplorer);
            ui.close_menu();
        }
        if dual_pane_active {
            if ui.button("Copy to other pane   F5").clicked() {
                picked = Some(ContextAction::CopyToOtherPane);
                ui.close_menu();
            }
            if ui.button("Move to other pane   F6").clicked() {
                picked = Some(ContextAction::MoveToOtherPane);
                ui.close_menu();
            }
        }
        if entry.is_dir() {
            if ui.button("Calculate folder size").clicked() {
                picked = Some(ContextAction::CalculateFolderSize);
                ui.close_menu();
            }
            if ui.button("Pin to sidebar").clicked() {
                picked = Some(ContextAction::PinBookmark);
                ui.close_menu();
            }
        }
        if entry.is_archive() && ui.button("Extract here").clicked() {
            picked = Some(ContextAction::ExtractZipHere);
            ui.close_menu();
        }
        let path_key = entry.path.to_string_lossy();
        let active_tag = cfg.file_tags.get(path_key.as_ref());
        ui.menu_button("Label tag", |ui| {
            for (tag_name, [r, g, b]) in &cfg.tags {
                let is_set = active_tag.map(|t| t == tag_name).unwrap_or(false);
                let label = if is_set {
                    format!("● {tag_name}  (clear)")
                } else {
                    format!("● {tag_name}")
                };
                if ui
                    .button(RichText::new(label).color(Color32::from_rgb(*r, *g, *b)))
                    .clicked()
                {
                    picked = Some(ContextAction::ToggleTag(tag_name.clone()));
                    ui.close_menu();
                }
            }
        });
        ui.separator();
        if ui.button("Properties").clicked() {
            picked = Some(ContextAction::Properties);
            ui.close_menu();
        }
        if ui.button("Move to Trash   Del").clicked() {
            picked = Some(ContextAction::DeleteTrash);
            ui.close_menu();
        }
    }
    picked
}

/// Middle-shortens a filename with a single "…" while preserving its extension.
fn format_grid_name(s: &str, max_chars: usize) -> String {
    if s.len() <= max_chars {
        return s.to_string();
    }
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    if let Some((stem, ext)) = s.rsplit_once('.') {
        if !stem.is_empty() && !ext.is_empty() && ext.chars().count() <= 8 {
            let ext_part = format!(".{ext}");
            let ext_len = ext_part.chars().count();
            let keep_stem = max_chars.saturating_sub(ext_len + 1);
            if keep_stem >= 6 {
                let head = (keep_stem * 2) / 3;
                let tail = keep_stem - head;
                let stem_chars: Vec<char> = stem.chars().collect();
                let start: String = stem_chars.iter().take(head).collect();
                let end: String = stem_chars
                    .iter()
                    .skip(stem_chars.len().saturating_sub(tail))
                    .collect();
                return format!("{start}…{end}{ext_part}");
            }
        }
    }
    let chars: Vec<char> = s.chars().collect();
    let head = max_chars.saturating_sub(7);
    let tail = 6;
    let start: String = chars.iter().take(head).collect();
    let end: String = chars.iter().skip(count.saturating_sub(tail)).collect();
    format!("{start}…{end}")
}
