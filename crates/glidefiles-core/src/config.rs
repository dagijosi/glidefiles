use crate::model::{DateFormat, SizeUnits};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeGroup {
    Focus,
    Soft,
    Color,
    Light,
    HighContrast,
}

impl ThemeGroup {
    pub const ALL: [ThemeGroup; 5] = [
        ThemeGroup::Focus,
        ThemeGroup::Soft,
        ThemeGroup::Color,
        ThemeGroup::Light,
        ThemeGroup::HighContrast,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            ThemeGroup::Focus => "Focus",
            ThemeGroup::Soft => "Soft",
            ThemeGroup::Color => "Color",
            ThemeGroup::Light => "Light",
            ThemeGroup::HighContrast => "High contrast",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeSpec {
    pub preset: ThemePreset,
    pub id: &'static str,
    pub name: &'static str,
    pub group: ThemeGroup,
    pub bg: [u8; 3],
    pub panel: [u8; 3],
    pub text: [u8; 3],
    pub muted: [u8; 3],
    pub accent: [u8; 3],
}

impl ThemeSpec {
    pub const fn is_light(self) -> bool {
        matches!(self.preset,
            ThemePreset::CatppuccinLatte
                | ThemePreset::SolarizedLight
                | ThemePreset::Clean
                | ThemePreset::PaperWarm
                | ThemePreset::Mint
                | ThemePreset::HighContrastLight
        )
    }

    /// Subtle paired folder icon colors (front, back) for each theme.
    pub const fn folder_colors(self) -> ([u8; 3], [u8; 3]) {
        match self.preset {
            // Gold #E4B95B
            ThemePreset::Obsidian
            | ThemePreset::Gruvbox
            | ThemePreset::Ember
            | ThemePreset::SolarizedLight
            | ThemePreset::PaperWarm
            | ThemePreset::HighContrastDark => ([0xE4, 0xB9, 0x5B], [0xBC, 0x92, 0x3E]),
            // Cobalt #6B9FF0
            ThemePreset::ObsidianBlue
            | ThemePreset::Graphite
            | ThemePreset::Nord
            | ThemePreset::TokyoNight
            | ThemePreset::OneDark
            | ThemePreset::Clean
            | ThemePreset::HighContrastLight => ([0x6B, 0x9F, 0xF0], [0x44, 0x74, 0xBE]),
            // Sage #6CC497
            ThemePreset::OledInk | ThemePreset::Forest | ThemePreset::Mint => {
                ([0x6C, 0xC4, 0x97], [0x46, 0x92, 0x6C])
            }
            // Rose #E4838F
            ThemePreset::RosePine
            | ThemePreset::Dracula
            | ThemePreset::CatppuccinMocha
            | ThemePreset::CatppuccinLatte => ([0xE4, 0x83, 0x8F], [0xB4, 0x58, 0x64]),
        }
    }
}

pub const THEME_LIST: [ThemeSpec; 20] = [
    ThemeSpec { preset: ThemePreset::Obsidian, id: "obsidian", name: "Obsidian", group: ThemeGroup::Focus, bg: [0x05, 0x05, 0x06], panel: [0x15, 0x15, 0x18], text: [0xed, 0xed, 0xf0], muted: [0x96, 0x96, 0x9f], accent: [0xd4, 0xd4, 0xd8] },
    ThemeSpec { preset: ThemePreset::ObsidianBlue, id: "obsidian-blue", name: "Obsidian Blue", group: ThemeGroup::Focus, bg: [0x08, 0x09, 0x0b], panel: [0x13, 0x16, 0x1b], text: [0xe8, 0xeb, 0xf0], muted: [0x90, 0x97, 0xa3], accent: [0x6f, 0x9d, 0xe6] },
    ThemeSpec { preset: ThemePreset::OledInk, id: "oled-ink", name: "OLED Ink", group: ThemeGroup::Focus, bg: [0x00, 0x00, 0x00], panel: [0x0e, 0x0e, 0x0f], text: [0xe0, 0xe0, 0xe3], muted: [0x94, 0x94, 0x99], accent: [0x6e, 0xc4, 0x9c] },
    ThemeSpec { preset: ThemePreset::Graphite, id: "graphite", name: "Graphite", group: ThemeGroup::Focus, bg: [0x1a, 0x1b, 0x1d], panel: [0x25, 0x26, 0x29], text: [0xe8, 0xe8, 0xea], muted: [0x9d, 0x9f, 0xa5], accent: [0x8d, 0xa8, 0xd6] },
    ThemeSpec { preset: ThemePreset::Nord, id: "nord", name: "Nord", group: ThemeGroup::Soft, bg: [0x1d, 0x20, 0x26], panel: [0x27, 0x2b, 0x33], text: [0xe6, 0xe9, 0xef], muted: [0x9a, 0xa3, 0xb2], accent: [0x82, 0xb4, 0xc4] },
    ThemeSpec { preset: ThemePreset::RosePine, id: "rose-pine", name: "Rose Pine", group: ThemeGroup::Soft, bg: [0x17, 0x16, 0x1c], panel: [0x22, 0x21, 0x2a], text: [0xe2, 0xe0, 0xe8], muted: [0x9b, 0x98, 0xa8], accent: [0xcf, 0xa6, 0xa9] },
    ThemeSpec { preset: ThemePreset::Gruvbox, id: "gruvbox", name: "Gruvbox", group: ThemeGroup::Soft, bg: [0x1b, 0x1b, 0x19], panel: [0x26, 0x25, 0x22], text: [0xe6, 0xdf, 0xd0], muted: [0xa3, 0x9b, 0x8d], accent: [0xcf, 0xa9, 0x55] },
    ThemeSpec { preset: ThemePreset::Forest, id: "forest", name: "Forest", group: ThemeGroup::Soft, bg: [0x11, 0x15, 0x13], panel: [0x1b, 0x21, 0x1e], text: [0xe0, 0xe6, 0xe2], muted: [0x8e, 0x9c, 0x93], accent: [0x7c, 0xb4, 0x86] },
    ThemeSpec { preset: ThemePreset::TokyoNight, id: "tokyo-night", name: "Tokyo Night", group: ThemeGroup::Color, bg: [0x13, 0x14, 0x1a], panel: [0x1c, 0x1e, 0x26], text: [0xd6, 0xdc, 0xf0], muted: [0x8f, 0x96, 0xad], accent: [0x7b, 0x9a, 0xe0] },
    ThemeSpec { preset: ThemePreset::Dracula, id: "dracula", name: "Dracula", group: ThemeGroup::Color, bg: [0x18, 0x18, 0x1e], panel: [0x23, 0x23, 0x2c], text: [0xeb, 0xea, 0xf0], muted: [0x9a, 0x9c, 0xad], accent: [0xa9, 0x92, 0xd6] },
    ThemeSpec { preset: ThemePreset::Ember, id: "ember", name: "Ember", group: ThemeGroup::Color, bg: [0x15, 0x13, 0x12], panel: [0x20, 0x1c, 0x1a], text: [0xec, 0xe6, 0xe2], muted: [0xa2, 0x97, 0x90], accent: [0xd4, 0x8e, 0x68] },
    ThemeSpec { preset: ThemePreset::CatppuccinMocha, id: "catppuccin-mocha", name: "Catppuccin Mocha", group: ThemeGroup::Color, bg: [0x18, 0x18, 0x1f], panel: [0x23, 0x23, 0x2d], text: [0xd8, 0xdc, 0xeb], muted: [0x9a, 0x9e, 0xb2], accent: [0xb0, 0x9a, 0xd6] },
    ThemeSpec { preset: ThemePreset::OneDark, id: "one-dark", name: "One Dark", group: ThemeGroup::Color, bg: [0x1c, 0x1e, 0x22], panel: [0x25, 0x28, 0x2e], text: [0xdc, 0xdf, 0xe6], muted: [0x9a, 0xa0, 0xac], accent: [0x6e, 0xa5, 0xd8] },
    ThemeSpec { preset: ThemePreset::CatppuccinLatte, id: "catppuccin-latte", name: "Catppuccin Latte", group: ThemeGroup::Light, bg: [0xf8, 0xf9, 0xfb], panel: [0xef, 0xf1, 0xf5], text: [0x2b, 0x2e, 0x3d], muted: [0x5c, 0x61, 0x75], accent: [0x6c, 0x46, 0xd4] },
    ThemeSpec { preset: ThemePreset::SolarizedLight, id: "solarized-light", name: "Solarized Light", group: ThemeGroup::Light, bg: [0xfc, 0xfb, 0xf7], panel: [0xf2, 0xef, 0xe7], text: [0x1d, 0x2f, 0x36], muted: [0x55, 0x67, 0x6e], accent: [0x1d, 0x6b, 0x99] },
    ThemeSpec { preset: ThemePreset::Clean, id: "clean", name: "Clean", group: ThemeGroup::Light, bg: [0xff, 0xff, 0xff], panel: [0xf4, 0xf5, 0xf7], text: [0x14, 0x15, 0x1a], muted: [0x59, 0x5d, 0x68], accent: [0x25, 0x63, 0xeb] },
    ThemeSpec { preset: ThemePreset::PaperWarm, id: "paper-warm", name: "Paper Warm", group: ThemeGroup::Light, bg: [0xfb, 0xf9, 0xf5], panel: [0xf1, 0xed, 0xe6], text: [0x25, 0x22, 0x1e], muted: [0x62, 0x5b, 0x52], accent: [0x96, 0x54, 0x33] },
    ThemeSpec { preset: ThemePreset::Mint, id: "mint", name: "Mint", group: ThemeGroup::Light, bg: [0xf8, 0xfb, 0xfa], panel: [0xed, 0xf3, 0xf0], text: [0x18, 0x25, 0x20], muted: [0x50, 0x63, 0x5b], accent: [0x1b, 0x72, 0x58] },
    ThemeSpec { preset: ThemePreset::HighContrastDark, id: "high-contrast-dark", name: "High Contrast Dark", group: ThemeGroup::HighContrast, bg: [0x00, 0x00, 0x00], panel: [0x14, 0x14, 0x14], text: [0xff, 0xff, 0xff], muted: [0xd0, 0xd0, 0xd0], accent: [0xff, 0xd4, 0x00] },
    ThemeSpec { preset: ThemePreset::HighContrastLight, id: "high-contrast-light", name: "High Contrast Light", group: ThemeGroup::HighContrast, bg: [0xff, 0xff, 0xff], panel: [0xeb, 0xeb, 0xed], text: [0x00, 0x00, 0x00], muted: [0x2d, 0x2d, 0x2d], accent: [0x00, 0x33, 0xcc] },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemePreset {
    #[default]
    Obsidian,
    ObsidianBlue,
    OledInk,
    Graphite,
    Nord,
    RosePine,
    Gruvbox,
    Forest,
    TokyoNight,
    Dracula,
    Ember,
    CatppuccinMocha,
    OneDark,
    CatppuccinLatte,
    SolarizedLight,
    Clean,
    PaperWarm,
    Mint,
    HighContrastDark,
    HighContrastLight,
}

impl ThemePreset {
    pub const ALL: [ThemePreset; 20] = [
        ThemePreset::Obsidian,
        ThemePreset::ObsidianBlue,
        ThemePreset::OledInk,
        ThemePreset::Graphite,
        ThemePreset::Nord,
        ThemePreset::RosePine,
        ThemePreset::Gruvbox,
        ThemePreset::Forest,
        ThemePreset::TokyoNight,
        ThemePreset::Dracula,
        ThemePreset::Ember,
        ThemePreset::CatppuccinMocha,
        ThemePreset::OneDark,
        ThemePreset::CatppuccinLatte,
        ThemePreset::SolarizedLight,
        ThemePreset::Clean,
        ThemePreset::PaperWarm,
        ThemePreset::Mint,
        ThemePreset::HighContrastDark,
        ThemePreset::HighContrastLight,
    ];

    pub fn spec(self) -> ThemeSpec {
        THEME_LIST
            .iter()
            .copied()
            .find(|t| t.preset == self)
            .unwrap_or(THEME_LIST[0])
    }

    pub fn id(self) -> &'static str {
        self.spec().id
    }

    pub fn from_id(id: &str) -> Self {
        THEME_LIST
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.preset)
            .unwrap_or(ThemePreset::Obsidian)
    }

    pub fn label(self) -> &'static str {
        self.spec().name
    }

    pub fn is_light(self) -> bool {
        self.spec().is_light()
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
            theme: ThemePreset::Obsidian,
            accent_rgb: [212, 212, 216],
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
