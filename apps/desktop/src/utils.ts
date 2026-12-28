import type { FileEntry, ThemeDef, ThemeGroupId, ThemeId } from './types';

export const THEME_GROUPS: ThemeGroupId[] = ['Focus', 'Soft', 'Color', 'Light', 'High contrast'];

export const THEMES: ThemeDef[] = [
  // Focus — ultra-quiet matte darks
  { id: 'obsidian', name: 'Obsidian', group: 'Focus', bg: '#050506', panel: '#151518', text: '#ededf0', muted: '#96969f', accent: '#d4d4d8', folderStyle: 'anodized', folderTint: 'gold', pattern: 'none' },
  { id: 'obsidian-blue', name: 'Obsidian Blue', group: 'Focus', bg: '#08090b', panel: '#13161b', text: '#e8ebf0', muted: '#9097a3', accent: '#6f9de6', folderStyle: 'obsidian', folderTint: 'cobalt', pattern: 'none' },
  { id: 'oled-ink', name: 'OLED Ink', group: 'Focus', bg: '#000000', panel: '#0e0e0f', text: '#e0e0e3', muted: '#949499', accent: '#6ec49c', folderStyle: 'graphite', folderTint: 'sage', pattern: 'none' },
  { id: 'graphite', name: 'Graphite', group: 'Focus', bg: '#1a1b1d', panel: '#252629', text: '#e8e8ea', muted: '#9d9fa5', accent: '#8da8d6', folderStyle: 'graphite', folderTint: 'cobalt', pattern: 'dots' },

  // Soft — desaturated neutrals with a whisper of warmth or cool
  { id: 'nord', name: 'Nord', group: 'Soft', bg: '#1d2026', panel: '#272b33', text: '#e6e9ef', muted: '#9aa3b2', accent: '#82b4c4', folderStyle: 'frosted', folderTint: 'cobalt', pattern: 'dots' },
  { id: 'rose-pine', name: 'Rose Pine', group: 'Soft', bg: '#17161c', panel: '#22212a', text: '#e2e0e8', muted: '#9b98a8', accent: '#cfa6a9', folderStyle: 'anodized', folderTint: 'rose', pattern: 'none' },
  { id: 'gruvbox', name: 'Gruvbox', group: 'Soft', bg: '#1b1b19', panel: '#262522', text: '#e6dfd0', muted: '#a39b8d', accent: '#cfa955', folderStyle: 'monolith', folderTint: 'gold', pattern: 'grain' },
  { id: 'forest', name: 'Forest', group: 'Soft', bg: '#111513', panel: '#1b211e', text: '#e0e6e2', muted: '#8e9c93', accent: '#7cb486', folderStyle: 'anodized', folderTint: 'sage', pattern: 'grain' },

  // Color — calm neutral surfaces with restrained single accents (no heavy tint wash)
  { id: 'tokyo-night', name: 'Tokyo Night', group: 'Color', bg: '#13141a', panel: '#1c1e26', text: '#d6dcf0', muted: '#8f96ad', accent: '#7b9ae0', folderStyle: 'frosted', folderTint: 'cobalt', pattern: 'grid' },
  { id: 'dracula', name: 'Dracula', group: 'Color', bg: '#18181e', panel: '#23232c', text: '#ebeaf0', muted: '#9a9cad', accent: '#a992d6', folderStyle: 'anodized', folderTint: 'rose', pattern: 'none' },
  { id: 'ember', name: 'Ember', group: 'Color', bg: '#151312', panel: '#201c1a', text: '#ece6e2', muted: '#a29790', accent: '#d48e68', folderStyle: 'anodized', folderTint: 'gold', pattern: 'none' },
  { id: 'catppuccin-mocha', name: 'Catppuccin Mocha', group: 'Color', bg: '#18181f', panel: '#23232d', text: '#d8dceb', muted: '#9a9eb2', accent: '#b09ad6', folderStyle: 'frosted', folderTint: 'rose', pattern: 'none' },
  { id: 'one-dark', name: 'One Dark', group: 'Color', bg: '#1c1e22', panel: '#25282e', text: '#dcdfe6', muted: '#9aa0ac', accent: '#6ea5d8', folderStyle: 'monolith', folderTint: 'cobalt', pattern: 'none' },

  // Light — clean, airy, Apple-calibrated daylight surfaces (≥ 4.5:1 text contrast)
  { id: 'catppuccin-latte', name: 'Catppuccin Latte', group: 'Light', bg: '#f8f9fb', panel: '#eff1f5', text: '#2b2e3d', muted: '#5c6175', accent: '#6c46d4', folderStyle: 'duotone', folderTint: 'rose', pattern: 'none' },
  { id: 'solarized-light', name: 'Solarized Light', group: 'Light', bg: '#fcfbf7', panel: '#f2efe7', text: '#1d2f36', muted: '#55676e', accent: '#1d6b99', folderStyle: 'duotone', folderTint: 'gold', pattern: 'grain' },
  { id: 'clean', name: 'Clean', group: 'Light', bg: '#ffffff', panel: '#f4f5f7', text: '#14151a', muted: '#595d68', accent: '#2563eb', folderStyle: 'duotone', folderTint: 'cobalt', pattern: 'dots' },
  { id: 'paper-warm', name: 'Paper Warm', group: 'Light', bg: '#fbf9f5', panel: '#f1ede6', text: '#25221e', muted: '#625b52', accent: '#965433', folderStyle: 'duotone', folderTint: 'gold', pattern: 'grain' },
  { id: 'mint', name: 'Mint', group: 'Light', bg: '#f8fbfa', panel: '#edf3f0', text: '#182520', muted: '#50635b', accent: '#1b7258', folderStyle: 'duotone', folderTint: 'sage', pattern: 'dots' },

  // High contrast — maximum legibility, zero background pattern
  { id: 'high-contrast-dark', name: 'High Contrast Dark', group: 'High contrast', bg: '#000000', panel: '#141414', text: '#ffffff', muted: '#d0d0d0', accent: '#ffd400', folderStyle: 'monolith', folderTint: 'gold', pattern: 'none' },
  { id: 'high-contrast-light', name: 'High Contrast Light', group: 'High contrast', bg: '#ffffff', panel: '#ebebed', text: '#000000', muted: '#2d2d2d', accent: '#0033cc', folderStyle: 'monolith', folderTint: 'cobalt', pattern: 'none' },
];

