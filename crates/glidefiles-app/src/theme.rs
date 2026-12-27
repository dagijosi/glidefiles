use egui::{Color32, CornerRadius, Margin, Stroke, Visuals};
use glidefiles_core::{AppConfig, ThemePreset};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Single source of truth for all colors, spacing, radii, and UI sizes.
/// Loaded from `%APPDATA%\glidefiles\theme.toml` (or OS config dir) via serde + toml.
/// Falls back cleanly to built-in defaults if the file is missing or invalid.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub name: String,
    pub is_light: bool,
    pub colors: ThemeColors,
    pub spacing: ThemeSpacing,
    pub radius: ThemeRadius,
    pub sizes: ThemeSizes,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeColors {
    pub bg_window: [u8; 3],
    pub bg_sidebar: [u8; 3],
    pub bg_toolbar: [u8; 3],
    pub bg_panel: [u8; 3],
    pub bg_card: [u8; 3],
    pub bg_raised: [u8; 3],
    pub bg_header: [u8; 3],
    pub bg_hover_alpha: u8,
    pub bg_row_alt_alpha: u8,
    pub border_alpha: u8,
    pub border_strong_alpha: u8,
    pub text_primary: [u8; 3],
    pub text_secondary: [u8; 3],
    pub text_muted: [u8; 3],
    pub folder_color: [u8; 3],
    pub folder_back_color: [u8; 3],
    pub file_color: [u8; 3],
    pub file_fold_color: [u8; 3],
    pub accent_text_doc: [u8; 3],
    pub accent_log: [u8; 3],
    pub accent_exe: [u8; 3],
    pub accent_image: [u8; 3],
    pub accent_archive: [u8; 3],
    pub accent_code: [u8; 3],
    pub accent_pdf: [u8; 3],
    pub accent_media: [u8; 3],
    pub danger: [u8; 3],
    pub danger_muted: [u8; 3],
    pub success: [u8; 3],
    pub warning: [u8; 3],
    pub scrim_alpha: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeSpacing {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub xl: f32,
    pub sidebar_pad_x: i8,
    pub sidebar_pad_y: i8,
    pub toolbar_pad_x: i8,
    pub toolbar_pad_y: i8,
    pub content_pad: i8,
    pub grid_gap: f32,
    pub grid_pad_left: f32,
    pub grid_pad_top: f32,
    pub grid_icon_name_gap: f32,
    pub status_pad_x: i8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeRadius {
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub xl: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeSizes {
    pub sidebar_default_width: f32,
    pub sidebar_row_height: f32,
    pub toolbar_height: f32,
    pub status_bar_height: f32,
    pub table_header_height: f32,
    pub row_icon_size: f32,
    pub grid_tile_width: f32,
    pub grid_tile_height: f32,
    pub grid_icon_size: f32,
    pub font_body: f32,
    pub font_secondary: f32,
    pub font_meta: f32,
    pub font_heading: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark_matte()
    }
}

impl Default for ThemeColors {
    fn default() -> Self {
        Theme::dark_matte().colors
    }
}

impl Default for ThemeSpacing {
    fn default() -> Self {
        Self {
            xs: 4.0,
            sm: 8.0,
            md: 12.0,
            lg: 16.0,
            xl: 20.0,
            sidebar_pad_x: 10,
            sidebar_pad_y: 10,
            toolbar_pad_x: 12,
            toolbar_pad_y: 6,
            content_pad: 8,
            grid_gap: 8.0,
            grid_pad_left: 16.0,
            grid_pad_top: 16.0,
            grid_icon_name_gap: 6.0,
            status_pad_x: 12,
        }
    }
}

impl Default for ThemeRadius {
    fn default() -> Self {
        Self {
            sm: 4.0,
            md: 7.0,
            lg: 10.0,
            xl: 12.0,
        }
    }
}

impl Default for ThemeSizes {
    fn default() -> Self {
        Self {
            sidebar_default_width: 224.0,
            sidebar_row_height: 30.0,
            toolbar_height: 28.0,
            status_bar_height: 28.0,
            table_header_height: 32.0,
            row_icon_size: 16.0,
            grid_tile_width: 112.0,
            grid_tile_height: 100.0,
            grid_icon_size: 44.0,
            font_body: 13.0,
            font_secondary: 12.0,
            font_meta: 12.0,
            font_heading: 15.0,
        }
    }
}

impl Theme {
    pub fn dark_matte() -> Self {
        Self {
            name: "Midnight Matte".to_string(),
            is_light: false,
            colors: ThemeColors {
                bg_window: [10, 10, 11],
                bg_sidebar: [15, 15, 17],
                bg_toolbar: [12, 12, 14],
                bg_panel: [18, 18, 20],
                bg_card: [25, 25, 28],
                bg_raised: [34, 34, 38],
                bg_header: [20, 20, 23],
                bg_hover_alpha: 16,
                bg_row_alt_alpha: 5,
                border_alpha: 18,
                border_strong_alpha: 32,
                text_primary: [242, 242, 244],
                text_secondary: [184, 184, 194],
                text_muted: [142, 142, 154],
                folder_color: [228, 186, 94],
                folder_back_color: [188, 146, 62],
                file_color: [198, 202, 212],
                file_fold_color: [146, 150, 162],
                accent_text_doc: [110, 172, 232],
                accent_log: [158, 164, 178],
                accent_exe: [142, 132, 224],
                accent_image: [88, 196, 148],
                accent_archive: [216, 144, 86],
                accent_code: [98, 184, 214],
                accent_pdf: [222, 92, 96],
                accent_media: [204, 118, 168],
                danger: [229, 78, 84],
                danger_muted: [204, 96, 102],
                success: [72, 192, 132],
                warning: [224, 172, 74],
                scrim_alpha: 165,
            },
            spacing: ThemeSpacing::default(),
            radius: ThemeRadius::default(),
            sizes: ThemeSizes::default(),
        }
    }

    pub fn dark_obsidian() -> Self {
        let mut t = Self::dark_matte();
        t.name = "Obsidian".to_string();
        t.colors.bg_window = [5, 5, 5];
        t.colors.bg_sidebar = [10, 10, 11];
        t.colors.bg_toolbar = [7, 7, 8];
        t.colors.bg_panel = [12, 12, 14];
        t.colors.bg_card = [20, 20, 23];
        t.colors.bg_raised = [30, 30, 34];
        t.colors.bg_header = [15, 15, 17];
        t.colors.folder_color = [232, 192, 104];
        t
    }

    pub fn dark_slate() -> Self {
        let mut t = Self::dark_matte();
        t.name = "Slate".to_string();
        t.colors.bg_window = [24, 24, 27];
        t.colors.bg_sidebar = [29, 29, 33];
        t.colors.bg_toolbar = [26, 26, 30];
        t.colors.bg_panel = [32, 32, 36];
        t.colors.bg_card = [40, 40, 46];
        t.colors.bg_raised = [50, 50, 58];
        t.colors.bg_header = [35, 35, 40];
        t
    }

    pub fn light() -> Self {
        Self {
            name: "Clean Light".to_string(),
            is_light: true,
            colors: ThemeColors {
                bg_window: [244, 245, 247],
                bg_sidebar: [236, 238, 242],
                bg_toolbar: [248, 249, 251],
                bg_panel: [255, 255, 255],
                bg_card: [245, 246, 249],
                bg_raised: [232, 235, 240],
                bg_header: [250, 251, 252],
                bg_hover_alpha: 12,
                bg_row_alt_alpha: 5,
                border_alpha: 18,
                border_strong_alpha: 36,
                text_primary: [22, 24, 28],
                text_secondary: [68, 74, 86],
                text_muted: [96, 104, 118],
                folder_color: [218, 162, 48],
                folder_back_color: [184, 132, 32],
                file_color: [226, 230, 238],
                file_fold_color: [176, 182, 194],
                accent_text_doc: [54, 118, 194],
                accent_log: [108, 114, 128],
                accent_exe: [102, 86, 192],
                accent_image: [32, 152, 102],
                accent_archive: [188, 112, 42],
                accent_code: [36, 134, 166],
                accent_pdf: [198, 56, 62],
                accent_media: [168, 72, 128],
                danger: [210, 44, 52],
                danger_muted: [186, 74, 80],
                success: [22, 148, 72],
                warning: [192, 118, 12],
                scrim_alpha: 80,
            },
            spacing: ThemeSpacing::default(),
            radius: ThemeRadius::default(),
            sizes: ThemeSizes::default(),
        }
    }

    pub fn from_preset(preset: ThemePreset) -> Self {
        match preset {
            ThemePreset::MidnightMica => Self::dark_matte(),
            ThemePreset::Obsidian => Self::dark_obsidian(),
            ThemePreset::SlateFrost => Self::dark_slate(),
            ThemePreset::CleanLight => Self::light(),
        }
    }

    pub fn config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("glidefiles").join("theme.toml"))
    }

    /// Loads `theme.toml` if present and valid; otherwise writes a default template
    /// if missing and returns the fallback built-in theme.
    pub fn load_or_default(fallback_preset: ThemePreset) -> Self {
        let Some(path) = Self::config_path() else {
            return Self::from_preset(fallback_preset);
        };
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(parsed) = toml::from_str::<Theme>(&raw) {
                return parsed.sanitized();
            }
            // Invalid TOML -> safely fall back to built-in default without crashing.
            return Self::from_preset(fallback_preset);
        }
        let default_theme = Self::from_preset(fallback_preset);
        default_theme.save();
        default_theme
    }

    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(encoded) = toml::to_string_pretty(self) {
            let tmp_path = path.with_extension("toml.tmp");
            if std::fs::write(&tmp_path, &encoded).is_ok() {
                if std::fs::rename(&tmp_path, &path).is_err() {
                    let _ = std::fs::write(&path, &encoded);
                    let _ = std::fs::remove_file(&tmp_path);
                }
            }
        }
    }

    /// Clamps numeric fields to safe usable ranges (e.g. minimum 12px secondary text).
    fn sanitized(mut self) -> Self {
        self.sizes.font_body = self.sizes.font_body.clamp(12.0, 20.0);
        self.sizes.font_secondary = self.sizes.font_secondary.clamp(12.0, 18.0);
        self.sizes.font_meta = self.sizes.font_meta.clamp(12.0, 16.0);
        self.sizes.font_heading = self.sizes.font_heading.clamp(13.0, 24.0);
        self.sizes.grid_tile_width = self.sizes.grid_tile_width.clamp(96.0, 200.0);
        self.sizes.grid_tile_height = self.sizes.grid_tile_height.clamp(88.0, 180.0);
        self.sizes.grid_icon_size = self.sizes.grid_icon_size.clamp(24.0, 64.0);
        self.sizes.row_icon_size = self.sizes.row_icon_size.clamp(12.0, 24.0);
        self.sizes.table_header_height = self.sizes.table_header_height.clamp(26.0, 44.0);
        self.spacing.xs = self.spacing.xs.clamp(0.0, 16.0);
        self.spacing.sm = self.spacing.sm.clamp(2.0, 24.0);
        self.spacing.md = self.spacing.md.clamp(4.0, 32.0);
        self.spacing.lg = self.spacing.lg.clamp(6.0, 40.0);
        self.spacing.xl = self.spacing.xl.clamp(8.0, 48.0);
        self.spacing.grid_gap = self.spacing.grid_gap.clamp(0.0, 28.0);
        self.spacing.grid_pad_left = self.spacing.grid_pad_left.clamp(0.0, 48.0);
        self.spacing.grid_pad_top = self.spacing.grid_pad_top.clamp(0.0, 48.0);
        self.spacing.grid_icon_name_gap = self.spacing.grid_icon_name_gap.clamp(2.0, 16.0);
        self.spacing.sidebar_pad_x = self.spacing.sidebar_pad_x.clamp(0, 32);
        self.spacing.sidebar_pad_y = self.spacing.sidebar_pad_y.clamp(0, 32);
        self.spacing.toolbar_pad_x = self.spacing.toolbar_pad_x.clamp(0, 32);
        self.spacing.toolbar_pad_y = self.spacing.toolbar_pad_y.clamp(0, 24);
        self.spacing.status_pad_x = self.spacing.status_pad_x.clamp(0, 32);
        self.radius.sm = self.radius.sm.clamp(0.0, 16.0);
        self.radius.md = self.radius.md.clamp(0.0, 16.0);
        self.radius.lg = self.radius.lg.clamp(0.0, 20.0);
        self.radius.xl = self.radius.xl.clamp(0.0, 24.0);
        self
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg_window: Color32,
    pub bg_sidebar: Color32,
    pub bg_toolbar: Color32,
    pub bg_panel: Color32,
    pub bg_card: Color32,
    pub bg_raised: Color32,
    pub bg_header: Color32,
    pub bg_hover: Color32,
    pub bg_row_alt: Color32,
    pub bg_selected: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub accent_soft: Color32,
    pub folder_tint: Color32,
    pub folder_back_tint: Color32,
    pub file_tint: Color32,
    pub file_fold_tint: Color32,
    pub accent_text_doc: Color32,
    pub accent_log: Color32,
    pub accent_exe: Color32,
    pub accent_image: Color32,
    pub accent_archive: Color32,
    pub accent_code: Color32,
    pub accent_pdf: Color32,
    pub accent_media: Color32,
    pub danger: Color32,
    pub danger_muted: Color32,
    pub success: Color32,
    #[allow(dead_code)]
    pub warning: Color32,
    pub scrim: Color32,
    pub is_light: bool,
}

