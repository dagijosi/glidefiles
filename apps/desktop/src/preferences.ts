export type FolderStyleId =
  | 'frosted'
  | 'graphite'
  | 'obsidian'
  | 'duotone'
  | 'monolith'
  | 'anodized';

export const FOLDER_STYLES: Array<{ id: FolderStyleId; label: string }> = [
  { id: 'anodized', label: 'Soft Anodized' },
  { id: 'frosted', label: 'Frosted' },
  { id: 'graphite', label: 'Graphite' },
  { id: 'obsidian', label: 'Obsidian Tab' },
  { id: 'duotone', label: 'Duotone Paper' },
  { id: 'monolith', label: 'Monolith' },
];

export type OpenBehavior = 'home' | 'last' | 'thispc';
export type DateFormatMode = 'absolute' | 'relative';
export type SizeUnitsMode = 'binary' | 'decimal';
export type DensityPresetId = 'compact' | 'comfortable' | 'spacious';
export type SurfaceTintId = 'graphite' | 'warm' | 'cool' | 'ink';
export type SurfaceContrastId = 'soft' | 'balanced' | 'high';
export type UiFontId = 'system' | 'sans' | 'mono';
export type SelectionStyleId = 'bar' | 'fill' | 'outline';
export type GridFitId = 'contain' | 'cover';
export type TabStyleId = 'underline' | 'pill' | 'flush';
export type BreadcrumbStyleId = 'chips' | 'classic';

export interface FileTagDef {
  id: string;
  label: string;
  color: string;
}

export const DEFAULT_TAGS: FileTagDef[] = [
  { id: 'work', label: 'Work', color: '#4cafff' },
  { id: 'personal', label: 'Personal', color: '#78dc8c' },
  { id: 'review', label: 'Review', color: '#ffb950' },
  { id: 'urgent', label: 'Urgent', color: '#ff6973' },
];

export const SURFACE_TINTS: Array<{ id: SurfaceTintId; label: string; swatch: string }> = [
  { id: 'graphite', label: 'Graphite', swatch: '#141417' },
  { id: 'warm', label: 'Warm', swatch: '#191714' },
  { id: 'cool', label: 'Cool', swatch: '#12151a' },
  { id: 'ink', label: 'Deep Ink', swatch: '#0e0f14' },
];

export const UI_FONTS: Array<{ id: UiFontId; label: string }> = [
  { id: 'system', label: 'System' },
  { id: 'sans', label: 'Clean Sans' },
  { id: 'mono', label: 'Mono' },
];

export const DENSITY_PRESETS: Record<
  DensityPresetId,
  { label: string; rowHeight: number; fontSize: number; cornerRadius: number }
> = {
  compact: { label: 'Compact', rowHeight: 28, fontSize: 12, cornerRadius: 6 },
  comfortable: { label: 'Comfortable', rowHeight: 32, fontSize: 13, cornerRadius: 8 },
  spacious: { label: 'Spacious', rowHeight: 38, fontSize: 14, cornerRadius: 10 },
};

export interface UiPreferences {
  folderStyle: FolderStyleId;
  folderTint: 'gold' | 'silver' | 'cobalt' | 'sage' | 'rose';
  rowHeight: number;
  cornerRadius: number;
  fontSize: number;
  showExtensions: boolean;
  showStatusBar: boolean;
  zebraRows: boolean;
  singleClickOpen: boolean;
  openBehavior: OpenBehavior;
  dateFormat: DateFormatMode;
  sizeUnits: SizeUnitsMode;
  reducedMotion: boolean;
  showQuickAccess: boolean;
  showPinned: boolean;
  showRecent: boolean;
  showDrives: boolean;
  fileTags: Record<string, string>;
  // Extended appearance customization
  followSystemTheme: boolean;
  surfaceTint: SurfaceTintId;
  surfaceContrast: SurfaceContrastId;
  uiFont: UiFontId;
  selectionStyle: SelectionStyleId;
  gridFit: GridFitId;
  gridLabelLines: 1 | 2;
  gridGap: number;
  hiddenOpacity: number;
  sidebarWidth: number;
  sidebarCompact: boolean;
  tabStyle: TabStyleId;
  breadcrumbStyle: BreadcrumbStyleId;
  customTags: FileTagDef[];
}

export const FOLDER_TINTS: Array<{
  id: UiPreferences['folderTint'];
  label: string;
  front: string;
  back: string;
}> = [
  { id: 'gold', label: 'Gold', front: '#e4ba5e', back: '#bc923e' },
  { id: 'silver', label: 'Silver', front: '#d2d4dc', back: '#9ea2ae' },
  { id: 'cobalt', label: 'Cobalt', front: '#6ca4f0', back: '#4474be' },
  { id: 'sage', label: 'Sage', front: '#6ec498', back: '#46926c' },
  { id: 'rose', label: 'Rose', front: '#e48692', back: '#b45864' },
];

