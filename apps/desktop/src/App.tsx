import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { convertFileSrc } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  ArrowUpDown,
  Check,
  ChevronDown,
  ChevronRight,
  ClipboardPaste,
  Columns2,
  Copy,
  ExternalLink,
  Eye,
  FileArchive,
  Folder,
  FolderOpen,
  FolderPlus,
  Globe,
  Hash,
  Info,
  LayoutGrid,
  List,
  Minus,
  Monitor,
  PanelLeft,
  PanelRight,
  Pencil,
  Pin,
  PinOff,
  Plus,
  RefreshCw,
  Scissors,
  Search,
  Settings,
  Share2,
  Square,
  SquareTerminal,
  Terminal,
  Trash2,
  Undo2,
  AlertTriangle,
  X,
} from 'lucide-react';
import { api } from './api';
import { syncDynamicAppIcon } from './appIcon';
import { FileIcon } from './components/FileIcon';
import { DefaultExplorerBanner } from './components/DefaultExplorerBanner';
import { FilePaneView } from './components/FilePaneView';
import {
  BulkRenameModal,
  CommandPaletteModal,
  ConfirmDeleteModal,
  InputModal,
  QuickLookModal,
  SettingsModal,
  type CommandEntry,
} from './components/Modals';
import { PreviewPane } from './components/PreviewPane';
import { Sidebar, type RecentItem } from './components/Sidebar';
import { ThisPcView } from './components/ThisPcView';
import { TransferManager } from './components/TransferManager';
import { ClipboardHistoryPanel } from './components/ClipboardHistoryPanel';
import {
  applyPreferencesCss,
  FOLDER_TINTS,
  loadLastFolder,
  loadPreferences,
  loadSidebarOpen,
  saveLastFolder,
  savePreferences,
  saveSidebarOpen,
  type UiPreferences,
} from './preferences';
import type {
  AppConfig,
  ClipboardHistoryEntry,
  ContextMenuState,
  DriveInfo,
  FileEntry,
  PreviewContent,
  QuickAccessItem,
  SortColumn,
  TabState,
  ThemeId,
} from './types';
import {
  applyThemeCss,
  buildBreadcrumbs,
  formatBytes,
  getTheme,
  hexToRgb,
  matchesFilter,
  parentPath,
  pathTitle,
  THEMES,
  themeLabel,
} from './utils';

const DEFAULT_CONFIG: AppConfig = {
  theme: 'obsidian',
  accent_rgb: [212, 212, 216],
  show_hidden: false,
  dual_pane: false,
  show_preview_pane: false,
  view_mode: 'grid',
  bookmarks: [],
  confirm_delete: true,
};

