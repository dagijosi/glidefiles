import { useEffect, useRef, useState } from 'react';
import { Check, Copy, Download, Keyboard, LayoutGrid, Palette as PaletteIcon, Search, SlidersHorizontal, Trash2, X } from 'lucide-react';
import type { AppConfig, PreviewContent, ThemeId } from '../types';
import {
  DEFAULT_PREFS,
  DENSITY_PRESETS,
  exportAppearanceJson,
  FOLDER_STYLES,
  FOLDER_TINTS,
  parseImportedAppearance,
  SURFACE_TINTS,
  UI_FONTS,
  type BreadcrumbStyleId,
  type DensityPresetId,
  type GridFitId,
  type TabStyleId,
  type UiPreferences,
} from '../preferences';
import { ACCENT_SWATCHES, computeBulkRenameName, THEME_PRESETS } from '../utils';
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
            className="flex-1 bg-transparent border-0 outline-none text-[14px]"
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
                            className="font-mono-num text-[11px] min-w-[20px] h-[20px] px-[5px] rounded-[4px] flex items-center justify-center"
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
                className="font-mono-num text-[11px] px-[4px] py-[1px] rounded-[4px]"
                style={{ background: 'var(--bg-card)', border: '1px solid var(--border)' }}
              >
                ↑↓
              </kbd>
              Navigate
            </span>
            <span className="flex items-center gap-[5px]">
              <kbd
                className="font-mono-num text-[11px] px-[5px] py-[1px] rounded-[4px]"
                style={{ background: 'var(--bg-card)', border: '1px solid var(--border)' }}
              >
                ↵
              </kbd>
              Run
            </span>
          </div>
          <span className="flex items-center gap-[5px]">
            <kbd
              className="font-mono-num text-[11px] px-[5px] py-[1px] rounded-[4px]"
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