export const DEFAULT_PREFS: UiPreferences = {
  folderStyle: 'anodized',
  folderTint: 'gold',
  rowHeight: 32,
  cornerRadius: 8,
  fontSize: 13,
  showExtensions: true,
  showStatusBar: true,
  zebraRows: true,
  singleClickOpen: false,
  openBehavior: 'home',
  dateFormat: 'absolute',
  sizeUnits: 'binary',
  reducedMotion: false,
  showQuickAccess: true,
  showPinned: true,
  showRecent: true,
  showDrives: true,
  fileTags: {},
  followSystemTheme: false,
  surfaceTint: 'graphite',
  surfaceContrast: 'balanced',
  uiFont: 'system',
  selectionStyle: 'bar',
  gridFit: 'contain',
  gridLabelLines: 2,
  gridGap: 8,
  hiddenOpacity: 0.62,
  sidebarWidth: 238,
  sidebarCompact: false,
  tabStyle: 'underline',
  breadcrumbStyle: 'chips',
  customTags: DEFAULT_TAGS,
};

const STORAGE_KEY = 'glidefiles.prefs.v1';
const LAST_FOLDER_KEY = 'glidefiles.lastFolder.v1';
const SIDEBAR_OPEN_KEY = 'glidefiles.sidebarOpen.v1';

export function loadLastFolder(): string | null {
  try {
    const val = localStorage.getItem(LAST_FOLDER_KEY);
    return val && val.trim().length > 0 ? val : null;
  } catch {
    return null;
  }
}

export function saveLastFolder(path: string) {
  try {
    localStorage.setItem(LAST_FOLDER_KEY, path);
  } catch {
    // ignore storage errors
  }
}

export function loadSidebarOpen(): boolean {
  try {
    const val = localStorage.getItem(SIDEBAR_OPEN_KEY);
    return val === null ? true : val !== '0';
  } catch {
    return true;
  }
}

export function saveSidebarOpen(open: boolean) {
  try {
    localStorage.setItem(SIDEBAR_OPEN_KEY, open ? '1' : '0');
  } catch {
    // ignore storage errors
  }
}

export function loadPreferences(): UiPreferences {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_PREFS;
    return { ...DEFAULT_PREFS, ...JSON.parse(raw) };
  } catch {
    return DEFAULT_PREFS;
  }
}

export function savePreferences(prefs: UiPreferences) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // ignore storage errors
  }
}

export function applyPreferencesCss(prefs: UiPreferences) {
  const root = document.documentElement;
  const tint = FOLDER_TINTS.find((f) => f.id === prefs.folderTint) ?? FOLDER_TINTS[0];
  root.style.setProperty('--folder-front', tint.front);
  root.style.setProperty('--folder-back', tint.back);
  root.style.setProperty('--ui-font-size', `${prefs.fontSize}px`);
  root.style.setProperty('--ui-radius', `${prefs.cornerRadius}px`);
  root.style.setProperty('--ui-row-height', `${prefs.rowHeight}px`);
  root.style.setProperty('--hidden-opacity', String(Math.min(1, Math.max(0.3, prefs.hiddenOpacity))));
  root.setAttribute('data-reduced-motion', prefs.reducedMotion ? 'true' : 'false');
  root.setAttribute('data-surface-tint', prefs.surfaceTint);
  root.setAttribute('data-surface-contrast', prefs.surfaceContrast);
  root.setAttribute('data-ui-font', prefs.uiFont);
  root.setAttribute('data-selection-style', prefs.selectionStyle);
  root.setAttribute('data-grid-fit', prefs.gridFit);
  root.setAttribute('data-tab-style', prefs.tabStyle);
  root.setAttribute('data-breadcrumb-style', prefs.breadcrumbStyle);
}

export function exportAppearanceJson(prefs: UiPreferences): string {
  const { fileTags: _ignore, ...appearance } = prefs;
  return JSON.stringify({ glidefiles_appearance_v1: true, ...appearance }, null, 2);
}

export function parseImportedAppearance(raw: string, current: UiPreferences): UiPreferences | null {
  try {
    const parsed = JSON.parse(raw) as Partial<UiPreferences> & { glidefiles_appearance_v1?: boolean };
    if (!parsed || typeof parsed !== 'object') return null;
    return {
      ...current,
      ...parsed,
      rowHeight: Math.min(48, Math.max(24, Number(parsed.rowHeight ?? current.rowHeight))),
      cornerRadius: Math.min(16, Math.max(4, Number(parsed.cornerRadius ?? current.cornerRadius))),
      fontSize: Math.min(18, Math.max(11, Number(parsed.fontSize ?? current.fontSize))),
      gridGap: Math.min(24, Math.max(4, Number(parsed.gridGap ?? current.gridGap))),
      hiddenOpacity: Math.min(1, Math.max(0.3, Number(parsed.hiddenOpacity ?? current.hiddenOpacity))),
      sidebarWidth: Math.min(380, Math.max(170, Number(parsed.sidebarWidth ?? current.sidebarWidth))),
      fileTags: current.fileTags,
    };
  } catch {
    return null;
  }
}
