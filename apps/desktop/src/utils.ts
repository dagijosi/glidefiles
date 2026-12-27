import type { FileEntry, ThemeId } from './types';

export const ACCENT_SWATCHES: Array<{ name: string; rgb: [number, number, number] }> = [
  { name: 'Silver', rgb: [212, 212, 218] },
  { name: 'Cobalt', rgb: [92, 156, 245] },
  { name: 'Teal', rgb: [62, 184, 178] },
  { name: 'Sage', rgb: [76, 186, 132] },
  { name: 'Amber', rgb: [224, 164, 68] },
  { name: 'Rose', rgb: [228, 102, 114] },
];

export const THEME_PRESETS: Array<{
  id: ThemeId;
  label: string;
  swatches: [string, string, string, string];
}> = [
  { id: 'midnight', label: 'Midnight Mica', swatches: ['#0a0a0b', '#0f0f11', '#18181b', '#f2f2f4'] },
  { id: 'obsidian', label: 'Obsidian Dark', swatches: ['#050505', '#0a0a0b', '#141417', '#f4f4f5'] },
  { id: 'slate', label: 'Slate Frost', swatches: ['#18181b', '#1d1d21', '#28282e', '#f4f4f6'] },
  { id: 'light', label: 'Clean Light', swatches: ['#f4f5f7', '#eceef2', '#ffffff', '#16181c'] },
];

export function themeLabel(id: ThemeId): string {
  return THEME_PRESETS.find((t) => t.id === id)?.label ?? 'Midnight Mica';
}

export function applyAccentCss(rgb: [number, number, number], isLight: boolean) {
  const [r, g, b] = rgb;
  const root = document.documentElement;
  root.style.setProperty('--accent', `rgb(${r}, ${g}, ${b})`);
  root.style.setProperty('--accent-soft', `rgba(${r}, ${g}, ${b}, ${isLight ? 0.14 : 0.13})`);
  root.style.setProperty('--accent-selected', `rgba(${r}, ${g}, ${b}, ${isLight ? 0.18 : 0.18})`);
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
