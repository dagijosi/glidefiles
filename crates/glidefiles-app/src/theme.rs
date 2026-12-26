use egui::{Color32, CornerRadius, Margin, Stroke, Visuals};
use glidefiles_core::{AppConfig, EntryKind, FileEntry, ThemePreset};

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg_window: Color32,
    pub bg_sidebar: Color32,
    pub bg_toolbar: Color32,
    pub bg_panel: Color32,
    pub bg_card: Color32,
    pub bg_hover: Color32,
    pub bg_selected: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub danger: Color32,
    pub success: Color32,
    #[allow(dead_code)]
    pub warning: Color32,
    pub is_light: bool,
}

impl Palette {
    pub fn from_config(cfg: &AppConfig) -> Self {
        let [r, g, b] = cfg.accent_rgb;
        let accent = Color32::from_rgb(r, g, b);

        match cfg.theme {
            ThemePreset::MidnightMica => Self {
                bg_window: Color32::from_rgb(17, 20, 27),
                bg_sidebar: Color32::from_rgb(22, 26, 35),
                bg_toolbar: Color32::from_rgb(24, 29, 39),
                bg_panel: Color32::from_rgb(19, 23, 31),
                bg_card: Color32::from_rgb(29, 35, 47),
                bg_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 16),
                bg_selected: Color32::from_rgba_unmultiplied(r, g, b, 52),
                border: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                text_primary: Color32::from_rgb(236, 240, 248),
                text_secondary: Color32::from_rgb(172, 181, 198),
                text_muted: Color32::from_rgb(115, 126, 146),
                accent,
                accent_soft: Color32::from_rgba_unmultiplied(r, g, b, 34),
                danger: Color32::from_rgb(242, 95, 108),
                success: Color32::from_rgb(82, 214, 138),
                warning: Color32::from_rgb(255, 190, 82),
                is_light: false,
            },
            ThemePreset::Obsidian => Self {
                bg_window: Color32::from_rgb(10, 11, 14),
                bg_sidebar: Color32::from_rgb(14, 16, 20),
                bg_toolbar: Color32::from_rgb(16, 18, 23),
                bg_panel: Color32::from_rgb(11, 12, 16),
                bg_card: Color32::from_rgb(22, 25, 31),
                bg_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                bg_selected: Color32::from_rgba_unmultiplied(r, g, b, 56),
                border: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                text_primary: Color32::from_rgb(242, 244, 248),
                text_secondary: Color32::from_rgb(165, 173, 188),
                text_muted: Color32::from_rgb(105, 114, 130),
                accent,
                accent_soft: Color32::from_rgba_unmultiplied(r, g, b, 36),
                danger: Color32::from_rgb(248, 102, 115),
                success: Color32::from_rgb(90, 222, 145),
                warning: Color32::from_rgb(255, 196, 88),
                is_light: false,
            },
            ThemePreset::SlateFrost => Self {
                bg_window: Color32::from_rgb(30, 35, 44),
                bg_sidebar: Color32::from_rgb(36, 42, 53),
                bg_toolbar: Color32::from_rgb(39, 46, 58),
                bg_panel: Color32::from_rgb(32, 38, 48),
                bg_card: Color32::from_rgb(46, 54, 68),
                bg_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                bg_selected: Color32::from_rgba_unmultiplied(r, g, b, 58),
                border: Color32::from_rgba_unmultiplied(255, 255, 255, 26),
                text_primary: Color32::from_rgb(242, 246, 252),
                text_secondary: Color32::from_rgb(186, 196, 212),
                text_muted: Color32::from_rgb(130, 142, 162),
                accent,
                accent_soft: Color32::from_rgba_unmultiplied(r, g, b, 38),
                danger: Color32::from_rgb(245, 104, 116),
                success: Color32::from_rgb(94, 222, 148),
                warning: Color32::from_rgb(255, 198, 92),
                is_light: false,
            },
            ThemePreset::CleanLight => Self {
                bg_window: Color32::from_rgb(244, 246, 250),
                bg_sidebar: Color32::from_rgb(235, 239, 246),
                bg_toolbar: Color32::from_rgb(250, 251, 254),
                bg_panel: Color32::from_rgb(255, 255, 255),
                bg_card: Color32::from_rgb(248, 250, 253),
                bg_hover: Color32::from_rgba_unmultiplied(15, 23, 42, 12),
                bg_selected: Color32::from_rgba_unmultiplied(r, g, b, 42),
                border: Color32::from_rgba_unmultiplied(15, 23, 42, 22),
                text_primary: Color32::from_rgb(24, 30, 42),
                text_secondary: Color32::from_rgb(76, 88, 108),
                text_muted: Color32::from_rgb(122, 134, 154),
                accent,
                accent_soft: Color32::from_rgba_unmultiplied(r, g, b, 26),
                danger: Color32::from_rgb(214, 58, 72),
                success: Color32::from_rgb(28, 156, 88),
                warning: Color32::from_rgb(212, 136, 18),
                is_light: true,
            },
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, cfg: &AppConfig) -> Palette {
    let p = Palette::from_config(cfg);
    let mut visuals = if p.is_light {
        Visuals::light()
    } else {
        Visuals::dark()
    };

    let rad = CornerRadius::same(cfg.corner_radius.round().clamp(2.0, 16.0) as u8);
    let rad_sm = CornerRadius::same((cfg.corner_radius * 0.7).round().clamp(2.0, 12.0) as u8);

    visuals.window_fill = p.bg_toolbar;
    visuals.panel_fill = p.bg_panel;
    visuals.extreme_bg_color = p.bg_window;
    visuals.faint_bg_color = p.bg_card;
    visuals.window_corner_radius = rad;
    visuals.menu_corner_radius = rad_sm;
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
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

    visuals.widgets.hovered.bg_fill = p.bg_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.corner_radius = rad_sm;

    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.active.corner_radius = rad_sm;

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(6.0, 4.0);
    style.spacing.button_padding = egui::vec2(8.0, 5.0);
    style.spacing.window_margin = Margin::same(12);
    style.text_styles = egui::Style::default()
        .text_styles
        .into_iter()
        .map(|(k, mut v)| {
            v.size = (v.size * cfg.font_scale.clamp(0.85, 1.35)).max(10.0);
            (k, v)
        })
        .collect();
    ctx.set_style(style);

    p
}

pub fn entry_icon_and_color(entry: &FileEntry, palette: &Palette) -> (&'static str, Color32) {
    match entry.kind {
        EntryKind::Directory => ("📁", Color32::from_rgb(245, 198, 92)),
        EntryKind::Symlink => ("🔗", palette.accent),
        EntryKind::Archive => ("🗜", Color32::from_rgb(198, 138, 255)),
        EntryKind::File => match entry.extension.to_ascii_lowercase().as_str() {
            "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "c" | "cpp" | "h" | "go" | "java"
            | "cs" | "toml" | "yaml" | "yml" | "json" | "html" | "css" | "sql" | "sh" | "ps1" => {
                ("📜", Color32::from_rgb(110, 200, 255))
            }
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "svg" => {
                ("🖼", Color32::from_rgb(110, 224, 165))
            }
            "mp4" | "mkv" | "mov" | "avi" | "webm" => ("🎬", Color32::from_rgb(255, 130, 165)),
            "mp3" | "wav" | "flac" | "ogg" | "aac" | "m4a" => {
                ("🎵", Color32::from_rgb(255, 165, 100))
            }
            "pdf" => ("📕", Color32::from_rgb(248, 108, 108)),
            "md" | "txt" | "log" | "csv" => ("📝", palette.text_secondary),
            "exe" | "msi" | "bat" | "appimage" => ("⚙", Color32::from_rgb(138, 180, 255)),
            _ => ("📄", palette.text_secondary),
        },
    }
}

pub const ACCENT_SWATCHES: [(&str, [u8; 3]); 6] = [
    ("Sky", [76, 175, 255]),
    ("Violet", [162, 118, 255]),
    ("Emerald", [72, 205, 140]),
    ("Amber", [255, 180, 72]),
    ("Coral", [255, 108, 128]),
    ("Teal", [64, 210, 205]),
];