impl Palette {
    pub fn from_theme_and_config(theme: &Theme, cfg: &AppConfig) -> Self {
        let [ar, ag, ab] = cfg.accent_rgb;
        let raw_accent = Color32::from_rgb(ar, ag, ab);
        let accent = if theme.is_light {
            darken_if_needed(raw_accent)
        } else {
            raw_accent
        };
        let on_accent = contrast_text_on(accent);

        let c = &theme.colors;
        let rgb = |v: [u8; 3]| Color32::from_rgb(v[0], v[1], v[2]);
        let tint = if theme.is_light { 17 } else { 255 };
        let tint_b = if theme.is_light { 24 } else { 255 };
        let tint_c = if theme.is_light { 39 } else { 255 };

        Self {
            bg_window: rgb(c.bg_window),
            bg_sidebar: rgb(c.bg_sidebar),
            bg_toolbar: rgb(c.bg_toolbar),
            bg_panel: rgb(c.bg_panel),
            bg_card: rgb(c.bg_card),
            bg_raised: rgb(c.bg_raised),
            bg_header: rgb(c.bg_header),
            bg_hover: Color32::from_rgba_unmultiplied(tint, tint_b, tint_c, c.bg_hover_alpha),
            bg_row_alt: Color32::from_rgba_unmultiplied(tint, tint_b, tint_c, c.bg_row_alt_alpha),
            bg_selected: Color32::from_rgba_unmultiplied(
                ar,
                ag,
                ab,
                if theme.is_light { 34 } else { 38 },
            ),
            border: Color32::from_rgba_unmultiplied(tint, tint_b, tint_c, c.border_alpha),
            border_strong: Color32::from_rgba_unmultiplied(
                tint,
                tint_b,
                tint_c,
                c.border_strong_alpha,
            ),
            text_primary: rgb(c.text_primary),
            text_secondary: rgb(c.text_secondary),
            text_muted: rgb(c.text_muted),
            accent,
            on_accent,
            accent_soft: Color32::from_rgba_unmultiplied(
                ar,
                ag,
                ab,
                if theme.is_light { 26 } else { 28 },
            ),
            folder_tint: rgb(c.folder_color),
            folder_back_tint: rgb(c.folder_back_color),
            file_tint: rgb(c.file_color),
            file_fold_tint: rgb(c.file_fold_color),
            accent_text_doc: rgb(c.accent_text_doc),
            accent_log: rgb(c.accent_log),
            accent_exe: rgb(c.accent_exe),
            accent_image: rgb(c.accent_image),
            accent_archive: rgb(c.accent_archive),
            accent_code: rgb(c.accent_code),
            accent_pdf: rgb(c.accent_pdf),
            accent_media: rgb(c.accent_media),
            danger: rgb(c.danger),
            danger_muted: rgb(c.danger_muted),
            success: rgb(c.success),
            warning: rgb(c.warning),
            scrim: Color32::from_rgba_unmultiplied(0, 0, 0, c.scrim_alpha),
            is_light: theme.is_light,
        }
    }

