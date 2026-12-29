import type { AppConfig, ThemeId } from './types';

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
export type SurfaceTintId = 'default' | 'graphite' | 'warm' | 'cool' | 'ink';
export type SurfaceContrastId = 'soft' | 'balanced' | 'high';
export type UiFontId = 'system' | 'sans' | 'mono';
export type SelectionStyleId = 'bar' | 'fill' | 'outline';
export type GridFitId = 'contain' | 'cover';
export type TabStyleId = 'underline' | 'pill' | 'flush';
export type BreadcrumbStyleId = 'chips' | 'classic';
export type BackgroundPatternId = 'none' | 'dots' | 'grid' | 'grain';

export interface ContextMenuPrefs {
  showQuickBarLabels: boolean;
  showShortcuts: boolean;
  compactWidth: boolean;
  showTags: boolean;
  showChecksums: boolean;
  showArchives: boolean;
  showFolderSize: boolean;
  showTerminal: boolean;
  showRevealInExplorer: boolean;
  showViewAndSort: boolean;
  showClipboardHistory: boolean;
  showOpenWith: boolean;
  showQuickLook: boolean;
  showOpenInNewTab: boolean;
  showHiddenToggle: boolean;
}

export const DEFAULT_CONTEXT_MENU_PREFS: ContextMenuPrefs = {
  showQuickBarLabels: true,
  showShortcuts: true,
  compactWidth: false,
  showTags: true,
  showChecksums: true,
  showArchives: true,
  showFolderSize: true,
  showTerminal: true,
  showRevealInExplorer: true,
  showViewAndSort: true,
  showClipboardHistory: true,
  showOpenWith: true,
  showQuickLook: true,
  showOpenInNewTab: true,
  showHiddenToggle: true,
};

export const BACKGROUND_PATTERNS: Array<{ id: BackgroundPatternId; label: string }> = [
  { id: 'none', label: 'None' },
  { id: 'dots', label: 'Dots' },
  { id: 'grid', label: 'Grid' },
  { id: 'grain', label: 'Grain' },
];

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
  { id: 'default', label: 'Theme', swatch: 'transparent' },
  { id: 'graphite', label: 'Graphite', swatch: '#141417' },
  { id: 'warm', label: 'Warm', swatch: '#191714' },
  { id: 'cool', label: 'Cool', swatch: '#12151a' },
  { id: 'ink', label: 'Deep Ink', swatch: '#0e0f14' },
];

export interface CustomThemeColors {
  bgWindow?: string;
  bgSidebar?: string;
  bgPanel?: string;
  bgCard?: string;
  textPrimary?: string;
  textMuted?: string;
  border?: string;
}

export interface SavedCustomTheme {
  id: string;
  name: string;
  baseTheme: ThemeId;
  accentRgb: [number, number, number];
  colors: CustomThemeColors;
  surfaceTint: SurfaceTintId;
  surfaceContrast: SurfaceContrastId;
}

