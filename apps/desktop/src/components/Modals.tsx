import { useEffect, useRef, useState } from 'react';
import { Check, ChevronRight, ClipboardPaste, Copy, Download, Eye, FileArchive, Folder, FolderOpen, FolderPlus, Hash, Image as ImageIcon, Info, Keyboard, LayoutGrid, List, Palette as PaletteIcon, Pencil, Pin, RefreshCw, RotateCcw, Scissors, Search, Share2, SlidersHorizontal, SquareTerminal, Trash2, Upload, X } from 'lucide-react';
import type { AppConfig, PreviewContent, ThemeGroupId, ThemeId } from '../types';
import {
  BACKGROUND_PATTERNS,
  CUSTOM_COLOR_FIELDS,
  DEFAULT_PREFS,
  DENSITY_PRESETS,
  exportAppearanceJson,
  FOLDER_STYLES,
  FOLDER_TINTS,
  parseImportedAppearance,
  SURFACE_TINTS,
  UI_FONTS,
  type BreadcrumbStyleId,
  type CustomThemeColors,
  type DensityPresetId,
  type GridFitId,
  type SavedCustomTheme,
  type TabStyleId,
  type UiPreferences,
} from '../preferences';
import { ACCENT_SWATCHES, computeBulkRenameName, hexToRgb, THEME_GROUPS, THEMES } from '../utils';
import { api } from '../api';
import { FolderGlyph } from './FileIcon';
import { PreviewPane } from './PreviewPane';
import { SystemIntegrationSection, UpdatesSettingsTab } from './UpdatesAndSystemPanel';

export interface CommandEntry {
  id: string;
  label: string;
  group?: string;
  icon?: React.ReactNode;
  shortcut?: string;
  run: () => void;
}

export function ModalScrim({
  onClose,
  children,
  alignTop = false,
}: {
  onClose: () => void;
  children: React.ReactNode;
  alignTop?: boolean;
}) {
  return (
    <div
      className={`fixed inset-0 z-50 flex justify-center ${
        alignTop ? 'items-start pt-[90px]' : 'items-center'
      }`}
      style={{ background: 'var(--scrim)' }}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="gf-popover-enter rounded-[12px] overflow-hidden"
        style={{
          background: 'var(--bg-toolbar)',
          border: '1px solid var(--border-strong)',
          boxShadow: 'var(--shadow-float)',
        }}
      >
        {children}
      </div>
    </div>
  );
}

export function CommandPaletteModal({
  commands,
  onClose,
}: {
  commands: CommandEntry[];
  onClose: () => void;
}) {
  const [query, setQuery] = useState('');
  const [selected, setSelected] = useState(0);
  const itemRefs = useRef<Array<HTMLButtonElement | null>>([]);

  const q = query.trim().toLowerCase();
  const filtered = commands.filter(
    (c) => c.label.toLowerCase().includes(q) || (c.group ?? '').toLowerCase().includes(q)
  );

  useEffect(() => {
    setSelected(0);
  }, [query]);

  useEffect(() => {
    itemRefs.current[selected]?.scrollIntoView({ block: 'nearest' });
  }, [selected]);

  // Group headers shown only when browsing without a search query.
  const showGroups = q.length === 0;

  return (
    <ModalScrim onClose={onClose} alignTop>
      <div className="w-[500px] flex flex-col">
        {/* Search header */}
        <div
          className="h-[48px] px-[16px] flex items-center gap-[10px]"
          style={{ borderBottom: '1px solid var(--border)' }}
        >
          <Search size={16} style={{ color: 'var(--text-muted)' }} className="shrink-0" />
          <input
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search commands…"
            onKeyDown={(e) => {
              if (e.key === 'ArrowDown' && filtered.length) {
                e.preventDefault();
                setSelected((s) => (s + 1) % filtered.length);
              } else if (e.key === 'ArrowUp' && filtered.length) {
                e.preventDefault();
                setSelected((s) => (s + filtered.length - 1) % filtered.length);
              } else if (e.key === 'Enter' && filtered[selected]) {
                e.preventDefault();
                filtered[selected].run();
                onClose();
              }
            }}
            className="flex-1 bg-transparent border-0 outline-none text-[15px]"
            style={{ color: 'var(--text-primary)' }}
          />
          {query && (
            <button
              type="button"
              onClick={() => setQuery('')}
              className="w-[22px] h-[22px] rounded-[5px] flex items-center justify-center bg-transparent border-0 cursor-pointer hover:bg-[var(--bg-hover)]"
              style={{ color: 'var(--text-muted)' }}
            >
              <X size={13} />
            </button>
          )}
        </div>

        {/* Grouped command list */}
        <div className="max-h-[340px] overflow-y-auto p-[8px] flex flex-col gap-[2px]">
          {filtered.length === 0 ? (
            <div className="py-[28px] text-center text-[13px]" style={{ color: 'var(--text-muted)' }}>
              No matching commands
            </div>
          ) : (
            filtered.map((cmd, idx) => {
              const active = idx === selected;
              const prevGroup = idx > 0 ? filtered[idx - 1].group : undefined;
              const renderGroupHeader = showGroups && cmd.group && cmd.group !== prevGroup;
              return (
                <div key={cmd.id}>
                  {renderGroupHeader && (
                    <div
                      className="px-[10px] pt-[8px] pb-[4px] text-[12px]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      {cmd.group}
                    </div>
                  )}
                  <button
                    ref={(el) => {
                      itemRefs.current[idx] = el;
                    }}
                    type="button"
                    onMouseMove={() => {
                      if (selected !== idx) setSelected(idx);
                    }}
                    onClick={() => {
                      cmd.run();
                      onClose();
                    }}
                    className="w-full h-[36px] px-[10px] rounded-[7px] flex items-center justify-between cursor-pointer border-0 text-left text-[13px] transition-colors"
                    style={{
                      background: active ? 'var(--bg-raised)' : 'transparent',
                      color: active ? 'var(--text-primary)' : 'var(--text-secondary)',
                      boxShadow: active ? 'inset 0 1px 0 rgba(255,255,255,0.05)' : 'none',
                    }}
                  >
                    <div className="flex items-center gap-[10px] min-w-0">
                      <span
                        className="w-[18px] h-[18px] flex items-center justify-center shrink-0"
                        style={{ color: active ? 'var(--text-primary)' : 'var(--text-muted)' }}
                      >
                        {cmd.icon}
                      </span>
                      <span className="truncate">{cmd.label}</span>
                    </div>
                    {cmd.shortcut && (
                      <div className="flex items-center gap-[3px] shrink-0">
                        {cmd.shortcut.split('+').map((k) => (
                          <kbd
                            key={k}
                            className="font-mono-num text-[12px] min-w-[20px] h-[20px] px-[5px] rounded-[4px] flex items-center justify-center"
                            style={{
                              background: active ? 'var(--bg-card)' : 'var(--bg-raised)',
                              color: active ? 'var(--text-secondary)' : 'var(--text-muted)',
                              border: '1px solid var(--border)',
                            }}
                          >
                            {k}
                          </kbd>
                        ))}
                      </div>
                    )}
                  </button>
                </div>
              );
            })
          )}
        </div>

        {/* Footer keyboard hints */}
        <div
          className="h-[34px] px-[14px] flex items-center justify-between text-[12px]"
          style={{
            background: 'var(--bg-window)',
            borderTop: '1px solid var(--border)',
            color: 'var(--text-muted)',
          }}
        >
          <div className="flex items-center gap-[12px]">
            <span className="flex items-center gap-[5px]">
              <kbd
                className="font-mono-num text-[12px] px-[4px] py-[1px] rounded-[4px]"
                style={{ background: 'var(--bg-card)', border: '1px solid var(--border)' }}
              >
                ↑↓
              </kbd>
              Navigate
            </span>
            <span className="flex items-center gap-[5px]">
              <kbd
                className="font-mono-num text-[12px] px-[5px] py-[1px] rounded-[4px]"
                style={{ background: 'var(--bg-card)', border: '1px solid var(--border)' }}
              >
                ↵
              </kbd>
              Run
            </span>
          </div>
          <span className="flex items-center gap-[5px]">
            <kbd
              className="font-mono-num text-[12px] px-[5px] py-[1px] rounded-[4px]"
              style={{ background: 'var(--bg-card)', border: '1px solid var(--border)' }}
            >
              Esc
            </kbd>
            Close
          </span>
        </div>
      </div>
    </ModalScrim>
  );
}

type SettingsTab = 'appearance' | 'background' | 'layout' | 'behavior' | 'updates' | 'shortcuts';

const SHORTCUT_LIST: Array<{ label: string; keys: string[] }> = [
  { label: 'Command palette', keys: ['Ctrl', 'Shift', 'P'] },
  { label: 'New tab', keys: ['Ctrl', 'T'] },
  { label: 'Close tab', keys: ['Ctrl', 'W'] },
  { label: 'Toggle sidebar', keys: ['Ctrl', 'B'] },
  { label: 'Edit address path', keys: ['Ctrl', 'L'] },
  { label: 'New folder', keys: ['Ctrl', 'Shift', 'N'] },
  { label: 'Undo last action', keys: ['Ctrl', 'Z'] },
  { label: 'Toggle dual pane', keys: ['F3'] },
  { label: 'Rename selected', keys: ['F2'] },
  { label: 'Refresh / Copy to other pane', keys: ['F5'] },
  { label: 'Move to other pane', keys: ['F6'] },
  { label: 'Quick Look preview', keys: ['Space'] },
  { label: 'Go up one folder', keys: ['Backspace'] },
  { label: 'Move to Trash', keys: ['Del'] },
];