export function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.replace('#', '');
  return [
    parseInt(clean.slice(0, 2), 16),
    parseInt(clean.slice(2, 4), 16),
    parseInt(clean.slice(4, 6), 16),
  ];
}

export function getTheme(id: ThemeId): ThemeDef {
  return THEMES.find((t) => t.id === id) ?? THEMES[0];
}

export function isLightTheme(id: ThemeId): boolean {
  const [r, g, b] = hexToRgb(getTheme(id).bg);
  return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255 > 0.5;
}

export function themeLabel(id: ThemeId): string {
  return getTheme(id).name;
}

export const ACCENT_SWATCHES: Array<{ name: string; rgb: [number, number, number] }> = [
  { name: 'Silver', rgb: [212, 212, 216] },
  { name: 'Cobalt', rgb: [91, 157, 255] },
  { name: 'Sky', rgb: [122, 162, 247] },
  { name: 'Teal', rgb: [136, 192, 208] },
  { name: 'Mint', rgb: [61, 220, 151] },
  { name: 'Sage', rgb: [143, 206, 143] },
  { name: 'Amber', rgb: [250, 189, 47] },
  { name: 'Ember', rgb: [255, 138, 76] },
  { name: 'Lavender', rgb: [189, 147, 249] },
  { name: 'Rose', rgb: [235, 188, 186] },
];