function makeTab(path: string, archiveInner: string | null = null): TabState {
  return {
    id: `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
    path,
    archiveInner,
    backStack: [],
    forwardStack: [],
    entries: [],
    searchResults: [],
    searchActive: false,
    isSearching: false,
    isLoading: true,
    error: null,
    filterText: '',
    elapsedMs: null,
    selectedPaths: new Set(),
    lastSelectedPath: null,
    sortCol: 'name',
    sortDir: 'asc',
  };
}

const RECENT_STORAGE_KEY = 'glidefiles.recent.v1';
const ICON_SIZE_KEY = 'glidefiles.iconSize.v1';
const CONFIG_CACHE_KEY = 'glidefiles.configCache.v1';
const QUICK_ACCESS_CACHE_KEY = 'glidefiles.quickAccessCache.v1';
const DRIVES_CACHE_KEY = 'glidefiles.drivesCache.v1';
const INITIAL_DIR_CACHE_KEY = 'glidefiles.initialDirCache.v1';
const MAX_RECENT = 10;
const MAX_CACHED_DIR_ENTRIES = 250;

function loadCachedDrives(): DriveInfo[] {
  try {
    const raw = localStorage.getItem(DRIVES_CACHE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function cacheDrives(items: DriveInfo[]) {
  try {
    localStorage.setItem(DRIVES_CACHE_KEY, JSON.stringify(items));
  } catch {
    // ignore
  }
}

function loadCachedInitialDir(): { path: string; entries: FileEntry[] } | null {
  try {
    const raw = localStorage.getItem(INITIAL_DIR_CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as { path?: unknown; entries?: unknown };
    if (typeof parsed.path !== 'string' || !Array.isArray(parsed.entries)) return null;
    return { path: parsed.path, entries: parsed.entries as FileEntry[] };
  } catch {
    return null;
  }
}

function cacheInitialDir(path: string, entries: FileEntry[]) {
  try {
    localStorage.setItem(
      INITIAL_DIR_CACHE_KEY,
      JSON.stringify({ path, entries: entries.slice(0, MAX_CACHED_DIR_ENTRIES) })
    );
  } catch {
    // ignore
  }
}

function loadCachedConfig(): AppConfig {
  try {
    const raw = localStorage.getItem(CONFIG_CACHE_KEY);
    if (!raw) return DEFAULT_CONFIG;
    return { ...DEFAULT_CONFIG, ...JSON.parse(raw) };
  } catch {
    return DEFAULT_CONFIG;
  }
}

function loadCachedQuickAccess(): QuickAccessItem[] {
  try {
    const raw = localStorage.getItem(QUICK_ACCESS_CACHE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function cacheConfig(cfg: AppConfig) {
  try {
    localStorage.setItem(CONFIG_CACHE_KEY, JSON.stringify(cfg));
  } catch {
    // ignore
  }
}

function cacheQuickAccess(items: QuickAccessItem[]) {
  try {
    localStorage.setItem(QUICK_ACCESS_CACHE_KEY, JSON.stringify(items));
  } catch {
    // ignore
  }
}

function loadIconSize(): 'medium' | 'large' {
  try {
    return localStorage.getItem(ICON_SIZE_KEY) === 'large' ? 'large' : 'medium';
  } catch {
    return 'medium';
  }
}

function loadRecent(): RecentItem[] {
  try {
    const raw = localStorage.getItem(RECENT_STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.slice(0, MAX_RECENT) : [];
  } catch {
    return [];
  }
}

export default function App() {
  const [config, setConfig] = useState<AppConfig>(loadCachedConfig);
  const [configPath, setConfigPath] = useState<string | null>(null);
  const [quickAccess, setQuickAccess] = useState<QuickAccessItem[]>(loadCachedQuickAccess);
  const [drives, setDrives] = useState<DriveInfo[]>(loadCachedDrives);
  const [recentItems, setRecentItems] = useState<RecentItem[]>(loadRecent);
  const [iconSize, setIconSize] = useState<'medium' | 'large'>(loadIconSize);
  const [prefs, setPrefs] = useState<UiPreferences>(loadPreferences);
  const [sidebarOpen, setSidebarOpen] = useState<boolean>(loadSidebarOpen);
  const [isThisPc, setIsThisPc] = useState<boolean>(() => loadPreferences().openBehavior === 'thispc');
  const [sortMenuOpen, setSortMenuOpen] = useState(false);
  const [activePane, setActivePane] = useState<'left' | 'right'>('left');
  const [leftTabs, setLeftTabs] = useState<TabState[]>(() => {
    const cached = loadCachedInitialDir();
    if (!cached) return [];
    return [
      {
        ...makeTab(cached.path),
        entries: cached.entries,
        isLoading: false,
        error: null,
      },
    ];
  });
  const [leftIdx, setLeftIdx] = useState(0);
  const [rightTabs, setRightTabs] = useState<TabState[]>([]);
  const [rightIdx, setRightIdx] = useState(0);
  const [addressEdit, setAddressEdit] = useState(false);
  const [addressValue, setAddressValue] = useState('');
  const [searchScope, setSearchScope] = useState<'folder' | 'global'>('folder');
  const searchInputRef = useRef<HTMLInputElement>(null);
  const nextSearchIdRef = useRef(1);
  const activeSearchRef = useRef<{ id: number; side: 'left' | 'right'; tabId: string } | null>(null);
  const [preview, setPreview] = useState<PreviewContent | null>(null);
  const [ctxMenu, setCtxMenu] = useState<ContextMenuState | null>(null);
  const [bgCtxMenu, setBgCtxMenu] = useState<{ x: number; y: number; pane: 'left' | 'right' } | null>(null);
  const [clipboardOpen, setClipboardOpen] = useState(false);
  const [clipboardHistory, setClipboardHistory] = useState<ClipboardHistoryEntry[]>(() => {
    try {
      const raw = localStorage.getItem('glidefiles.clipboardHistory.v1');
      if (!raw) return [];
      const parsed = JSON.parse(raw);
      return Array.isArray(parsed) ? parsed.slice(0, 20) : [];
    } catch {
      return [];
    }
  });
  const [modal, setModal] = useState<
    | null
    | { type: 'cmd' }
    | { type: 'settings' }
    | { type: 'mkdir' }
    | { type: 'rename'; entry: FileEntry }
    | { type: 'bulkrename'; entries: FileEntry[] }
    | { type: 'delete'; paths: string[]; permanent: boolean }
    | { type: 'quicklook' }
  >(null);
  const [clipboard, setClipboard] = useState<{ paths: string[]; isCut: boolean } | null>(null);
  const [dragState, setDragState] = useState<{
    paths: string[];
    primaryEntry: FileEntry;
    label: string;
    isCopy: boolean;
    targetLabel: string | null;
    phase: 'dragging' | 'returning' | 'docking';
  } | null>(null);
  const [dragAnnouncement, setDragAnnouncement] = useState('');
  const [osDropHover, setOsDropHover] = useState(false);
  const dragGhostRef = useRef<HTMLDivElement>(null);
  const mainPaneRef = useRef<HTMLElement>(null);
  const dragPosRef = useRef<{ x: number; y: number }>({ x: 0, y: 0 });
  const dragOutActiveRef = useRef(false);
  const dragHoverElRef = useRef<HTMLElement | null>(null);
  const dragFinishTimerRef = useRef<number | null>(null);
  const dragPendingRef = useRef<{
    entry: FileEntry;
    paths: string[];
    label: string;
    startX: number;
    startY: number;
  } | null>(null);
  const dragActiveRef = useRef<{
    entry: FileEntry;
    paths: string[];
    label: string;
    originX: number;
    originY: number;
    isCopy: boolean;
    targetDir: string | null;
    targetLabel: string | null;
  } | null>(null);
  const [toast, setToast] = useState<{ message: string; isError: boolean } | null>(null);
  const [showDefaultPrompt, setShowDefaultPrompt] = useState(false);
  const toastTimer = useRef<number | null>(null);
  const bootstrappedRef = useRef(false);
  const rightLoadedRef = useRef(false);

  const appWindow = useMemo(() => getCurrentWindow(), []);

  const showToast = useCallback((message: string, isError = false) => {
    setToast({ message, isError });
    if (toastTimer.current) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 3600);
  }, []);

  const updatePrefs = useCallback((next: UiPreferences) => {
    setPrefs(next);
    savePreferences(next);
  }, []);

  const activeThemeObj = useMemo(() => {
    const mqLight =
      typeof window !== 'undefined' && window.matchMedia('(prefers-color-scheme: light)').matches;
    const id: ThemeId = prefs.followSystemTheme ? (mqLight ? 'clean' : 'obsidian') : config.theme;
    return getTheme(id);
  }, [config.theme, prefs.followSystemTheme]);

  const effectiveFolderStyle = prefs.pairFolderTint ? activeThemeObj.folderStyle : prefs.folderStyle;
  const effectiveFolderTint = prefs.pairFolderTint ? activeThemeObj.folderTint : prefs.folderTint;

  const iconSyncedOnceRef = useRef(false);
  useEffect(() => {
    const updateShortcuts = iconSyncedOnceRef.current;
    const timer = window.setTimeout(() => {
      syncDynamicAppIcon(effectiveFolderStyle, effectiveFolderTint, updateShortcuts).catch(() => {});
      iconSyncedOnceRef.current = true;
    }, updateShortcuts ? 140 : 400);
    return () => window.clearTimeout(timer);
  }, [effectiveFolderStyle, effectiveFolderTint]);

  useEffect(() => {
    let dismissed = false;
    try {
      dismissed = localStorage.getItem('glidefiles.dismissDefaultPrompt.v1') === '1';
    } catch {
      dismissed = true;
    }
    if (dismissed) return;
    const timer = window.setTimeout(() => {
      api
        .getSystemIntegrationStatus()
        .then((st) => {
          if (st.supported && !st.is_default_explorer) {
            setShowDefaultPrompt(true);
          }
        })
        .catch(() => {});
    }, 1500);
    return () => window.clearTimeout(timer);
  }, []);

  useEffect(() => {
    applyPreferencesCss(prefs);
  }, [prefs]);

  useEffect(() => {
    saveSidebarOpen(sidebarOpen);
  }, [sidebarOpen]);

  const updateIconSize = useCallback((size: 'medium' | 'large') => {
    setIconSize(size);
    try {
      localStorage.setItem(ICON_SIZE_KEY, size);
    } catch {
      // ignore
    }
  }, []);

  const updateConfig = useCallback((next: AppConfig) => {
    setConfig(next);
    cacheConfig(next);
    api.saveConfig(next).catch(() => {});
  }, []);

  // Apply theme & accent CSS variables live (Auto follows system light/dark: Obsidian / Clean)
  useEffect(() => {
    const mq = window.matchMedia('(prefers-color-scheme: light)');
    const apply = () => {
      const effectiveTheme: ThemeId = prefs.followSystemTheme
        ? mq.matches
          ? 'clean'
          : 'obsidian'
        : config.theme;
      const themeObj = getTheme(effectiveTheme);
      const accentRgb: [number, number, number] = prefs.followSystemTheme
        ? hexToRgb(themeObj.accent)
        : config.accent_rgb;
      applyThemeCss(themeObj, accentRgb);

      // Subtle paired folder tint (only when "Pair accent" / "Pair folders" is enabled)
      const root = document.documentElement;
      const tintId = prefs.pairFolderTint ? themeObj.folderTint : prefs.folderTint;
      const tint = FOLDER_TINTS.find((t) => t.id === tintId) ?? FOLDER_TINTS[0];
      root.style.setProperty('--folder-front', tint.front);
      root.style.setProperty('--folder-back', tint.back);

      // Subtle paired background pattern (auto-disabled on High Contrast themes)
      const isHc =
        themeObj.id === 'high-contrast-dark' || themeObj.id === 'high-contrast-light';
      const effectivePattern = isHc
        ? 'none'
        : prefs.pairBgPattern
        ? themeObj.pattern
        : prefs.bgPattern;
      root.setAttribute('data-bg-pattern', effectivePattern);
    };
    apply();
    if (prefs.followSystemTheme) {
      mq.addEventListener('change', apply);
      return () => mq.removeEventListener('change', apply);
    }
  }, [
    config.theme,
    config.accent_rgb,
    prefs.followSystemTheme,
    prefs.pairFolderTint,
    prefs.folderTint,
    prefs.pairBgPattern,
    prefs.bgPattern,
  ]);

  const recordRecent = useCallback((item: RecentItem) => {
    setRecentItems((prev) => {
      const next = [item, ...prev.filter((x) => x.path.toLowerCase() !== item.path.toLowerCase())].slice(
        0,
        MAX_RECENT
      );
      try {
        localStorage.setItem(RECENT_STORAGE_KEY, JSON.stringify(next));
      } catch {
        // ignore storage quota errors
      }
      return next;
    });
  }, []);

  const loadTab = useCallback(
    async (
      side: 'left' | 'right',
      tabId: string,
      path: string,
      archiveInner: string | null,
      sortCol: SortColumn,
      sortDir: 'asc' | 'desc',
      recordHistory = false
    ) => {
      const patch = (fn: (t: TabState) => TabState) => {
        const setter = side === 'left' ? setLeftTabs : setRightTabs;
        setter((prev) => prev.map((t) => (t.id === tabId ? fn(t) : t)));
      };
      patch((t) => ({ ...t, isLoading: true, error: null }));
      try {
        const res = await api.listDirectory(path, archiveInner, sortCol, sortDir);
        if (recordHistory && archiveInner === null && path) {
          if (!/^[A-Za-z]:\\?$/.test(path)) {
            recordRecent({ name: pathTitle(path, null), path, kind: 'dir' });
          }
          saveLastFolder(path);
        }
        patch((t) => ({
          ...t,
          entries: res.entries,
          elapsedMs: res.elapsed_ms,
          isLoading: false,
          error: null,
        }));
      } catch (err) {
        patch((t) => ({
          ...t,
          isLoading: false,
          error: String(err),
        }));
      }
    },
    [recordRecent]
  );

  // Initial bootstrap: single off-main-thread IPC call loads config, quick access, and start folder together.
  useEffect(() => {
    if (bootstrappedRef.current) return;
    bootstrappedRef.current = true;

    api
      .bootstrap()
      .then((res) => {
        setConfig(res.config);
        cacheConfig(res.config);
        setConfigPath(res.config_path);
        setQuickAccess(res.quick_access);
        cacheQuickAccess(res.quick_access);
        const hasStartupArg = Boolean(res.has_startup_arg);
        const startPrefs = loadPreferences();
        const savedLastFolder =
          !hasStartupArg && startPrefs.openBehavior === 'last' ? loadLastFolder() : null;
        const targetStartDir =
          savedLastFolder && savedLastFolder.trim().length > 0 ? savedLastFolder : res.default_dir;

        if (!hasStartupArg) {
          cacheInitialDir(res.default_dir, res.initial_dir.entries);
        }

        const matchedSelectPath = (() => {
          const rawSel = res.startup_select_path;
          if (!rawSel) return null;
          const lowerSel = rawSel.toLowerCase();
          const hit = res.initial_dir.entries.find((e) => e.path.toLowerCase() === lowerSel);
          return hit ? hit.path : rawSel;
        })();

        const lt: TabState = {
          ...makeTab(res.default_dir),
          entries: res.initial_dir.entries,
          elapsedMs: res.initial_dir.elapsed_ms,
          isLoading: false,
          error: null,
          selectedPaths: matchedSelectPath ? new Set([matchedSelectPath]) : new Set(),
          lastSelectedPath: matchedSelectPath,
        };
        const rt = makeTab(res.default_dir);

        if (hasStartupArg) {
          setIsThisPc(false);
          setActivePane('left');
          setLeftIdx(0);
          setLeftTabs([lt]);
        } else {
          setLeftTabs((prev) => {
            if (prev.length === 0 || (prev.length === 1 && prev[0].backStack.length === 0)) {
              return [lt];
            }
            return prev;
          });
        }
        setRightTabs([rt]);

        if (!hasStartupArg && targetStartDir !== res.default_dir) {
          api
            .listDirectory(targetStartDir, null, 'name', 'asc')
            .then((dirRes) => {
              cacheInitialDir(targetStartDir, dirRes.entries);
              setLeftTabs([
                {
                  ...makeTab(targetStartDir),
                  entries: dirRes.entries,
                  elapsedMs: dirRes.elapsed_ms,
                  isLoading: false,
                  error: null,
                },
              ]);
            })
            .catch(() => {
              // Last folder may have been moved or removed; stay on Home.
            });
        }

        if (res.config.dual_pane) {
          rightLoadedRef.current = true;
          loadTab('right', rt.id, res.default_dir, null, 'name', 'asc');
        } else {
          setRightTabs([{ ...rt, isLoading: false }]);
        }

        // Load drives after first paint so sysinfo enumeration never competes with opening time.
        const refreshDrives = () => {
          api
            .getDrives()
            .then((next) => {
              setDrives(next);
              cacheDrives(next);
            })
            .catch(() => {});
        };
        if (typeof window.requestIdleCallback === 'function') {
          window.requestIdleCallback(refreshDrives, { timeout: 600 });
        } else {
          window.setTimeout(refreshDrives, 150);
        }
      })
      .catch(() => {
        api
          .getDefaultDir()
          .catch(() => '.')
          .then((startDir) => {
            const lt = makeTab(startDir);
            const rt = makeTab(startDir);
            setLeftTabs([lt]);
            setRightTabs([{ ...rt, isLoading: false }]);
            loadTab('left', lt.id, startDir, null, 'name', 'asc');
          });
        api.getDrives().then(setDrives).catch(() => {});
      });
  }, [loadTab]);

  // Lazy-load right pane the first time dual pane is enabled.
  useEffect(() => {
    if (!config.dual_pane || rightLoadedRef.current || rightTabs.length === 0) return;
    const rt = rightTabs[rightIdx];
    if (!rt) return;
    rightLoadedRef.current = true;
    loadTab('right', rt.id, rt.path, rt.archiveInner, rt.sortCol, rt.sortDir);
  }, [config.dual_pane, rightTabs, rightIdx, loadTab]);

  // Refresh drives every 20s
  useEffect(() => {
    const id = window.setInterval(() => {
      api
        .getDrives()
        .then((next) => {
          setDrives(next);
          cacheDrives(next);
        })
        .catch(() => {});
    }, 20_000);
    return () => window.clearInterval(id);
  }, []);

  const currentSide = config.dual_pane ? activePane : 'left';
  const curTabs = currentSide === 'left' ? leftTabs : rightTabs;
  const curIdx = currentSide === 'left' ? leftIdx : rightIdx;
  const curTab = curTabs[curIdx] ?? leftTabs[0];

  const patchActiveTab = useCallback(
    (fn: (t: TabState) => TabState, side: 'left' | 'right' = currentSide) => {
      const setter = side === 'left' ? setLeftTabs : setRightTabs;
      const idx = side === 'left' ? leftIdx : rightIdx;
      setter((prev) => prev.map((t, i) => (i === idx ? fn(t) : t)));
    },
    [currentSide, leftIdx, rightIdx]
  );

  const togglePin = useCallback(
    (targetPath: string, label?: string) => {
      const exists = config.bookmarks.some((b) => b.toLowerCase() === targetPath.toLowerCase());
      if (exists) {
        updateConfig({
          ...config,
          bookmarks: config.bookmarks.filter((b) => b.toLowerCase() !== targetPath.toLowerCase()),
        });
        showToast(`Unpinned ${label ?? pathTitle(targetPath, null)}`);
      } else {
        updateConfig({
          ...config,
          bookmarks: [...config.bookmarks, targetPath],
        });
        showToast(`Pinned ${label ?? pathTitle(targetPath, null)}`);
      }
    },
    [config, updateConfig, showToast]
  );

  const navigate = useCallback(
    (path: string, archiveInner: string | null = null, side: 'left' | 'right' = currentSide) => {
      const tabs = side === 'left' ? leftTabs : rightTabs;
      const idx = side === 'left' ? leftIdx : rightIdx;
      const tab = tabs[idx];
      if (!tab) return;
      const back =
        tab.path !== path || tab.archiveInner !== archiveInner
          ? [...tab.backStack, { path: tab.path, archiveInner: tab.archiveInner }]
          : tab.backStack;
      const setter = side === 'left' ? setLeftTabs : setRightTabs;
      setter((prev) =>
        prev.map((t, i) =>
          i === idx
            ? {
                ...t,
                path,
                archiveInner,
                backStack: back,
                forwardStack: [],
                filterText: '',
                searchActive: false,
                searchScope: 'folder',
                isSearching: false,
                searchResults: [],
                selectedPaths: new Set(),
                lastSelectedPath: null,
              }
            : t
        )
      );
      setAddressEdit(false);
      setIsThisPc(false);
      setPreview(null);
      activeSearchRef.current = null;
      api.cancelSearch().catch(() => {});
      loadTab(side, tab.id, path, archiveInner, tab.sortCol, tab.sortDir, true);
    },
    [currentSide, leftTabs, rightTabs, leftIdx, rightIdx, loadTab]
  );

  const refreshSide = useCallback(
    (side: 'left' | 'right' = currentSide) => {
      const tabs = side === 'left' ? leftTabs : rightTabs;
      const idx = side === 'left' ? leftIdx : rightIdx;
      const tab = tabs[idx];
      if (!tab) return;
      loadTab(side, tab.id, tab.path, tab.archiveInner, tab.sortCol, tab.sortDir);
    },
    [currentSide, leftTabs, rightTabs, leftIdx, rightIdx, loadTab]
  );

  const goBack = useCallback(() => {
    if (!curTab || curTab.backStack.length === 0) return;
    activeSearchRef.current = null;
    api.cancelSearch().catch(() => {});
    const prevLoc = curTab.backStack[curTab.backStack.length - 1];
    patchActiveTab((t) => ({
      ...t,
      path: prevLoc.path,
      archiveInner: prevLoc.archiveInner,
      backStack: t.backStack.slice(0, -1),
      forwardStack: [...t.forwardStack, { path: t.path, archiveInner: t.archiveInner }],
      searchActive: false,
      filterText: '',
    }));
    loadTab(currentSide, curTab.id, prevLoc.path, prevLoc.archiveInner, curTab.sortCol, curTab.sortDir);
  }, [curTab, currentSide, loadTab, patchActiveTab]);

  const goForward = useCallback(() => {
    if (!curTab || curTab.forwardStack.length === 0) return;
    activeSearchRef.current = null;
    api.cancelSearch().catch(() => {});
    const nextLoc = curTab.forwardStack[curTab.forwardStack.length - 1];
    patchActiveTab((t) => ({
      ...t,
      path: nextLoc.path,
      archiveInner: nextLoc.archiveInner,
      forwardStack: t.forwardStack.slice(0, -1),
      backStack: [...t.backStack, { path: t.path, archiveInner: t.archiveInner }],
      searchActive: false,
      filterText: '',
    }));
    loadTab(currentSide, curTab.id, nextLoc.path, nextLoc.archiveInner, curTab.sortCol, curTab.sortDir);
  }, [curTab, currentSide, loadTab, patchActiveTab]);

  const goUp = useCallback(() => {
    if (!curTab) return;
    if (curTab.archiveInner !== null) {
      if (!curTab.archiveInner) {
        const p = parentPath(curTab.path);
        if (p) navigate(p, null);
      } else {
        const trimmed = curTab.archiveInner.replace(/\/+$/, '');
        const idx = trimmed.lastIndexOf('/');
        navigate(curTab.path, idx >= 0 ? trimmed.slice(0, idx) : '');
      }
      return;
    }
    const p = parentPath(curTab.path);
    if (p) navigate(p, null);
  }, [curTab, navigate]);

  // Stream live search batches from the parallel Rust BFS engine.
  useEffect(() => {
    let unlistenBatch: (() => void) | undefined;
    let unlistenDone: (() => void) | undefined;

    listen<{ search_id: number; entries: FileEntry[]; elapsed_ms: number }>(
      'search-batch',
      (event) => {
        const active = activeSearchRef.current;
        if (!active || event.payload.search_id !== active.id) return;
        const setter = active.side === 'left' ? setLeftTabs : setRightTabs;
        const incoming = event.payload.entries;
        if (incoming.length === 0) return;
        setter((prev) =>
          prev.map((t) => {
            if (t.id !== active.tabId || !t.searchActive) return t;
            const seen = new Set(t.searchResults.map((x) => x.path));
            const unique = incoming.filter((x) => !seen.has(x.path));
            if (unique.length === 0) {
              return { ...t, elapsedMs: event.payload.elapsed_ms };
            }
            return {
              ...t,
              searchResults: [...t.searchResults, ...unique],
              elapsedMs: event.payload.elapsed_ms,
            };
          })
        );
      }
    ).then((fn) => {
      unlistenBatch = fn;
    });

    listen<{ search_id: number; total_found: number; elapsed_ms: number }>(
      'search-done',
      (event) => {
        const active = activeSearchRef.current;
        if (!active || event.payload.search_id !== active.id) return;
        const setter = active.side === 'left' ? setLeftTabs : setRightTabs;
        setter((prev) =>
          prev.map((t) =>
            t.id === active.tabId
              ? {
                  ...t,
                  isSearching: false,
                  elapsedMs: event.payload.elapsed_ms,
                }
              : t
          )
        );
      }
    ).then((fn) => {
      unlistenDone = fn;
    });

    return () => {
      unlistenBatch?.();
      unlistenDone?.();
    };
  }, []);

  const triggerGlobalSearch = useCallback(
    async (overrideQuery?: string) => {
      if (!curTab) return;
      const q = (overrideQuery ?? curTab.filterText).trim();
      if (!q) {
        activeSearchRef.current = null;
        api.cancelSearch().catch(() => {});
        patchActiveTab((t) => ({
          ...t,
          searchActive: false,
          searchScope: 'folder',
          searchResults: [],
          isSearching: false,
        }));
        return;
      }
      setSearchScope('global');
      setIsThisPc(false);
      const searchId = nextSearchIdRef.current++;
      activeSearchRef.current = { id: searchId, side: currentSide, tabId: curTab.id };
      patchActiveTab((t) => ({
        ...t,
        filterText: q,
        error: null,
        searchActive: true,
        searchScope: 'global',
        isSearching: true,
        searchResults: [],
      }));
      try {
        let roots = drives.map((d) => d.mount_point).filter(Boolean);
        if (roots.length === 0) {
          const fresh = await api.getDrives();
          setDrives(fresh);
          roots = fresh.map((d) => d.mount_point).filter(Boolean);
        }
        await api.startSearch(searchId, roots, q, config.show_hidden);
      } catch (e) {
        if (activeSearchRef.current?.id === searchId) {
          patchActiveTab((t) => ({ ...t, isSearching: false }));
        }
        showToast(`Global search failed: ${e}`, true);
      }
    },
    [curTab, currentSide, drives, config.show_hidden, patchActiveTab, showToast]
  );

  const triggerDeepSearch = useCallback(async () => {
    if (!curTab) return;
    if (isThisPc || searchScope === 'global') {
      await triggerGlobalSearch();
      return;
    }
    if (curTab.archiveInner !== null) return;
    const q = curTab.filterText.trim();
    if (!q) {
      activeSearchRef.current = null;
      api.cancelSearch().catch(() => {});
      patchActiveTab((t) => ({
        ...t,
        searchActive: false,
        searchScope: 'folder',
        searchResults: [],
        isSearching: false,
      }));
      return;
    }
    const searchId = nextSearchIdRef.current++;
    activeSearchRef.current = { id: searchId, side: currentSide, tabId: curTab.id };
    patchActiveTab((t) => ({
      ...t,
      searchActive: true,
      searchScope: 'folder',
      isSearching: true,
      searchResults: [],
    }));
    try {
      await api.startSearch(searchId, [curTab.path], q, config.show_hidden);
    } catch (e) {
      if (activeSearchRef.current?.id === searchId) {
        patchActiveTab((t) => ({ ...t, isSearching: false }));
      }
      showToast(`Search failed: ${e}`, true);
    }
  }, [curTab, currentSide, isThisPc, searchScope, triggerGlobalSearch, config.show_hidden, patchActiveTab, showToast]);

  const goHome = useCallback(() => {
    const home = quickAccess[0]?.path;
    if (home) navigate(home, null);
    else setIsThisPc(true);
  }, [quickAccess, navigate]);

  const visibleEntries = useCallback(
    (tab: TabState | undefined): FileEntry[] => {
      if (!tab) return [];
      const src = tab.searchActive ? tab.searchResults : tab.entries;
      return src.filter((e) => {
        if (!config.show_hidden && e.is_hidden && !tab.searchActive) return false;
        if (tab.searchActive || !tab.filterText.trim()) return true;
        return matchesFilter(e.name, tab.filterText);
      });
    },
    [config.show_hidden]
  );

  const curVisible = useMemo(() => visibleEntries(curTab), [visibleEntries, curTab]);

  const fetchPreview = useCallback((entry: FileEntry) => {
    const ext = entry.extension.toLowerCase();
    if (!entry.archive_root && ['mp4', 'mkv', 'mov', 'avi', 'webm', 'm4v'].includes(ext)) {
      setPreview({
        type: 'Video',
        title: entry.name,
        src: convertFileSrc(entry.path),
        size_bytes: entry.size,
        path: entry.path,
      });
      return;
    }
    if (!entry.archive_root && ['mp3', 'wav', 'flac', 'ogg', 'aac', 'm4a'].includes(ext)) {
      setPreview({
        type: 'Audio',
        title: entry.name,
        src: convertFileSrc(entry.path),
        size_bytes: entry.size,
        path: entry.path,
      });
      return;
    }
    api
      .getPreview(entry.path, entry.kind === 'dir', entry.size, entry.extension)
      .then((res) => {
        if (res.type === 'BinaryInfo') {
          setPreview({ ...res, path: entry.path });
        } else {
          setPreview(res);
        }
      })
      .catch(() => {});
  }, []);

  const openEntry = useCallback(
    (entry: FileEntry, side: 'left' | 'right' = currentSide) => {
      if (entry.kind === 'dir') {
        if (entry.archive_root) {
          navigate(entry.archive_root, entry.archive_inner ?? '', side);
        } else {
          navigate(entry.path, null, side);
        }
      } else if (entry.kind === 'archive' && !entry.archive_root) {
        navigate(entry.path, '', side);
      } else if (!entry.archive_root) {
        recordRecent({ name: entry.name, path: entry.path, kind: 'file' });
        api.openEntry(entry.path).catch((e) => showToast(`Couldn't open file: ${e}`, true));
      } else {
        fetchPreview(entry);
        setModal({ type: 'quicklook' });
      }
    },
    [currentSide, navigate, fetchPreview, showToast]
  );

  const handleSelect = useCallback(
    (side: 'left' | 'right', entry: FileEntry, ctrl: boolean, shift: boolean) => {
      setActivePane(side);
      const tabs = side === 'left' ? leftTabs : rightTabs;
      const idx = side === 'left' ? leftIdx : rightIdx;
      const tab = tabs[idx];
      if (!tab) return;
      const list = visibleEntries(tab);
      const next = new Set(ctrl ? tab.selectedPaths : []);
      if (shift && tab.lastSelectedPath) {
        const a = list.findIndex((x) => x.path === tab.lastSelectedPath);
        const b = list.findIndex((x) => x.path === entry.path);
        if (a >= 0 && b >= 0) {
          const [lo, hi] = a <= b ? [a, b] : [b, a];
          for (let i = lo; i <= hi; i++) next.add(list[i].path);
        } else {
          next.add(entry.path);
        }
      } else if (ctrl) {
        if (next.has(entry.path)) next.delete(entry.path);
        else next.add(entry.path);
      } else {
        next.add(entry.path);
      }
      const setter = side === 'left' ? setLeftTabs : setRightTabs;
      setter((prev) =>
        prev.map((t, i) => (i === idx ? { ...t, selectedPaths: next, lastSelectedPath: entry.path } : t))
      );
      if (config.show_preview_pane) fetchPreview(entry);
    },
    [leftTabs, rightTabs, leftIdx, rightIdx, visibleEntries, config.show_preview_pane, fetchPreview]
  );

  const handleSort = useCallback(
    (side: 'left' | 'right', col: SortColumn) => {
      const tabs = side === 'left' ? leftTabs : rightTabs;
      const idx = side === 'left' ? leftIdx : rightIdx;
      const tab = tabs[idx];
      if (!tab) return;
      const nextDir: 'asc' | 'desc' = tab.sortCol === col && tab.sortDir === 'asc' ? 'desc' : 'asc';
      const setter = side === 'left' ? setLeftTabs : setRightTabs;
      setter((prev) => prev.map((t, i) => (i === idx ? { ...t, sortCol: col, sortDir: nextDir } : t)));
      loadTab(side, tab.id, tab.path, tab.archiveInner, col, nextDir);
    },
    [leftTabs, rightTabs, leftIdx, rightIdx, loadTab]
  );

  const newTab = useCallback(() => {
    const startPath = curTab?.path ?? '.';
    const nt = makeTab(startPath, curTab?.archiveInner ?? null);
    if (currentSide === 'left') {
      setLeftTabs((p) => {
        const next = [...p, nt];
        setLeftIdx(next.length - 1);
        return next;
      });
    } else {
      setRightTabs((p) => {
        const next = [...p, nt];
        setRightIdx(next.length - 1);
        return next;
      });
    }
    loadTab(currentSide, nt.id, nt.path, nt.archiveInner, nt.sortCol, nt.sortDir);
  }, [curTab, currentSide, loadTab]);

  const closeTab = useCallback(
    (idx: number) => {
      if (curTabs.length <= 1) return;
      if (currentSide === 'left') {
        setLeftTabs((p) => p.filter((_, i) => i !== idx));
        setLeftIdx((i) => Math.min(i, curTabs.length - 2));
      } else {
        setRightTabs((p) => p.filter((_, i) => i !== idx));
        setRightIdx((i) => Math.min(i, curTabs.length - 2));
      }
    },
    [curTabs.length, currentSide]
  );

  const performUndo = useCallback(() => {
    api
      .undoLast()
      .then((msg) => {
        showToast(`Undone: ${msg}`);
        refreshSide('left');
        if (config.dual_pane) refreshSide('right');
      })
      .catch((e) => showToast(String(e), true));
  }, [config.dual_pane, refreshSide, showToast]);

  const performDropTransfer = useCallback(
    (sources: string[], destDir: string, isCopy: boolean) => {
      const filtered = sources.filter((s) => {
        if (s.toLowerCase() === destDir.toLowerCase()) return false;
        const normSrc = s.replace(/[\\/]+$/, '').toLowerCase();
        const normDst = destDir.replace(/[\\/]+$/, '').toLowerCase();
        if (normDst.startsWith(`${normSrc}\\`) || normDst.startsWith(`${normSrc}/`)) return false;
        if (!isCopy) {
          const p = parentPath(s);
          if (p && p.replace(/[\\/]+$/, '').toLowerCase() === normDst) return false;
        }
        return true;
      });
      if (filtered.length === 0) return;
      api
        .copyOrMove(filtered, destDir, !isCopy)
        .then((msg) => {
          showToast(msg);
          refreshSide('left');
          if (config.dual_pane) refreshSide('right');
        })
        .catch((e) => showToast(String(e), true));
    },
    [config.dual_pane, refreshSide, showToast]
  );

  // Zero-rerender pointer-based internal drag-and-drop with flocking deck, single active target,
  // live Ctrl copy/move toggle, fly-back cancel physics, and landing pulse.
  const clearDropHover = useCallback(() => {
    if (dragHoverElRef.current) {
      dragHoverElRef.current.removeAttribute('data-drop-hover');
      dragHoverElRef.current = null;
    }
  }, []);

  const positionGhost = useCallback((x: number, y: number) => {
    dragPosRef.current = { x, y };
    const el = dragGhostRef.current;
    if (el) {
      el.style.transform = `translate3d(${Math.round(x - 20)}px, ${Math.round(y - 18)}px, 0)`;
    }
  }, []);

  const cancelActiveDrag = useCallback(() => {
    const active = dragActiveRef.current;
    dragPendingRef.current = null;
    clearDropHover();
    delete document.body.dataset.gfDrag;
    if (!active) return;

    dragActiveRef.current = null;
    const reduced =
      prefs.reducedMotion || window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    if (reduced) {
      setDragState(null);
      return;
    }
    setDragState((prev) => (prev ? { ...prev, phase: 'returning', targetLabel: null } : null));
    window.requestAnimationFrame(() => {
      const el = dragGhostRef.current;
      if (el) {
        el.style.transition = 'transform 220ms cubic-bezier(0.16, 1, 0.3, 1), opacity 180ms cubic-bezier(0.32, 0, 0.67, 0)';
        el.style.transform = `translate3d(${Math.round(active.originX - 20)}px, ${Math.round(active.originY - 18)}px, 0) scale(0.94)`;
        el.style.opacity = '0';
      }
    });
    if (dragFinishTimerRef.current) window.clearTimeout(dragFinishTimerRef.current);
    dragFinishTimerRef.current = window.setTimeout(() => setDragState(null), 230);
    setDragAnnouncement('Drag cancelled');
  }, [clearDropHover, prefs.reducedMotion]);

  const startEntryDrag = useCallback(
    (e: React.PointerEvent, entry: FileEntry, side: 'left' | 'right') => {
      if (dragFinishTimerRef.current) {
        window.clearTimeout(dragFinishTimerRef.current);
        dragFinishTimerRef.current = null;
      }
      const tabs = side === 'left' ? leftTabs : rightTabs;
      const idx = side === 'left' ? leftIdx : rightIdx;
      const tab = tabs[idx];
      const selected = tab?.selectedPaths.has(entry.path)
        ? Array.from(tab.selectedPaths)
        : [entry.path];
      const label = selected.length === 1 ? entry.name : `${selected.length} items`;
      dragPendingRef.current = {
        entry,
        paths: selected,
        label,
        startX: e.clientX,
        startY: e.clientY,
      };
    },
    [leftTabs, rightTabs, leftIdx, rightIdx]
  );

  // Ensure initial frame of mounted ghost starts exactly at the pointer (0ms lag).
  useEffect(() => {
    if (dragState?.phase === 'dragging') {
      const el = dragGhostRef.current;
      if (el) {
        el.style.transition = 'none';
        el.style.opacity = '1';
        el.style.transform = `translate3d(${Math.round(dragPosRef.current.x - 20)}px, ${Math.round(dragPosRef.current.y - 18)}px, 0)`;
      }
    }
  }, [dragState?.phase]);

  useEffect(() => {
    const updateDropTarget = (x: number, y: number) => {
      const active = dragActiveRef.current;
      if (!active) return;
      const hit = document.elementFromPoint(x, y) as HTMLElement | null;
      const dropEl = (hit?.closest('[data-drop-dir]') as HTMLElement | null) ?? null;

      if (dropEl !== dragHoverElRef.current) {
        if (dragHoverElRef.current) dragHoverElRef.current.removeAttribute('data-drop-hover');
        if (dropEl) dropEl.setAttribute('data-drop-hover', 'true');
        dragHoverElRef.current = dropEl;

        const nextDir = dropEl?.getAttribute('data-drop-dir') ?? null;
        const nextLabel = dropEl?.getAttribute('data-drop-label') ?? (nextDir ? pathTitle(nextDir, null) : null);
        active.targetDir = nextDir;
        active.targetLabel = nextLabel;
        setDragState((prev) =>
          prev && prev.phase === 'dragging' ? { ...prev, targetLabel: nextLabel } : prev
        );
      }
    };

    const onMove = (e: PointerEvent) => {
      const pending = dragPendingRef.current;
      if (pending && !dragActiveRef.current) {
        const dx = e.clientX - pending.startX;
        const dy = e.clientY - pending.startY;
        if (dx * dx + dy * dy >= 16) {
          const isCopy = e.ctrlKey || e.metaKey;
          dragActiveRef.current = {
            entry: pending.entry,
            paths: pending.paths,
            label: pending.label,
            originX: pending.startX,
            originY: pending.startY,
            isCopy,
            targetDir: null,
            targetLabel: null,
          };
          dragPosRef.current = { x: e.clientX, y: e.clientY };
          document.body.dataset.gfDrag = isCopy ? 'copy' : 'move';
          setDragState({
            paths: pending.paths,
            primaryEntry: pending.entry,
            label: pending.label,
            isCopy,
            targetLabel: null,
            phase: 'dragging',
          });
          setDragAnnouncement(`Dragging ${pending.label}`);
        }
        return;
      }

      const active = dragActiveRef.current;
      if (!active) return;

      // Hand off to native OS OLE drag-out when the pointer leaves the window bounds.
      if (
        !dragOutActiveRef.current &&
        (e.clientX <= 4 ||
          e.clientY <= 4 ||
          e.clientX >= window.innerWidth - 4 ||
          e.clientY >= window.innerHeight - 4)
      ) {
        dragOutActiveRef.current = true;
        const paths = [...active.paths];
        clearDropHover();
        delete document.body.dataset.gfDrag;
        dragActiveRef.current = null;
        dragPendingRef.current = null;
        setDragState(null);
        api
          .startExternalDrag(paths)
          .then((outcome) => {
            if (outcome === 'moved') refreshSide();
          })
          .catch(() => {})
          .finally(() => {
            dragOutActiveRef.current = false;
          });
        return;
      }

      // 1:1 direct manipulation on compositor thread — zero React re-render per frame.
      positionGhost(e.clientX, e.clientY);
      updateDropTarget(e.clientX, e.clientY);

      const isCopy = e.ctrlKey || e.metaKey;
      if (isCopy !== active.isCopy) {
        active.isCopy = isCopy;
        document.body.dataset.gfDrag = isCopy ? 'copy' : 'move';
        setDragState((prev) => (prev ? { ...prev, isCopy } : prev));
      }
    };

    const onUp = (e: PointerEvent) => {
      const active = dragActiveRef.current;
      dragPendingRef.current = null;
      if (!active) return;

      const dropEl = dragHoverElRef.current;
      const destDir = active.targetDir;
      const isCopy = e.ctrlKey || e.metaKey;

      if (destDir) {
        clearDropHover();
        delete document.body.dataset.gfDrag;
        dragActiveRef.current = null;

        // Subtle landing pulse on the destination element.
        if (dropEl) {
          dropEl.classList.remove('gf-drop-pulse');
          void dropEl.offsetWidth;
          dropEl.classList.add('gf-drop-pulse');
          window.setTimeout(() => dropEl.classList.remove('gf-drop-pulse'), 320);
        }

        const reduced =
          prefs.reducedMotion || window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        if (reduced) {
          setDragState(null);
        } else {
          const rect = dropEl?.getBoundingClientRect();
          const tx = rect ? rect.left + Math.min(rect.width * 0.5, 80) : e.clientX;
          const ty = rect ? rect.top + rect.height * 0.5 : e.clientY;
          setDragState((prev) => (prev ? { ...prev, phase: 'docking' } : null));
          window.requestAnimationFrame(() => {
            const el = dragGhostRef.current;
            if (el) {
              el.style.transition =
                'transform 160ms cubic-bezier(0.32, 0, 0.67, 0), opacity 140ms cubic-bezier(0.32, 0, 0.67, 0)';
              el.style.transform = `translate3d(${Math.round(tx - 20)}px, ${Math.round(ty - 18)}px, 0) scale(0.84)`;
              el.style.opacity = '0';
            }
          });
          if (dragFinishTimerRef.current) window.clearTimeout(dragFinishTimerRef.current);
          dragFinishTimerRef.current = window.setTimeout(() => setDragState(null), 170);
        }

        setDragAnnouncement(
          `${isCopy ? 'Copied' : 'Moved'} ${active.label} to ${active.targetLabel ?? 'folder'}`
        );
        performDropTransfer(active.paths, destDir, isCopy);
      } else {
        cancelActiveDrag();
      }
    };

    const onModKey = (e: KeyboardEvent) => {
      const active = dragActiveRef.current;
      if (!active) return;
      const isCopy = e.ctrlKey || e.metaKey;
      if (isCopy !== active.isCopy) {
        active.isCopy = isCopy;
        document.body.dataset.gfDrag = isCopy ? 'copy' : 'move';
        setDragState((prev) => (prev ? { ...prev, isCopy } : prev));
      }
    };

    window.addEventListener('pointermove', onMove, { passive: true });
    window.addEventListener('pointerup', onUp);
    window.addEventListener('keydown', onModKey);
    window.addEventListener('keyup', onModKey);
    return () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('keydown', onModKey);
      window.removeEventListener('keyup', onModKey);
      clearDropHover();
      delete document.body.dataset.gfDrag;
    };
  }, [performDropTransfer, positionGhost, clearDropHover, cancelActiveDrag, prefs.reducedMotion]);

  // External OS drag-and-drop (dragging files/folders from Windows Explorer into GlideFiles).
  useEffect(() => {
    let unlisten: (() => void) | null = null;
    appWindow
      .onDragDropEvent((event) => {
        if (event.payload.type === 'enter' || event.payload.type === 'over') {
          setOsDropHover(true);
        } else if (event.payload.type === 'leave') {
          setOsDropHover(false);
        } else if (event.payload.type === 'drop') {
          setOsDropHover(false);
          const paths = event.payload.paths;
          if (!paths || paths.length === 0) return;
          if (!curTab || curTab.archiveInner !== null) {
            showToast('Cannot drop files into a read-only archive', true);
            return;
          }
          performDropTransfer(paths, curTab.path, true);
        }
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});
    return () => {
      if (unlisten) unlisten();
    };
  }, [appWindow, curTab, performDropTransfer, showToast]);

  const toggleFileTag = useCallback(
    (path: string, tagId: string) => {
      const next = { ...prefs.fileTags };
      if (next[path] === tagId) delete next[path];
      else next[path] = tagId;
      updatePrefs({ ...prefs, fileTags: next });
    },
    [prefs, updatePrefs]
  );

  const copyOrMoveOther = useCallback(
    (isMove: boolean) => {
      if (!config.dual_pane || !curTab) return;
      const otherTab = currentSide === 'left' ? rightTabs[rightIdx] : leftTabs[leftIdx];
      if (!otherTab || otherTab.archiveInner !== null) {
        showToast('Target pane is read-only', true);
        return;
      }
      const srcs = Array.from(curTab.selectedPaths);
      if (srcs.length === 0) {
        showToast('Select items first');
        return;
      }
      api
        .copyOrMove(srcs, otherTab.path, isMove)
        .then((msg) => {
          showToast(msg);
          refreshSide('left');
          refreshSide('right');
        })
        .catch((e) => showToast(String(e), true));
    },
    [config.dual_pane, curTab, currentSide, leftTabs, leftIdx, rightTabs, rightIdx, refreshSide, showToast]
  );

  // Global keyboard shortcuts
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const typing = target?.tagName === 'INPUT' || target?.tagName === 'TEXTAREA';
      const ctrl = e.ctrlKey || e.metaKey;

      if (ctrl && e.shiftKey && e.key.toLowerCase() === 'p') {
        e.preventDefault();
        setModal({ type: 'cmd' });
        return;
      }
      if (ctrl && e.key.toLowerCase() === 'b') {
        e.preventDefault();
        setSidebarOpen((v) => !v);
        return;
      }
      if (ctrl && e.key.toLowerCase() === 't') {
        e.preventDefault();
        newTab();
        return;
      }
      if (ctrl && e.key.toLowerCase() === 'w') {
        e.preventDefault();
        closeTab(curIdx);
        return;
      }
      if (ctrl && e.key.toLowerCase() === 'l') {
        e.preventDefault();
        if (curTab) {
          setAddressValue(curTab.path);
          setAddressEdit(true);
        }
        return;
      }
      if (ctrl && e.shiftKey && e.key.toLowerCase() === 'f') {
        e.preventDefault();
        setSearchScope('global');
        searchInputRef.current?.focus();
        searchInputRef.current?.select();
        return;
      }
      if (ctrl && e.shiftKey && e.key.toLowerCase() === 'n') {
        e.preventDefault();
        setModal({ type: 'mkdir' });
        return;
      }
      if (e.key === 'F3') {
        e.preventDefault();
        updateConfig({ ...config, dual_pane: !config.dual_pane });
        return;
      }
      if (e.key === 'F5') {
        e.preventDefault();
        if (config.dual_pane && curTab && curTab.selectedPaths.size > 0) copyOrMoveOther(false);
        else refreshSide();
        return;
      }
      if (e.key === 'F6' && config.dual_pane) {
        e.preventDefault();
        copyOrMoveOther(true);
        return;
      }
      if (e.key === 'Escape') {
        if (dragActiveRef.current) {
          cancelActiveDrag();
          return;
        }
        if (ctxMenu) setCtxMenu(null);
        else if (bgCtxMenu) setBgCtxMenu(null);
        else if (clipboardOpen) setClipboardOpen(false);
        else if (modal) setModal(null);
        else if (addressEdit) setAddressEdit(false);
        return;
      }
      if (typing || modal) return;

      if (e.key === 'F1') {
        e.preventDefault();
        setModal({ type: 'settings' });
      } else if (e.key === 'Tab' && config.dual_pane) {
        e.preventDefault();
        setActivePane((p) => (p === 'left' ? 'right' : 'left'));
      } else if (ctrl && e.shiftKey && e.key.toLowerCase() === 'v') {
        e.preventDefault();
        setClipboardOpen((v) => !v);
      } else if (ctrl && e.key.toLowerCase() === 'c' && curTab && curTab.selectedPaths.size > 0) {
        e.preventDefault();
        const paths = Array.from(curTab.selectedPaths);
        setClipboard({ paths, isCut: false });
        pushClipboardHistory(paths, false);
        api.setOsClipboardFiles(paths, false).catch(() => {});
        showToast(`Copied ${paths.length} item(s)`);
      } else if (ctrl && e.key.toLowerCase() === 'x' && curTab && curTab.selectedPaths.size > 0) {
        e.preventDefault();
        const paths = Array.from(curTab.selectedPaths);
        setClipboard({ paths, isCut: true });
        pushClipboardHistory(paths, true);
        api.setOsClipboardFiles(paths, true).catch(() => {});
        showToast(`Cut ${paths.length} item(s)`);
      } else if (ctrl && e.key.toLowerCase() === 'v' && curTab && curTab.archiveInner === null) {
        e.preventDefault();
        performPasteInto(curTab.path);
      } else if (ctrl && e.key.toLowerCase() === 'z') {
        e.preventDefault();
        performUndo();
      } else if (e.key === 'Backspace') {
        e.preventDefault();
        goUp();
      } else if (e.key === ' ' && curTab?.lastSelectedPath) {
        const entry = curVisible.find((x) => x.path === curTab.lastSelectedPath);
        if (entry) {
          e.preventDefault();
          fetchPreview(entry);
          setModal({ type: 'quicklook' });
        }
      } else if (e.key === 'F2' && curTab?.lastSelectedPath) {
        const entry = curVisible.find((x) => x.path === curTab.lastSelectedPath);
        if (entry && !entry.archive_root) setModal({ type: 'rename', entry });
      } else if (e.key === 'Delete' && curTab && curTab.selectedPaths.size > 0) {
        const paths = Array.from(curTab.selectedPaths);
        const permanent = e.shiftKey;
        if (config.confirm_delete || permanent) {
          setModal({ type: 'delete', paths, permanent });
        } else {
          api
            .deleteEntries(paths, false)
            .then((m) => {
              showToast(m);
              refreshSide();
            })
            .catch((err) => showToast(String(err), true));
        }
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [
    ctxMenu,
    modal,
    addressEdit,
    curTab,
    curIdx,
    curVisible,
    config,
    newTab,
    closeTab,
    updateConfig,
    copyOrMoveOther,
    refreshSide,
    performUndo,
    goUp,
    fetchPreview,
    showToast,
  ]);

  const pushClipboardHistory = useCallback((paths: string[], isCut: boolean) => {
    if (paths.length === 0) return;
    const key = paths.join('\0');
    setClipboardHistory((prev) => {
      const filtered = prev.filter((item) => item.paths.join('\0') !== key);
      const next: ClipboardHistoryEntry[] = [
        {
          id: `${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
          paths: [...paths],
          isCut,
          timestamp: Date.now(),
        },
        ...filtered,
      ].slice(0, 20);
      try {
        localStorage.setItem('glidefiles.clipboardHistory.v1', JSON.stringify(next));
      } catch {
        // ignore storage errors
      }
      return next;
    });
  }, []);

  const performPasteInto = useCallback(
    (destDir: string) => {
      api
        .getOsClipboardFiles()
        .then((osClip) => {
          if (osClip && osClip.paths.length > 0) {
            performDropTransfer(osClip.paths, destDir, !osClip.is_cut);
            if (osClip.is_cut) setClipboard(null);
          } else if (clipboard && clipboard.paths.length > 0) {
            performDropTransfer(clipboard.paths, destDir, !clipboard.isCut);
            if (clipboard.isCut) setClipboard(null);
          } else {
            showToast('Clipboard has no files to paste', true);
          }
        })
        .catch(() => {
          if (clipboard && clipboard.paths.length > 0) {
            performDropTransfer(clipboard.paths, destDir, !clipboard.isCut);
            if (clipboard.isCut) setClipboard(null);
          } else {
            showToast('Clipboard has no files to paste', true);
          }
        });
    },
    [clipboard, performDropTransfer, showToast]
  );

  // Close context menu / sort menu on outside click
  useEffect(() => {
    if (!ctxMenu && !bgCtxMenu && !sortMenuOpen) return;
    const close = () => {
      setCtxMenu(null);
      setBgCtxMenu(null);
      setSortMenuOpen(false);
    };
    window.addEventListener('mousedown', close);
    return () => window.removeEventListener('mousedown', close);
  }, [ctxMenu, bgCtxMenu, sortMenuOpen]);

  const commands: CommandEntry[] = useMemo(
    () => [
      { id: 'tab', group: 'Actions', label: 'New tab', icon: <Plus size={14} />, shortcut: 'Ctrl+T', run: newTab },
      { id: 'mkdir', group: 'Actions', label: 'New folder', icon: <FolderPlus size={14} />, shortcut: 'Ctrl+Shift+N', run: () => setModal({ type: 'mkdir' }) },
      { id: 'undo', group: 'Actions', label: 'Undo last action', icon: <Undo2 size={14} />, shortcut: 'Ctrl+Z', run: performUndo },
      { id: 'refresh', group: 'Actions', label: 'Refresh folder', icon: <RefreshCw size={14} />, shortcut: 'F5', run: () => refreshSide() },
      { id: 'sb', group: 'View', label: 'Toggle sidebar', icon: <PanelLeft size={14} />, shortcut: 'Ctrl+B', run: () => setSidebarOpen((v) => !v) },
      {
        id: 'dual',
        group: 'View',
        label: 'Toggle dual pane',
        icon: <Columns2 size={14} />,
        shortcut: 'F3',
        run: () => updateConfig({ ...config, dual_pane: !config.dual_pane }),
      },
      {
        id: 'prev',
        group: 'View',
        label: 'Toggle preview pane',
        icon: <PanelRight size={14} />,
        run: () => updateConfig({ ...config, show_preview_pane: !config.show_preview_pane }),
      },
      {
        id: 'grid',
        group: 'View',
        label: 'Switch to Grid view',
        icon: <LayoutGrid size={14} />,
        run: () => updateConfig({ ...config, view_mode: 'grid' }),
      },
      {
        id: 'list',
        group: 'View',
        label: 'Switch to List view',
        icon: <List size={14} />,
        run: () => updateConfig({ ...config, view_mode: 'list' }),
      },
      {
        id: 'sz-med',
        group: 'View',
        label: 'Icon size: Medium',
        icon: <LayoutGrid size={13} />,
        run: () => {
          updateConfig({ ...config, view_mode: 'grid' });
          updateIconSize('medium');
        },
      },
      {
        id: 'sz-lg',
        group: 'View',
        label: 'Icon size: Large',
        icon: <LayoutGrid size={15} />,
        run: () => {
          updateConfig({ ...config, view_mode: 'grid' });
          updateIconSize('large');
        },
      },
      {
        id: 'hidden',
        group: 'View',
        label: config.show_hidden ? 'Hide hidden items' : 'Show hidden items',
        icon: <Search size={14} />,
        run: () => updateConfig({ ...config, show_hidden: !config.show_hidden }),
      },
      ...THEMES.map((preset) => ({
        id: `t-${preset.id}`,
        group: 'Themes',
        label: preset.name,
        icon: <Settings size={14} />,
        run: () =>
          updateConfig({
            ...config,
            theme: preset.id,
            ...(prefs.pairThemeAccent ? { accent_rgb: hexToRgb(preset.accent) } : {}),
          }),
      })),
    ],
    [config, prefs.pairThemeAccent, newTab, updateConfig, updateIconSize, performUndo, refreshSide]
  );

  const selectedBytes = useMemo(() => {
    if (!curTab) return 0;
    return curVisible
      .filter((e) => curTab.selectedPaths.has(e.path) && e.kind !== 'dir')
      .reduce((acc, e) => acc + e.size, 0);
  }, [curTab, curVisible]);

  const selectedSummary = useMemo(() => {
    if (!curTab || curTab.selectedPaths.size === 0) return null;
    if (curTab.selectedPaths.size === 1) {
      const only = curVisible.find((e) => curTab.selectedPaths.has(e.path));
      if (only) {
        return only.kind === 'dir' ? only.name : `${only.name} (${formatBytes(only.size)})`;
      }
    }
    return `${curTab.selectedPaths.size} selected (${formatBytes(selectedBytes)})`;
  }, [curTab, curVisible, selectedBytes]);

  const breadcrumbs = useMemo(
    () => (curTab ? buildBreadcrumbs(curTab.path, curTab.archiveInner) : []),
    [curTab]
  );

  const hasSelection = (curTab?.selectedPaths.size ?? 0) > 0 && !isThisPc;
  const primarySelectedEntry = useMemo(() => {
    if (!curTab?.lastSelectedPath) return null;
    return curVisible.find((x) => x.path === curTab.lastSelectedPath) ?? null;
  }, [curTab?.lastSelectedPath, curVisible]);

  return (
    <div
      className="h-screen w-screen flex flex-col overflow-hidden"
      style={{
        background: 'var(--bg-window)',
        border: '1px solid var(--border-strong)',
      }}
    >
      {/* Unified frameless header: Row 1 (Tabs + integrated window controls) */}
      <header className="shrink-0 flex flex-col" style={{ background: 'var(--bg-toolbar)' }}>
        <div
          data-tauri-drag-region
          className="h-[38px] px-[10px] flex items-center gap-[6px]"
          onDoubleClick={(e) => {
            if ((e.target as HTMLElement).dataset.tauriDragRegion !== undefined) {
              appWindow.toggleMaximize();
            }
          }}
        >
          {/* Minimal geometric brand glyph */}
          <svg
            width="18"
            height="18"
            viewBox="0 0 18 18"
            fill="none"
            className="shrink-0 mr-[2px] pointer-events-none"
          >
            <rect
              x="2"
              y="5"
              width="10.5"
              height="9"
              rx="2"
              stroke="var(--accent)"
              strokeWidth="1.4"
              opacity="0.7"
            />
            <rect
              x="5.5"
              y="3"
              width="10.5"
              height="9"
              rx="2"
              fill="var(--accent-soft)"
              stroke="var(--accent)"
              strokeWidth="1.4"
            />
          </svg>

          {/* Tabs */}
          <div className="flex items-center gap-[4px] min-w-0 overflow-x-auto">
            {curTabs.map((t, i) => {
              const active = i === curIdx;
              const title = pathTitle(t.path, t.archiveInner);
              return (
                <div
                  key={t.id}
                  className="group relative h-[28px] max-w-[190px] min-w-[84px] flex items-center gap-[6px] pl-[12px] pr-[6px] rounded-[7px] cursor-pointer transition-colors"
                  style={{
                    background: active ? 'var(--bg-card)' : 'transparent',
                    border: active ? '1px solid var(--border)' : '1px solid transparent',
                    color: active ? 'var(--text-primary)' : 'var(--text-muted)',
                  }}
                  onClick={() => {
                    if (currentSide === 'left') setLeftIdx(i);
                    else setRightIdx(i);
                  }}
                >
                  {active && (
                    <span
                      className="absolute bottom-0 left-[10px] right-[10px] h-[2px] rounded-full"
                      style={{ background: 'var(--accent)' }}
                    />
                  )}
                  <span className="truncate text-[13px] flex-1">{title}</span>
                  {curTabs.length > 1 && (
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        closeTab(i);
                      }}
                      className="gf-focus w-[18px] h-[18px] rounded-[4px] flex items-center justify-center opacity-0 group-hover:opacity-100 cursor-pointer bg-transparent border-0"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      <X size={11} />
                    </button>
                  )}
                </div>
              );
            })}
            <button
              type="button"
              title="New tab (Ctrl+T)"
              onClick={newTab}
              className="gf-press gf-focus w-[26px] h-[26px] rounded-[6px] flex items-center justify-center cursor-pointer bg-transparent border-0 shrink-0"
              style={{ color: 'var(--text-secondary)' }}
            >
              <Plus size={14} />
            </button>
          </div>

          {/* Drag spacer */}
          <div data-tauri-drag-region className="flex-1 h-full min-w-[16px]" />

          {/* Integrated window controls */}
          <button
            type="button"
            title="Minimize"
            onClick={() => appWindow.minimize()}
            className="gf-focus w-[32px] h-[28px] rounded-[6px] flex items-center justify-center cursor-pointer bg-transparent border-0 transition-colors hover:bg-[var(--bg-hover)]"
            style={{ color: 'var(--text-secondary)' }}
          >
            <Minus size={13} />
          </button>
          <button
            type="button"
            title="Maximize / Restore"
            onClick={() => appWindow.toggleMaximize()}
            className="gf-focus w-[32px] h-[28px] rounded-[6px] flex items-center justify-center cursor-pointer bg-transparent border-0 transition-colors hover:bg-[var(--bg-hover)]"
            style={{ color: 'var(--text-secondary)' }}
          >
            <Square size={10.5} />
          </button>
          <button
            type="button"
            title="Close"
            onClick={() => appWindow.close()}
            className="gf-focus w-[32px] h-[28px] rounded-[6px] flex items-center justify-center cursor-pointer bg-transparent border-0 transition-colors hover:bg-[#c42b1c] hover:text-white"
            style={{ color: 'var(--text-secondary)' }}
          >
            <X size={13.5} />
          </button>
        </div>

        {/* Row 2: Navigation + Interactive Breadcrumbs + Search (Explorer-style clean row) */}
        <div
          className="h-[40px] px-[10px] pb-[6px] flex items-center gap-[6px]"
          style={{ borderBottom: '1px solid var(--border)' }}
        >
          <ToolbarIconBtn
            active={sidebarOpen}
            title="Toggle sidebar (Ctrl+B)"
            onClick={() => setSidebarOpen((v) => !v)}
          >
            <PanelLeft size={15} />
          </ToolbarIconBtn>

          <div className="w-px h-[18px]" style={{ background: 'var(--border)' }} />

          <ToolbarIconBtn
            disabled={!curTab || curTab.backStack.length === 0}
            title="Back"
            onClick={goBack}
          >
            <ArrowLeft size={15} />
          </ToolbarIconBtn>
          <ToolbarIconBtn
            disabled={!curTab || curTab.forwardStack.length === 0}
            title="Forward"
            onClick={goForward}
          >
            <ArrowRight size={15} />
          </ToolbarIconBtn>
          <ToolbarIconBtn title="Up one folder (Backspace)" onClick={goUp}>
            <ArrowUp size={15} />
          </ToolbarIconBtn>
          <ToolbarIconBtn title="Refresh (F5)" onClick={() => refreshSide()}>
            <RefreshCw size={14} />
          </ToolbarIconBtn>

          {/* Breadcrumb / editable address bar */}
          <div
            className="flex-1 min-w-[140px] h-[28px] px-[9px] rounded-[7px] flex items-center gap-[3px] overflow-hidden cursor-text"
            style={{
              background: 'var(--bg-card)',
              border: addressEdit ? '1px solid var(--accent)' : '1px solid var(--border)',
            }}
            onClick={() => {
              if (!addressEdit && curTab) {
                setAddressValue(curTab.path);
                setAddressEdit(true);
              }
            }}
          >
            {isThisPc ? (
              <div className="flex items-center gap-[7px] text-[13px]" style={{ color: 'var(--text-primary)' }}>
                <Monitor size={14} style={{ color: 'var(--text-muted)' }} />
                <span>This PC</span>
              </div>
            ) : addressEdit ? (
              <input
                autoFocus
                value={addressValue}
                onFocus={(e) => e.currentTarget.select()}
                onChange={(e) => setAddressValue(e.target.value)}
                onBlur={() => setAddressEdit(false)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    const target = addressValue.trim();
                    if (target) navigate(target, null);
                    setAddressEdit(false);
                  }
                }}
                className="w-full h-full bg-transparent border-0 outline-none text-[13px]"
                style={{ color: 'var(--text-primary)' }}
              />
            ) : (
              <>
                <Folder size={13.5} className="shrink-0 mr-[3px]" style={{ color: 'var(--text-muted)' }} />
                {breadcrumbs.map((seg, i) => {
                  const isLast = i === breadcrumbs.length - 1;
                  return (
                    <div key={`${seg.path}-${seg.archiveInner ?? ''}-${i}`} className="flex items-center gap-[2px] shrink-0">
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          if (!isLast) navigate(seg.path, seg.archiveInner);
                        }}
                        className="gf-focus px-[6px] h-[22px] rounded-[5px] text-[13px] bg-transparent border-0 cursor-pointer hover:bg-[var(--bg-raised)]"
                        style={{ color: isLast ? 'var(--text-primary)' : 'var(--text-secondary)' }}
                      >
                        {seg.label}
                      </button>
                      {!isLast && <ChevronRight size={12} style={{ color: 'var(--text-muted)' }} />}
                    </div>
                  );
                })}
              </>
            )}
          </div>

          {/* Search input (fluid width for narrow split windows) */}
          <div
            className="shrink-0 h-[28px] pl-[9px] pr-[4px] rounded-[7px] flex items-center gap-[6px]"
            style={{
              width: 'clamp(190px, 24vw, 310px)',
              background: 'var(--bg-card)',
              border:
                searchScope === 'global' || isThisPc
                  ? '1px solid color-mix(in srgb, var(--accent) 55%, var(--border))'
                  : '1px solid var(--border)',
            }}
          >
            <Search size={13.5} style={{ color: 'var(--text-muted)' }} className="shrink-0" />
            <input
              ref={searchInputRef}
              value={curTab?.filterText ?? ''}
              placeholder={
                isThisPc || searchScope === 'global'
                  ? 'Search all drives (Enter)'
                  : `Search ${pathTitle(curTab?.path ?? '', curTab?.archiveInner ?? null)} (Enter = deep)`
              }
              onChange={(e) => {
                const v = e.target.value;
                if (!v.trim()) {
                  activeSearchRef.current = null;
                  api.cancelSearch().catch(() => {});
                  patchActiveTab((t) => ({
                    ...t,
                    filterText: v,
                    searchActive: false,
                    searchScope: 'folder',
                    searchResults: [],
                    isSearching: false,
                  }));
                  return;
                }
                patchActiveTab((t) => ({
                  ...t,
                  filterText: v,
                }));
              }}
              onKeyDown={(e) => {
                if (e.key === 'Enter') triggerDeepSearch();
              }}
              className="flex-1 min-w-0 bg-transparent border-0 outline-none text-[12px]"
              style={{ color: 'var(--text-primary)' }}
            />
            {(curTab?.filterText || curTab?.searchActive) && (
              <button
                type="button"
                title="Clear search"
                onClick={() => {
                  activeSearchRef.current = null;
                  api.cancelSearch().catch(() => {});
                  patchActiveTab((t) => ({
                    ...t,
                    filterText: '',
                    searchActive: false,
                    searchScope: 'folder',
                    searchResults: [],
                    isSearching: false,
                  }));
                }}
                className="w-[18px] h-[18px] rounded-[4px] flex items-center justify-center cursor-pointer bg-transparent border-0 shrink-0"
                style={{ color: 'var(--text-muted)' }}
              >
                <X size={12} />
              </button>
            )}
            <button
              type="button"
              title={
                searchScope === 'global'
                  ? 'Global search ON — searching all drives (Ctrl+Shift+F)'
                  : 'Search all drives (Ctrl+Shift+F)'
              }
              onClick={() => {
                const next = searchScope === 'global' ? 'folder' : 'global';
                setSearchScope(next);
                if (next === 'global' && curTab?.filterText.trim()) {
                  triggerGlobalSearch();
                } else {
                  searchInputRef.current?.focus();
                }
              }}
              className="gf-press gf-focus w-[20px] h-[20px] rounded-[5px] flex items-center justify-center cursor-pointer border-0 shrink-0"
              style={{
                background:
                  searchScope === 'global' || isThisPc ? 'var(--accent-soft)' : 'transparent',
                color:
                  searchScope === 'global' || isThisPc ? 'var(--accent)' : 'var(--text-muted)',
              }}
            >
              <Globe size={12.5} />
            </button>
          </div>
        </div>

        {/* Row 3: Clean 2-zone Command Bar (Left: File actions · Right: View & App controls) */}
        <div
          className="h-[40px] px-[10px] flex items-center justify-between gap-[8px]"
          style={{
            background: 'var(--bg-toolbar)',
            borderBottom: '1px solid var(--border)',
          }}
        >
          {/* Left Zone: Creation + contextual item actions */}
          <div className="flex items-center gap-[4px] min-w-0">
            <button
              type="button"
              disabled={isThisPc}
              title="New folder (Ctrl+Shift+N)"
              onClick={() => setModal({ type: 'mkdir' })}
              className="gf-press gf-focus h-[28px] px-[11px] rounded-[7px] flex items-center gap-[6px] text-[13px] font-medium cursor-pointer shrink-0 disabled:opacity-40 hover:bg-[var(--bg-raised)]"
              style={{
                background: 'var(--bg-card)',
                border: '1px solid var(--border)',
                color: 'var(--text-primary)',
              }}
            >
              <FolderPlus size={14} style={{ color: 'var(--accent)' }} />
              <span>New folder</span>
            </button>

            <div className="w-px h-[18px] mx-[4px]" style={{ background: 'var(--border)' }} />

            <ToolbarIconBtn
              disabled={!primarySelectedEntry && (isThisPc || !curTab)}
              title={(() => {
                const target =
                  primarySelectedEntry?.kind === 'dir' ? primarySelectedEntry.path : curTab?.path;
                const pinned = target
                  ? config.bookmarks.some((b) => b.toLowerCase() === target.toLowerCase())
                  : false;
                return pinned ? 'Unpin folder' : 'Pin folder to sidebar';
              })()}
              active={(() => {
                const target =
                  primarySelectedEntry?.kind === 'dir' ? primarySelectedEntry.path : curTab?.path;
                return target
                  ? config.bookmarks.some((b) => b.toLowerCase() === target.toLowerCase())
                  : false;
              })()}
              onClick={() => {
                const target =
                  primarySelectedEntry?.kind === 'dir' ? primarySelectedEntry.path : curTab?.path;
                if (target) togglePin(target);
              }}
            >
              {(() => {
                const target =
                  primarySelectedEntry?.kind === 'dir' ? primarySelectedEntry.path : curTab?.path;
                const pinned = target
                  ? config.bookmarks.some((b) => b.toLowerCase() === target.toLowerCase())
                  : false;
                return pinned ? <PinOff size={14} /> : <Pin size={14} />;
              })()}
            </ToolbarIconBtn>
            <ToolbarIconBtn
              disabled={!primarySelectedEntry || Boolean(primarySelectedEntry.archive_root)}
              title="Rename (F2)"
              onClick={() => {
                if (primarySelectedEntry) setModal({ type: 'rename', entry: primarySelectedEntry });
              }}
            >
              <Pencil size={14} />
            </ToolbarIconBtn>
            <ToolbarIconBtn
              disabled={!primarySelectedEntry}
              title="Copy path"
              onClick={() => {
                if (primarySelectedEntry) {
                  navigator.clipboard.writeText(primarySelectedEntry.path).catch(() => {});
                  showToast('Path copied');
                }
              }}
            >
              <Copy size={14} />
            </ToolbarIconBtn>
            <button
              type="button"
              disabled={!hasSelection || Boolean(primarySelectedEntry?.archive_root)}
              title="Move to Trash (Delete)"
              onClick={() => {
                if (!curTab) return;
                const paths = Array.from(curTab.selectedPaths);
                if (config.confirm_delete) {
                  setModal({ type: 'delete', paths, permanent: false });
                } else {
                  api
                    .deleteEntries(paths, false)
                    .then((m) => {
                      showToast(m);
                      refreshSide();
                    })
                    .catch((e) => showToast(String(e), true));
                }
              }}
              className="gf-press gf-focus w-[28px] h-[28px] rounded-[6px] flex items-center justify-center cursor-pointer border-0 shrink-0 disabled:opacity-35 disabled:cursor-default hover:bg-[var(--bg-hover)] hover:text-[var(--danger)]"
              style={{ background: 'transparent', color: 'var(--text-secondary)' }}
            >
              <Trash2 size={14} />
            </button>
          </div>

          {/* Right Zone: Sort, View mode, Icon size, Panes, Utilities */}
          <div className="flex items-center gap-[5px] shrink-0">
            <div className="relative" onMouseDown={(e) => e.stopPropagation()}>
              <button
                type="button"
                aria-expanded={sortMenuOpen}
                aria-haspopup="menu"
                onClick={() => setSortMenuOpen((v) => !v)}
                className="gf-press gf-focus h-[26px] px-[9px] rounded-[6px] flex items-center gap-[5px] text-[12px] cursor-pointer border-0 hover:bg-[var(--bg-hover)]"
                style={{
                  background: sortMenuOpen ? 'var(--bg-raised)' : 'transparent',
                  color: 'var(--text-secondary)',
                }}
              >
                <ArrowUpDown size={13} />
                <span>Sort</span>
                <ChevronDown size={12} />
              </button>
              {sortMenuOpen && (
                <div
                  role="menu"
                  className="gf-popover-enter absolute right-0 top-[31px] z-40 w-[164px] p-[4px] rounded-[9px] flex flex-col gap-[2px]"
                  style={{
                    background: 'var(--bg-card)',
                    border: '1px solid var(--border-strong)',
                    boxShadow: 'var(--shadow-float)',
                  }}
                >
                  {(['name', 'modified', 'type', 'size'] as SortColumn[]).map((col) => {
                    const active = curTab?.sortCol === col;
                    const label =
                      col === 'modified' ? 'Date modified' : col[0].toUpperCase() + col.slice(1);
                    return (
                      <button
                        key={col}
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          handleSort(currentSide, col);
                          setSortMenuOpen(false);
                        }}
                        className="gf-focus w-full h-[28px] px-[10px] rounded-[5px] flex items-center justify-between text-[13px] cursor-pointer bg-transparent border-0 hover:bg-[var(--bg-hover)]"
                        style={{ color: active ? 'var(--text-primary)' : 'var(--text-secondary)' }}
                      >
                        <span>{label}</span>
                        {active && (
                          <span className="font-mono-num text-[12px]" style={{ color: 'var(--accent)' }}>
                            {curTab?.sortDir === 'asc' ? '↑' : '↓'}
                          </span>
                        )}
                      </button>
                    );
                  })}
                </div>
              )}
            </div>

            <div className="w-px h-[18px] mx-[2px]" style={{ background: 'var(--border)' }} />

            <div
              className="h-[26px] p-[2px] rounded-[6px] flex items-center shrink-0"
              style={{ background: 'var(--bg-card)' }}
            >
              <button
                type="button"
                onClick={() => updateConfig({ ...config, view_mode: 'grid' })}
                className="gf-press gf-focus h-full px-[8px] rounded-[4px] flex items-center gap-[5px] text-[12px] cursor-pointer border-0"
                style={{
                  background: config.view_mode === 'grid' ? 'var(--bg-raised)' : 'transparent',
                  color: config.view_mode === 'grid' ? 'var(--text-primary)' : 'var(--text-secondary)',
                }}
              >
                <LayoutGrid size={13} />
                <span>Grid</span>
              </button>
              <button
                type="button"
                onClick={() => updateConfig({ ...config, view_mode: 'list' })}
                className="gf-press gf-focus h-full px-[8px] rounded-[4px] flex items-center gap-[5px] text-[12px] cursor-pointer border-0"
                style={{
                  background: config.view_mode === 'list' ? 'var(--bg-raised)' : 'transparent',
                  color: config.view_mode === 'list' ? 'var(--text-primary)' : 'var(--text-secondary)',
                }}
              >
                <List size={13} />
                <span>List</span>
              </button>
            </div>

            {config.view_mode === 'grid' && (
              <div
                className="h-[26px] p-[2px] rounded-[6px] flex items-center shrink-0"
                style={{ background: 'var(--bg-card)' }}
                title="Grid icon size"
              >
                {(['medium', 'large'] as const).map((sz) => {
                  const active = iconSize === sz;
                  return (
                    <button
                      key={sz}
                      type="button"
                      onClick={() => updateIconSize(sz)}
                      className="gf-press gf-focus h-full px-[7px] rounded-[4px] text-[12px] cursor-pointer border-0"
                      style={{
                        background: active ? 'var(--bg-raised)' : 'transparent',
                        color: active ? 'var(--text-primary)' : 'var(--text-secondary)',
                      }}
                    >
                      {sz === 'medium' ? 'M' : 'L'}
                    </button>
                  );
                })}
              </div>
            )}

            <div className="w-px h-[18px] mx-[2px]" style={{ background: 'var(--border)' }} />

            <button
              type="button"
              title="Toggle dual pane (F3)"
              onClick={() => updateConfig({ ...config, dual_pane: !config.dual_pane })}
              className="gf-press gf-focus h-[26px] px-[8px] rounded-[6px] flex items-center gap-[5px] text-[12px] cursor-pointer border-0 hover:bg-[var(--bg-hover)]"
              style={{
                background: config.dual_pane ? 'var(--accent-soft)' : 'transparent',
                color: config.dual_pane ? 'var(--accent)' : 'var(--text-secondary)',
              }}
            >
              <Columns2 size={14} />
              <span className="hidden lg:inline">Dual</span>
            </button>

            <button
              type="button"
              title="Toggle preview pane"
              onClick={() => updateConfig({ ...config, show_preview_pane: !config.show_preview_pane })}
              className="gf-press gf-focus h-[26px] px-[8px] rounded-[6px] flex items-center gap-[5px] text-[12px] cursor-pointer border-0 hover:bg-[var(--bg-hover)]"
              style={{
                background: config.show_preview_pane ? 'var(--accent-soft)' : 'transparent',
                color: config.show_preview_pane ? 'var(--accent)' : 'var(--text-secondary)',
              }}
            >
              <PanelRight size={14} />
              <span className="hidden lg:inline">Preview</span>
            </button>

            <div className="w-px h-[18px] mx-[2px]" style={{ background: 'var(--border)' }} />

            <ToolbarIconBtn
              active={modal?.type === 'cmd'}
              title="Command palette (Ctrl+Shift+P)"
              onClick={() => setModal({ type: 'cmd' })}
            >
              <Terminal size={14} />
            </ToolbarIconBtn>
            <ToolbarIconBtn
              active={modal?.type === 'settings'}
              title="Appearance & settings"
              onClick={() => setModal({ type: 'settings' })}
            >
              <Settings size={14} />
            </ToolbarIconBtn>
          </div>
        </div>
      </header>

      {/* Main body: Sidebar + File Panes + Optional Preview */}
      <div className="flex-1 min-h-0 flex overflow-hidden">
        {sidebarOpen && (
          <Sidebar
            quickAccess={quickAccess}
            bookmarks={config.bookmarks}
            recentItems={recentItems}
            drives={drives}
            currentPath={curTab?.path ?? ''}
            isThisPc={isThisPc}
            showHidden={config.show_hidden}
            showQuickAccess={prefs.showQuickAccess}
            showPinned={prefs.showPinned}
            showRecent={prefs.showRecent}
            showDrives={prefs.showDrives}
            sizeUnits={prefs.sizeUnits}
            width={prefs.sidebarWidth}
            compact={prefs.sidebarCompact}
            onResizeWidth={(w) => updatePrefs({ ...prefs, sidebarWidth: w })}
            isDragging={Boolean(dragState && dragState.phase === 'dragging')}
            onSelectThisPc={() => setIsThisPc(true)}
            onNavigate={(p) => navigate(p, null)}
            onOpenRecent={(item) => {
              if (item.kind === 'dir') {
                navigate(item.path, null);
              } else {
                api.openEntry(item.path).catch((e) => showToast(`Couldn't open file: ${e}`, true));
              }
            }}
            onRemoveRecent={(path) => {
              setRecentItems((prev) => {
                const next = prev.filter((x) => x.path.toLowerCase() !== path.toLowerCase());
                try {
                  localStorage.setItem(RECENT_STORAGE_KEY, JSON.stringify(next));
                } catch {
                  // ignore
                }
                return next;
              });
            }}
            onClearRecent={() => {
              setRecentItems([]);
              try {
                localStorage.removeItem(RECENT_STORAGE_KEY);
              } catch {
                // ignore
              }
            }}
            onUnpin={(bm) =>
              updateConfig({ ...config, bookmarks: config.bookmarks.filter((x) => x !== bm) })
            }
          />
        )}

        <main ref={mainPaneRef} className="flex-1 min-w-0 min-h-0 flex">
          {isThisPc ? (
            <ThisPcView drives={drives} onOpenDrive={(mp) => navigate(mp, null)} />
          ) : config.dual_pane ? (
            <>
              <div
                className="flex-1 min-w-0 min-h-0"
                data-drop-dir={dragState?.phase === 'dragging' && leftTabs[leftIdx]?.archiveInner === null ? leftTabs[leftIdx].path : undefined}
                data-drop-label={leftTabs[leftIdx] ? pathTitle(leftTabs[leftIdx].path, null) : undefined}
                style={{
                  borderRight: '1px solid var(--border)',
                  boxShadow: activePane === 'left' ? 'inset 0 2px 0 var(--accent)' : 'none',
                }}
                onMouseDown={() => setActivePane('left')}
              >
                <FilePaneView
                  entries={visibleEntries(leftTabs[leftIdx])}
                  viewMode={config.view_mode}
                  iconSize={iconSize}
                  folderStyle={effectiveFolderStyle}
                  rowHeight={prefs.rowHeight}
                  zebraRows={prefs.zebraRows}
                  showExtensions={prefs.showExtensions}
                  singleClickOpen={prefs.singleClickOpen}
                  dateFormat={prefs.dateFormat}
                  sizeUnits={prefs.sizeUnits}
                  selectionStyle={prefs.selectionStyle}
                  gridLabelLines={prefs.gridLabelLines}
                  gridGap={prefs.gridGap}
                  tags={prefs.customTags}
                  fileTags={prefs.fileTags}
                  draggingPaths={dragState?.phase === 'dragging' ? dragState.paths : []}
                  onStartDrag={(ev, entry) => startEntryDrag(ev, entry, 'left')}
                  selectedPaths={leftTabs[leftIdx]?.selectedPaths ?? new Set()}
                  lastSelectedPath={leftTabs[leftIdx]?.lastSelectedPath ?? null}
                  sortCol={leftTabs[leftIdx]?.sortCol ?? 'name'}
                  sortDir={leftTabs[leftIdx]?.sortDir ?? 'asc'}
                  isLoading={leftTabs[leftIdx]?.isLoading ?? false}
                  isSearching={leftTabs[leftIdx]?.isSearching ?? false}
                  error={leftTabs[leftIdx]?.error ?? null}
                  currentPath={leftTabs[leftIdx]?.path}
                  canGoBack={(leftTabs[leftIdx]?.backStack.length ?? 0) > 0}
                  isGlobalSearch={leftTabs[leftIdx]?.searchScope === 'global'}
                  hasFilter={Boolean(leftTabs[leftIdx]?.filterText.trim())}
                  archiveInner={leftTabs[leftIdx]?.archiveInner ?? null}
                  onExitArchive={() => goUp()}
                  onGoBack={goBack}
                  onOpenParent={(p) => navigate(p, null, 'left')}
                  onRetry={() => refreshSide('left')}
                  onGoHome={goHome}
                  onSearchGlobal={(q) => triggerGlobalSearch(q)}
                  onSort={(c) => handleSort('left', c)}
                  onSelect={(e, ctrl, shift) => handleSelect('left', e, ctrl, shift)}
                  onOpen={(e) => openEntry(e, 'left')}
                  onContextMenu={(ev, entry) => {
                    setBgCtxMenu(null);
                    setCtxMenu({ x: ev.clientX, y: ev.clientY, entry, pane: 'left' });
                  }}
                  onBgContextMenu={(ev) => {
                    setCtxMenu(null);
                    setActivePane('left');
                    setBgCtxMenu({ x: ev.clientX, y: ev.clientY, pane: 'left' });
                  }}
                  onClearSelection={() =>
                    patchActiveTab((t) => ({ ...t, selectedPaths: new Set() }), 'left')
                  }
                />
              </div>
              <div
                className="flex-1 min-w-0 min-h-0"
                data-drop-dir={dragState?.phase === 'dragging' && rightTabs[rightIdx]?.archiveInner === null ? rightTabs[rightIdx].path : undefined}
                data-drop-label={rightTabs[rightIdx] ? pathTitle(rightTabs[rightIdx].path, null) : undefined}
                style={{
                  boxShadow: activePane === 'right' ? 'inset 0 2px 0 var(--accent)' : 'none',
                }}
                onMouseDown={() => setActivePane('right')}
              >
                <FilePaneView
                  entries={visibleEntries(rightTabs[rightIdx])}
                  viewMode={config.view_mode}
                  iconSize={iconSize}
                  folderStyle={effectiveFolderStyle}
                  rowHeight={prefs.rowHeight}
                  zebraRows={prefs.zebraRows}
                  showExtensions={prefs.showExtensions}
                  singleClickOpen={prefs.singleClickOpen}
                  dateFormat={prefs.dateFormat}
                  sizeUnits={prefs.sizeUnits}
                  selectionStyle={prefs.selectionStyle}
                  gridLabelLines={prefs.gridLabelLines}
                  gridGap={prefs.gridGap}
                  tags={prefs.customTags}
                  fileTags={prefs.fileTags}
                  draggingPaths={dragState?.phase === 'dragging' ? dragState.paths : []}
                  onStartDrag={(ev, entry) => startEntryDrag(ev, entry, 'right')}
                  selectedPaths={rightTabs[rightIdx]?.selectedPaths ?? new Set()}
                  lastSelectedPath={rightTabs[rightIdx]?.lastSelectedPath ?? null}
                  sortCol={rightTabs[rightIdx]?.sortCol ?? 'name'}
                  sortDir={rightTabs[rightIdx]?.sortDir ?? 'asc'}
                  isLoading={rightTabs[rightIdx]?.isLoading ?? false}
                  isSearching={rightTabs[rightIdx]?.isSearching ?? false}
                  error={rightTabs[rightIdx]?.error ?? null}
                  currentPath={rightTabs[rightIdx]?.path}
                  canGoBack={(rightTabs[rightIdx]?.backStack.length ?? 0) > 0}
                  isGlobalSearch={rightTabs[rightIdx]?.searchScope === 'global'}
                  hasFilter={Boolean(rightTabs[rightIdx]?.filterText.trim())}
                  archiveInner={rightTabs[rightIdx]?.archiveInner ?? null}
                  onExitArchive={() => goUp()}
                  onGoBack={goBack}
                  onOpenParent={(p) => navigate(p, null, 'right')}
                  onRetry={() => refreshSide('right')}
                  onGoHome={goHome}
                  onSearchGlobal={(q) => triggerGlobalSearch(q)}
                  onSort={(c) => handleSort('right', c)}
                  onSelect={(e, ctrl, shift) => handleSelect('right', e, ctrl, shift)}
                  onOpen={(e) => openEntry(e, 'right')}
                  onContextMenu={(ev, entry) => {
                    setBgCtxMenu(null);
                    setCtxMenu({ x: ev.clientX, y: ev.clientY, entry, pane: 'right' });
                  }}
                  onBgContextMenu={(ev) => {
                    setCtxMenu(null);
                    setActivePane('right');
                    setBgCtxMenu({ x: ev.clientX, y: ev.clientY, pane: 'right' });
                  }}
                  onClearSelection={() =>
                    patchActiveTab((t) => ({ ...t, selectedPaths: new Set() }), 'right')
                  }
                />
              </div>
            </>
          ) : (
            <FilePaneView
              entries={curVisible}
              viewMode={config.view_mode}
              iconSize={iconSize}
              folderStyle={effectiveFolderStyle}
              rowHeight={prefs.rowHeight}
              zebraRows={prefs.zebraRows}
              showExtensions={prefs.showExtensions}
              singleClickOpen={prefs.singleClickOpen}
              dateFormat={prefs.dateFormat}
              sizeUnits={prefs.sizeUnits}
              selectionStyle={prefs.selectionStyle}
              gridLabelLines={prefs.gridLabelLines}
              gridGap={prefs.gridGap}
              tags={prefs.customTags}
              fileTags={prefs.fileTags}
              draggingPaths={dragState?.phase === 'dragging' ? dragState.paths : []}
              onStartDrag={(ev, entry) => startEntryDrag(ev, entry, 'left')}
              selectedPaths={curTab?.selectedPaths ?? new Set()}
              lastSelectedPath={curTab?.lastSelectedPath ?? null}
              sortCol={curTab?.sortCol ?? 'name'}
              sortDir={curTab?.sortDir ?? 'asc'}
              isLoading={curTab?.isLoading ?? false}
              isSearching={curTab?.isSearching ?? false}
              error={curTab?.error ?? null}
              currentPath={curTab?.path}
              canGoBack={(curTab?.backStack.length ?? 0) > 0}
              isGlobalSearch={curTab?.searchScope === 'global'}
              hasFilter={Boolean(curTab?.filterText.trim())}
              archiveInner={curTab?.archiveInner ?? null}
              onExitArchive={() => goUp()}
              onGoBack={goBack}
              onOpenParent={(p) => navigate(p, null)}
              onRetry={() => refreshSide()}
              onGoHome={goHome}
              onSearchGlobal={(q) => triggerGlobalSearch(q)}
              onSort={(c) => handleSort('left', c)}
              onSelect={(e, ctrl, shift) => handleSelect('left', e, ctrl, shift)}
              onOpen={(e) => openEntry(e, 'left')}
              onContextMenu={(ev, entry) => {
                setBgCtxMenu(null);
                setCtxMenu({ x: ev.clientX, y: ev.clientY, entry, pane: 'left' });
              }}
              onBgContextMenu={(ev) => {
                setCtxMenu(null);
                setActivePane('left');
                setBgCtxMenu({ x: ev.clientX, y: ev.clientY, pane: 'left' });
              }}
              onClearSelection={() =>
                patchActiveTab((t) => ({ ...t, selectedPaths: new Set() }), 'left')
              }
            />
          )}
        </main>

        {config.show_preview_pane && (
          <div className="w-[300px] shrink-0 h-full" style={{ borderLeft: '1px solid var(--border)' }}>
            <PreviewPane
              content={preview}
              onClose={() => updateConfig({ ...config, show_preview_pane: false })}
            />
          </div>
        )}
      </div>

      {/* Fixed 32px Status bar with comfortable vertical padding so text never clips */}
      {prefs.showStatusBar && (
        <footer
          className="h-[32px] px-[12px] pb-[2px] flex items-center justify-between shrink-0 text-[12px] leading-[16px]"
          style={{
            background: 'var(--bg-toolbar)',
            borderTop: '1px solid var(--border)',
            color: 'var(--text-secondary)',
          }}
        >
          <div className="flex items-center gap-[10px] font-mono-num min-w-0 truncate">
            <span>{curVisible.length} items</span>
            {selectedSummary && <span className="truncate">· {selectedSummary}</span>}
            {curTab?.elapsedMs !== null && curTab?.elapsedMs !== undefined && (
              <span>· {curTab.elapsedMs.toFixed(1)} ms</span>
            )}
            {curTab?.isSearching && <span style={{ color: 'var(--accent)' }}>Searching…</span>}
          </div>
          <div className="flex items-center gap-[8px] shrink-0">
            <button
              type="button"
              title="Clipboard history (Ctrl+Shift+V)"
              onClick={() => setClipboardOpen((v) => !v)}
              className="gf-focus h-[20px] px-[5px] rounded-[4px] flex items-center gap-[3px] bg-transparent border-0 cursor-pointer hover:bg-[var(--bg-hover)]"
              style={{ color: clipboardHistory.length > 0 ? 'var(--accent)' : 'var(--text-muted)' }}
            >
              <ClipboardPaste size={12.5} />
              {clipboardHistory.length > 0 && (
                <span className="font-mono-num text-[12px]">{clipboardHistory.length}</span>
              )}
            </button>
            <button
              type="button"
              title="Undo (Ctrl+Z)"
              onClick={performUndo}
              className="gf-focus w-[20px] h-[20px] rounded-[4px] flex items-center justify-center bg-transparent border-0 cursor-pointer hover:bg-[var(--bg-hover)]"
              style={{ color: 'var(--text-muted)' }}
            >
              <Undo2 size={12.5} />
            </button>
            <span className="whitespace-nowrap">{themeLabel(config.theme)}</span>
          </div>
        </footer>
      )}

      {/* Upgraded Context menu (Windows 11 style: distinct File vs Folder actions) */}
      {ctxMenu && (() => {
        const entry = ctxMenu.entry;
        const isDir = entry.kind === 'dir';
        const isArchive = entry.kind === 'archive';
        const isPinned = config.bookmarks.some(
          (b) => b.toLowerCase() === entry.path.toLowerCase()
        );
        const tab = ctxMenu.pane === 'left' ? leftTabs[leftIdx] : rightTabs[rightIdx];
        const selectionPaths =
          tab && tab.selectedPaths.has(entry.path) && tab.selectedPaths.size > 1
            ? Array.from(tab.selectedPaths)
            : [entry.path];

        const cm = prefs.contextMenu;
        const menuWidth = cm.compactWidth ? 248 : 288;
        const sc = (s: string) => (cm.showShortcuts ? s : undefined);
        const ql = (s: string) => (cm.showQuickBarLabels ? s : undefined);

        return (
          <SmartContextMenu
            x={ctxMenu.x}
            y={ctxMenu.y}
            width={menuWidth}
            boundsEl={mainPaneRef.current}
          >
            {/* Quick action icon+label bar */}
            {!entry.archive_root && (
              <div
                className="flex items-center justify-between gap-[2px] px-[2px] pb-[6px] mb-[2px]"
                style={{ borderBottom: '1px solid var(--border)' }}
              >
                <QuickIconBtn
                  title="Cut (Ctrl+X)"
                  label={ql('Cut')}
                  onClick={() => {
                    setClipboard({ paths: selectionPaths, isCut: true });
                    pushClipboardHistory(selectionPaths, true);
                    api.setOsClipboardFiles(selectionPaths, true).catch(() => {});
                    showToast(`Cut ${selectionPaths.length} item(s)`);
                    setCtxMenu(null);
                  }}
                >
                  <Scissors size={15} strokeWidth={1.6} />
                </QuickIconBtn>
                <QuickIconBtn
                  title="Copy (Ctrl+C)"
                  label={ql('Copy')}
                  onClick={() => {
                    setClipboard({ paths: selectionPaths, isCut: false });
                    pushClipboardHistory(selectionPaths, false);
                    api.setOsClipboardFiles(selectionPaths, false).catch(() => {});
                    showToast(`Copied ${selectionPaths.length} item(s)`);
                    setCtxMenu(null);
                  }}
                >
                  <Copy size={15} strokeWidth={1.6} />
                </QuickIconBtn>
                <QuickIconBtn
                  title="Rename (F2)"
                  label={ql('Rename')}
                  onClick={() => {
                    setModal({ type: 'rename', entry });
                    setCtxMenu(null);
                  }}
                >
                  <Pencil size={15} strokeWidth={1.6} />
                </QuickIconBtn>
                {isDir ? (
                  <QuickIconBtn
                    title={isPinned ? 'Unpin from sidebar' : 'Pin to sidebar'}
                    label={ql(isPinned ? 'Unpin' : 'Pin')}
                    onClick={() => {
                      togglePin(entry.path, entry.name);
                      setCtxMenu(null);
                    }}
                  >
                    {isPinned ? (
                      <PinOff size={15} strokeWidth={1.6} />
                    ) : (
                      <Pin size={15} strokeWidth={1.6} />
                    )}
                  </QuickIconBtn>
                ) : (
                  <QuickIconBtn
                    title="Copy path to share"
                    label={ql('Share')}
                    onClick={() => {
                      navigator.clipboard.writeText(entry.path).catch(() => {});
                      showToast('Copied path to share');
                      setCtxMenu(null);
                    }}
                  >
                    <Share2 size={15} strokeWidth={1.6} />
                  </QuickIconBtn>
                )}
                <QuickIconBtn
                  title="Delete (Del)"
                  label={ql('Delete')}
                  danger
                  onClick={() => {
                    if (config.confirm_delete) {
                      setModal({ type: 'delete', paths: selectionPaths, permanent: false });
                    } else {
                      api
                        .deleteEntries(selectionPaths, false)
                        .then((m) => {
                          showToast(m);
                          refreshSide();
                        })
                        .catch((e) => showToast(errMsg(e), true));
                    }
                    setCtxMenu(null);
                  }}
                >
                  <Trash2 size={15} strokeWidth={1.6} />
                </QuickIconBtn>
              </div>
            )}

            <MenuItem
              icon={<FolderOpen size={15} strokeWidth={1.6} />}
              label="Open"
              shortcut={sc('Enter')}
              onClick={() => {
                openEntry(entry, ctxMenu.pane);
                setCtxMenu(null);
              }}
            />

            {/* File-only actions */}
            {!isDir && !entry.archive_root && (
              <>
                {cm.showOpenWith && (
                  <MenuItem
                    icon={<ExternalLink size={15} strokeWidth={1.6} />}
                    label="Open with…"
                    onClick={() => {
                      api.openWithDialog(entry.path).catch((e) => showToast(String(e), true));
                      setCtxMenu(null);
                    }}
                  />
                )}
                {cm.showQuickLook && (
                  <MenuItem
                    icon={<Eye size={15} strokeWidth={1.6} />}
                    label="Quick Look"
                    shortcut={sc('Space')}
                    onClick={() => {
                      fetchPreview(entry);
                      setModal({ type: 'quicklook' });
                      setCtxMenu(null);
                    }}
                  />
                )}
              </>
            )}

            {/* Folder-only actions */}
            {isDir && !entry.archive_root && cm.showOpenInNewTab && (
              <MenuItem
                icon={<Plus size={15} strokeWidth={1.6} />}
                label="Open in new tab"
                onClick={() => {
                  const newTabState = makeTab(entry.path);
                  if (ctxMenu.pane === 'right') {
                    setRightTabs((prev) => {
                      const next = [...prev, newTabState];
                      setRightIdx(next.length - 1);
                      return next;
                    });
                  } else {
                    setLeftTabs((prev) => {
                      const next = [...prev, newTabState];
                      setLeftIdx(next.length - 1);
                      return next;
                    });
                  }
                  setCtxMenu(null);
                }}
              />
            )}

            {!entry.archive_root && (
              <>
                <div className="my-[4px] mx-[4px] h-px" style={{ background: 'var(--border)' }} />

                {cm.showArchives && isArchive && (
                  <MenuItem
                    icon={<FileArchive size={15} strokeWidth={1.6} />}
                    label="Extract here"
                    onClick={() => {
                      api
                        .extractZip(entry.path)
                        .then((m) => {
                          showToast(m);
                          refreshSide();
                        })
                        .catch((e) => showToast(String(e), true));
                      setCtxMenu(null);
                    }}
                  />
                )}
                {cm.showArchives && !entry.archive_inner && (
                  <MenuItem
                    icon={<FileArchive size={15} strokeWidth={1.6} />}
                    label="Compress to ZIP"
                    onClick={() => {
                      api
                        .compressToZip(selectionPaths)
                        .then((m) => {
                          showToast(m);
                          refreshSide();
                        })
                        .catch((e) => showToast(String(e), true));
                      setCtxMenu(null);
                    }}
                  />
                )}
                <MenuItem
                  icon={<Copy size={15} strokeWidth={1.6} />}
                  label="Copy as path"
                  shortcut={sc('Ctrl+Shift+C')}
                  onClick={() => {
                    navigator.clipboard.writeText(entry.path).catch(() => {});
                    showToast('Path copied');
                    setCtxMenu(null);
                  }}
                />
                {cm.showChecksums && !isDir && !entry.archive_inner && (
                  <MenuItem
                    icon={<Hash size={15} strokeWidth={1.6} />}
                    label="Copy SHA-256"
                    onClick={() => {
                      const targetPath = entry.path;
                      setCtxMenu(null);
                      showToast('Computing SHA-256…');
                      api
                        .computeSha256(targetPath)
                        .then((hash) => {
                          navigator.clipboard?.writeText(hash).catch(() => {});
                          showToast(`SHA-256 copied: ${hash.slice(0, 12)}…`);
                        })
                        .catch((e) => showToast(String(e), true));
                    }}
                  />
                )}
                {cm.showFolderSize && isDir && (
                  <MenuItem
                    icon={<Info size={15} strokeWidth={1.6} />}
                    label="Calculate folder size"
                    onClick={() => {
                      const p = entry.path;
                      showToast('Calculating folder size…');
                      api
                        .calculateFolderSize(p)
                        .then((summary) => showToast(summary))
                        .catch((e) => showToast(String(e), true));
                      setCtxMenu(null);
                    }}
                  />
                )}
                {curTab && curTab.selectedPaths.size > 1 && (
                  <MenuItem
                    icon={<Pencil size={15} strokeWidth={1.6} />}
                    label={`Bulk rename (${curTab.selectedPaths.size})`}
                    onClick={() => {
                      const selected = curVisible.filter(
                        (x) => curTab.selectedPaths.has(x.path) && !x.archive_root
                      );
                      if (selected.length > 0) setModal({ type: 'bulkrename', entries: selected });
                      setCtxMenu(null);
                    }}
                  />
                )}

                {cm.showTags && (
                  <div
                    className="flex items-center justify-between px-[8px] h-[30px]"
                    title="Label tag"
                  >
                    <span className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                      Tag
                    </span>
                    <div className="flex items-center gap-[6px]">
                      {prefs.customTags.map((tag) => {
                        const active = prefs.fileTags[entry.path] === tag.id;
                        return (
                          <button
                            key={tag.id}
                            type="button"
                            title={active ? `Remove ${tag.label} tag` : `Tag as ${tag.label}`}
                            onClick={() => {
                              toggleFileTag(entry.path, tag.id);
                              setCtxMenu(null);
                            }}
                            className="gf-press w-[14px] h-[14px] rounded-full cursor-pointer border-0"
                            style={{
                              background: tag.color,
                              outline: active ? '2px solid var(--text-primary)' : 'none',
                              outlineOffset: 1.5,
                            }}
                          />
                        );
                      })}
                    </div>
                  </div>
                )}

                <div className="my-[4px] mx-[4px] h-px" style={{ background: 'var(--border)' }} />

                {cm.showTerminal && isDir && (
                  <MenuItem
                    icon={<SquareTerminal size={15} strokeWidth={1.6} />}
                    label="Open in Terminal"
                    onClick={() => {
                      api.openTerminalHere(entry.path).catch((e) => showToast(String(e), true));
                      setCtxMenu(null);
                    }}
                  />
                )}
                {cm.showRevealInExplorer && (
                  <MenuItem
                    icon={<Folder size={15} strokeWidth={1.6} />}
                    label="Reveal in Explorer"
                    onClick={() => {
                      api.revealInExplorer(entry.path).catch((e) => showToast(String(e), true));
                      setCtxMenu(null);
                    }}
                  />
                )}
                {config.dual_pane && (
                  <>
                    <MenuItem
                      icon={<Copy size={15} strokeWidth={1.6} />}
                      label="Copy to other pane"
                      shortcut="F5"
                      onClick={() => {
                        handleSelect(ctxMenu.pane, entry, false, false);
                        copyOrMoveOther(false);
                        setCtxMenu(null);
                      }}
                    />
                    <MenuItem
                      icon={<ExternalLink size={15} strokeWidth={1.6} />}
                      label="Move to other pane"
                      shortcut="F6"
                      onClick={() => {
                        handleSelect(ctxMenu.pane, entry, false, false);
                        copyOrMoveOther(true);
                        setCtxMenu(null);
                      }}
                    />
                  </>
                )}
                <MenuItem
                  icon={<Info size={15} strokeWidth={1.6} />}
                  label="Properties"
                  shortcut="Alt+Enter"
                  onClick={() => {
                    api.showProperties(entry.path).catch((e) => showToast(String(e), true));
                    setCtxMenu(null);
                  }}
                />
              </>
            )}
          </SmartContextMenu>
        );
      })()}

      {/* Empty-body / Folder Background Context menu (compact icon bar + segmented controls) */}
      {bgCtxMenu && curTab && (() => {
        const cm = prefs.contextMenu;
        const bgTab = bgCtxMenu.pane === 'left' ? leftTabs[leftIdx] : rightTabs[rightIdx];
        const targetDir = bgTab?.path ?? curTab.path;
        const curSort = bgTab?.sortCol ?? curTab.sortCol;
        const curDir = bgTab?.sortDir ?? curTab.sortDir;
        const canWrite = curTab.archiveInner === null;
        const ql = (s: string) => (cm.showQuickBarLabels ? s : undefined);
        return (
          <SmartContextMenu
            x={bgCtxMenu.x}
            y={bgCtxMenu.y}
            width={cm.compactWidth ? 248 : 284}
            boundsEl={mainPaneRef.current}
          >
            {/* Top quick-action icon+label bar */}
            <div
              className="flex items-center gap-[2px] px-[2px] pt-[2px] pb-[8px]"
              style={{ borderBottom: '1px solid var(--border)' }}
            >
              {canWrite && (
                <>
                  <QuickIconBtn
                    title="Paste (Ctrl+V)"
                    label={ql('Paste')}
                    onClick={() => {
                      performPasteInto(targetDir);
                      setBgCtxMenu(null);
                    }}
                  >
                    <ClipboardPaste size={15} strokeWidth={1.6} />
                  </QuickIconBtn>
                  {cm.showClipboardHistory && (
                    <QuickIconBtn
                      title="Clipboard history (Ctrl+Shift+V)"
                      label={ql('History')}
                      badge={clipboardHistory.length > 0 ? clipboardHistory.length : undefined}
                      onClick={() => {
                        setClipboardOpen(true);
                        setBgCtxMenu(null);
                      }}
                    >
                      <Copy size={15} strokeWidth={1.6} />
                    </QuickIconBtn>
                  )}
                  <QuickIconBtn
                    title="New folder (Ctrl+Shift+N)"
                    label={ql('New')}
                    onClick={() => {
                      setModal({ type: 'mkdir' });
                      setBgCtxMenu(null);
                    }}
                  >
                    <FolderPlus size={15} strokeWidth={1.6} />
                  </QuickIconBtn>
                </>
              )}
              <QuickIconBtn
                title="Refresh (F5)"
                label={ql('Refresh')}
                onClick={() => {
                  refreshSide();
                  setBgCtxMenu(null);
                }}
              >
                <RefreshCw size={15} strokeWidth={1.6} />
              </QuickIconBtn>
              {cm.showTerminal && canWrite && (
                <QuickIconBtn
                  title="Open in Terminal"
                  label={ql('Terminal')}
                  onClick={() => {
                    api.openTerminalHere(targetDir).catch((e) => showToast(String(e), true));
                    setBgCtxMenu(null);
                  }}
                >
                  <SquareTerminal size={15} strokeWidth={1.6} />
                </QuickIconBtn>
              )}
            </div>

            {cm.showViewAndSort && (
              <div className="px-[8px] pt-[8px] pb-[4px] flex flex-col gap-[10px]">
                {/* View row */}
                <div className="flex items-center justify-between gap-[10px]">
                  <span className="text-[12px] font-medium" style={{ color: 'var(--text-secondary)' }}>
                    View
                  </span>
                  <div
                    className="flex items-center p-[2px] rounded-[7px] gap-[2px]"
                    style={{ background: 'var(--bg-window)' }}
                  >
                    <button
                      type="button"
                      title="Grid view"
                      aria-pressed={config.view_mode === 'grid'}
                      onClick={() => {
                        updateConfig({ ...config, view_mode: 'grid' });
                        setBgCtxMenu(null);
                      }}
                      className="gf-focus h-[26px] px-[10px] rounded-[5px] flex items-center justify-center gap-[5px] text-[12px] cursor-pointer border-0 transition-colors"
                      style={{
                        background: config.view_mode === 'grid' ? 'var(--bg-raised)' : 'transparent',
                        color: config.view_mode === 'grid' ? 'var(--text-primary)' : 'var(--text-muted)',
                        boxShadow: config.view_mode === 'grid' ? 'inset 0 0 0 1px var(--border)' : 'none',
                      }}
                    >
                      <LayoutGrid size={13} strokeWidth={1.6} />
                      <span>Grid</span>
                    </button>
                    <button
                      type="button"
                      title="List view"
                      aria-pressed={config.view_mode === 'list'}
                      onClick={() => {
                        updateConfig({ ...config, view_mode: 'list' });
                        setBgCtxMenu(null);
                      }}
                      className="gf-focus h-[26px] px-[10px] rounded-[5px] flex items-center justify-center gap-[5px] text-[12px] cursor-pointer border-0 transition-colors"
                      style={{
                        background: config.view_mode === 'list' ? 'var(--bg-raised)' : 'transparent',
                        color: config.view_mode === 'list' ? 'var(--text-primary)' : 'var(--text-muted)',
                        boxShadow: config.view_mode === 'list' ? 'inset 0 0 0 1px var(--border)' : 'none',
                      }}
                    >
                      <List size={13} strokeWidth={1.6} />
                      <span>List</span>
                    </button>
                  </div>
                </div>

                {/* Sort row */}
                <div className="flex flex-col gap-[6px]">
                  <div className="flex items-center justify-between">
                    <span className="text-[12px] font-medium" style={{ color: 'var(--text-secondary)' }}>
                      Sort by
                    </span>
                    <button
                      type="button"
                      title="Toggle sort direction"
                      onClick={() => {
                        handleSort(bgCtxMenu.pane, curSort);
                        setBgCtxMenu(null);
                      }}
                      className="gf-focus px-[6px] py-[2px] rounded-[5px] font-mono-num text-[12px] bg-transparent border-0 cursor-pointer transition-colors hover:bg-[var(--bg-hover)]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      {curDir === 'asc' ? 'Asc ↑' : 'Desc ↓'}
                    </button>
                  </div>
                  <div
                    className="grid grid-cols-4 p-[2px] rounded-[7px] gap-[2px]"
                    style={{ background: 'var(--bg-window)' }}
                  >
                    {(
                      [
                        ['name', 'Name'],
                        ['modified', 'Date'],
                        ['size', 'Size'],
                        ['type', 'Type'],
                      ] as Array<[SortColumn, string]>
                    ).map(([col, lbl]) => {
                      const active = curSort === col;
                      return (
                        <button
                          key={col}
                          type="button"
                          aria-pressed={active}
                          onClick={() => {
                            handleSort(bgCtxMenu.pane, col);
                            setBgCtxMenu(null);
                          }}
                          className="gf-focus h-[26px] rounded-[5px] text-[12px] cursor-pointer border-0 transition-colors"
                          style={{
                            background: active ? 'var(--bg-raised)' : 'transparent',
                            color: active ? 'var(--text-primary)' : 'var(--text-muted)',
                            boxShadow: active ? 'inset 0 0 0 1px var(--border)' : 'none',
                            fontWeight: active ? 500 : 400,
                          }}
                        >
                          {lbl}
                        </button>
                      );
                    })}
                  </div>
                </div>
              </div>
            )}

            {/* Hidden files toggle switch row */}
            {cm.showHiddenToggle && (
              <button
                type="button"
                role="menuitemcheckbox"
                aria-checked={config.show_hidden}
                onClick={() => {
                  updateConfig({ ...config, show_hidden: !config.show_hidden });
                  setBgCtxMenu(null);
                }}
                className="gf-focus w-full h-[34px] px-[8px] my-[2px] rounded-[7px] flex items-center justify-between gap-[10px] text-[13px] cursor-pointer bg-transparent border-0 transition-colors hover:bg-[var(--bg-hover)]"
                style={{ color: 'var(--text-primary)' }}
              >
                <div className="flex items-center gap-[9px]">
                  <Eye size={15} strokeWidth={1.6} style={{ color: 'var(--text-muted)' }} />
                  <span>Hidden files</span>
                </div>
                <span
                  className="relative w-[30px] h-[16px] rounded-full transition-colors shrink-0"
                  style={{
                    background: config.show_hidden ? 'var(--accent)' : 'var(--bg-window)',
                    boxShadow: config.show_hidden ? 'none' : 'inset 0 0 0 1px var(--border-strong)',
                  }}
                >
                  <span
                    className="absolute top-[2px] left-[2px] w-[12px] h-[12px] rounded-full transition-transform"
                    style={{
                      background: config.show_hidden ? 'var(--on-accent)' : 'var(--text-muted)',
                      transform: config.show_hidden ? 'translateX(14px)' : 'translateX(0)',
                    }}
                  />
                </span>
              </button>
            )}

            <div
              className="flex items-center gap-[4px] pt-[6px] mt-[2px]"
              style={{ borderTop: '1px solid var(--border)' }}
            >
              {canWrite && (
                <button
                  type="button"
                  title="Folder Properties"
                  onClick={() => {
                    api.showProperties(targetDir).catch((e) => showToast(String(e), true));
                    setBgCtxMenu(null);
                  }}
                  className="gf-focus flex-1 h-[30px] px-[8px] rounded-[6px] flex items-center justify-center gap-[6px] text-[12px] cursor-pointer bg-transparent border-0 transition-colors hover:bg-[var(--bg-hover)] whitespace-nowrap"
                  style={{ color: 'var(--text-secondary)' }}
                >
                  <Info size={13.5} strokeWidth={1.6} />
                  <span>Properties</span>
                </button>
              )}
              {canWrite && (
                <div className="w-px h-[16px]" style={{ background: 'var(--border)' }} />
              )}
              <button
                type="button"
                title="Customize context menu"
                onClick={() => {
                  setModal({ type: 'settings' });
                  setBgCtxMenu(null);
                }}
                className="gf-focus flex-1 h-[30px] px-[8px] rounded-[6px] flex items-center justify-center gap-[6px] text-[12px] cursor-pointer bg-transparent border-0 transition-colors hover:bg-[var(--bg-hover)] whitespace-nowrap"
                style={{ color: 'var(--text-muted)' }}
              >
                <Settings size={13.5} strokeWidth={1.6} />
                <span>Customize</span>
              </button>
            </div>
          </SmartContextMenu>
        );
      })()}

      {/* Multi-Clipboard History panel */}
      {clipboardOpen && (
        <ClipboardHistoryPanel
          items={clipboardHistory}
          canPasteHere={Boolean(curTab && curTab.archiveInner === null)}
          onPasteItem={(entry) => {
            if (!curTab || curTab.archiveInner !== null) return;
            performDropTransfer(entry.paths, curTab.path, !entry.isCut);
            if (entry.isCut) {
              setClipboardHistory((prev) => {
                const next = prev.filter((x) => x.id !== entry.id);
                try {
                  localStorage.setItem('glidefiles.clipboardHistory.v1', JSON.stringify(next));
                } catch {
                  // ignore
                }
                return next;
              });
            }
            setClipboardOpen(false);
          }}
          onCopyToClipboard={(entry) => {
            setClipboard({ paths: entry.paths, isCut: entry.isCut });
            api.setOsClipboardFiles(entry.paths, entry.isCut).catch(() => {});
            showToast(`Loaded ${entry.paths.length} item(s) to clipboard`);
          }}
          onRemoveItem={(id) => {
            setClipboardHistory((prev) => {
              const next = prev.filter((x) => x.id !== id);
              try {
                localStorage.setItem('glidefiles.clipboardHistory.v1', JSON.stringify(next));
              } catch {
                // ignore
              }
              return next;
            });
          }}
          onClearAll={() => {
            setClipboardHistory([]);
            try {
              localStorage.removeItem('glidefiles.clipboardHistory.v1');
            } catch {
              // ignore
            }
          }}
          onClose={() => setClipboardOpen(false)}
        />
      )}

      {/* Modals */}
      {modal?.type === 'cmd' && (
        <CommandPaletteModal commands={commands} onClose={() => setModal(null)} />
      )}
      {modal?.type === 'settings' && (
        <SettingsModal
          config={config}
          prefs={prefs}
          configPath={configPath}
          iconSize={iconSize}
          onChangeIconSize={updateIconSize}
          onUpdate={updateConfig}
          onUpdatePrefs={updatePrefs}
          onClose={() => setModal(null)}
        />
      )}
      {modal?.type === 'mkdir' && (
        <InputModal
          title="New folder"
          initialValue="New Folder"
          submitLabel="Create"
          onSubmit={(name) => {
            if (!curTab || curTab.archiveInner !== null) return;
            api
              .createFolder(curTab.path, name)
              .then(() => {
                showToast(`Created ${name}`);
                refreshSide();
              })
              .catch((e) => showToast(String(e), true));
          }}
          onClose={() => setModal(null)}
        />
      )}
      {modal?.type === 'rename' && (
        <InputModal
          title="Rename item"
          initialValue={modal.entry.name}
          submitLabel="Rename"
          selectStemOnly={modal.entry.kind !== 'dir'}
          onSubmit={(name) => {
            api
              .renameEntry(modal.entry.path, name)
              .then(() => {
                showToast(`Renamed to ${name}`);
                refreshSide();
              })
              .catch((e) => showToast(String(e), true));
          }}
          onClose={() => setModal(null)}
        />
      )}
      {modal?.type === 'bulkrename' && (
        <BulkRenameModal
          entries={modal.entries.map((e) => ({
            path: e.path,
            name: e.name,
            isDir: e.kind === 'dir',
          }))}
          onSubmit={(pairs) => {
            api
              .bulkRename(pairs)
              .then((msg) => {
                showToast(msg);
                refreshSide();
              })
              .catch((e) => showToast(String(e), true));
          }}
          onClose={() => setModal(null)}
        />
      )}
      {modal?.type === 'delete' && (
        <ConfirmDeleteModal
          count={modal.paths.length}
          permanent={modal.permanent}
          onConfirm={() => {
            api
              .deleteEntries(modal.paths, modal.permanent)
              .then((m) => {
                showToast(m);
                refreshSide();
              })
              .catch((e) => showToast(String(e), true));
          }}
          onClose={() => setModal(null)}
        />
      )}
      {modal?.type === 'quicklook' && (
        <QuickLookModal content={preview} onClose={() => setModal(null)} />
      )}

      {/* Zero-rerender floating drag deck following cursor 1:1 */}
      {dragState && (
        <div ref={dragGhostRef} className="gf-drag-ghost" aria-hidden="true">
          <div className="relative inline-flex flex-col items-start">
            <div className="gf-drag-deck">
              {dragState.paths.length > 1 && <div className="gf-drag-stack gf-drag-stack-1" />}
              {dragState.paths.length > 2 && <div className="gf-drag-stack gf-drag-stack-2" />}
              <FileIcon
                entry={dragState.primaryEntry}
                size={22}
                folderStyle={effectiveFolderStyle}
              />
              <span className="truncate font-medium max-w-[180px]">
                {dragState.primaryEntry.name}
              </span>
              {dragState.paths.length > 1 && (
                <span className="gf-drag-badge">{dragState.paths.length}</span>
              )}
            </div>
            {(dragState.targetLabel || dragState.isCopy) && (
              <div className="gf-drag-pill" data-mode={dragState.isCopy ? 'copy' : 'move'}>
                {dragState.isCopy ? <Copy size={11} /> : <Folder size={11} />}
                <span>
                  {dragState.targetLabel
                    ? `${dragState.isCopy ? 'Copy' : 'Move'} to ${dragState.targetLabel}`
                    : 'Copy (release to drop)'}
                </span>
              </div>
            )}
          </div>
        </div>
      )}

      {/* Screen-reader announcement for drag actions */}
      <div role="status" aria-live="polite" className="sr-only">
        {dragAnnouncement}
      </div>

      {/* External OS drag-and-drop overlay (quiet frosted frame) */}
      {osDropHover && (
        <div
          className="gf-os-drop-overlay fixed inset-0 z-50 pointer-events-none p-[12px] flex"
          style={{ background: 'var(--scrim)' }}
        >
          <div
            className="flex-1 rounded-[12px] flex flex-col items-center justify-center gap-[10px]"
            style={{
              background: 'var(--accent-soft)',
              border: '1.5px solid var(--accent)',
            }}
          >
            <div
              className="w-[44px] h-[44px] rounded-[12px] flex items-center justify-center"
              style={{
                background: 'var(--bg-raised)',
                border: '1px solid var(--border-strong)',
                color: 'var(--accent)',
              }}
            >
              <Copy size={20} strokeWidth={1.6} />
            </div>
            <div className="text-[15px] font-medium" style={{ color: 'var(--text-primary)' }}>
              Drop to copy into {curTab ? pathTitle(curTab.path, curTab.archiveInner) : 'folder'}
            </div>
          </div>
        </div>
      )}

      {/* First-run prompt to set GlideFiles as default folder explorer */}
      {showDefaultPrompt && (
        <DefaultExplorerBanner
          onSetDefault={() => {
            setShowDefaultPrompt(false);
            showToast('GlideFiles is now your default folder explorer.');
          }}
          onDismiss={() => setShowDefaultPrompt(false)}
          onDontAskAgain={() => {
            setShowDefaultPrompt(false);
            try {
              localStorage.setItem('glidefiles.dismissDefaultPrompt.v1', '1');
            } catch {
              // ignore
            }
          }}
        />
      )}

      {/* Live Transfer Manager tray */}
      <TransferManager />

      {/* Floating toast */}
      {toast && (
        <div
          onClick={() => setToast(null)}
          className="gf-toast-enter fixed right-[18px] bottom-[40px] z-50 px-[14px] py-[9px] rounded-[9px] flex items-center gap-[8px] text-[13px] cursor-pointer"
          style={{
            background: 'var(--bg-raised)',
            border: '1px solid var(--border-strong)',
            boxShadow: 'var(--shadow-float)',
            color: 'var(--text-primary)',
          }}
        >
          {toast.isError ? (
            <AlertTriangle size={14} style={{ color: 'var(--danger)' }} />
          ) : (
            <Check size={14} style={{ color: 'var(--success)' }} />
          )}
          <span>{toast.message}</span>
        </div>
      )}
    </div>
  );
}

