import { invoke } from '@tauri-apps/api/core';
import type {
  AppConfig,
  BootstrapResponse,
  DirResponse,
  DriveInfo,
  PreviewContent,
  QuickAccessItem,
  ShortcutResult,
  SortColumn,
  SortDirection,
  SystemIntegrationStatus,
  UpdateReleaseInfo,
  UpdateStatusSnapshot,
} from './types';

export const api = {
  bootstrap: () => invoke<BootstrapResponse>('bootstrap'),
  getDefaultDir: () => invoke<string>('get_default_dir'),
  getQuickAccess: () => invoke<QuickAccessItem[]>('get_quick_access'),
  getDrives: () => invoke<DriveInfo[]>('get_drives'),
  listDirectory: (
    path: string,
    archiveInner: string | null,
    sortCol: SortColumn,
    sortDir: SortDirection
  ) =>
    invoke<DirResponse>('list_directory', {
      path,
      archiveInner,
      sortCol,
      sortDir,
    }),
  searchDirectory: (root: string, query: string, showHidden: boolean) =>
    invoke<DirResponse>('search_directory', { root, query, showHidden }),
  openEntry: (path: string) => invoke<void>('open_entry', { path }),
  revealInExplorer: (path: string) => invoke<void>('reveal_in_explorer', { path }),
  openWithDialog: (path: string) => invoke<void>('open_with_dialog', { path }),
  openTerminalHere: (path: string) => invoke<void>('open_terminal_here', { path }),
  showProperties: (path: string) => invoke<void>('show_properties', { path }),
  duplicateEntry: (path: string) => invoke<string>('duplicate_entry', { path }),
  createFolder: (dir: string, name: string) => invoke<string>('create_folder', { dir, name }),
  renameEntry: (path: string, newName: string) => invoke<string>('rename_entry', { path, newName }),
  bulkRename: (pairs: Array<{ path: string; new_name: string }>) =>
    invoke<string>('bulk_rename', { pairs }),
  calculateFolderSize: (path: string) => invoke<string>('calculate_folder_size', { path }),
  openConfigFolder: () => invoke<void>('open_config_folder'),
  deleteEntries: (paths: string[], permanent: boolean) =>
    invoke<string>('delete_entries', { paths, permanent }),
  copyOrMove: (sources: string[], destDir: string, isMove: boolean) =>
    invoke<string>('copy_or_move', { sources, destDir, isMove }),
  extractZip: (path: string) => invoke<string>('extract_zip', { path }),
  undoLast: () => invoke<string>('undo_last'),
  getPreview: (path: string, isDir: boolean, size: number, extension: string) =>
    invoke<PreviewContent>('get_preview', { path, isDir, size, extension }),
  getConfig: () => invoke<AppConfig>('get_config'),
  saveConfig: (dto: AppConfig) => invoke<void>('save_config', { dto }),
  getConfigPath: () => invoke<string | null>('get_config_path'),
  getAppVersion: () => invoke<string>('get_app_version'),
  getSystemIntegrationStatus: () =>
    invoke<SystemIntegrationStatus>('get_system_integration_status'),
  setDefaultExplorer: (enabled: boolean) =>
    invoke<boolean>('set_default_explorer', { enabled }),
  createShortcuts: (desktop: boolean, startMenu: boolean) =>
    invoke<ShortcutResult>('create_shortcuts', { desktop, startMenu }),
  setAppIcon: (pngBase64: string, updateShortcuts: boolean) =>
    invoke<void>('set_app_icon', { pngBase64, updateShortcuts }),
  checkForUpdates: () => invoke<UpdateReleaseInfo>('check_for_updates'),
  startOrResumeUpdate: (release?: UpdateReleaseInfo | null) =>
    invoke<void>('start_or_resume_update', { release: release ?? null }),
  pauseUpdate: () => invoke<void>('pause_update'),
  cancelUpdate: () => invoke<void>('cancel_update'),
  getUpdateStatus: () => invoke<UpdateStatusSnapshot>('get_update_status'),
  launchUpdateInstaller: () => invoke<void>('launch_update_installer'),
};

// Client-side thumbnail cache + limited concurrency queue so opening large folders never stalls.
const thumbCache = new Map<string, string | null>();
const inflight = new Map<string, Promise<string | null>>();
const MAX_CONCURRENT_THUMBS = 4;
let activeThumbRequests = 0;
const thumbQueue: Array<() => void> = [];

function pumpThumbQueue() {
  while (activeThumbRequests < MAX_CONCURRENT_THUMBS && thumbQueue.length > 0) {
    const run = thumbQueue.shift();
    if (run) run();
  }
}

function clientThumbKey(path: string, size: number, isDir: boolean): string {
  if (isDir) return `dir:${size}:${path}`;
  const dot = path.lastIndexOf('.');
  const ext = dot >= 0 ? path.slice(dot + 1).toLowerCase() : '';
  const perFile = [
    'exe', 'lnk', 'ico', 'url', 'png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp',
    'mp4', 'mkv', 'mov', 'avi', 'webm', 'wmv', 'm4v',
  ].includes(ext);
  if (perFile) return `file:${size}:${path}`;
  return ext ? `ext:${size}:${ext}` : `file:${size}:${path}`;
}

export function getCachedThumbnail(path: string, size: number, isDir: boolean): string | null | undefined {
  return thumbCache.get(clientThumbKey(path, size, isDir));
}

export function requestThumbnail(path: string, size: number, isDir: boolean): Promise<string | null> {
  const key = clientThumbKey(path, size, isDir);
  if (thumbCache.has(key)) return Promise.resolve(thumbCache.get(key) ?? null);
  const existing = inflight.get(key);
  if (existing) return existing;

  const p = new Promise<string | null>((resolve) => {
    const start = () => {
      activeThumbRequests += 1;
      invoke<string | null>('get_thumbnail', { path, size, isDir })
        .then((res) => {
          if (thumbCache.size > 1200) thumbCache.clear();
          thumbCache.set(key, res);
          resolve(res);
        })
        .catch(() => {
          thumbCache.set(key, null);
          resolve(null);
        })
        .finally(() => {
          inflight.delete(key);
          activeThumbRequests -= 1;
          pumpThumbQueue();
        });
    };

    if (activeThumbRequests < MAX_CONCURRENT_THUMBS) {
      start();
    } else {
      thumbQueue.push(start);
    }
  });

  inflight.set(key, p);
  return p;
}