export function applyThemeCss(theme: ThemeDef, accentRgb: [number, number, number]) {
  const root = document.documentElement;
  const light = isLightTheme(theme.id);
  const [tr, tg, tb] = hexToRgb(theme.text);

  root.setAttribute('data-theme', theme.id);
  root.setAttribute('data-theme-mode', light ? 'light' : 'dark');

  // bg = main file area; panel = sidebar and address bar; muted = sizes, dates, inactive items
  const isObsidian = theme.id === 'obsidian';
  root.style.setProperty('--bg-window', theme.bg);
  root.style.setProperty('--bg-panel', theme.bg);
  root.style.setProperty('--bg-toolbar', theme.panel);
  root.style.setProperty('--bg-sidebar', theme.panel);
  root.style.setProperty('--bg-header', theme.panel);
  root.style.setProperty('--bg-card', theme.panel);
  root.style.setProperty(
    '--bg-raised',
    isObsidian ? '#2F2F32' : `color-mix(in srgb, ${theme.panel} 88%, ${theme.text} 12%)`
  );
  root.style.setProperty('--bg-hover', `rgba(${tr}, ${tg}, ${tb}, ${light ? 0.06 : 0.08})`);
  root.style.setProperty('--bg-row-alt', `rgba(${tr}, ${tg}, ${tb}, 0.025)`);
  root.style.setProperty(
    '--border',
    isObsidian
      ? '#28282B'
      : `rgba(${tr}, ${tg}, ${tb}, ${theme.group === 'High contrast' ? 0.28 : light ? 0.1 : 0.09})`
  );
  root.style.setProperty(
    '--border-strong',
    isObsidian
      ? '#3A3A3F'
      : `rgba(${tr}, ${tg}, ${tb}, ${theme.group === 'High contrast' ? 0.5 : light ? 0.18 : 0.17})`
  );
  root.style.setProperty('--danger-muted', isObsidian ? '#CC6066' : '#cc6066');
  root.style.setProperty('--text-primary', theme.text);
  root.style.setProperty('--text-secondary', theme.text);
  root.style.setProperty('--text-muted', theme.muted);
  root.style.setProperty('--scrim', light ? 'rgba(0, 0, 0, 0.34)' : 'rgba(0, 0, 0, 0.65)');
  root.style.setProperty(
    '--shadow-float',
    light ? '0 10px 28px rgba(0, 0, 0, 0.14)' : '0 12px 32px rgba(0, 0, 0, 0.58)'
  );

  applyAccentCss(accentRgb, light);
}

export function applyAccentCss(rgb: [number, number, number], isLight: boolean) {
  const [r, g, b] = rgb;
  const root = document.documentElement;
  root.style.setProperty('--accent', `rgb(${r}, ${g}, ${b})`);
  root.style.setProperty('--accent-soft', `rgba(${r}, ${g}, ${b}, ${isLight ? 0.14 : 0.13})`);
  root.style.setProperty('--accent-selected', `rgba(${r}, ${g}, ${b}, 0.20)`);
  const lum = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
  root.style.setProperty('--on-accent', lum > 0.52 ? '#0f1116' : '#f8fafc');
}

export function formatBytes(bytes: number, unitsMode: 'binary' | 'decimal' = 'binary'): string {
  const base = unitsMode === 'decimal' ? 1000 : 1024;
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  if (bytes < base) return `${bytes} B`;
  let val = bytes;
  let idx = 0;
  while (val >= base && idx < units.length - 1) {
    val /= base;
    idx++;
  }
  if (val >= 100) return `${val.toFixed(0)} ${units[idx]}`;
  if (val >= 10) return `${val.toFixed(1)} ${units[idx]}`;
  return `${val.toFixed(2)} ${units[idx]}`;
}

export function formatTimestamp(
  epochSecs: number | null,
  mode: 'absolute' | 'relative' = 'absolute'
): string {
  if (epochSecs === null) return '—';
  if (mode === 'relative') {
    const diff = Math.floor(Date.now() / 1000) - epochSecs;
    if (diff < 0) return 'in future';
    if (diff < 60) return 'just now';
    if (diff < 3600) return `${Math.floor(diff / 60)}m ago`;
    if (diff < 86400) return `${Math.floor(diff / 3600)}h ago`;
    if (diff < 86400 * 7) {
      const days = Math.floor(diff / 86400);
      return days === 1 ? 'Yesterday' : `${days}d ago`;
    }
  }
  const d = new Date(epochSecs * 1000);
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}  ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export function computeBulkRenameName(
  original: string,
  isDir: boolean,
  find: string,
  replace: string,
  prefix: string,
  suffix: string,
  numberIndex: number | null
): string {
  const dot = isDir ? -1 : original.lastIndexOf('.');
  const stem = dot > 0 ? original.slice(0, dot) : original;
  const ext = dot > 0 ? original.slice(dot) : '';
  const replaced = find ? stem.split(find).join(replace) : stem;
  const num = numberIndex !== null ? `_${String(numberIndex).padStart(2, '0')}` : '';
  return `${prefix}${replaced}${suffix}${num}${ext}`;
}

export function entryTypeLabel(entry: FileEntry): string {
  if (entry.kind === 'dir') return 'Folder';
  if (entry.kind === 'symlink') return 'Shortcut';
  if (entry.kind === 'archive') {
    return entry.extension ? `${entry.extension.toUpperCase()} Archive` : 'Archive';
  }
  return entry.extension ? `${entry.extension.toUpperCase()} File` : 'File';
}