function SmartContextMenu({
  x,
  y,
  width,
  minWidth,
  boundsEl,
  children,
}: {
  x: number;
  y: number;
  width?: number;
  minWidth?: number;
  boundsEl?: HTMLElement | null;
  children: React.ReactNode;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const estWidth = width ?? minWidth ?? 256;
  const [pos, setPos] = useState<{
    left: number;
    top: number;
    maxHeight: number;
    origin: string;
  }>({
    left: Math.max(8, Math.min(x, window.innerWidth - estWidth - 8)),
    top: Math.max(8, y),
    maxHeight: Math.max(160, window.innerHeight - 16),
    origin: 'top left',
  });

  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const pad = 8;
    const cursorGap = 2;
    const rect = el.getBoundingClientRect();

    // Match Windows Explorer: keep context menus inside the file pane safe zone
    // so they never cover the titlebar, tabs, address bar, toolbar, or status bar.
    const bounds = boundsEl?.getBoundingClientRect();
    const minLeft = (bounds ? bounds.left : 0) + pad;
    const maxRight = (bounds ? bounds.right : window.innerWidth) - pad;
    const minTop = (bounds ? bounds.top : 0) + pad;
    const maxBottom = (bounds ? bounds.bottom : window.innerHeight) - pad;
    const availHeight = Math.max(120, maxBottom - minTop);

    let flipX = false;
    let flipY = false;

    const menuW = Math.min(rect.width, Math.max(180, maxRight - minLeft));
    const spaceRight = maxRight - (x + cursorGap);
    const spaceLeft = (x - cursorGap) - minLeft;

    let left: number;
    if (spaceRight >= menuW) {
      left = x + cursorGap;
    } else if (spaceLeft >= menuW) {
      left = x - cursorGap - menuW;
      flipX = true;
    } else {
      left = Math.max(minLeft, maxRight - menuW);
      flipX = spaceLeft > spaceRight;
    }

    const menuH = Math.min(rect.height, availHeight);
    const spaceBelow = maxBottom - (y + cursorGap);
    const spaceAbove = (y - cursorGap) - minTop;

    let top: number;
    if (spaceBelow >= menuH) {
      top = y + cursorGap;
    } else if (spaceAbove >= menuH) {
      top = y - cursorGap - menuH;
      flipY = true;
    } else if (spaceBelow >= spaceAbove) {
      top = Math.max(minTop, maxBottom - menuH);
    } else {
      top = minTop;
      flipY = true;
    }

    setPos({
      left,
      top,
      maxHeight: availHeight,
      origin: `${flipY ? 'bottom' : 'top'} ${flipX ? 'right' : 'left'}`,
    });
  }, [x, y, width, minWidth, boundsEl]);

  return (
    <div
      ref={ref}
      role="menu"
      className="gf-popover-enter fixed z-40 p-[6px] rounded-[12px] flex flex-col gap-[2px] overflow-y-auto"
      style={{
        width: width ? width : 'max-content',
        minWidth: minWidth ?? width ?? 248,
        maxWidth: 'min(320px, calc(100vw - 16px))',
        maxHeight: pos.maxHeight,
        left: pos.left,
        top: pos.top,
        transformOrigin: pos.origin,
        background: 'var(--bg-card)',
        border: '1px solid var(--border-strong)',
        boxShadow: 'var(--shadow-float)',
      }}
      onMouseDown={(e) => e.stopPropagation()}
    >
      {children}
    </div>
  );
}