export function SettingsModal({
  config,
  prefs,
  configPath,
  iconSize,
  onChangeIconSize,
  onUpdate,
  onUpdatePrefs,
  onClose,
}: {
  config: AppConfig;
  prefs: UiPreferences;
  configPath: string | null;
  iconSize: 'medium' | 'large';
  onChangeIconSize: (size: 'medium' | 'large') => void;
  onUpdate: (next: AppConfig) => void;
  onUpdatePrefs: (next: UiPreferences) => void;
  onClose: () => void;
}) {
  const [tab, setTab] = useState<SettingsTab>('appearance');
  const [copied, setCopied] = useState(false);
  const [presetMsg, setPresetMsg] = useState<string | null>(null);
  const [themeFilter, setThemeFilter] = useState<'All' | ThemeGroupId>('All');
  const [newThemeName, setNewThemeName] = useState('');
  const [showColorEditor, setShowColorEditor] = useState(false);
  const [showAdvancedSurface, setShowAdvancedSurface] = useState(false);
  const [showTagsEditor, setShowTagsEditor] = useState(false);
  const [showPresetsPanel, setShowPresetsPanel] = useState(false);
  const [bgDragOver, setBgDragOver] = useState(false);
  const importFileRef = useRef<HTMLInputElement | null>(null);
  const bgImageFileRef = useRef<HTMLInputElement | null>(null);

  const navItems: Array<{ id: SettingsTab; label: string; icon: React.ReactNode }> = [
    { id: 'appearance', label: 'Appearance', icon: <PaletteIcon size={15} strokeWidth={1.5} /> },
    { id: 'background', label: 'Background', icon: <ImageIcon size={15} strokeWidth={1.5} /> },
    { id: 'layout', label: 'Layout', icon: <LayoutGrid size={15} strokeWidth={1.5} /> },
    { id: 'behavior', label: 'Behavior', icon: <SlidersHorizontal size={15} strokeWidth={1.5} /> },
    { id: 'updates', label: 'Updates', icon: <Download size={15} strokeWidth={1.5} /> },
    { id: 'shortcuts', label: 'Shortcuts', icon: <Keyboard size={15} strokeWidth={1.5} /> },
  ];

  const handleBgImageFile = (file: File | undefined) => {
    if (!file) return;
    if (!file.type.startsWith('image/')) {
      flashPresetMsg('Please pick a PNG, JPEG, or WebP image');
      return;
    }
    if (file.size > 3 * 1024 * 1024) {
      flashPresetMsg('Image must be under 3 MB');
      return;
    }
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        onUpdatePrefs({ ...prefs, bgImageDataUrl: reader.result });
      }
    };
    reader.readAsDataURL(file);
  };

  const accentHex = `#${config.accent_rgb
    .map((v) => v.toString(16).padStart(2, '0'))
    .join('')}`;

  const flashPresetMsg = (msg: string) => {
    setPresetMsg(msg);
    window.setTimeout(() => setPresetMsg(null), 2000);
  };

  const readComputedHex = (cssVar: string, fallback: string) => {
    try {
      const raw = getComputedStyle(document.documentElement).getPropertyValue(cssVar).trim();
      if (/^#[0-9a-fA-F]{6}$/.test(raw)) return raw;
      const m = raw.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/);
      if (m) {
        return `#${[m[1], m[2], m[3]]
          .map((n) => Number(n).toString(16).padStart(2, '0'))
          .join('')}`;
      }
    } catch {
      // ignore
    }
    return fallback;
  };

  const applyPresetTheme = (presetId: ThemeId, presetAccent: [number, number, number]) => {
    onUpdate({
      ...config,
      theme: presetId,
      ...(prefs.pairThemeAccent ? { accent_rgb: presetAccent } : {}),
    });
    if (
      Object.keys(prefs.customColors ?? {}).length > 0 ||
      (prefs.pairThemeAccent && (!prefs.pairFolderTint || !prefs.pairBgPattern))
    ) {
      onUpdatePrefs({
        ...prefs,
        customColors: {},
        ...(prefs.pairThemeAccent ? { pairFolderTint: true, pairBgPattern: true } : {}),
      });
    }
  };

  const saveCurrentAsCustomTheme = () => {
    const trimmed = newThemeName.trim();
    if (!trimmed) return;
    const saved: SavedCustomTheme = {
      id: `ct_${Date.now()}`,
      name: trimmed,
      baseTheme: config.theme,
      accentRgb: config.accent_rgb,
      colors: { ...(prefs.customColors ?? {}) },
      surfaceTint: prefs.surfaceTint,
      surfaceContrast: prefs.surfaceContrast,
    };
    onUpdatePrefs({
      ...prefs,
      customThemes: [...(prefs.customThemes ?? []), saved],
    });
    setNewThemeName('');
    flashPresetMsg(`Saved "${trimmed}"`);
  };

  const applySavedCustomTheme = (ct: SavedCustomTheme) => {
    onUpdate({ ...config, theme: ct.baseTheme, accent_rgb: ct.accentRgb });
    onUpdatePrefs({
      ...prefs,
      customColors: { ...ct.colors },
      surfaceTint: ct.surfaceTint,
      surfaceContrast: ct.surfaceContrast,
    });
  };

  const activeOverrideCount = Object.values(prefs.customColors ?? {}).filter(Boolean).length;
  const visibleThemes = THEMES.filter((p) =>
    themeFilter === 'All' ? true : p.group === themeFilter
  );

  return (
    <ModalScrim onClose={onClose}>
      <div className="w-[min(720px,94vw)] h-[min(560px,86dvh)] flex flex-col sm:flex-row overflow-hidden">
        {/* Responsive navigation: vertical rail on desktop, horizontal pill bar on narrow screens */}
        <nav
          aria-label="Settings sections"
          className="sm:w-[176px] shrink-0 p-[12px] flex flex-row sm:flex-col items-center sm:items-stretch gap-[4px] overflow-x-auto sm:overflow-visible border-b sm:border-b-0 sm:border-r"
          style={{
            background: 'var(--bg-sidebar)',
            borderColor: 'var(--border)',
          }}
        >
          <div
            className="hidden sm:block px-[10px] pb-[8px] pt-[4px] text-[15px] font-medium"
            style={{ color: 'var(--text-primary)' }}
          >
            Settings
          </div>
          {navItems.map((item) => {
            const active = tab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                aria-current={active ? 'page' : undefined}
                onClick={() => setTab(item.id)}
                className="gf-press gf-focus h-[32px] px-[10px] rounded-[7px] flex items-center gap-[8px] text-[13px] cursor-pointer border-0 text-left whitespace-nowrap shrink-0 transition-colors"
                style={{
                  background: active ? 'var(--bg-raised)' : 'transparent',
                  color: active ? 'var(--text-primary)' : 'var(--text-secondary)',
                  fontWeight: active ? 500 : 400,
                }}
              >
                <span style={{ color: active ? 'var(--text-primary)' : 'var(--text-muted)' }}>
                  {item.icon}
                </span>
                <span>{item.label}</span>
              </button>
            );
          })}
        </nav>

        {/* Right content column */}
        <div className="flex-1 min-w-0 min-h-0 flex flex-col" style={{ background: 'var(--bg-toolbar)' }}>
          {/* Quiet sticky header */}
          <header
            className="h-[48px] px-[20px] flex items-center justify-between shrink-0"
            style={{ borderBottom: '1px solid var(--border)' }}
          >
            <h2 className="m-0 text-[15px] font-medium" style={{ color: 'var(--text-primary)' }}>
              {navItems.find((n) => n.id === tab)?.label}
            </h2>
            <button
              type="button"
              aria-label="Close settings"
              onClick={onClose}
              className="gf-press gf-focus w-[28px] h-[28px] rounded-[7px] flex items-center justify-center cursor-pointer bg-transparent border-0 hover:bg-[var(--bg-hover)]"
              style={{ color: 'var(--text-muted)' }}
            >
              <X size={15} />
            </button>
          </header>

          {/* Animated scrollable panel content with masked fade edges */}
          <div
            key={tab}
            className="gf-settings-panel gf-scroll-mask flex-1 min-h-0 overflow-y-auto p-[20px] flex flex-col gap-[20px]"
          >
            {tab === 'appearance' && (() => {
              const currentTheme = THEMES.find((t) => t.id === config.theme) ?? THEMES[0];
              const pairedStyleLabel =
                FOLDER_STYLES.find((s) => s.id === currentTheme.folderStyle)?.label ??
                currentTheme.folderStyle;
              const pairedTintLabel =
                FOLDER_TINTS.find((t) => t.id === currentTheme.folderTint)?.label ??
                currentTheme.folderTint;

              return (
                <>
                  {/* 1. Theme Picker */}
                  <SettingsSection
                    title="Theme"
                    action={
                      <div className="flex items-center gap-[12px]">
                        <InlineToggle
                          label="Pair style"
                          checked={prefs.pairThemeAccent}
                          onChange={(val) =>
                            onUpdatePrefs({
                              ...prefs,
                              pairThemeAccent: val,
                              pairFolderTint: val,
                              pairBgPattern: val,
                            })
                          }
                        />
                        <InlineToggle
                          label="Auto"
                          checked={prefs.followSystemTheme}
                          onChange={(val) => onUpdatePrefs({ ...prefs, followSystemTheme: val })}
                        />
                      </div>
                    }
                  >
                    {/* Quiet segmented filter bar */}
                    <div
                      className="inline-flex items-center gap-[2px] p-[2px] rounded-[8px] self-start flex-wrap"
                      style={{
                        background: 'var(--bg-card)',
                        border: '1px solid var(--border)',
                      }}
                    >
                      {(['All', ...THEME_GROUPS] as const).map((g) => {
                        const active = themeFilter === g;
                        return (
                          <button
                            key={g}
                            type="button"
                            onClick={() => setThemeFilter(g)}
                            className="gf-press gf-focus h-[24px] px-[10px] rounded-[6px] text-[12px] cursor-pointer border-0 transition-colors"
                            style={{
                              background: active ? 'var(--bg-raised)' : 'transparent',
                              color: active ? 'var(--text-primary)' : 'var(--text-muted)',
                              fontWeight: active ? 500 : 400,
                            }}
                          >
                            {g}
                          </button>
                        );
                      })}
                    </div>

                    {/* Clean 3-column theme swatch tray — keeps Accent, Folders & Customize visible below */}
                    <div className="grid grid-cols-2 sm:grid-cols-3 gap-[10px] max-h-[196px] overflow-y-auto p-[2px] -m-[2px]">
                      {visibleThemes.map((preset) => {
                        const active = config.theme === preset.id;
                        const [ar, ag, ab] = hexToRgb(preset.accent);
                        const selectedBg = `rgba(${ar}, ${ag}, ${ab}, 0.20)`;
                        const isLight =
                          preset.group === 'Light' || preset.id === 'high-contrast-light';
                        return (
                          <button
                            key={preset.id}
                            type="button"
                            onClick={() => applyPresetTheme(preset.id, hexToRgb(preset.accent))}
                            className="gf-press gf-focus p-[6px] rounded-[14px] text-left cursor-pointer flex flex-col gap-[6px] transition-shadow"
                            style={{
                              background: 'var(--bg-card)',
                              border: active
                                ? '1px solid var(--accent)'
                                : '1px solid var(--border)',
                              boxShadow: active ? '0 0 0 1px var(--accent)' : 'none',
                            }}
                          >
                            <div
                              data-bg-pattern={preset.pattern}
                              className="relative h-[44px] w-full rounded-[8px] overflow-hidden flex"
                              style={{
                                background: preset.bg,
                                border: isLight
                                  ? '1px solid rgba(0,0,0,0.08)'
                                  : '1px solid rgba(255,255,255,0.08)',
                              }}
                            >
                              {preset.pattern !== 'none' && (
                                <div
                                  className="gf-file-area-bg-pattern"
                                  style={{ opacity: isLight ? 0.08 : 0.1 }}
                                />
                              )}
                              <div
                                className="w-[26px] h-full p-[5px] flex flex-col gap-[4px] shrink-0 relative z-[1]"
                                style={{
                                  background: preset.panel,
                                  borderRight: isLight
                                    ? '1px solid rgba(0,0,0,0.06)'
                                    : '1px solid rgba(255,255,255,0.06)',
                                }}
                              >
                                <div
                                  className="w-full h-[3px] rounded-full"
                                  style={{ background: preset.muted, opacity: 0.7 }}
                                />
                                <div
                                  className="w-[70%] h-[3px] rounded-full"
                                  style={{ background: preset.muted, opacity: 0.45 }}
                                />
                              </div>
                              <div className="flex-1 h-full p-[5px] flex flex-col justify-center gap-[4px] relative z-[1]">
                                <div
                                  className="relative h-[13px] rounded-[4px] pl-[7px] pr-[4px] flex items-center overflow-hidden"
                                  style={{ background: selectedBg }}
                                >
                                  <span
                                    className="absolute left-0 top-0 bottom-0 w-[3px]"
                                    style={{ background: preset.accent }}
                                  />
                                  <div
                                    className="w-[68%] h-[3px] rounded-full"
                                    style={{ background: preset.text }}
                                  />
                                </div>
                                <div className="pl-[7px] flex items-center">
                                  <div
                                    className="w-[46%] h-[3px] rounded-full"
                                    style={{ background: preset.muted, opacity: 0.6 }}
                                  />
                                </div>
                              </div>
                            </div>

                            <div className="flex items-center justify-between gap-[6px] px-[2px]">
                              <span className="flex items-center gap-[6px] min-w-0">
                                <span
                                  className="w-[8px] h-[8px] rounded-full shrink-0"
                                  style={{
                                    background: preset.accent,
                                    boxShadow: 'inset 0 0 0 1px rgba(0,0,0,0.12)',
                                  }}
                                />
                                <span
                                  className="text-[12px] truncate"
                                  style={{
                                    color: active
                                      ? 'var(--text-primary)'
                                      : 'var(--text-secondary)',
                                    fontWeight: active ? 500 : 400,
                                  }}
                                >
                                  {preset.name}
                                </span>
                              </span>
                              {active && (
                                <Check
                                  size={12}
                                  strokeWidth={1.75}
                                  style={{ color: 'var(--accent)' }}
                                  className="gf-icon-swap shrink-0"
                                />
                              )}
                            </div>
                          </button>
                        );
                      })}
                    </div>
                  </SettingsSection>

                  {/* 2. Grouped Accent & Selection card */}
                  <div
                    className="rounded-[12px] overflow-hidden"
                    style={{
                      background: 'var(--bg-card)',
                      border: '1px solid var(--border)',
                    }}
                  >
                    <div
                      className="p-[14px] flex flex-col gap-[12px]"
                      style={{ borderBottom: '1px solid var(--border)' }}
                    >
                      <div className="flex items-center justify-between gap-[8px]">
                        <span
                          className="text-[13px] font-medium"
                          style={{ color: 'var(--text-primary)' }}
                        >
                          Accent color
                        </span>
                        <label
                          title="Pick custom accent color"
                          className="gf-press h-[26px] px-[8px] rounded-[6px] flex items-center gap-[6px] cursor-pointer text-[12px] font-mono-num"
                          style={{
                            border: '1px solid var(--border-strong)',
                            background: 'var(--bg-toolbar)',
                            color: 'var(--text-secondary)',
                          }}
                        >
                          <span
                            className="w-[10px] h-[10px] rounded-full shrink-0"
                            style={{ background: accentHex }}
                          />
                          <span>{accentHex.toUpperCase()}</span>
                          <input
                            type="color"
                            value={accentHex}
                            onChange={(e) => {
                              const h = e.target.value.replace('#', '');
                              if (h.length === 6) {
                                onUpdate({
                                  ...config,
                                  accent_rgb: [
                                    parseInt(h.slice(0, 2), 16),
                                    parseInt(h.slice(2, 4), 16),
                                    parseInt(h.slice(4, 6), 16),
                                  ],
                                });
                              }
                            }}
                            className="sr-only"
                          />
                        </label>
                      </div>
                      <div className="flex items-center gap-[8px] flex-wrap">
                        {ACCENT_SWATCHES.map((sw) => {
                          const active =
                            config.accent_rgb[0] === sw.rgb[0] &&
                            config.accent_rgb[1] === sw.rgb[1] &&
                            config.accent_rgb[2] === sw.rgb[2];
                          const col = `rgb(${sw.rgb[0]}, ${sw.rgb[1]}, ${sw.rgb[2]})`;
                          return (
                            <button
                              key={sw.name}
                              type="button"
                              title={sw.name}
                              aria-label={`Accent ${sw.name}`}
                              onClick={() => onUpdate({ ...config, accent_rgb: sw.rgb })}
                              className="gf-press gf-focus w-[24px] h-[24px] rounded-full flex items-center justify-center cursor-pointer border-0"
                              style={{
                                background: col,
                                outline: active ? '2px solid var(--text-primary)' : 'none',
                                outlineOffset: 2,
                              }}
                            >
                              {active && <Check size={12} style={{ color: 'var(--on-accent)' }} />}
                            </button>
                          );
                        })}
                      </div>
                    </div>

                    <div className="px-[14px] py-[10px] flex items-center justify-between gap-[12px]">
                      <span className="text-[13px]" style={{ color: 'var(--text-secondary)' }}>
                        Row selection
                      </span>
                      <SegmentedControl
                        value={prefs.selectionStyle}
                        onChange={(v) => onUpdatePrefs({ ...prefs, selectionStyle: v })}
                        options={[
                          { id: 'bar', label: 'Bar' },
                          { id: 'fill', label: 'Fill' },
                          { id: 'outline', label: 'Outline' },
                        ]}
                      />
                    </div>
                  </div>

                  {/* 3. Folder Icons */}
                  <SettingsSection
                    title="Folder icons"
                    action={
                      prefs.pairFolderTint ? (
                        <span className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                          {pairedStyleLabel} · {pairedTintLabel}
                        </span>
                      ) : undefined
                    }
                  >
                    <div className="grid grid-cols-3 sm:grid-cols-6 gap-[8px]">
                      {FOLDER_STYLES.map((fs) => {
                        const active = prefs.pairFolderTint
                          ? currentTheme.folderStyle === fs.id
                          : prefs.folderStyle === fs.id;
                        return (
                          <button
                            key={fs.id}
                            type="button"
                            onClick={() =>
                              onUpdatePrefs({ ...prefs, folderStyle: fs.id, pairFolderTint: false })
                            }
                            className="group gf-press gf-focus py-[10px] px-[4px] rounded-[10px] flex flex-col items-center gap-[6px] text-[12px] cursor-pointer transition-colors"
                            style={{
                              background: active ? 'var(--bg-raised)' : 'var(--bg-card)',
                              color: active ? 'var(--text-primary)' : 'var(--text-secondary)',
                              border: active
                                ? '1px solid var(--border-strong)'
                                : '1px solid var(--border)',
                            }}
                          >
                            <FolderGlyph style={fs.id} size={32} />
                            <span className="truncate max-w-full">{fs.label.split(' ')[0]}</span>
                          </button>
                        );
                      })}
                    </div>
                    <div className="flex items-center gap-[8px] flex-wrap">
                      {FOLDER_TINTS.map((ft) => {
                        const active = prefs.pairFolderTint
                          ? currentTheme.folderTint === ft.id
                          : prefs.folderTint === ft.id;
                        return (
                          <button
                            key={ft.id}
                            type="button"
                            onClick={() =>
                              onUpdatePrefs({ ...prefs, folderTint: ft.id, pairFolderTint: false })
                            }
                            className="gf-press gf-focus h-[28px] px-[10px] rounded-[7px] flex items-center gap-[6px] text-[12px] cursor-pointer transition-colors"
                            style={{
                              background: active ? 'var(--bg-raised)' : 'var(--bg-card)',
                              color: active ? 'var(--text-primary)' : 'var(--text-secondary)',
                              border: active
                                ? '1px solid var(--border-strong)'
                                : '1px solid var(--border)',
                            }}
                          >
                            <span
                              className="w-[9px] h-[9px] rounded-[3px]"
                              style={{ background: ft.front }}
                            />
                            <span>{ft.label}</span>
                          </button>
                        );
                      })}
                    </div>
                  </SettingsSection>

                  {/* 4. Progressive disclosure group: Customize */}
                  <SettingsSection title="Customize">
                  <div
                    className="rounded-[12px] overflow-hidden"
                    style={{
                      background: 'var(--bg-card)',
                      border: '1px solid var(--border)',
                    }}
                  >
                    {/* Surface & Typography */}
                    <button
                      type="button"
                      onClick={() => setShowAdvancedSurface((v) => !v)}
                      className="gf-focus w-full px-[14px] h-[40px] flex items-center justify-between bg-transparent border-0 cursor-pointer text-[13px] hover:bg-[var(--bg-hover)] transition-colors"
                      style={{
                        color: 'var(--text-primary)',
                        borderBottom: '1px solid var(--border)',
                      }}
                    >
                      <span>Surface & typography</span>
                      <span className="flex items-center gap-[6px] text-[12px]" style={{ color: 'var(--text-muted)' }}>
                        <span>{showAdvancedSurface ? 'Hide' : `${prefs.surfaceContrast} · ${prefs.uiFont}`}</span>
                        <ChevronRight
                          size={14}
                          strokeWidth={1.5}
                          className="transition-transform duration-150"
                          style={{ transform: showAdvancedSurface ? 'rotate(90deg)' : 'rotate(0deg)' }}
                        />
                      </span>
                    </button>
                    {showAdvancedSurface && (
                      <div
                        className="p-[14px] flex flex-col gap-[12px]"
                        style={{
                          background: 'var(--bg-toolbar)',
                          borderBottom: '1px solid var(--border)',
                        }}
                      >
                        <div className="flex flex-wrap gap-[6px]">
                          {SURFACE_TINTS.map((st) => {
                            const active = prefs.surfaceTint === st.id;
                            return (
                              <button
                                key={st.id}
                                type="button"
                                onClick={() => onUpdatePrefs({ ...prefs, surfaceTint: st.id })}
                                className="gf-press gf-focus h-[28px] px-[10px] rounded-[7px] flex items-center gap-[6px] text-[12px] cursor-pointer"
                                style={{
                                  background: active ? 'var(--bg-raised)' : 'var(--bg-card)',
                                  color: active ? 'var(--text-primary)' : 'var(--text-secondary)',
                                  border: active
                                    ? '1px solid var(--border-strong)'
                                    : '1px solid var(--border)',
                                }}
                              >
                                <span
                                  className="w-[9px] h-[9px] rounded-full shrink-0"
                                  style={{
                                    background: st.swatch,
                                    border: '1px solid var(--border-strong)',
                                  }}
                                />
                                <span>{st.label}</span>
                              </button>
                            );
                          })}
                        </div>
                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-[12px]">
                          <div className="flex flex-col gap-[6px]">
                            <span className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                              Contrast
                            </span>
                            <SegmentedControl
                              value={prefs.surfaceContrast}
                              onChange={(v) => onUpdatePrefs({ ...prefs, surfaceContrast: v })}
                              options={[
                                { id: 'soft', label: 'Soft' },
                                { id: 'balanced', label: 'Balanced' },
                                { id: 'high', label: 'High' },
                              ]}
                            />
                          </div>
                          <div className="flex flex-col gap-[6px]">
                            <span className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                              UI font
                            </span>
                            <SegmentedControl
                              value={prefs.uiFont}
                              onChange={(v) => onUpdatePrefs({ ...prefs, uiFont: v })}
                              options={UI_FONTS.map((f) => ({ id: f.id, label: f.label }))}
                            />
                          </div>
                        </div>
                      </div>
                    )}

                    {/* Custom Colors & Saved Themes */}
                    <button
                      type="button"
                      onClick={() => setShowColorEditor((v) => !v)}
                      className="gf-focus w-full px-[14px] h-[40px] flex items-center justify-between bg-transparent border-0 cursor-pointer text-[13px] hover:bg-[var(--bg-hover)] transition-colors"
                      style={{
                        color: 'var(--text-primary)',
                        borderBottom: '1px solid var(--border)',
                      }}
                    >
                      <span>Custom colors & saved themes</span>
                      <span className="flex items-center gap-[6px] text-[12px]" style={{ color: 'var(--text-muted)' }}>
                        <span>
                          {showColorEditor
                            ? 'Hide'
                            : activeOverrideCount > 0
                            ? `${activeOverrideCount} override${activeOverrideCount === 1 ? '' : 's'}`
                            : (prefs.customThemes ?? []).length > 0
                            ? `${prefs.customThemes.length} saved`
                            : 'Edit'}
                        </span>
                        <ChevronRight
                          size={14}
                          strokeWidth={1.5}
                          className="transition-transform duration-150"
                          style={{ transform: showColorEditor ? 'rotate(90deg)' : 'rotate(0deg)' }}
                        />
                      </span>
                    </button>
                    {showColorEditor && (
                      <div
                        className="p-[14px] flex flex-col gap-[12px]"
                        style={{
                          background: 'var(--bg-toolbar)',
                          borderBottom: '1px solid var(--border)',
                        }}
                      >
                        {activeOverrideCount > 0 && (
                          <div className="flex justify-end">
                            <button
                              type="button"
                              onClick={() => onUpdatePrefs({ ...prefs, customColors: {} })}
                              className="gf-press gf-focus h-[24px] px-[8px] rounded-[6px] text-[12px] cursor-pointer border-0 flex items-center gap-[4px]"
                              style={{ background: 'var(--bg-card)', color: 'var(--text-muted)' }}
                            >
                              <RotateCcw size={11} />
                              <span>Reset overrides ({activeOverrideCount})</span>
                            </button>
                          </div>
                        )}
                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-[8px]">
                          {CUSTOM_COLOR_FIELDS.map((field) => {
                            const override = prefs.customColors?.[field.key];
                            const displayHex = override ?? readComputedHex(field.cssVar, '#18181b');
                            return (
                              <div
                                key={field.key}
                                className="h-[34px] px-[10px] rounded-[8px] flex items-center justify-between gap-[8px]"
                                style={{
                                  background: 'var(--bg-card)',
                                  border: override
                                    ? '1px solid var(--accent)'
                                    : '1px solid var(--border)',
                                }}
                              >
                                <span
                                  className="text-[12px] truncate"
                                  style={{ color: 'var(--text-secondary)' }}
                                >
                                  {field.label}
                                </span>
                                <div className="flex items-center gap-[6px] shrink-0">
                                  <input
                                    type="color"
                                    aria-label={`${field.label} color`}
                                    value={displayHex}
                                    onChange={(e) => {
                                      const next: CustomThemeColors = {
                                        ...(prefs.customColors ?? {}),
                                        [field.key]: e.target.value,
                                      };
                                      onUpdatePrefs({ ...prefs, customColors: next });
                                    }}
                                    className="w-[20px] h-[20px] rounded-[4px] cursor-pointer border-0 bg-transparent p-0"
                                  />
                                  <span
                                    className="text-[12px] font-code w-[56px] text-right uppercase"
                                    style={{
                                      color: override
                                        ? 'var(--text-primary)'
                                        : 'var(--text-muted)',
                                    }}
                                  >
                                    {displayHex}
                                  </span>
                                  {override && (
                                    <button
                                      type="button"
                                      title={`Reset ${field.label}`}
                                      aria-label={`Reset ${field.label}`}
                                      onClick={() => {
                                        const next = { ...(prefs.customColors ?? {}) };
                                        delete next[field.key];
                                        onUpdatePrefs({ ...prefs, customColors: next });
                                      }}
                                      className="gf-focus w-[18px] h-[18px] rounded-[4px] flex items-center justify-center bg-transparent border-0 cursor-pointer hover:bg-[var(--bg-hover)]"
                                      style={{ color: 'var(--text-muted)' }}
                                    >
                                      <X size={11} />
                                    </button>
                                  )}
                                </div>
                              </div>
                            );
                          })}
                        </div>
                        <div className="flex items-center gap-[8px]">
                          <input
                            value={newThemeName}
                            onChange={(e) => setNewThemeName(e.target.value)}
                            onKeyDown={(e) => {
                              if (e.key === 'Enter') saveCurrentAsCustomTheme();
                            }}
                            placeholder="Save current look as theme…"
                            className="flex-1 min-w-0 h-[30px] px-[10px] rounded-[7px] text-[12px] outline-none"
                            style={{
                              background: 'var(--bg-card)',
                              border: '1px solid var(--border)',
                              color: 'var(--text-primary)',
                            }}
                          />
                          <button
                            type="button"
                            disabled={!newThemeName.trim()}
                            onClick={saveCurrentAsCustomTheme}
                            className="gf-press gf-focus h-[30px] px-[12px] rounded-[7px] text-[12px] cursor-pointer border-0 disabled:opacity-40"
                            style={{
                              background: 'var(--accent)',
                              color: 'var(--on-accent)',
                            }}
                          >
                            Save
                          </button>
                        </div>
                        {(prefs.customThemes ?? []).length > 0 && (
                          <div className="flex flex-wrap gap-[6px]">
                            {(prefs.customThemes ?? []).map((ct) => {
                              const swatch = ct.colors.bgWindow ?? '#18181b';
                              const acc = `rgb(${ct.accentRgb[0]}, ${ct.accentRgb[1]}, ${ct.accentRgb[2]})`;
                              return (
                                <div
                                  key={ct.id}
                                  className="h-[28px] pl-[8px] pr-[4px] rounded-[7px] flex items-center gap-[6px]"
                                  style={{
                                    background: 'var(--bg-card)',
                                    border: '1px solid var(--border)',
                                  }}
                                >
                                  <button
                                    type="button"
                                    onClick={() => applySavedCustomTheme(ct)}
                                    className="gf-focus flex items-center gap-[6px] bg-transparent border-0 cursor-pointer p-0 text-[12px]"
                                    style={{ color: 'var(--text-primary)' }}
                                  >
                                    <span
                                      className="w-[10px] h-[10px] rounded-[3px]"
                                      style={{
                                        background: swatch,
                                        boxShadow: `inset 0 0 0 2px ${acc}`,
                                      }}
                                    />
                                    <span>{ct.name}</span>
                                  </button>
                                  <button
                                    type="button"
                                    aria-label={`Delete theme ${ct.name}`}
                                    onClick={() =>
                                      onUpdatePrefs({
                                        ...prefs,
                                        customThemes: (prefs.customThemes ?? []).filter(
                                          (t) => t.id !== ct.id
                                        ),
                                      })
                                    }
                                    className="gf-focus w-[20px] h-[20px] rounded-[4px] flex items-center justify-center bg-transparent border-0 cursor-pointer hover:bg-[var(--bg-hover)]"
                                    style={{ color: 'var(--text-muted)' }}
                                  >
                                    <Trash2 size={11} />
                                  </button>
                                </div>
                              );
                            })}
                          </div>
                        )}
                      </div>
                    )}

                    {/* Label Tags */}
                    <button
                      type="button"
                      onClick={() => setShowTagsEditor((v) => !v)}
                      className="gf-focus w-full px-[14px] h-[40px] flex items-center justify-between bg-transparent border-0 cursor-pointer text-[13px] hover:bg-[var(--bg-hover)] transition-colors"
                      style={{
                        color: 'var(--text-primary)',
                        borderBottom: '1px solid var(--border)',
                      }}
                    >
                      <span>Label tags</span>
                      <span className="flex items-center gap-[6px] text-[12px]" style={{ color: 'var(--text-muted)' }}>
                        <span>{showTagsEditor ? 'Hide' : `${prefs.customTags.length} tags`}</span>
                        <ChevronRight
                          size={14}
                          strokeWidth={1.5}
                          className="transition-transform duration-150"
                          style={{ transform: showTagsEditor ? 'rotate(90deg)' : 'rotate(0deg)' }}
                        />
                      </span>
                    </button>
                    {showTagsEditor && (
                      <div
                        className="p-[14px] flex flex-col gap-[8px]"
                        style={{
                          background: 'var(--bg-toolbar)',
                          borderBottom: '1px solid var(--border)',
                        }}
                      >
                        {prefs.customTags.map((tag, idx) => (
                          <div key={tag.id} className="flex items-center gap-[8px]">
                            <input
                              type="color"
                              aria-label={`${tag.label} color`}
                              value={tag.color}
                              onChange={(e) => {
                                const next = prefs.customTags.map((t, i) =>
                                  i === idx ? { ...t, color: e.target.value } : t
                                );
                                onUpdatePrefs({ ...prefs, customTags: next });
                              }}
                              className="w-[24px] h-[24px] rounded-[5px] cursor-pointer border-0 bg-transparent p-0 shrink-0"
                            />
                            <input
                              aria-label={`Tag name ${idx + 1}`}
                              value={tag.label}
                              onChange={(e) => {
                                const next = prefs.customTags.map((t, i) =>
                                  i === idx ? { ...t, label: e.target.value } : t
                                );
                                onUpdatePrefs({ ...prefs, customTags: next });
                              }}
                              className="flex-1 min-w-0 h-[28px] px-[10px] rounded-[7px] text-[12px] outline-none"
                              style={{
                                background: 'var(--bg-card)',
                                border: '1px solid var(--border)',
                                color: 'var(--text-primary)',
                              }}
                            />
                            {prefs.customTags.length > 1 && (
                              <button
                                type="button"
                                aria-label={`Remove ${tag.label}`}
                                onClick={() =>
                                  onUpdatePrefs({
                                    ...prefs,
                                    customTags: prefs.customTags.filter((_, i) => i !== idx),
                                  })
                                }
                                className="gf-press gf-focus w-[24px] h-[24px] rounded-[6px] flex items-center justify-center bg-transparent border-0 cursor-pointer hover:bg-[var(--bg-hover)] shrink-0"
                                style={{ color: 'var(--text-muted)' }}
                              >
                                <X size={12} />
                              </button>
                            )}
                          </div>
                        ))}
                        <button
                          type="button"
                          onClick={() =>
                            onUpdatePrefs({
                              ...prefs,
                              customTags: [
                                ...prefs.customTags,
                                { id: `tag_${Date.now()}`, label: 'Tag', color: '#8ab4f8' },
                              ],
                            })
                          }
                          className="gf-press gf-focus self-start h-[28px] px-[10px] rounded-[7px] text-[12px] cursor-pointer border-0"
                          style={{ background: 'var(--bg-card)', color: 'var(--text-secondary)' }}
                        >
                          Add tag
                        </button>
                      </div>
                    )}

                    {/* Import / Export Presets */}
                    <button
                      type="button"
                      onClick={() => setShowPresetsPanel((v) => !v)}
                      className="gf-focus w-full px-[14px] h-[40px] flex items-center justify-between bg-transparent border-0 cursor-pointer text-[13px] hover:bg-[var(--bg-hover)] transition-colors"
                      style={{ color: 'var(--text-primary)' }}
                    >
                      <span>Import & export</span>
                      <span className="flex items-center gap-[6px] text-[12px]" style={{ color: 'var(--text-muted)' }}>
                        <span>{showPresetsPanel ? 'Hide' : 'JSON'}</span>
                        <ChevronRight
                          size={14}
                          strokeWidth={1.5}
                          className="transition-transform duration-150"
                          style={{ transform: showPresetsPanel ? 'rotate(90deg)' : 'rotate(0deg)' }}
                        />
                      </span>
                    </button>
                    {showPresetsPanel && (
                      <div
                        className="p-[14px] flex items-center gap-[8px] flex-wrap"
                        style={{
                          background: 'var(--bg-toolbar)',
                          borderTop: '1px solid var(--border)',
                        }}
                      >
                        <button
                          type="button"
                          onClick={() => {
                            navigator.clipboard
                              .writeText(exportAppearanceJson(prefs, config))
                              .catch(() => {});
                            flashPresetMsg('Copied JSON');
                          }}
                          className="gf-press gf-focus h-[28px] px-[10px] rounded-[7px] text-[12px] cursor-pointer flex items-center gap-[6px]"
                          style={{
                            background: 'var(--bg-card)',
                            border: '1px solid var(--border)',
                            color: 'var(--text-secondary)',
                          }}
                        >
                          <Copy size={12} />
                          <span>Copy</span>
                        </button>
                        <button
                          type="button"
                          onClick={async () => {
                            try {
                              const raw = await navigator.clipboard.readText();
                              const imported = parseImportedAppearance(raw, prefs);
                              if (imported) {
                                onUpdatePrefs(imported.prefs);
                                if (imported.theme || imported.accent_rgb) {
                                  onUpdate({
                                    ...config,
                                    ...(imported.theme ? { theme: imported.theme } : {}),
                                    ...(imported.accent_rgb
                                      ? { accent_rgb: imported.accent_rgb }
                                      : {}),
                                  });
                                }
                                flashPresetMsg('Preset applied');
                              } else {
                                flashPresetMsg('Invalid JSON');
                              }
                            } catch {
                              flashPresetMsg('Clipboard unavailable');
                            }
                          }}
                          className="gf-press gf-focus h-[28px] px-[10px] rounded-[7px] text-[12px] cursor-pointer"
                          style={{
                            background: 'var(--bg-card)',
                            border: '1px solid var(--border)',
                            color: 'var(--text-secondary)',
                          }}
                        >
                          Paste
                        </button>
                        <button
                          type="button"
                          onClick={() => {
                            const json = exportAppearanceJson(prefs, config);
                            const blob = new Blob([json], { type: 'application/json' });
                            const url = URL.createObjectURL(blob);
                            const a = document.createElement('a');
                            a.href = url;
                            a.download = `glidefiles-theme-${config.theme}.json`;
                            a.click();
                            URL.revokeObjectURL(url);
                            flashPresetMsg('Downloaded JSON');
                          }}
                          className="gf-press gf-focus h-[28px] px-[10px] rounded-[7px] text-[12px] cursor-pointer flex items-center gap-[6px]"
                          style={{
                            background: 'var(--bg-card)',
                            border: '1px solid var(--border)',
                            color: 'var(--text-secondary)',
                          }}
                        >
                          <Download size={12} />
                          <span>Export</span>
                        </button>
                        <button
                          type="button"
                          onClick={() => importFileRef.current?.click()}
                          className="gf-press gf-focus h-[28px] px-[10px] rounded-[7px] text-[12px] cursor-pointer flex items-center gap-[6px]"
                          style={{
                            background: 'var(--bg-card)',
                            border: '1px solid var(--border)',
                            color: 'var(--text-secondary)',
                          }}
                        >
                          <Upload size={12} />
                          <span>Import</span>
                        </button>
                        <input
                          ref={importFileRef}
                          type="file"
                          accept=".json,application/json"
                          className="sr-only"
                          onChange={async (e) => {
                            const file = e.target.files?.[0];
                            e.target.value = '';
                            if (!file) return;
                            try {
                              const raw = await file.text();
                              const imported = parseImportedAppearance(raw, prefs);
                              if (imported) {
                                onUpdatePrefs(imported.prefs);
                                if (imported.theme || imported.accent_rgb) {
                                  onUpdate({
                                    ...config,
                                    ...(imported.theme ? { theme: imported.theme } : {}),
                                    ...(imported.accent_rgb
                                      ? { accent_rgb: imported.accent_rgb }
                                      : {}),
                                  });
                                }
                                flashPresetMsg('Imported theme');
                              } else {
                                flashPresetMsg('Invalid theme file');
                              }
                            } catch {
                              flashPresetMsg('Could not read file');
                            }
                          }}
                        />
                        {presetMsg && (
                          <span className="text-[12px]" style={{ color: 'var(--accent)' }}>
                            {presetMsg}
                          </span>
                        )}
                      </div>
                    )}
                  </div>
                  </SettingsSection>
                </>
              );
            })()}

            {tab === 'background' && (() => {
              const isHc =
                config.theme === 'high-contrast-dark' || config.theme === 'high-contrast-light';
              const activeTheme = THEMES.find((t) => t.id === config.theme);
              const activePattern = isHc
                ? 'none'
                : prefs.pairBgPattern
                ? activeTheme?.pattern ?? 'none'
                : prefs.bgPattern;
              return (
                <>
                  {/* Live preview well */}
                  <div
                    className="relative h-[112px] rounded-[12px] overflow-hidden flex border"
                    style={{
                      background: 'var(--bg-panel)',
                      borderColor: 'var(--border-strong)',
                    }}
                  >
                    {!isHc && (
                      <div className="gf-file-area-bg" aria-hidden="true">
                        <div className="gf-file-area-bg-image" />
                        <div className="gf-file-area-bg-pattern" />
                      </div>
                    )}
                    <div
                      className="w-[104px] h-full p-[12px] flex flex-col gap-[8px] shrink-0 relative z-[1]"
                      style={{
                        background: 'var(--bg-sidebar)',
                        borderRight: '1px solid var(--border)',
                      }}
                    >
                      <div className="h-[6px] w-[58%] rounded-full" style={{ background: 'var(--text-muted)', opacity: 0.55 }} />
                      <div className="h-[6px] w-[76%] rounded-full" style={{ background: 'var(--text-muted)', opacity: 0.35 }} />
                      <div className="h-[6px] w-[48%] rounded-full" style={{ background: 'var(--text-muted)', opacity: 0.35 }} />
                    </div>
                    <div className="flex-1 p-[16px] flex flex-col justify-center gap-[8px] relative z-[1]">
                      <div
                        className="relative h-[28px] px-[12px] rounded-[7px] flex items-center gap-[10px]"
                        style={{ background: 'var(--accent-selected)' }}
                      >
                        <span
                          className="absolute left-0 top-[5px] bottom-[5px] w-[3px] rounded-full"
                          style={{ background: 'var(--accent)' }}
                        />
                        <FolderGlyph style={activeTheme?.folderStyle ?? prefs.folderStyle} size={18} />
                        <span className="text-[13px]" style={{ color: 'var(--text-primary)' }}>
                          Projects
                        </span>
                        <span className="ml-auto text-[12px] font-mono-num" style={{ color: 'var(--text-muted)' }}>
                          14 items
                        </span>
                      </div>
                      <div className="h-[24px] px-[12px] flex items-center gap-[10px]">
                        <FolderGlyph style={activeTheme?.folderStyle ?? prefs.folderStyle} size={18} />
                        <span className="text-[13px]" style={{ color: 'var(--text-secondary)' }}>
                          Documents
                        </span>
                        <span className="ml-auto text-[12px] font-mono-num" style={{ color: 'var(--text-muted)' }}>
                          8 items
                        </span>
                      </div>
                    </div>
                  </div>

                  {isHc && (
                    <div className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                      Background patterns and images are disabled automatically on High Contrast themes for maximum legibility.
                    </div>
                  )}

                  <SettingsSection
                    title="Pattern"
                    action={
                      <InlineToggle
                        label="Match theme"
                        checked={prefs.pairBgPattern}
                        onChange={(val) => onUpdatePrefs({ ...prefs, pairBgPattern: val })}
                      />
                    }
                  >
                    <div className="grid grid-cols-2 sm:grid-cols-4 gap-[8px]">
                      {BACKGROUND_PATTERNS.map((p) => {
                        const active = activePattern === p.id;
                        return (
                          <button
                            key={p.id}
                            type="button"
                            onClick={() =>
                              onUpdatePrefs({ ...prefs, bgPattern: p.id, pairBgPattern: false })
                            }
                            className="gf-press gf-focus p-[6px] rounded-[14px] flex flex-col gap-[6px] cursor-pointer text-left"
                            style={{
                              background: 'var(--bg-panel)',
                              border: active ? '1px solid var(--accent)' : '1px solid var(--border)',
                              boxShadow: active ? '0 0 0 1px var(--accent)' : 'none',
                            }}
                          >
                            <div
                              data-bg-pattern={p.id}
                              className="h-[36px] w-full rounded-[8px] relative overflow-hidden"
                              style={{
                                background: 'var(--bg-window)',
                                border: '1px solid var(--border)',
                              }}
                            >
                              <div
                                className="gf-file-area-bg-pattern"
                                style={{ opacity: p.id === 'none' ? 0 : 0.14 }}
                              />
                            </div>
                            <div className="flex items-center justify-between px-[2px]">
                              <span className="text-[12px]" style={{ color: active ? 'var(--text-primary)' : 'var(--text-secondary)' }}>
                                {p.label}
                              </span>
                              {active && <Check size={12} style={{ color: 'var(--accent)' }} />}
                            </div>
                          </button>
                        );
                      })}
                    </div>

                    {activePattern !== 'none' && (
                      <div className="pt-[4px]">
                        <SliderRow
                          label="Intensity"
                          value={Math.round(prefs.bgPatternOpacity * 100)}
                          min={2}
                          max={14}
                          unit="%"
                          onChange={(val) =>
                            onUpdatePrefs({ ...prefs, bgPatternOpacity: val / 100 })
                          }
                        />
                      </div>
                    )}
                  </SettingsSection>

                  <SettingsSection
                    title="Custom image"
                    action={
                      prefs.bgImageDataUrl ? (
                        <button
                          type="button"
                          onClick={() => onUpdatePrefs({ ...prefs, bgImageDataUrl: null })}
                          className="gf-press gf-focus h-[24px] px-[8px] rounded-[6px] text-[12px] cursor-pointer border-0 flex items-center gap-[4px]"
                          style={{ background: 'var(--bg-card)', color: 'var(--text-muted)' }}
                        >
                          <RotateCcw size={11} />
                          <span>Remove</span>
                        </button>
                      ) : undefined
                    }
                  >
                    <div
                      onDragOver={(e) => {
                        e.preventDefault();
                        setBgDragOver(true);
                      }}
                      onDragLeave={() => setBgDragOver(false)}
                      onDrop={(e) => {
                        e.preventDefault();
                        setBgDragOver(false);
                        handleBgImageFile(e.dataTransfer.files?.[0]);
                      }}
                      onClick={() => bgImageFileRef.current?.click()}
                      role="button"
                      tabIndex={0}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter' || e.key === ' ') {
                          e.preventDefault();
                          bgImageFileRef.current?.click();
                        }
                      }}
                      className="gf-press gf-focus p-[16px] rounded-[12px] flex items-center justify-center gap-[12px] cursor-pointer transition-colors"
                      style={{
                        background: bgDragOver ? 'var(--accent-soft)' : 'var(--bg-card)',
                        border: bgDragOver
                          ? '1.5px dashed var(--accent)'
                          : '1px dashed var(--border-strong)',
                      }}
                    >
                      <Upload size={16} style={{ color: 'var(--text-muted)' }} />
                      <div className="flex flex-col">
                        <span className="text-[13px]" style={{ color: 'var(--text-primary)' }}>
                          {prefs.bgImageDataUrl
                            ? 'Drop a new image or click to replace'
                            : 'Drop an image here or click to browse'}
                        </span>
                        <span className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                          PNG, JPEG, or WebP · Max 3 MB · Stays behind files with blur and dim
                        </span>
                      </div>
                      <input
                        ref={bgImageFileRef}
                        type="file"
                        accept="image/png,image/jpeg,image/webp"
                        className="sr-only"
                        onChange={(e) => {
                          handleBgImageFile(e.target.files?.[0]);
                          e.target.value = '';
                        }}
                      />
                    </div>

                    {presetMsg && (
                      <span className="text-[12px]" style={{ color: 'var(--accent)' }}>
                        {presetMsg}
                      </span>
                    )}

                    {prefs.bgImageDataUrl && (
                      <div className="flex flex-col gap-[8px] pt-[4px]">
                        <SliderRow
                          label="Opacity"
                          value={Math.round(prefs.bgImageOpacity * 100)}
                          min={5}
                          max={45}
                          unit="%"
                          onChange={(val) =>
                            onUpdatePrefs({ ...prefs, bgImageOpacity: val / 100 })
                          }
                        />
                        <SliderRow
                          label="Blur"
                          value={prefs.bgImageBlur}
                          min={0}
                          max={24}
                          unit="px"
                          onChange={(val) => onUpdatePrefs({ ...prefs, bgImageBlur: val })}
                        />
                      </div>
                    )}
                  </SettingsSection>
                </>
              );
            })()}

            {tab === 'layout' && (
              <>
                <SettingsSection title="Density preset">
                  <SegmentedControl
                    value={
                      (['compact', 'comfortable', 'spacious'] as DensityPresetId[]).find((pid) => {
                        const p = DENSITY_PRESETS[pid];
                        return (
                          prefs.rowHeight === p.rowHeight &&
                          prefs.fontSize === p.fontSize &&
                          prefs.cornerRadius === p.cornerRadius
                        );
                      }) ?? ''
                    }
                    onChange={(pid) => {
                      const p = DENSITY_PRESETS[pid as DensityPresetId];
                      if (!p) return;
                      onUpdatePrefs({
                        ...prefs,
                        rowHeight: p.rowHeight,
                        fontSize: p.fontSize,
                        cornerRadius: p.cornerRadius,
                      });
                    }}
                    options={[
                      { id: 'compact', label: 'Compact' },
                      { id: 'comfortable', label: 'Comfortable' },
                      { id: 'spacious', label: 'Spacious' },
                    ]}
                  />
                </SettingsSection>

                <SettingsSection title="Dimensions">
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-x-[20px] gap-y-[14px]">
                    <SliderRow
                      label="List row height"
                      value={prefs.rowHeight}
                      min={28}
                      max={44}
                      unit="px"
                      onChange={(v) => onUpdatePrefs({ ...prefs, rowHeight: v })}
                    />
                    <SliderRow
                      label="Font size"
                      value={prefs.fontSize}
                      min={12}
                      max={16}
                      unit="px"
                      onChange={(v) => onUpdatePrefs({ ...prefs, fontSize: v })}
                    />
                    <SliderRow
                      label="Corner radius"
                      value={prefs.cornerRadius}
                      min={4}
                      max={14}
                      unit="px"
                      onChange={(v) => onUpdatePrefs({ ...prefs, cornerRadius: v })}
                    />
                    <SliderRow
                      label="Grid gap"
                      value={prefs.gridGap}
                      min={4}
                      max={24}
                      unit="px"
                      onChange={(v) => onUpdatePrefs({ ...prefs, gridGap: v })}
                    />
                  </div>
                  <div className="pt-[4px]">
                    <SliderRow
                      label="Hidden item opacity"
                      value={Math.round(prefs.hiddenOpacity * 100)}
                      min={35}
                      max={100}
                      unit="%"
                      onChange={(v) => onUpdatePrefs({ ...prefs, hiddenOpacity: v / 100 })}
                    />
                  </div>
                </SettingsSection>

                <SettingsSection title="Grid & chrome">
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-[12px]">
                    <div className="flex flex-col gap-[6px]">
                      <span className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                        Icon size
                      </span>
                      <SegmentedControl
                        value={iconSize}
                        onChange={(sz) => onChangeIconSize(sz)}
                        options={[
                          { id: 'medium', label: 'Medium' },
                          { id: 'large', label: 'Large' },
                        ]}
                      />
                    </div>
                    <div className="flex flex-col gap-[6px]">
                      <span className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                        Thumbnail fit
                      </span>
                      <SegmentedControl
                        value={prefs.gridFit}
                        onChange={(m: GridFitId) => onUpdatePrefs({ ...prefs, gridFit: m })}
                        options={[
                          { id: 'contain', label: 'Fit' },
                          { id: 'cover', label: 'Cover' },
                        ]}
                      />
                    </div>
                    <div className="flex flex-col gap-[6px]">
                      <span className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                        Grid labels
                      </span>
                      <SegmentedControl
                        value={String(prefs.gridLabelLines)}
                        onChange={(v) =>
                          onUpdatePrefs({ ...prefs, gridLabelLines: v === '1' ? 1 : 2 })
                        }
                        options={[
                          { id: '1', label: '1 line' },
                          { id: '2', label: '2 lines' },
                        ]}
                      />
                    </div>
                    <div className="flex flex-col gap-[6px]">
                      <span className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                        Breadcrumbs
                      </span>
                      <SegmentedControl
                        value={prefs.breadcrumbStyle}
                        onChange={(bs: BreadcrumbStyleId) =>
                          onUpdatePrefs({ ...prefs, breadcrumbStyle: bs })
                        }
                        options={[
                          { id: 'chips', label: 'Chips' },
                          { id: 'classic', label: 'Classic' },
                        ]}
                      />
                    </div>
                  </div>
                  <div className="flex flex-col gap-[6px] pt-[2px]">
                    <span className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                      Tab style
                    </span>
                    <SegmentedControl
                      value={prefs.tabStyle}
                      onChange={(ts: TabStyleId) => onUpdatePrefs({ ...prefs, tabStyle: ts })}
                      options={[
                        { id: 'underline', label: 'Underline' },
                        { id: 'pill', label: 'Pill' },
                        { id: 'flush', label: 'Flush' },
                      ]}
                    />
                  </div>
                </SettingsSection>

                <SettingsSection title="Sidebar">
                  <ToggleRow
                    label="Compact icon-only rail"
                    checked={prefs.sidebarCompact}
                    onChange={(val) => onUpdatePrefs({ ...prefs, sidebarCompact: val })}
                  />
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-[10px] pt-[2px]">
                    <ToggleRow
                      label="Quick access"
                      checked={prefs.showQuickAccess}
                      onChange={(val) => onUpdatePrefs({ ...prefs, showQuickAccess: val })}
                    />
                    <ToggleRow
                      label="Pinned"
                      checked={prefs.showPinned}
                      onChange={(val) => onUpdatePrefs({ ...prefs, showPinned: val })}
                    />
                    <ToggleRow
                      label="Recent"
                      checked={prefs.showRecent}
                      onChange={(val) => onUpdatePrefs({ ...prefs, showRecent: val })}
                    />
                    <ToggleRow
                      label="Drives"
                      checked={prefs.showDrives}
                      onChange={(val) => onUpdatePrefs({ ...prefs, showDrives: val })}
                    />
                  </div>
                </SettingsSection>

                <SettingsSection title="Display">
                  <ToggleRow
                    label="Alternating row stripes"
                    checked={prefs.zebraRows}
                    onChange={(val) => onUpdatePrefs({ ...prefs, zebraRows: val })}
                  />
                  <ToggleRow
                    label="Show status bar"
                    checked={prefs.showStatusBar}
                    onChange={(val) => onUpdatePrefs({ ...prefs, showStatusBar: val })}
                  />
                </SettingsSection>

                <SettingsSection title="Context menu">
                  <ContextMenuCustomizer prefs={prefs} onUpdatePrefs={onUpdatePrefs} />
                </SettingsSection>
              </>
            )}

            {tab === 'behavior' && (
              <>
                <SettingsSection title="Startup">
                  <SegmentedControl
                    value={prefs.openBehavior}
                    onChange={(id) => onUpdatePrefs({ ...prefs, openBehavior: id })}
                    options={[
                      { id: 'home', label: 'Home' },
                      { id: 'last', label: 'Last folder' },
                      { id: 'thispc', label: 'This PC' },
                    ]}
                  />
                  <p className="m-0 text-[12px]" style={{ color: 'var(--text-muted)' }}>
                    Window size, position, and sidebar width are saved automatically.
                  </p>
                </SettingsSection>

                <SettingsSection title="Formatting">
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-[12px]">
                    <div className="flex flex-col gap-[6px]">
                      <span className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                        Dates
                      </span>
                      <SegmentedControl
                        value={prefs.dateFormat}
                        onChange={(m) => onUpdatePrefs({ ...prefs, dateFormat: m })}
                        options={[
                          { id: 'absolute', label: 'Absolute' },
                          { id: 'relative', label: 'Relative' },
                        ]}
                      />
                    </div>
                    <div className="flex flex-col gap-[6px]">
                      <span className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                        Size units
                      </span>
                      <SegmentedControl
                        value={prefs.sizeUnits}
                        onChange={(u) => onUpdatePrefs({ ...prefs, sizeUnits: u })}
                        options={[
                          { id: 'binary', label: 'Binary (1024)' },
                          { id: 'decimal', label: 'Decimal (1000)' },
                        ]}
                      />
                    </div>
                  </div>
                </SettingsSection>

                <SettingsSection title="Interaction">
                  <ToggleRow
                    label="Show hidden items"
                    checked={config.show_hidden}
                    onChange={(val) => onUpdate({ ...config, show_hidden: val })}
                  />
                  <ToggleRow
                    label="Confirm before moving to Trash"
                    checked={config.confirm_delete}
                    onChange={(val) => onUpdate({ ...config, confirm_delete: val })}
                  />
                  <ToggleRow
                    label="Single-click to open items"
                    checked={prefs.singleClickOpen}
                    onChange={(val) => onUpdatePrefs({ ...prefs, singleClickOpen: val })}
                  />
                  <ToggleRow
                    label="Show file extensions"
                    checked={prefs.showExtensions}
                    onChange={(val) => onUpdatePrefs({ ...prefs, showExtensions: val })}
                  />
                  <ToggleRow
                    label="Reduced motion"
                    checked={prefs.reducedMotion}
                    onChange={(val) => onUpdatePrefs({ ...prefs, reducedMotion: val })}
                  />
                </SettingsSection>

                <SystemIntegrationSection />

                {configPath && (
                  <SettingsSection title="Configuration">
                    <div
                      className="h-[34px] px-[10px] rounded-[7px] flex items-center justify-between gap-[8px]"
                      style={{ background: 'var(--bg-card)', border: '1px solid var(--border)' }}
                    >
                      <span
                        className="font-mono-num text-[12px] truncate"
                        style={{ color: 'var(--text-secondary)' }}
                        title={configPath}
                      >
                        {configPath}
                      </span>
                      <button
                        type="button"
                        onClick={() => {
                          navigator.clipboard.writeText(configPath).catch(() => {});
                          setCopied(true);
                          window.setTimeout(() => setCopied(false), 1600);
                        }}
                        className="gf-focus px-[8px] h-[24px] rounded-[5px] flex items-center gap-[5px] text-[12px] cursor-pointer border-0 shrink-0 hover:bg-[var(--bg-raised)]"
                        style={{ background: 'transparent', color: 'var(--text-secondary)' }}
                      >
                        {copied ? <Check size={12} /> : <Copy size={12} />}
                        <span>{copied ? 'Copied' : 'Copy'}</span>
                      </button>
                    </div>
                  </SettingsSection>
                )}

                <div
                  className="pt-[16px] flex items-center justify-between gap-[12px] flex-wrap"
                  style={{ borderTop: '1px solid var(--border)' }}
                >
                  <button
                    type="button"
                    onClick={() => api.openConfigFolder().catch(() => {})}
                    className="gf-press gf-focus h-[30px] px-[12px] rounded-[7px] text-[12px] cursor-pointer"
                    style={{
                      background: 'var(--bg-card)',
                      border: '1px solid var(--border)',
                      color: 'var(--text-secondary)',
                    }}
                  >
                    Open config folder
                  </button>
                  <button
                    type="button"
                    onClick={() => onUpdatePrefs({ ...DEFAULT_PREFS, fileTags: prefs.fileTags })}
                    className="gf-press gf-focus h-[30px] px-[12px] rounded-[7px] text-[12px] cursor-pointer"
                    style={{
                      background: 'transparent',
                      border: '1px solid var(--border)',
                      color: 'var(--danger-muted)',
                    }}
                  >
                    Reset preferences
                  </button>
                </div>
              </>
            )}

            {tab === 'updates' && <UpdatesSettingsTab />}

            {tab === 'shortcuts' && (
              <div className="flex flex-col gap-[6px]">
                {SHORTCUT_LIST.map((sc) => (
                  <div
                    key={sc.label}
                    className="min-h-[34px] px-[12px] py-[4px] rounded-[7px] flex items-center justify-between gap-[12px]"
                    style={{ background: 'var(--bg-card)', border: '1px solid var(--border)' }}
                  >
                    <span className="text-[13px]" style={{ color: 'var(--text-secondary)' }}>
                      {sc.label}
                    </span>
                    <div className="flex items-center gap-[4px] shrink-0">
                      {sc.keys.map((k) => (
                        <kbd
                          key={k}
                          className="font-mono-num text-[12px] min-w-[22px] h-[20px] px-[5px] rounded-[4px] flex items-center justify-center"
                          style={{
                            background: 'var(--bg-raised)',
                            color: 'var(--text-secondary)',
                            border: '1px solid var(--border)',
                          }}
                        >
                          {k}
                        </kbd>
                      ))}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      </div>
    </ModalScrim>
  );
}

function ContextMenuCustomizer({
  prefs,
  onUpdatePrefs,
}: {
  prefs: UiPreferences;
  onUpdatePrefs: (next: UiPreferences) => void;
}) {
  const [mode, setMode] = useState<'bg' | 'file' | 'folder'>('bg');
  const cm = prefs.contextMenu;
  const menuW = cm.compactWidth ? 240 : 276;

  const setCm = (patch: Partial<UiPreferences['contextMenu']>) =>
    onUpdatePrefs({ ...prefs, contextMenu: { ...prefs.contextMenu, ...patch } });

  const QuickCell = ({
    icon,
    label,
  }: {
    icon: React.ReactNode;
    label: string;
  }) => (
    <div
      className={`flex-1 ${cm.showQuickBarLabels ? 'h-[42px] gap-[3px]' : 'h-[30px]'} rounded-[6px] flex flex-col items-center justify-center`}
      style={{ color: 'var(--text-secondary)' }}
    >
      {icon}
      {cm.showQuickBarLabels && (
        <span className="text-[10px] leading-none" style={{ color: 'var(--text-muted)' }}>
          {label}
        </span>
      )}
    </div>
  );

  const PreviewRow = ({
    icon,
    label,
    shortcut,
  }: {
    icon: React.ReactNode;
    label: string;
    shortcut?: string;
  }) => (
    <div
      className="h-[28px] px-[8px] rounded-[6px] flex items-center justify-between gap-[10px] text-[12px]"
      style={{ color: 'var(--text-primary)' }}
    >
      <div className="flex items-center gap-[9px] min-w-0">
        <span className="w-[15px] h-[15px] flex items-center justify-center shrink-0" style={{ color: 'var(--text-muted)' }}>
          {icon}
        </span>
        <span className="truncate">{label}</span>
      </div>
      {cm.showShortcuts && shortcut && (
        <kbd
          className="font-mono-num text-[10px] leading-none px-[5px] py-[2px] rounded-[4px] shrink-0"
          style={{
            background: 'var(--bg-window)',
            border: '1px solid var(--border)',
            color: 'var(--text-muted)',
          }}
        >
          {shortcut}
        </kbd>
      )}
    </div>
  );

  return (
    <div
      className="p-[12px] rounded-[10px] flex flex-col items-center gap-[10px]"
      style={{ background: 'var(--bg-window)', border: '1px solid var(--border)' }}
    >
      <div className="w-full flex items-center justify-between gap-[8px]">
        <span className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
          Live preview
        </span>
        <div
          className="flex items-center p-[2px] rounded-[6px] gap-[2px]"
          style={{ background: 'var(--bg-card)', border: '1px solid var(--border)' }}
        >
          {(
            [
              ['bg', 'Empty'],
              ['file', 'File'],
              ['folder', 'Folder'],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              onClick={() => setMode(id)}
              className="gf-focus h-[22px] px-[8px] rounded-[4px] text-[12px] cursor-pointer border-0 transition-colors"
              style={{
                background: mode === id ? 'var(--bg-raised)' : 'transparent',
                color: mode === id ? 'var(--text-primary)' : 'var(--text-muted)',
                fontWeight: mode === id ? 500 : 400,
              }}
            >
              {label}
            </button>
          ))}
        </div>
      </div>

      <div
        className="p-[6px] rounded-[12px] flex flex-col gap-[2px] transition-[width] duration-150 max-w-full"
        style={{
          width: menuW,
          background: 'var(--bg-card)',
          border: '1px solid var(--border-strong)',
          boxShadow: 'var(--shadow-float)',
        }}
      >
        {mode === 'bg' ? (
          <>
            <div
              className="flex items-center gap-[2px] px-[2px] pb-[6px] mb-[2px]"
              style={{ borderBottom: '1px solid var(--border)' }}
            >
              <QuickCell icon={<ClipboardPaste size={14} strokeWidth={1.6} />} label="Paste" />
              {cm.showClipboardHistory && (
                <QuickCell icon={<Copy size={14} strokeWidth={1.6} />} label="History" />
              )}
              <QuickCell icon={<FolderPlus size={14} strokeWidth={1.6} />} label="New" />
              <QuickCell icon={<RefreshCw size={14} strokeWidth={1.6} />} label="Refresh" />
              {cm.showTerminal && (
                <QuickCell icon={<SquareTerminal size={14} strokeWidth={1.6} />} label="Terminal" />
              )}
            </div>
            {cm.showViewAndSort && (
              <div className="px-[6px] py-[4px] flex flex-col gap-[7px]">
                <div className="flex items-center justify-between">
                  <span className="text-[12px] font-medium" style={{ color: 'var(--text-secondary)' }}>
                    View
                  </span>
                  <div
                    className="flex items-center p-[2px] rounded-[6px] gap-[2px]"
                    style={{ background: 'var(--bg-window)' }}
                  >
                    <span
                      className="h-[20px] px-[7px] rounded-[4px] flex items-center gap-[4px] text-[12px]"
                      style={{ background: 'var(--bg-raised)', color: 'var(--text-primary)' }}
                    >
                      <LayoutGrid size={11} /> Grid
                    </span>
                    <span
                      className="h-[20px] px-[7px] rounded-[4px] flex items-center gap-[4px] text-[12px]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      <List size={11} /> List
                    </span>
                  </div>
                </div>
                <div
                  className="grid grid-cols-4 p-[2px] rounded-[6px] gap-[2px] text-[12px] text-center"
                  style={{ background: 'var(--bg-window)', color: 'var(--text-muted)' }}
                >
                  <span
                    className="py-[3px] rounded-[4px] font-medium"
                    style={{ background: 'var(--bg-raised)', color: 'var(--text-primary)' }}
                  >
                    Name
                  </span>
                  <span className="py-[3px]">Date</span>
                  <span className="py-[3px]">Size</span>
                  <span className="py-[3px]">Type</span>
                </div>
              </div>
            )}
            {cm.showHiddenToggle && (
              <div
                className="h-[28px] px-[8px] flex items-center justify-between text-[12px]"
                style={{ color: 'var(--text-primary)' }}
              >
                <div className="flex items-center gap-[9px]">
                  <Eye size={14} strokeWidth={1.6} style={{ color: 'var(--text-muted)' }} />
                  <span>Hidden files</span>
                </div>
                <span
                  className="w-[26px] h-[14px] rounded-full relative"
                  style={{ background: 'var(--bg-window)', boxShadow: 'inset 0 0 0 1px var(--border-strong)' }}
                >
                  <span
                    className="absolute top-[2px] left-[2px] w-[10px] h-[10px] rounded-full"
                    style={{ background: 'var(--text-muted)' }}
                  />
                </span>
              </div>
            )}
            <div
              className="flex items-center gap-[4px] pt-[5px] mt-[2px] text-[12px]"
              style={{ borderTop: '1px solid var(--border)', color: 'var(--text-secondary)' }}
            >
              <span className="flex-1 h-[24px] flex items-center justify-center gap-[5px]">
                <Info size={12.5} /> Properties
              </span>
              <span className="w-px h-[14px]" style={{ background: 'var(--border)' }} />
              <span className="flex-1 h-[24px] flex items-center justify-center gap-[5px]" style={{ color: 'var(--text-muted)' }}>
                <SlidersHorizontal size={12.5} /> Customize
              </span>
            </div>
          </>
        ) : (
          <>
            <div
              className="flex items-center gap-[2px] px-[2px] pb-[6px] mb-[2px]"
              style={{ borderBottom: '1px solid var(--border)' }}
            >
              <QuickCell icon={<Scissors size={14} strokeWidth={1.6} />} label="Cut" />
              <QuickCell icon={<Copy size={14} strokeWidth={1.6} />} label="Copy" />
              <QuickCell icon={<Pencil size={14} strokeWidth={1.6} />} label="Rename" />
              {mode === 'folder' ? (
                <QuickCell icon={<Pin size={14} strokeWidth={1.6} />} label="Pin" />
              ) : (
                <QuickCell icon={<Share2 size={14} strokeWidth={1.6} />} label="Share" />
              )}
              <QuickCell icon={<Trash2 size={14} strokeWidth={1.6} />} label="Delete" />
            </div>
            <PreviewRow icon={<FolderOpen size={14} strokeWidth={1.6} />} label="Open" shortcut="Enter" />
            {mode === 'file' ? (
              <>
                {cm.showOpenWith && (
                  <PreviewRow icon={<FolderOpen size={14} strokeWidth={1.6} />} label="Open with…" />
                )}
                {cm.showQuickLook && (
                  <PreviewRow icon={<Eye size={14} strokeWidth={1.6} />} label="Quick Look" shortcut="Space" />
                )}
              </>
            ) : (
              cm.showOpenInNewTab && (
                <PreviewRow icon={<FolderPlus size={14} strokeWidth={1.6} />} label="Open in new tab" />
              )
            )}
            {cm.showArchives && (
              <PreviewRow icon={<FileArchive size={14} strokeWidth={1.6} />} label="Compress to ZIP" />
            )}
            <PreviewRow icon={<Copy size={14} strokeWidth={1.6} />} label="Copy as path" shortcut="Ctrl+Shift+C" />
            {mode === 'file' && cm.showChecksums && (
              <PreviewRow icon={<Hash size={14} strokeWidth={1.6} />} label="Copy SHA-256" />
            )}
            {mode === 'folder' && cm.showFolderSize && (
              <PreviewRow icon={<Info size={14} strokeWidth={1.6} />} label="Calculate folder size" />
            )}
            {cm.showTags && (
              <div className="h-[26px] px-[8px] flex items-center justify-between">
                <span className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                  Tag
                </span>
                <div className="flex items-center gap-[5px]">
                  {prefs.customTags.slice(0, 4).map((t) => (
                    <span
                      key={t.id}
                      className="w-[11px] h-[11px] rounded-full"
                      style={{ background: t.color }}
                    />
                  ))}
                </div>
              </div>
            )}
            {mode === 'folder' && cm.showTerminal && (
              <PreviewRow icon={<SquareTerminal size={14} strokeWidth={1.6} />} label="Open in Terminal" />
            )}
            {cm.showRevealInExplorer && (
              <PreviewRow icon={<Folder size={14} strokeWidth={1.6} />} label="Reveal in Explorer" />
            )}
            <PreviewRow icon={<Info size={14} strokeWidth={1.6} />} label="Properties" shortcut="Alt+Enter" />
          </>
        )}
      </div>

      {/* Per-menu customization controls */}
      <div className="w-full pt-[6px] flex flex-col gap-[10px]">
        <div
          className="grid grid-cols-1 sm:grid-cols-2 gap-[10px] pt-[8px]"
          style={{ borderTop: '1px solid var(--border)' }}
        >
          {mode === 'bg' && (
            <>
              <ToggleRow
                label="View & sort controls"
                checked={cm.showViewAndSort}
                onChange={(val) => setCm({ showViewAndSort: val })}
              />
              <ToggleRow
                label="Clipboard history"
                checked={cm.showClipboardHistory}
                onChange={(val) => setCm({ showClipboardHistory: val })}
              />
              <ToggleRow
                label="Hidden files toggle"
                checked={cm.showHiddenToggle}
                onChange={(val) => setCm({ showHiddenToggle: val })}
              />
              <ToggleRow
                label="Open in Terminal"
                checked={cm.showTerminal}
                onChange={(val) => setCm({ showTerminal: val })}
              />
            </>
          )}
          {mode === 'file' && (
            <>
              <ToggleRow
                label="Open with…"
                checked={cm.showOpenWith}
                onChange={(val) => setCm({ showOpenWith: val })}
              />
              <ToggleRow
                label="Quick Look"
                checked={cm.showQuickLook}
                onChange={(val) => setCm({ showQuickLook: val })}
              />
              <ToggleRow
                label="ZIP compress / extract"
                checked={cm.showArchives}
                onChange={(val) => setCm({ showArchives: val })}
              />
              <ToggleRow
                label="SHA-256 checksum"
                checked={cm.showChecksums}
                onChange={(val) => setCm({ showChecksums: val })}
              />
              <ToggleRow
                label="Color tags row"
                checked={cm.showTags}
                onChange={(val) => setCm({ showTags: val })}
              />
              <ToggleRow
                label="Reveal in Explorer"
                checked={cm.showRevealInExplorer}
                onChange={(val) => setCm({ showRevealInExplorer: val })}
              />
            </>
          )}
          {mode === 'folder' && (
            <>
              <ToggleRow
                label="Open in new tab"
                checked={cm.showOpenInNewTab}
                onChange={(val) => setCm({ showOpenInNewTab: val })}
              />
              <ToggleRow
                label="ZIP compress"
                checked={cm.showArchives}
                onChange={(val) => setCm({ showArchives: val })}
              />
              <ToggleRow
                label="Calculate folder size"
                checked={cm.showFolderSize}
                onChange={(val) => setCm({ showFolderSize: val })}
              />
              <ToggleRow
                label="Color tags row"
                checked={cm.showTags}
                onChange={(val) => setCm({ showTags: val })}
              />
              <ToggleRow
                label="Open in Terminal"
                checked={cm.showTerminal}
                onChange={(val) => setCm({ showTerminal: val })}
              />
              <ToggleRow
                label="Reveal in Explorer"
                checked={cm.showRevealInExplorer}
                onChange={(val) => setCm({ showRevealInExplorer: val })}
              />
            </>
          )}
        </div>

        <div
          className="grid grid-cols-1 sm:grid-cols-3 gap-[10px] pt-[8px]"
          style={{ borderTop: '1px solid var(--border)' }}
        >
          <ToggleRow
            label="Quick bar labels"
            checked={cm.showQuickBarLabels}
            onChange={(val) => setCm({ showQuickBarLabels: val })}
          />
          <ToggleRow
            label="Shortcut keycaps"
            checked={cm.showShortcuts}
            onChange={(val) => setCm({ showShortcuts: val })}
          />
          <ToggleRow
            label="Compact width"
            checked={cm.compactWidth}
            onChange={(val) => setCm({ compactWidth: val })}
          />
        </div>
      </div>
    </div>
  );
}

function SettingsSection({
  title,
  action,
  children,
}: {
  title: string;
  action?: React.ReactNode;
  children: React.ReactNode;
}) {
  return (
    <section className="flex flex-col gap-[10px]">
      <div className="flex items-center justify-between gap-[8px]">
        <h3 className="m-0 text-[12px] font-medium" style={{ color: 'var(--text-muted)' }}>
          {title}
        </h3>
        {action}
      </div>
      <div className="flex flex-col gap-[10px]">{children}</div>
    </section>
  );
}

function SegmentedControl<T extends string>({
  value,
  options,
  onChange,
}: {
  value: T | '';
  options: Array<{ id: T; label: string }>;
  onChange: (value: T) => void;
}) {
  return (
    <div
      className="p-[2px] rounded-[8px] flex items-center gap-[2px]"
      style={{ background: 'var(--bg-card)', border: '1px solid var(--border)' }}
    >
      {options.map((opt) => {
        const active = value === opt.id;
        return (
          <button
            key={opt.id}
            type="button"
            aria-pressed={active}
            onClick={() => onChange(opt.id)}
            className="gf-press gf-focus flex-1 min-w-0 h-[28px] px-[8px] rounded-[6px] text-[12px] cursor-pointer border-0 truncate transition-colors"
            style={{
              background: active ? 'var(--bg-raised)' : 'transparent',
              color: active ? 'var(--text-primary)' : 'var(--text-secondary)',
              fontWeight: active ? 500 : 400,
              boxShadow: active ? '0 1px 2px rgba(0,0,0,0.18)' : 'none',
            }}
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );
}

function InlineToggle({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: (val: boolean) => void;
}) {
  return (
    <button
      type="button"
      onClick={() => onChange(!checked)}
      className="gf-toggle-btn gf-focus flex items-center gap-[8px] cursor-pointer bg-transparent border-0 p-0"
    >
      <span className="text-[12px]" style={{ color: 'var(--text-secondary)' }}>
        {label}
      </span>
      <span
        className="relative w-[32px] h-[18px] rounded-full transition-colors duration-150 shrink-0"
        style={{
          background: checked ? 'var(--accent)' : 'var(--bg-raised)',
          border: checked ? 'none' : '1px solid var(--border-strong)',
        }}
      >
        <span
          className="gf-toggle-knob absolute top-[2px] w-[14px] h-[14px] rounded-full"
          style={
            {
              left: 2,
              '--knob-x': checked ? 'translateX(14px)' : 'translateX(0)',
              transform: checked ? 'translateX(14px)' : 'translateX(0)',
              background: checked ? 'var(--on-accent)' : 'var(--text-secondary)',
            } as React.CSSProperties
          }
        />
      </span>
    </button>
  );
}

function SliderRow({
  label,
  value,
  min,
  max,
  unit,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  unit: string;
  onChange: (val: number) => void;
}) {
  return (
    <div className="flex flex-col gap-[6px]">
      <div className="flex items-center justify-between text-[13px]">
        <span style={{ color: 'var(--text-primary)' }}>{label}</span>
        <span className="font-mono-num text-[12px]" style={{ color: 'var(--text-muted)' }}>
          {value}
          {unit}
        </span>
      </div>
      <input
        type="range"
        min={min}
        max={max}
        step={1}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        className="w-full cursor-pointer"
        style={{ accentColor: 'var(--accent)' }}
      />
    </div>
  );
}

function ToggleRow({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: (val: boolean) => void;
}) {
  return (
    <button
      type="button"
      onClick={() => onChange(!checked)}
      className="gf-toggle-btn gf-focus w-full min-h-[28px] flex items-center justify-between gap-[12px] cursor-pointer bg-transparent border-0 p-0 text-left"
    >
      <span className="text-[13px]" style={{ color: 'var(--text-primary)' }}>
        {label}
      </span>
      <span
        className="relative w-[36px] h-[20px] rounded-full transition-colors duration-150 shrink-0"
        style={{
          background: checked ? 'var(--accent)' : 'var(--bg-raised)',
          border: checked ? 'none' : '1px solid var(--border-strong)',
        }}
      >
        <span
          className="gf-toggle-knob absolute top-[3px] w-[14px] h-[14px] rounded-full"
          style={
            {
              left: 3,
              '--knob-x': checked ? 'translateX(16px)' : 'translateX(0)',
              transform: checked ? 'translateX(16px)' : 'translateX(0)',
              background: checked ? 'var(--on-accent)' : 'var(--text-secondary)',
            } as React.CSSProperties
          }
        />
      </span>
    </button>
  );
}

export function InputModal({
  title,
  initialValue,
  submitLabel,
  selectStemOnly = false,
  onSubmit,
  onClose,
}: {
  title: string;
  initialValue: string;
  submitLabel: string;
  selectStemOnly?: boolean;
  onSubmit: (value: string) => void;
  onClose: () => void;
}) {
  const [val, setVal] = useState(initialValue);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const el = inputRef.current;
    if (!el) return;
    el.focus();
    if (selectStemOnly) {
      const dot = initialValue.lastIndexOf('.');
      el.setSelectionRange(0, dot > 0 ? dot : initialValue.length);
    } else {
      el.select();
    }
  }, [initialValue, selectStemOnly]);

  return (
    <ModalScrim onClose={onClose}>
      <form
        className="w-[360px] p-[20px] flex flex-col gap-[14px]"
        onSubmit={(e) => {
          e.preventDefault();
          if (val.trim()) onSubmit(val.trim());
          onClose();
        }}
      >
        <span className="text-[15px] font-medium" style={{ color: 'var(--text-primary)' }}>
          {title}
        </span>
        <input
          ref={inputRef}
          value={val}
          onChange={(e) => setVal(e.target.value)}
          className="w-full h-[34px] px-[10px] rounded-[7px] text-[13px] outline-none"
          style={{
            background: 'var(--bg-card)',
            border: '1px solid var(--border-strong)',
            color: 'var(--text-primary)',
          }}
        />
        <div className="flex justify-end gap-[8px]">
          <button
            type="button"
            onClick={onClose}
            className="gf-press gf-focus h-[30px] px-[14px] rounded-[7px] text-[13px] cursor-pointer border-0"
            style={{ background: 'var(--bg-card)', color: 'var(--text-secondary)' }}
          >
            Cancel
          </button>
          <button
            type="submit"
            className="gf-press gf-focus h-[30px] px-[14px] rounded-[7px] text-[13px] font-medium cursor-pointer border-0"
            style={{ background: 'var(--accent)', color: 'var(--on-accent)' }}
          >
            {submitLabel}
          </button>
        </div>
      </form>
    </ModalScrim>
  );
}

export function ConfirmDeleteModal({
  count,
  permanent,
  onConfirm,
  onClose,
}: {
  count: number;
  permanent: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) {
  return (
    <ModalScrim onClose={onClose}>
      <div className="w-[380px] p-[20px] flex flex-col gap-[14px]">
        <div className="flex items-center gap-[10px]">
          <Trash2 size={18} style={{ color: 'var(--danger)' }} />
          <span className="text-[15px] font-medium" style={{ color: 'var(--text-primary)' }}>
            {permanent ? 'Delete permanently' : 'Move to Trash'}
          </span>
        </div>
        <div className="text-[13px]" style={{ color: 'var(--text-secondary)' }}>
          {permanent
            ? `${count} item(s) will be permanently removed. This cannot be undone.`
            : `${count} item(s) will be moved to Trash.`}
        </div>
        <div className="flex justify-end gap-[8px]">
          <button
            type="button"
            onClick={onClose}
            className="gf-press gf-focus h-[30px] px-[14px] rounded-[7px] text-[13px] cursor-pointer border-0"
            style={{ background: 'var(--bg-card)', color: 'var(--text-secondary)' }}
          >
            Cancel
          </button>
          <button
            type="button"
            onClick={() => {
              onConfirm();
              onClose();
            }}
            className="gf-press gf-focus h-[30px] px-[14px] rounded-[7px] text-[13px] font-medium cursor-pointer border-0"
            style={{ background: 'var(--danger)', color: '#fff' }}
          >
            {permanent ? 'Delete' : 'Move to Trash'}
          </button>
        </div>
      </div>
    </ModalScrim>
  );
}

export function BulkRenameModal({
  entries,
  onSubmit,
  onClose,
}: {
  entries: Array<{ path: string; name: string; isDir: boolean }>;
  onSubmit: (pairs: Array<{ path: string; new_name: string }>) => void;
  onClose: () => void;
}) {
  const [find, setFind] = useState('');
  const [replace, setReplace] = useState('');
  const [prefix, setPrefix] = useState('');
  const [suffix, setSuffix] = useState('');
  const [addNumbering, setAddNumbering] = useState(false);

  const preview = entries.map((e, i) => ({
    ...e,
    next: computeBulkRenameName(
      e.name,
      e.isDir,
      find,
      replace,
      prefix,
      suffix,
      addNumbering ? i + 1 : null
    ),
  }));

  return (
    <ModalScrim onClose={onClose}>
      <div className="w-[min(520px,92vw)] p-[20px] flex flex-col gap-[12px]">
        <div className="flex items-center justify-between">
          <span className="text-[15px] font-medium" style={{ color: 'var(--text-primary)' }}>
            Bulk rename ({entries.length} items)
          </span>
          <button
            type="button"
            onClick={onClose}
            className="gf-focus w-[26px] h-[26px] rounded-[6px] flex items-center justify-center bg-transparent border-0 cursor-pointer hover:bg-[var(--bg-hover)]"
            style={{ color: 'var(--text-muted)' }}
          >
            <X size={15} />
          </button>
        </div>
        <div className="grid grid-cols-2 gap-[8px]">
          <input
            placeholder="Find…"
            value={find}
            onChange={(e) => setFind(e.target.value)}
            className="h-[32px] px-[10px] rounded-[7px] text-[13px] outline-none"
            style={{
              background: 'var(--bg-card)',
              border: '1px solid var(--border)',
              color: 'var(--text-primary)',
            }}
          />
          <input
            placeholder="Replace with…"
            value={replace}
            onChange={(e) => setReplace(e.target.value)}
            className="h-[32px] px-[10px] rounded-[7px] text-[13px] outline-none"
            style={{
              background: 'var(--bg-card)',
              border: '1px solid var(--border)',
              color: 'var(--text-primary)',
            }}
          />
          <input
            placeholder="Prefix…"
            value={prefix}
            onChange={(e) => setPrefix(e.target.value)}
            className="h-[32px] px-[10px] rounded-[7px] text-[13px] outline-none"
            style={{
              background: 'var(--bg-card)',
              border: '1px solid var(--border)',
              color: 'var(--text-primary)',
            }}
          />
          <input
            placeholder="Suffix…"
            value={suffix}
            onChange={(e) => setSuffix(e.target.value)}
            className="h-[32px] px-[10px] rounded-[7px] text-[13px] outline-none"
            style={{
              background: 'var(--bg-card)',
              border: '1px solid var(--border)',
              color: 'var(--text-primary)',
            }}
          />
        </div>
        <ToggleRow
          label="Append sequential numbering (_01, _02, …)"
          checked={addNumbering}
          onChange={setAddNumbering}
        />
        <div
          className="max-h-[180px] overflow-y-auto p-[10px] rounded-[8px] flex flex-col gap-[4px] font-mono-num text-[12px]"
          style={{ background: 'var(--bg-window)', border: '1px solid var(--border)' }}
        >
          {preview.map((p) => (
            <div key={p.path} className="flex items-center gap-[8px] truncate">
              <span className="truncate" style={{ color: 'var(--text-muted)' }}>
                {p.name}
              </span>
              <span style={{ color: 'var(--text-muted)' }}>→</span>
              <span className="truncate" style={{ color: 'var(--accent)' }}>
                {p.next}
              </span>
            </div>
          ))}
        </div>
        <div className="flex justify-end gap-[8px]">
          <button
            type="button"
            onClick={onClose}
            className="gf-press gf-focus h-[30px] px-[14px] rounded-[7px] text-[13px] cursor-pointer border-0"
            style={{ background: 'var(--bg-card)', color: 'var(--text-secondary)' }}
          >
            Cancel
          </button>
          <button
            type="button"
            onClick={() => {
              onSubmit(preview.map((p) => ({ path: p.path, new_name: p.next })));
              onClose();
            }}
            className="gf-press gf-focus h-[30px] px-[14px] rounded-[7px] text-[13px] font-medium cursor-pointer border-0"
            style={{ background: 'var(--accent)', color: 'var(--on-accent)' }}
          >
            Apply rename
          </button>
        </div>
      </div>
    </ModalScrim>
  );
}

export function QuickLookModal({
  content,
  onClose,
}: {
  content: PreviewContent | null;
  onClose: () => void;
}) {
  return (
    <ModalScrim onClose={onClose}>
      <div className="w-[min(740px,88vw)] h-[min(540px,80vh)] overflow-hidden">
        <PreviewPane content={content} onClose={onClose} title="Quick Look" />
      </div>
    </ModalScrim>
  );
}
