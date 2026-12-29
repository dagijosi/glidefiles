export type EntryKind = 'dir' | 'symlink' | 'archive' | 'file';
export type SortColumn = 'name' | 'size' | 'type' | 'modified';
export type SortDirection = 'asc' | 'desc';
export type ViewMode = 'grid' | 'list';
export type ThemeGroupId = 'Focus' | 'Soft' | 'Color' | 'Light' | 'High contrast';

export type ThemeId =
  | 'obsidian'
  | 'obsidian-blue'
  | 'oled-ink'
  | 'graphite'
  | 'nord'
  | 'rose-pine'
  | 'gruvbox'
  | 'forest'
  | 'tokyo-night'
  | 'dracula'
  | 'ember'
  | 'catppuccin-mocha'
  | 'one-dark'
  | 'catppuccin-latte'
  | 'solarized-light'
  | 'clean'
  | 'paper-warm'
  | 'mint'
  | 'high-contrast-dark'
  | 'high-contrast-light';

export type FolderTintId = 'gold' | 'silver' | 'cobalt' | 'sage' | 'rose';
export type FolderStyleKind = 'frosted' | 'graphite' | 'obsidian' | 'duotone' | 'monolith' | 'anodized';
export type ThemePatternKind = 'none' | 'dots' | 'grid' | 'grain';

export interface ThemeDef {
  id: ThemeId;
  name: string;
  group: ThemeGroupId;
  bg: string;
  panel: string;
  text: string;
  muted: string;
  accent: string;
  folderStyle: FolderStyleKind;
  folderTint: FolderTintId;
  pattern: ThemePatternKind;
}

export interface FileEntry {
  name: string;
  path: string;
  kind: EntryKind;
  size: number;
  modified_epoch_secs: number | null;
  extension: string;
  is_hidden: boolean;
  archive_root: string | null;
  archive_inner: string | null;
}

export interface DirResponse {
  entries: FileEntry[];
  elapsed_ms: number;
  path: string;
  archive_inner: string | null;
}

export interface BootstrapResponse {
  config: AppConfig;
  config_path: string | null;
  default_dir: string;
  has_startup_arg?: boolean;
  startup_select_path?: string | null;
  quick_access: QuickAccessItem[];
  initial_dir: DirResponse;
}

export interface QuickAccessItem {
  label: string;
  path: string;
}

export interface DriveInfo {
  name: string;
  mount_point: string;
  total_bytes: number;
  available_bytes: number;
  file_system: string;
  used_fraction: number;
}

export interface AppConfig {
  theme: ThemeId;
  accent_rgb: [number, number, number];
  show_hidden: boolean;
  dual_pane: boolean;
  show_preview_pane: boolean;
  view_mode: ViewMode;
  bookmarks: string[];
  confirm_delete: boolean;
}

export type PreviewContent =
  | { type: 'Text'; title: string; body: string; truncated: boolean }
  | { type: 'Image'; title: string; data_url: string | null; size_bytes: number }
  | { type: 'Video'; title: string; src: string; size_bytes: number; path: string }
  | { type: 'Audio'; title: string; src: string; size_bytes: number; path: string }
  | { type: 'ArchiveList'; title: string; items: string[]; total_items: number }
  | { type: 'DirectoryInfo'; title: string; child_count: number }
  | { type: 'BinaryInfo'; title: string; kind: string; size_bytes: number; path?: string }
  | { type: 'Error'; title: string; message: string };

export interface TabState {
  id: string;
  path: string;
  archiveInner: string | null;
  backStack: Array<{ path: string; archiveInner: string | null }>;
  forwardStack: Array<{ path: string; archiveInner: string | null }>;
  entries: FileEntry[];
  searchResults: FileEntry[];
  searchActive: boolean;
  searchScope?: 'folder' | 'global';
  isSearching: boolean;
  isLoading: boolean;
  error: string | null;
  filterText: string;
  elapsedMs: number | null;
  selectedPaths: Set<string>;
  lastSelectedPath: string | null;
  sortCol: SortColumn;
  sortDir: SortDirection;
}

export interface ContextMenuState {
  x: number;
  y: number;
  entry: FileEntry;
  pane: 'left' | 'right';
}

export interface SystemIntegrationStatus {
  is_default_explorer: boolean;
  exe_path: string;
  is_installed: boolean;
  has_desktop_shortcut: boolean;
  has_start_menu_shortcut: boolean;
  supported: boolean;
}

export interface ShortcutResult {
  desktop_created: boolean;
  start_menu_created: boolean;
  message: string;
}

export interface UpdateReleaseInfo {
  version: string;
  current_version: string;
  has_update: boolean;
  asset_name: string;
  download_url: string;
  sha256_url: string | null;
  total_bytes: number;
  release_notes: string;
  html_url: string;
  is_installer: boolean;
}

export type UpdateStateKind =
  | 'idle'
  | 'checking'
  | 'available'
  | 'up_to_date'
  | 'downloading'
  | 'paused'
  | 'verifying'
  | 'ready'
  | 'error';

export interface UpdateStatusSnapshot {
  state: UpdateStateKind;
  downloaded_bytes: number;
  total_bytes: number;
  speed_bps: number;
  version: string | null;
  asset_name: string | null;
  message: string | null;
  error: string | null;
  installer_path: string | null;
  has_partial: boolean;
  is_installer: boolean;
}

export type ConflictPolicy = 'keep_both' | 'overwrite' | 'skip';

export interface JobEventPayload {
  id: number;
  label: string;
  done: number;
  total: number;
  current_item: string;
  bytes_done: number;
  bytes_total: number;
  speed_bps: number;
  state: 'running' | 'finished' | 'failed';
  summary: string | null;
  error: string | null;
}

export interface ClipboardHistoryEntry {
  id: string;
  paths: string[];
  isCut: boolean;
  timestamp: number;
}