    pub fn preview_swatches(preset: ThemePreset) -> (Color32, Color32, Color32, Color32) {
        let t = Theme::from_preset(preset);
        let rgb = |v: [u8; 3]| Color32::from_rgb(v[0], v[1], v[2]);
        (
            rgb(t.colors.bg_window),
            rgb(t.colors.bg_sidebar),
            rgb(t.colors.bg_card),
            rgb(t.colors.text_primary),
        )
    }
}

fn contrast_text_on(bg: Color32) -> Color32 {
    if relative_luminance(bg) > 0.36 {
        Color32::from_rgb(15, 17, 22)
    } else {
        Color32::from_rgb(248, 250, 252)
    }
}

fn darken_if_needed(c: Color32) -> Color32 {
    if relative_luminance(c) > 0.32 {
        let f = 0.78;
        Color32::from_rgb(
            (c.r() as f32 * f) as u8,
            (c.g() as f32 * f) as u8,
            (c.b() as f32 * f) as u8,
        )
    } else {
        c
    }
}

fn relative_luminance(c: Color32) -> f32 {
    let ch = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

pub fn apply_theme(ctx: &egui::Context, theme: &Theme, cfg: &AppConfig) -> Palette {
    let p = Palette::from_theme_and_config(theme, cfg);
    let mut visuals = if p.is_light {
        Visuals::light()
    } else {
        Visuals::dark()
    };

    let rad = CornerRadius::same(cfg.corner_radius.round().clamp(4.0, 14.0) as u8);
    let rad_sm = CornerRadius::same((cfg.corner_radius - 2.0).round().clamp(4.0, 10.0) as u8);

    visuals.window_fill = p.bg_toolbar;
    visuals.panel_fill = p.bg_panel;
    visuals.extreme_bg_color = p.bg_window;
    visuals.faint_bg_color = p.bg_card;
    visuals.window_corner_radius = rad;
    visuals.menu_corner_radius = rad_sm;
    visuals.window_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 12],
        blur: 32,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, if p.is_light { 36 } else { 110 }),
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, if p.is_light { 28 } else { 90 }),
    };
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);

    visuals.widgets.noninteractive.bg_fill = p.bg_panel;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = rad_sm;

    visuals.widgets.inactive.bg_fill = p.bg_card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = rad_sm;

    visuals.widgets.hovered.bg_fill = p.bg_raised;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.corner_radius = rad_sm;

    visuals.widgets.active.bg_fill = p.bg_hover;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.active.corner_radius = rad_sm;

    visuals.widgets.open.bg_fill = p.bg_raised;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.open.corner_radius = rad_sm;

    visuals.slider_trailing_fill = true;

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(theme.spacing.sm, theme.spacing.xs);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.window_margin = Margin::same(theme.spacing.lg as i8);
    style.spacing.scroll = egui::style::ScrollStyle::floating();
    style.interaction.tooltip_delay = 0.35;
    style.animation_time = 0.14;

    let scale = cfg.font_scale.clamp(0.85, 1.35);
    style.text_styles = egui::Style::default()
        .text_styles
        .into_iter()
        .map(|(k, mut v)| {
            v.size = (v.size * scale).max(12.0);
            (k, v)
        })
        .collect();
    ctx.set_style(style);

    p
}

/// Installs crisp native system fonts when available (Segoe UI / Consolas on Windows,
/// SF / Menlo on macOS) so text renders sharp instead of egui's default fallback.
pub fn install_system_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let ui_candidates = [
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\seguisb.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/System/Library/Fonts/SFNS.ttf",
    ];
    for path in ui_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("system_ui".to_owned(), egui::FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "system_ui".to_owned());
            break;
        }
    }

    let mono_candidates = [
        "C:\\Windows\\Fonts\\consola.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/System/Library/Fonts/Menlo.ttc",
    ];
    for path in mono_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("system_mono".to_owned(), egui::FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .insert(0, "system_mono".to_owned());
            break;
        }
    }

    ctx.set_fonts(fonts);
}

/// Restrained, desaturated accents calibrated for matte black and clean light surfaces.
pub const ACCENT_SWATCHES: [(&str, [u8; 3]); 6] = [
    ("Silver", [212, 212, 218]),
    ("Cobalt", [92, 156, 245]),
    ("Teal", [62, 184, 178]),
    ("Sage", [76, 186, 132]),
    ("Amber", [224, 164, 68]),
    ("Rose", [228, 102, 114]),
];