export function pathTitle(fullPath: string, archiveInner: string | null): string {
  if (archiveInner) {
    const clean = archiveInner.replace(/\/+$/, '');
    const parts = clean.split('/');
    return parts[parts.length - 1] || clean;
  }
  const clean = fullPath.replace(/[\\/]+$/, '');
  if (!clean) return fullPath;
  const parts = clean.split(/[\\/]/);
  return parts[parts.length - 1] || fullPath;
}

export function parentPath(fullPath: string): string | null {
  const clean = fullPath.replace(/[\\/]+$/, '');
  const idx = Math.max(clean.lastIndexOf('\\'), clean.lastIndexOf('/'));
  if (idx < 0) return null;
  if (idx === 2 && clean[1] === ':') return `${clean.slice(0, 3)}`;
  if (idx === 0) return '/';
  return clean.slice(0, idx);
}

export interface BreadcrumbSegment {
  label: string;
  path: string;
  archiveInner: string | null;
}

export function buildBreadcrumbs(fullPath: string, archiveInner: string | null): BreadcrumbSegment[] {
  const isWin = /^[A-Za-z]:/.test(fullPath);
  const segments: BreadcrumbSegment[] = [];
  if (isWin) {
    const norm = fullPath.replace(/\//g, '\\').replace(/\\+$/, '');
    const parts = norm.split('\\').filter(Boolean);
    let acc = '';
    parts.forEach((p, i) => {
      acc = i === 0 ? `${p}\\` : `${acc.replace(/\\$/, '')}\\${p}`;
      segments.push({ label: p, path: acc, archiveInner: null });
    });
  } else {
    const parts = fullPath.split('/').filter(Boolean);
    let acc = '';
    if (parts.length === 0) {
      segments.push({ label: '/', path: '/', archiveInner: null });
    } else {
      parts.forEach((p) => {
        acc += `/${p}`;
        segments.push({ label: p, path: acc, archiveInner: null });
      });
    }
  }
  if (archiveInner) {
    let acc = '';
    archiveInner
      .split('/')
      .filter(Boolean)
      .forEach((p) => {
        acc = acc ? `${acc}/${p}` : p;
        segments.push({ label: p, path: fullPath, archiveInner: acc });
      });
  }
  return segments;
}

/** Shortens long names in the middle with a single "…" while keeping the extension. */
export function formatGridName(name: string, maxChars = 28): string {
  if (name.length <= maxChars) return name;
  const dot = name.lastIndexOf('.');
  if (dot > 0 && dot < name.length - 1 && name.length - dot <= 9) {
    const ext = name.slice(dot);
    const stem = name.slice(0, dot);
    const keepStem = maxChars - ext.length - 1;
    if (keepStem >= 6) {
      const head = Math.ceil((keepStem * 2) / 3);
      const tail = keepStem - head;
      return `${stem.slice(0, head)}…${tail > 0 ? stem.slice(stem.length - tail) : ''}${ext}`;
    }
  }
  const head = Math.max(6, maxChars - 7);
  return `${name.slice(0, head)}…${name.slice(name.length - 6)}`;
}

/** Linear O(n) wildcard matcher supporting `*` and `?` without RegExp backtracking (ReDoS-safe). */
export function matchesFilter(name: string, query: string): boolean {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  const s = name.toLowerCase();
  if (!q.includes('*') && !q.includes('?')) {
    return s.includes(q);
  }
  const parts = q.split('*');
  let pos = 0;
  for (let i = 0; i < parts.length; i++) {
    const part = parts[i];
    if (!part) continue;
    const found = findWildcardPart(s, part, pos);
    if (found < 0) return false;
    if (i === 0 && found !== 0) return false;
    pos = found + part.length;
  }
  const last = parts[parts.length - 1];
  if (last && !endsWithWildcardPart(s, last)) return false;
  return true;
}

function findWildcardPart(str: string, part: string, start: number): number {
  for (let i = start; i <= str.length - part.length; i++) {
    let ok = true;
    for (let j = 0; j < part.length; j++) {
      if (part[j] !== '?' && str[i + j] !== part[j]) {
        ok = false;
        break;
      }
    }
    if (ok) return i;
  }
  return -1;
}

function endsWithWildcardPart(str: string, part: string): boolean {
  if (part.length > str.length) return false;
  const offset = str.length - part.length;
  for (let j = 0; j < part.length; j++) {
    if (part[j] !== '?' && str[offset + j] !== part[j]) return false;
  }
  return true;
}