export const CUSTOM_COLOR_FIELDS: Array<{
  key: keyof CustomThemeColors;
  label: string;
  cssVar: string;
}> = [
  { key: 'bgWindow', label: 'Window', cssVar: '--bg-window' },
  { key: 'bgSidebar', label: 'Sidebar', cssVar: '--bg-sidebar' },
  { key: 'bgPanel', label: 'Panel', cssVar: '--bg-panel' },
  { key: 'bgCard', label: 'Card', cssVar: '--bg-card' },
  { key: 'textPrimary', label: 'Text', cssVar: '--text-primary' },
  { key: 'textMuted', label: 'Muted text', cssVar: '--text-muted' },
  { key: 'border', label: 'Border', cssVar: '--border' },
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
  pairThemeAccent: boolean;
  pairFolderTint: boolean;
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
  customColors: CustomThemeColors;
  customThemes: SavedCustomTheme[];
  // Optional subtle background texture / muted image
  pairBgPattern: boolean;
  bgPattern: BackgroundPatternId;
  bgPatternOpacity: number;
  bgImageDataUrl: string | null;
  bgImageOpacity: number;
  bgImageBlur: number;
  contextMenu: ContextMenuPrefs;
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
  pairThemeAccent: true,
  pairFolderTint: true,
  surfaceTint: 'default',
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
  customColors: {},
  customThemes: [],
  pairBgPattern: true,
  bgPattern: 'none',
  bgPatternOpacity: 0.05,
  bgImageDataUrl: null,
  bgImageOpacity: 0.18,
  bgImageBlur: 8,
  contextMenu: DEFAULT_CONTEXT_MENU_PREFS,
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
    const parsed = JSON.parse(raw);
    return {
      ...DEFAULT_PREFS,
      ...parsed,
      contextMenu: {
        ...DEFAULT_CONTEXT_MENU_PREFS,
        ...(parsed?.contextMenu ?? {}),
      },
    };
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
  if (!prefs.pairFolderTint) {
    root.style.setProperty('--folder-front', tint.front);
    root.style.setProperty('--folder-back', tint.back);
  }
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
  root.style.setProperty(
    '--bg-pattern-opacity',
    String(Math.min(0.14, Math.max(0.02, prefs.bgPatternOpacity ?? 0.05)))
  );
  root.style.setProperty(
    '--bg-image-opacity',
    String(Math.min(0.45, Math.max(0.05, prefs.bgImageOpacity ?? 0.18)))
  );
  root.style.setProperty(
    '--bg-image-blur',
    `${Math.min(24, Math.max(0, prefs.bgImageBlur ?? 8))}px`
  );
  if (prefs.bgImageDataUrl) {
    root.style.setProperty('--bg-image-url', `url("${prefs.bgImageDataUrl}")`);
  } else {
    root.style.removeProperty('--bg-image-url');
  }

  // Apply custom per-token color overrides live, removing any cleared overrides
  const colors = prefs.customColors ?? {};
  for (const field of CUSTOM_COLOR_FIELDS) {
    const val = colors[field.key];
    if (val && /^#[0-9a-fA-F]{6}$/.test(val)) {
      root.style.setProperty(field.cssVar, val);
      if (field.key === 'bgPanel') {
        root.style.setProperty('--bg-header', val);
      } else if (field.key === 'bgWindow') {
        root.style.setProperty('--bg-toolbar', val);
      } else if (field.key === 'border') {
        root.style.setProperty('--border-strong', val);
      }
    } else {
      root.style.removeProperty(field.cssVar);
      if (field.key === 'bgPanel') {
        root.style.removeProperty('--bg-header');
      } else if (field.key === 'bgWindow') {
        root.style.removeProperty('--bg-toolbar');
      } else if (field.key === 'border') {
        root.style.removeProperty('--border-strong');
      }
    }
  }
}

export function exportAppearanceJson(
  prefs: UiPreferences,
  config?: Pick<AppConfig, 'theme' | 'accent_rgb'>
): string {
  const { fileTags: _ignore, bgImageDataUrl: _ignoreImg, ...appearance } = prefs;
  return JSON.stringify(
    {
      glidefiles_appearance_v1: true,
      ...(config ? { theme: config.theme, accent_rgb: config.accent_rgb } : {}),
      ...appearance,
    },
    null,
    2
  );
}

export function parseImportedAppearance(
  raw: string,
  current: UiPreferences
): { prefs: UiPreferences; theme?: ThemeId; accent_rgb?: [number, number, number] } | null {
  try {
    const parsed = JSON.parse(raw) as Partial<UiPreferences> & {
      glidefiles_appearance_v1?: boolean;
      theme?: ThemeId;
      accent_rgb?: [number, number, number];
    };
    if (!parsed || typeof parsed !== 'object') return null;
    const prefs: UiPreferences = {
      ...current,
      ...parsed,
      rowHeight: Math.min(48, Math.max(24, Number(parsed.rowHeight ?? current.rowHeight))),
      cornerRadius: Math.min(16, Math.max(4, Number(parsed.cornerRadius ?? current.cornerRadius))),
      fontSize: Math.min(18, Math.max(11, Number(parsed.fontSize ?? current.fontSize))),
      gridGap: Math.min(24, Math.max(4, Number(parsed.gridGap ?? current.gridGap))),
      hiddenOpacity: Math.min(1, Math.max(0.3, Number(parsed.hiddenOpacity ?? current.hiddenOpacity))),
      sidebarWidth: Math.min(380, Math.max(170, Number(parsed.sidebarWidth ?? current.sidebarWidth))),
      customColors:
        parsed.customColors && typeof parsed.customColors === 'object'
          ? parsed.customColors
          : current.customColors,
      customThemes: Array.isArray(parsed.customThemes) ? parsed.customThemes : current.customThemes,
      fileTags: current.fileTags,
    };
    const validAccent =
      Array.isArray(parsed.accent_rgb) &&
      parsed.accent_rgb.length === 3 &&
      parsed.accent_rgb.every((n) => typeof n === 'number' && n >= 0 && n <= 255)
        ? (parsed.accent_rgb as [number, number, number])
        : undefined;
    return {
      prefs,
      theme: typeof parsed.theme === 'string' ? parsed.theme : undefined,
      accent_rgb: validAccent,
    };
  } catch {
    return null;
  }
}