type SettingsTab = 'appearance' | 'layout' | 'behavior' | 'updates' | 'shortcuts';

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

  const navItems: Array<{ id: SettingsTab; label: string; icon: React.ReactNode }> = [
    { id: 'appearance', label: 'Appearance', icon: <PaletteIcon size={14} strokeWidth={1.6} /> },
    { id: 'layout', label: 'Layout', icon: <LayoutGrid size={14} strokeWidth={1.6} /> },
    { id: 'behavior', label: 'Behavior', icon: <SlidersHorizontal size={14} strokeWidth={1.6} /> },
    { id: 'updates', label: 'Updates', icon: <Download size={14} strokeWidth={1.6} /> },
    { id: 'shortcuts', label: 'Shortcuts', icon: <Keyboard size={14} strokeWidth={1.6} /> },
  ];

  const accentHex = `#${config.accent_rgb
    .map((v) => v.toString(16).padStart(2, '0'))
    .join('')}`;

  const flashPresetMsg = (msg: string) => {
    setPresetMsg(msg);
    window.setTimeout(() => setPresetMsg(null), 2000);
  };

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
            className="hidden sm:block px-[10px] pb-[8px] pt-[4px] text-[14px] font-medium"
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
            <h2 className="m-0 text-[14px] font-medium" style={{ color: 'var(--text-primary)' }}>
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

          {/* Animated scrollable panel content */}
          <div
            key={tab}
            className="gf-settings-panel flex-1 min-h-0 overflow-y-auto p-[20px] flex flex-col gap-[24px]"
          >
            {tab === 'appearance' && (
              <>
                <SettingsSection
                  title="Theme"
                  action={
                    <InlineToggle
                      label="Auto"
                      checked={prefs.followSystemTheme}
                      onChange={(val) => onUpdatePrefs({ ...prefs, followSystemTheme: val })}
                    />
                  }
                >
                  <div className="grid grid-cols-2 sm:grid-cols-4 gap-[8px]">
                    {THEME_PRESETS.map((preset) => {
                      const active = config.theme === preset.id;
                      const [bgW, bgS, bgC, fg] = preset.swatches;
                      return (
                        <button
                          key={preset.id}
                          type="button"
                          onClick={() => onUpdate({ ...config, theme: preset.id as ThemeId })}
                          className="gf-press gf-focus p-[8px] rounded-[9px] text-left cursor-pointer flex flex-col gap-[8px]"
                          style={{
                            background: bgW,
                            border: active ? '1.5px solid var(--accent)' : '1px solid var(--border)',
                          }}
                        >
                          <div className="h-[28px] flex gap-[4px]">
                            <div className="w-[20px] h-full rounded-[4px]" style={{ background: bgS }} />
                            <div
                              className="flex-1 h-full rounded-[4px] p-[5px] flex flex-col gap-[4px]"
                              style={{ background: bgC }}
                            >
                              <div className="w-[64%] h-[3px] rounded-full opacity-75" style={{ background: fg }} />
                              <div className="w-[42%] h-[3px] rounded-full opacity-35" style={{ background: fg }} />
                            </div>
                          </div>
                          <div className="flex items-center justify-between gap-[4px] px-[2px]">
                            <span className="text-[12px] truncate" style={{ color: fg }}>
                              {preset.label.split(' ')[0]}
                            </span>
                            {active && <Check size={12} style={{ color: 'var(--accent)' }} />}
                          </div>
                        </button>
                      );
                    })}
                  </div>
                </SettingsSection>

                <SettingsSection title="Surface">
                  <div className="grid grid-cols-2 sm:grid-cols-4 gap-[8px]">
                    {SURFACE_TINTS.map((st) => {
                      const active = prefs.surfaceTint === st.id;
                      return (
                        <button
                          key={st.id}
                          type="button"
                          onClick={() => onUpdatePrefs({ ...prefs, surfaceTint: st.id })}
                          className="gf-press gf-focus h-[32px] px-[10px] rounded-[7px] flex items-center gap-[8px] text-[12px] cursor-pointer transition-colors"
                          style={{
                            background: active ? 'var(--bg-raised)' : 'var(--bg-card)',
                            color: active ? 'var(--text-primary)' : 'var(--text-secondary)',
                            border: active ? '1px solid var(--border-strong)' : '1px solid var(--border)',
                          }}
                        >
                          <span
                            className="w-[10px] h-[10px] rounded-full shrink-0"
                            style={{ background: st.swatch, border: '1px solid var(--border-strong)' }}
                          />
                          <span className="truncate">{st.label}</span>
                        </button>
                      );
                    })}
                  </div>

                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-[12px] pt-[4px]">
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
                </SettingsSection>

                <SettingsSection title="Accent & selection">
                  <div className="flex items-center gap-[10px] flex-wrap">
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
                          className="gf-press gf-focus w-[28px] h-[28px] rounded-full flex items-center justify-center cursor-pointer border-0"
                          style={{
                            background: col,
                            outline: active ? '2px solid var(--text-primary)' : 'none',
                            outlineOffset: 2,
                          }}
                        >
                          {active && <Check size={13} style={{ color: 'var(--on-accent)' }} />}
                        </button>
                      );
                    })}
                    <label
                      title="Custom accent color"
                      className="h-[28px] px-[10px] rounded-full flex items-center gap-[6px] cursor-pointer text-[12px] font-mono-num"
                      style={{
                        border: '1px solid var(--border-strong)',
                        background: 'var(--bg-card)',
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

                  <SegmentedControl
                    value={prefs.selectionStyle}
                    onChange={(v) => onUpdatePrefs({ ...prefs, selectionStyle: v })}
                    options={[
                      { id: 'bar', label: 'Accent bar' },
                      { id: 'fill', label: 'Soft fill' },
                      { id: 'outline', label: 'Outline' },
                    ]}
                  />
                </SettingsSection>

                <SettingsSection title="Folder icons">
                  <div className="grid grid-cols-2 sm:grid-cols-3 gap-[8px]">
                    {FOLDER_STYLES.map((fs) => {
                      const active = prefs.folderStyle === fs.id;
                      return (
                        <button
                          key={fs.id}
                          type="button"
                          onClick={() => onUpdatePrefs({ ...prefs, folderStyle: fs.id })}
                          className="group gf-press gf-focus py-[8px] px-[6px] rounded-[9px] flex flex-col items-center gap-[4px] text-[12px] cursor-pointer transition-colors"
                          style={{
                            background: active ? 'var(--bg-raised)' : 'var(--bg-card)',
                            color: active ? 'var(--text-primary)' : 'var(--text-secondary)',
                            border: active ? '1px solid var(--border-strong)' : '1px solid var(--border)',
                          }}
                        >
                          <FolderGlyph style={fs.id} size={36} />
                          <span className="truncate max-w-full">{fs.label}</span>
                        </button>
                      );
                    })}
                  </div>
                  <div className="flex items-center gap-[8px] flex-wrap pt-[2px]">
                    {FOLDER_TINTS.map((ft) => {
                      const active = prefs.folderTint === ft.id;
                      return (
                        <button
                          key={ft.id}
                          type="button"
                          onClick={() => onUpdatePrefs({ ...prefs, folderTint: ft.id })}
                          className="gf-press gf-focus h-[30px] px-[10px] rounded-[7px] flex items-center gap-[7px] text-[12px] cursor-pointer transition-colors"
                          style={{
                            background: active ? 'var(--bg-raised)' : 'var(--bg-card)',
                            color: active ? 'var(--text-primary)' : 'var(--text-secondary)',
                            border: active ? '1px solid var(--border-strong)' : '1px solid var(--border)',
                          }}
                        >
                          <span
                            className="w-[10px] h-[10px] rounded-[3px]"
                            style={{ background: ft.front }}
                          />
                          <span>{ft.label}</span>
                        </button>
                      );
                    })}
                  </div>
                </SettingsSection>

                <SettingsSection
                  title="Label tags"
                  action={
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
                      className="gf-press gf-focus h-[24px] px-[8px] rounded-[5px] text-[12px] cursor-pointer border-0"
                      style={{ background: 'var(--bg-card)', color: 'var(--text-secondary)' }}
                    >
                      Add tag
                    </button>
                  }
                >
                  <div className="flex flex-col gap-[6px]">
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
                          className="w-[28px] h-[28px] rounded-[6px] cursor-pointer border-0 bg-transparent p-0 shrink-0"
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
                          className="flex-1 min-w-0 h-[30px] px-[10px] rounded-[7px] text-[12.5px] outline-none"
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
                            className="gf-press gf-focus w-[28px] h-[28px] rounded-[6px] flex items-center justify-center bg-transparent border-0 cursor-pointer hover:bg-[var(--bg-hover)] shrink-0"
                            style={{ color: 'var(--text-muted)' }}
                          >
                            <X size={13} />
                          </button>
                        )}
                      </div>
                    ))}
                  </div>
                </SettingsSection>

                <SettingsSection title="Presets">
                  <div className="flex items-center gap-[8px] flex-wrap">
                    <button
                      type="button"
                      onClick={() => {
                        navigator.clipboard.writeText(exportAppearanceJson(prefs)).catch(() => {});
                        flashPresetMsg('Copied JSON');
                      }}
                      className="gf-press gf-focus h-[30px] px-[12px] rounded-[7px] text-[12px] cursor-pointer flex items-center gap-[6px]"
                      style={{
                        background: 'var(--bg-card)',
                        border: '1px solid var(--border)',
                        color: 'var(--text-secondary)',
                      }}
                    >
                      <Copy size={12.5} />
                      <span>Copy JSON</span>
                    </button>
                    <button
                      type="button"
                      onClick={async () => {
                        try {
                          const raw = await navigator.clipboard.readText();
                          const imported = parseImportedAppearance(raw, prefs);
                          if (imported) {
                            onUpdatePrefs(imported);
                            flashPresetMsg('Preset applied');
                          } else {
                            flashPresetMsg('Invalid JSON');
                          }
                        } catch {
                          flashPresetMsg('Clipboard unavailable');
                        }
                      }}
                      className="gf-press gf-focus h-[30px] px-[12px] rounded-[7px] text-[12px] cursor-pointer"
                      style={{
                        background: 'var(--bg-card)',
                        border: '1px solid var(--border)',
                        color: 'var(--text-secondary)',
                      }}
                    >
                      Paste JSON
                    </button>
                    {presetMsg && (
                      <span className="text-[12px]" style={{ color: 'var(--accent)' }}>
                        {presetMsg}
                      </span>
                    )}
                  </div>
                </SettingsSection>
              </>
            )}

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
                    <span className="text-[12.5px]" style={{ color: 'var(--text-secondary)' }}>
                      {sc.label}
                    </span>
                    <div className="flex items-center gap-[4px] shrink-0">
                      {sc.keys.map((k) => (
                        <kbd
                          key={k}
                          className="font-mono-num text-[11px] min-w-[22px] h-[20px] px-[5px] rounded-[4px] flex items-center justify-center"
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
      <div className="flex items-center justify-between text-[12.5px]">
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
            className="h-[32px] px-[10px] rounded-[7px] text-[12.5px] outline-none"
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
            className="h-[32px] px-[10px] rounded-[7px] text-[12.5px] outline-none"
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
            className="h-[32px] px-[10px] rounded-[7px] text-[12.5px] outline-none"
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
            className="h-[32px] px-[10px] rounded-[7px] text-[12.5px] outline-none"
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