function errMsg(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

function ToolbarIconBtn({
  children,
  title,
  onClick,
  active = false,
  disabled = false,
}: {
  children: React.ReactNode;
  title: string;
  onClick: () => void;
  active?: boolean;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      title={title}
      disabled={disabled}
      onClick={onClick}
      className="gf-press gf-focus w-[28px] h-[28px] rounded-[6px] flex items-center justify-center cursor-pointer border-0 shrink-0 disabled:opacity-35 disabled:cursor-default hover:bg-[var(--bg-hover)]"
      style={{
        background: active ? 'var(--accent-soft)' : 'transparent',
        color: active ? 'var(--accent)' : 'var(--text-secondary)',
      }}
    >
      {children}
    </button>
  );
}

function QuickIconBtn({
  children,
  title,
  label,
  badge,
  danger = false,
  onClick,
}: {
  children: React.ReactNode;
  title: string;
  label?: string;
  badge?: number;
  danger?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      title={title}
      aria-label={title}
      onClick={onClick}
      className={`gf-press gf-focus relative flex-1 ${label ? 'h-[46px] gap-[3px]' : 'h-[32px]'} rounded-[7px] flex flex-col items-center justify-center bg-transparent border-0 cursor-pointer transition-colors hover:bg-[var(--bg-raised)] ${danger ? 'hover:text-[var(--danger)]' : ''}`}
      style={{ color: 'var(--text-secondary)' }}
    >
      {children}
      {label && (
        <span className="text-[12px] leading-none" style={{ color: 'var(--text-muted)' }}>
          {label}
        </span>
      )}
      {badge !== undefined && badge > 0 && (
        <span
          className="font-mono-num absolute top-[3px] right-[6px] min-w-[13px] h-[13px] px-[3px] rounded-full text-[9px] leading-[13px] text-center"
          style={{ background: 'var(--accent)', color: 'var(--on-accent)' }}
        >
          {badge > 9 ? '9+' : badge}
        </span>
      )}
    </button>
  );
}

function MenuItem({
  icon,
  label,
  shortcut,
  checked,
  danger = false,
  onClick,
}: {
  icon?: React.ReactNode;
  label: string;
  shortcut?: string;
  checked?: boolean;
  danger?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      role={checked !== undefined ? 'menuitemcheckbox' : 'menuitem'}
      aria-checked={checked}
      onClick={onClick}
      className="gf-focus w-full h-[32px] px-[8px] rounded-[6px] flex items-center justify-between gap-[16px] text-[13px] cursor-pointer bg-transparent border-0 transition-colors hover:bg-[var(--bg-hover)]"
      style={{ color: danger ? 'var(--danger)' : 'var(--text-primary)' }}
    >
      <div className="flex items-center gap-[10px] min-w-0">
        {icon && (
          <span
            className="w-[16px] h-[16px] flex items-center justify-center shrink-0"
            style={{ color: danger ? 'var(--danger)' : 'var(--text-muted)' }}
          >
            {icon}
          </span>
        )}
        <span className="whitespace-nowrap">{label}</span>
      </div>
      {checked !== undefined ? (
        <span
          className="w-[16px] h-[16px] flex items-center justify-center shrink-0"
          style={{ color: checked ? 'var(--accent)' : 'transparent' }}
        >
          <Check size={14} strokeWidth={2} />
        </span>
      ) : (
        shortcut && (
          <kbd
            className="font-mono-num text-[12px] leading-none px-[5px] py-[3px] rounded-[4px] shrink-0 whitespace-nowrap"
            style={{
              background: 'var(--bg-window)',
              border: '1px solid var(--border)',
              color: 'var(--text-muted)',
            }}
          >
            {shortcut}
          </kbd>
        )
      )}
    </button>
  );
}
