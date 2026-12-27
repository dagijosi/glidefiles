export type EntryKind = 'dir' | 'symlink' | 'archive' | 'file';
export type SortColumn = 'name' | 'size' | 'type' | 'modified';
export type SortDirection = 'asc' | 'desc';
export type ViewMode = 'grid' | 'list';
export type ThemeId = 'midnight' | 'obsidian' | 'slate' | 'light';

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
