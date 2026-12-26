use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreset {
    MidnightMica,
    Obsidian,
    SlateFrost,
    CleanLight,
}

impl ThemePreset {
    pub const ALL: [ThemePreset; 4] = [
        ThemePreset::MidnightMica,
        ThemePreset::Obsidian,
        ThemePreset::SlateFrost,
        ThemePreset::CleanLight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemePreset::MidnightMica => "Midnight Mica",
            ThemePreset::Obsidian => "Obsidian Dark",
            ThemePreset::SlateFrost => "Slate Frost",
            ThemePreset::CleanLight => "Clean Light",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    Details,
    Grid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub theme: ThemePreset,
    /// Accent color as [R, G, B]. Defaults to Windows-inspired electric sky blue.
    pub accent_rgb: [u8; 3],
    pub corner_radius: f32,
    pub font_scale: f32,
    pub row_height: f32,
    pub show_hidden: bool,
    pub dual_pane: bool,
    pub show_preview_pane: bool,
    pub view_mode: ViewMode,
    pub bookmarks: Vec<String>,
    pub tags: Vec<(String, [u8; 3])>,
    pub confirm_delete: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemePreset::MidnightMica,
            accent_rgb: [76, 175, 255],
            corner_radius: 8.0,
            font_scale: 1.0,
            row_height: 28.0,
            show_hidden: false,
            dual_pane: false,
            show_preview_pane: false,
            view_mode: ViewMode::Details,
            bookmarks: Vec::new(),
            tags: vec![
                ("Work".to_string(), [76, 175, 255]),
                ("Personal".to_string(), [120, 220, 140]),
                ("Review".to_string(), [255, 185, 80]),
                ("Urgent".to_string(), [255, 105, 115]),
            ],
            confirm_delete: true,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("glidefiles").join("config.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}
