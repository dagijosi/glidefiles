use crate::model::{DateFormat, SizeUnits};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DensityPreset {
    Compact,
    #[default]
    Comfortable,
    Spacious,
}

impl DensityPreset {
    pub const ALL: [DensityPreset; 3] = [
        DensityPreset::Compact,
        DensityPreset::Comfortable,
        DensityPreset::Spacious,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DensityPreset::Compact => "Compact",
            DensityPreset::Comfortable => "Comfortable",
            DensityPreset::Spacious => "Spacious",
        }
    }

    pub fn metrics(self) -> (f32, f32, f32) {
        // (row_height, font_scale, corner_radius)
        match self {
            DensityPreset::Compact => (28.0, 0.94, 6.0),
            DensityPreset::Comfortable => (32.0, 1.0, 8.0),
            DensityPreset::Spacious => (38.0, 1.08, 10.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum StartupBehavior {
    #[default]
    Home,
    RestoreSession,
    Custom,
}

impl StartupBehavior {
    pub const ALL: [StartupBehavior; 3] = [
        StartupBehavior::Home,
        StartupBehavior::RestoreSession,
        StartupBehavior::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            StartupBehavior::Home => "Home",
            StartupBehavior::RestoreSession => "Last session",
            StartupBehavior::Custom => "Custom folder",
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub theme: ThemePreset,
    /// Accent color as [R, G, B]. Defaults to calm silver.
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
    #[serde(default)]
    pub date_format: DateFormat,
    #[serde(default)]
    pub size_units: SizeUnits,
    #[serde(default)]
    pub density: DensityPreset,
    #[serde(default)]
    pub reduced_motion: bool,
    #[serde(default)]
    pub startup_behavior: StartupBehavior,
    #[serde(default)]
    pub startup_path: String,
    #[serde(default = "default_true")]
    pub show_quick_access: bool,
    #[serde(default = "default_true")]
    pub show_pinned: bool,
    #[serde(default = "default_true")]
    pub show_drives: bool,
    #[serde(default)]
    pub last_session_tabs: Vec<String>,
    #[serde(default)]
    pub recent_dirs: Vec<String>,
    /// Lightweight path -> tag name map wired to `tags`.
    #[serde(default)]
    pub file_tags: BTreeMap<String, String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemePreset::MidnightMica,
            accent_rgb: [212, 212, 218],
            corner_radius: 8.0,
            font_scale: 1.0,
            row_height: 32.0,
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
            date_format: DateFormat::Absolute,
            size_units: SizeUnits::Binary,
            density: DensityPreset::Comfortable,
            reduced_motion: false,
            startup_behavior: StartupBehavior::Home,
            startup_path: String::new(),
            show_quick_access: true,
            show_pinned: true,
            show_drives: true,
            last_session_tabs: Vec::new(),
            recent_dirs: Vec::new(),
            file_tags: BTreeMap::new(),
        }
    }
}

impl AppConfig {
    pub fn record_recent_dir(&mut self, path: &str) {
        self.recent_dirs.retain(|p| p != path);
        self.recent_dirs.insert(0, path.to_string());
        self.recent_dirs.truncate(12);
    }

    pub fn tag_color(&self, path: &str) -> Option<[u8; 3]> {
        let tag_name = self.file_tags.get(path)?;
        self.tags
            .iter()
            .find(|(n, _)| n == tag_name)
            .map(|(_, rgb)| *rgb)
    }

    pub fn toggle_file_tag(&mut self, path: &str, tag_name: &str) {
        match self.file_tags.get(path) {
            Some(existing) if existing == tag_name => {
                self.file_tags.remove(path);
            }
            _ => {
                self.file_tags.insert(path.to_string(), tag_name.to_string());
            }
        }
    }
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
            .map(Self::sanitized)
            .unwrap_or_default()
    }

    pub fn sanitized(mut self) -> Self {
        self.corner_radius = self.corner_radius.clamp(4.0, 14.0);
        self.font_scale = self.font_scale.clamp(0.85, 1.35);
        self.row_height = self.row_height.clamp(24.0, 48.0);
        self
    }

    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let tmp_path = path.with_extension("json.tmp");
            if std::fs::write(&tmp_path, &json).is_ok() {
                if std::fs::rename(&tmp_path, &path).is_err() {
                    let _ = std::fs::write(&path, &json);
                    let _ = std::fs::remove_file(&tmp_path);
                }
            }
        }
    }
}
