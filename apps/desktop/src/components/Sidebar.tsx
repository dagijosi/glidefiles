import {
  ChevronDown,
  ChevronRight,
  Clock,
  Download,
  FileText,
  Film,
  Folder,
  FolderOpen,
  HardDrive,
  Home,
  Image as ImageIcon,
  Monitor,
  Pin,
  X,
} from 'lucide-react';
import { useState } from 'react';
import { api } from '../api';
import type { DriveInfo, QuickAccessItem } from '../types';
import { formatBytes } from '../utils';

export interface RecentItem {
  name: string;
  path: string;
  kind: 'dir' | 'file';
}

interface SidebarProps {
  quickAccess: QuickAccessItem[];
  bookmarks: string[];
  recentItems: RecentItem[];
  drives: DriveInfo[];
  currentPath: string;
  isThisPc: boolean;
  showHidden: boolean;
  showQuickAccess?: boolean;
  showPinned?: boolean;
  showRecent?: boolean;
  showDrives?: boolean;
  sizeUnits?: 'binary' | 'decimal';
  width?: number;
  compact?: boolean;
  onResizeWidth?: (width: number) => void;
  isDragging?: boolean;
  onSelectThisPc: () => void;
  onNavigate: (path: string) => void;
  onOpenRecent: (item: RecentItem) => void;
  onRemoveRecent: (path: string) => void;
  onClearRecent: () => void;
  onUnpin: (path: string) => void;
}

function quickIcon(label: string) {
  switch (label) {
    case 'Home':
      return Home;
    case 'Desktop':
      return Monitor;
    case 'Downloads':
      return Download;
    case 'Documents':
      return FileText;
    case 'Pictures':
      return ImageIcon;
    case 'Videos':
      return Film;
    default:
      return Folder;
  }
}

function normalizePath(p: string): string {
  return p.replace(/[\\/]+$/, '').toLowerCase();
}

interface SubfolderNode {
  name: string;
  path: string;
}

export function Sidebar({
  quickAccess,
  bookmarks,
  recentItems,
  drives,
  currentPath,
  isThisPc,
  showHidden,
  showQuickAccess = true,
  showPinned = true,
  showRecent = true,
  showDrives = true,
  sizeUnits = 'binary',
  width = 238,
  compact = false,
  onResizeWidth,
  isDragging = false,
  onSelectThisPc,
  onNavigate,
  onOpenRecent,
  onRemoveRecent,
  onClearRecent,
  onUnpin,
}: SidebarProps) {
  const [pcExpanded, setPcExpanded] = useState(true);
  const [recentExpanded, setRecentExpanded] = useState(true);
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
  const [childrenMap, setChildrenMap] = useState<Record<string, SubfolderNode[]>>({});
  const [loadingPaths, setLoadingPaths] = useState<Set<string>>(() => new Set());
  const [resizing, setResizing] = useState(false);
  const curNorm = normalizePath(currentPath);

  const startResize = (e: React.PointerEvent) => {
    if (compact || !onResizeWidth) return;
    e.preventDefault();
    const startX = e.clientX;
    const startW = width;
    setResizing(true);
    const onMove = (ev: PointerEvent) => {
      const next = Math.min(360, Math.max(180, startW + (ev.clientX - startX)));
      onResizeWidth(Math.round(next));
    };
    const onUp = () => {
      setResizing(false);
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  };

  const toggleExpand = async (path: string) => {
    const key = normalizePath(path);
    if (expanded.has(key)) {
      setExpanded((prev) => {
        const next = new Set(prev);
        next.delete(key);
        return next;
      });
      return;
    }
    setExpanded((prev) => new Set(prev).add(key));
    if (childrenMap[key]) return;

    setLoadingPaths((prev) => new Set(prev).add(key));
    try {
      const res = await api.listDirectory(path, null, 'name', 'asc');
      const dirs = res.entries
        .filter((e) => e.kind === 'dir' && (showHidden || !e.is_hidden))
        .map((e) => ({ name: e.name, path: e.path }));
      setChildrenMap((prev) => ({ ...prev, [key]: dirs }));
    } catch {
      setChildrenMap((prev) => ({ ...prev, [key]: [] }));
    } finally {
      setLoadingPaths((prev) => {
        const next = new Set(prev);
        next.delete(key);
        return next;
      });
    }
  };

  const renderTreeChildren = (parentPath: string, depth: number) => {
    if (depth > 6) return null;
    const key = normalizePath(parentPath);
    if (!expanded.has(key)) return null;
    const loading = loadingPaths.has(key);
    const kids = childrenMap[key] ?? [];

    if (loading) {
      return (
        <div
          className="text-[12px] py-[4px]"
          style={{ paddingLeft: 18 + depth * 14, color: 'var(--text-muted)' }}
        >
          Loading…
        </div>
      );
    }
    if (kids.length === 0) {
      return (
        <div
          className="text-[12px] py-[3px]"
          style={{ paddingLeft: 18 + depth * 14, color: 'var(--text-muted)' }}
        >
          No subfolders
        </div>
      );
    }

    return (
      <div className="flex flex-col gap-[1px] mt-[1px]">
        {kids.map((child) => {
          const cKey = normalizePath(child.path);
          const isOpen = expanded.has(cKey);
          const active = !isThisPc && curNorm === cKey;
          return (
            <div key={child.path}>
              <div
                className="relative w-full h-[27px] flex items-center rounded-[6px] transition-colors"
                style={{
                  paddingLeft: 6 + depth * 14,
                  background: active ? 'var(--bg-raised)' : 'transparent',
                  boxShadow: active ? 'inset 0 1px 0 rgba(255,255,255,0.05)' : 'none',
                }}
                onMouseEnter={(e) => {
                  if (!active) e.currentTarget.style.background = 'var(--bg-hover)';
                }}
                onMouseLeave={(e) => {
                  if (!active) e.currentTarget.style.background = 'transparent';
                }}
              >
                <button
                  type="button"
                  title={isOpen ? 'Collapse' : 'Expand subfolders'}
                  onClick={() => toggleExpand(child.path)}
                  className="gf-focus w-[18px] h-full flex items-center justify-center bg-transparent border-0 cursor-pointer shrink-0"
                  style={{ color: 'var(--text-muted)' }}
                >
                  {isOpen ? <ChevronDown size={11} /> : <ChevronRight size={11} />}
                </button>
                <button
                  type="button"
                  onClick={() => onNavigate(child.path)}
                  className="gf-focus flex-1 min-w-0 h-full flex items-center gap-[7px] pr-[8px] text-left text-[13px] bg-transparent border-0 cursor-pointer"
                  style={{ color: active ? 'var(--text-primary)' : 'var(--text-secondary)' }}
                >
                  {isOpen ? (
                    <FolderOpen
                      size={13.5}
                      strokeWidth={1.6}
                      className="shrink-0"
                      style={{ color: 'var(--folder-front)' }}
                    />
                  ) : (
                    <Folder
                      size={13.5}
                      strokeWidth={1.6}
                      className="shrink-0"
                      style={{ color: 'var(--folder-front)' }}
                    />
                  )}
                  <span className="truncate">{child.name}</span>
                </button>
              </div>
              {renderTreeChildren(child.path, depth + 1)}
            </div>
          );
        })}
      </div>
    );
  };

  if (compact) {
    return (
      <aside
        className="h-full flex flex-col items-center shrink-0 overflow-y-auto py-[10px] gap-[4px]"
        style={{
          width: 54,
          background: 'var(--bg-sidebar)',
          borderRight: '1px solid var(--border)',
        }}
      >
        {showQuickAccess &&
          quickAccess.map((item) => {
            const Icon = quickIcon(item.label);
            const active = !isThisPc && curNorm === normalizePath(item.path);
            return (
              <button
                key={item.path}
                type="button"
                title={item.label}
                data-drop-dir={isDragging ? item.path : undefined}
                data-drop-label={isDragging ? item.label : undefined}
                onClick={() => onNavigate(item.path)}
                className="gf-press gf-focus w-[36px] h-[36px] rounded-[8px] flex items-center justify-center border-0 cursor-pointer"
                style={{
                  background: active ? 'var(--bg-raised)' : 'transparent',
                  color: active ? 'var(--accent)' : 'var(--text-secondary)',
                }}
              >
                <Icon size={16} strokeWidth={1.6} />
              </button>
            );
          })}
        {showDrives && (
          <>
            <div className="my-[6px] w-[24px] h-px" style={{ background: 'var(--border)' }} />
            <button
              type="button"
              title="This PC"
              onClick={onSelectThisPc}
              className="gf-press gf-focus w-[36px] h-[36px] rounded-[8px] flex items-center justify-center border-0 cursor-pointer"
              style={{
                background: isThisPc ? 'var(--bg-raised)' : 'transparent',
                color: isThisPc ? 'var(--accent)' : 'var(--text-secondary)',
              }}
            >
              <Monitor size={16} strokeWidth={1.6} />
            </button>
            {drives.map((drive) => {
              const active = !isThisPc && curNorm === normalizePath(drive.mount_point);
              return (
                <button
                  key={drive.mount_point}
                  type="button"
                  title={drive.name}
                  data-drop-dir={isDragging ? drive.mount_point : undefined}
                  data-drop-label={isDragging ? drive.name : undefined}
                  onClick={() => onNavigate(drive.mount_point)}
                  className="gf-press gf-focus w-[36px] h-[36px] rounded-[8px] flex items-center justify-center border-0 cursor-pointer"
                  style={{
                    background: active ? 'var(--bg-raised)' : 'transparent',
                    color: active ? 'var(--accent)' : 'var(--text-secondary)',
                  }}
                >
                  <HardDrive size={15} strokeWidth={1.6} />
                </button>
              );
            })}
          </>
        )}
      </aside>
    );
  }

  return (
    <div className="h-full flex shrink-0">
    <aside
      className="h-full flex flex-col shrink-0 overflow-y-auto px-[8px] py-[10px]"
      style={{
        width,
        background: 'var(--bg-sidebar)',
        borderRight: '1px solid var(--border)',
      }}
    >
      {/* Quick access */}
      {showQuickAccess && (
        <>
          <div
            className="px-[10px] h-[22px] flex items-center text-[12px]"
            style={{ color: 'var(--text-muted)' }}
          >
            Quick access
          </div>
          <div className="flex flex-col gap-[1px] mt-[3px]">
            {quickAccess.map((item) => {
              const Icon = quickIcon(item.label);
              const key = normalizePath(item.path);
              const active = !isThisPc && curNorm === key;
              const isOpen = expanded.has(key);
              return (
                <div key={item.path}>
                  <div
                    data-drop-dir={isDragging ? item.path : undefined}
                    data-drop-label={isDragging ? item.label : undefined}
                    className="relative w-full h-[30px] flex items-center rounded-[7px] transition-colors"
                    style={{
                      background: active ? 'var(--bg-raised)' : 'transparent',
                      boxShadow: active ? 'inset 0 1px 0 rgba(255,255,255,0.05)' : 'none',
                    }}
                    onMouseEnter={(e) => {
                      if (!isDragging && !active) {
                        e.currentTarget.style.background = 'var(--bg-hover)';
                      }
                    }}
                    onMouseLeave={(e) => {
                      if (!isDragging) {
                        e.currentTarget.style.background = active ? 'var(--bg-raised)' : 'transparent';
                      }
                    }}
                  >
                    <button
                      type="button"
                      title={isOpen ? 'Collapse' : 'Expand subfolders'}
                      onClick={() => toggleExpand(item.path)}
                      className="gf-focus w-[20px] h-full flex items-center justify-center bg-transparent border-0 cursor-pointer shrink-0 pl-[2px]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      {isOpen ? <ChevronDown size={11} /> : <ChevronRight size={11} />}
                    </button>
                    <button
                      type="button"
                      onClick={() => onNavigate(item.path)}
                      className="gf-focus flex-1 min-w-0 h-full flex items-center gap-[8px] pr-[10px] text-left text-[13px] cursor-pointer bg-transparent border-0"
                      style={{
                        color: active ? 'var(--text-primary)' : 'var(--text-secondary)',
                        fontWeight: active ? 500 : 400,
                      }}
                    >
                      <Icon
                        size={15}
                        strokeWidth={1.6}
                        className="shrink-0"
                        style={{ color: active ? 'var(--text-primary)' : 'var(--text-muted)' }}
                      />
                      <span className="truncate">{item.label}</span>
                    </button>
                  </div>
                  {renderTreeChildren(item.path, 1)}
                </div>
              );
            })}
          </div>
        </>
      )}

      {/* Pinned bookmarks (expandable subfolders + unpin on hover) */}
      {showPinned && bookmarks.length > 0 && (
        <>
          <div className="my-[9px] mx-[10px] h-px" style={{ background: 'var(--border)' }} />
          <div
            className="px-[10px] h-[22px] flex items-center text-[12px]"
            style={{ color: 'var(--text-muted)' }}
          >
            Pinned
          </div>
          <div className="flex flex-col gap-[1px] mt-[3px]">
            {bookmarks.map((bm) => {
              const parts = bm.replace(/[\\/]+$/, '').split(/[\\/]/);
              const label = parts[parts.length - 1] || bm;
              const key = normalizePath(bm);
              const active = !isThisPc && curNorm === key;
              const isOpen = expanded.has(key);
              return (
                <div key={bm}>
                  <div
                    className="group relative w-full h-[30px] flex items-center rounded-[7px] transition-colors"
                    style={{
                      background: active ? 'var(--bg-raised)' : 'transparent',
                      boxShadow: active ? 'inset 0 1px 0 rgba(255,255,255,0.05)' : 'none',
                    }}
                    onMouseEnter={(e) => {
                      if (!active) e.currentTarget.style.background = 'var(--bg-hover)';
                    }}
                    onMouseLeave={(e) => {
                      if (!active) e.currentTarget.style.background = 'transparent';
                    }}
                  >
                    <button
                      type="button"
                      title={isOpen ? 'Collapse' : 'Expand subfolders'}
                      onClick={() => toggleExpand(bm)}
                      className="gf-focus w-[20px] h-full flex items-center justify-center bg-transparent border-0 cursor-pointer shrink-0 pl-[2px]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      {isOpen ? <ChevronDown size={11} /> : <ChevronRight size={11} />}
                    </button>
                    <button
                      type="button"
                      onClick={() => onNavigate(bm)}
                      className="gf-focus flex-1 min-w-0 h-full flex items-center gap-[8px] pr-[4px] text-left text-[13px] cursor-pointer bg-transparent border-0"
                      style={{
                        color: active ? 'var(--text-primary)' : 'var(--text-secondary)',
                        fontWeight: active ? 500 : 400,
                      }}
                    >
                      <Pin
                        size={13.5}
                        strokeWidth={1.6}
                        className="shrink-0"
                        style={{ color: active ? 'var(--text-primary)' : 'var(--text-muted)' }}
                      />
                      <span className="truncate">{label}</span>
                    </button>
                    <button
                      type="button"
                      title="Unpin"
                      onClick={(e) => {
                        e.stopPropagation();
                        onUnpin(bm);
                      }}
                      className="gf-focus opacity-0 group-hover:opacity-100 mr-[6px] w-[20px] h-[20px] rounded-[4px] flex items-center justify-center cursor-pointer bg-transparent border-0 transition-opacity hover:bg-[var(--bg-card)]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      <X size={12} />
                    </button>
                  </div>
                  {renderTreeChildren(bm, 1)}
                </div>
              );
            })}
          </div>
        </>
      )}

      {/* Recent opened */}
      {showRecent && recentItems.length > 0 && (
        <>
          <div className="my-[9px] mx-[10px] h-px" style={{ background: 'var(--border)' }} />
          <div className="px-[10px] h-[22px] flex items-center justify-between">
            <button
              type="button"
              onClick={() => setRecentExpanded((v) => !v)}
              className="gf-focus flex items-center gap-[5px] text-[12px] bg-transparent border-0 cursor-pointer p-0"
              style={{ color: 'var(--text-muted)' }}
            >
              {recentExpanded ? <ChevronDown size={11} /> : <ChevronRight size={11} />}
              <span>Recent</span>
            </button>
            <button
              type="button"
              onClick={onClearRecent}
              className="gf-focus text-[12px] bg-transparent border-0 cursor-pointer hover:underline p-0"
              style={{ color: 'var(--text-muted)' }}
            >
              Clear
            </button>
          </div>
          {recentExpanded && (
            <div className="flex flex-col gap-[1px] mt-[3px]">
              {recentItems.map((item) => {
                const active =
                  item.kind === 'dir' && !isThisPc && curNorm === normalizePath(item.path);
                return (
                  <div
                    key={item.path}
                    className="group relative w-full h-[28px] flex items-center rounded-[7px] transition-colors"
                    style={{ background: active ? 'var(--bg-raised)' : 'transparent' }}
                    onMouseEnter={(e) => {
                      if (!active) e.currentTarget.style.background = 'var(--bg-hover)';
                    }}
                    onMouseLeave={(e) => {
                      if (!active) e.currentTarget.style.background = 'transparent';
                    }}
                  >
                    <button
                      type="button"
                      title={item.path}
                      onClick={() => onOpenRecent(item)}
                      className="gf-focus flex-1 min-w-0 h-full flex items-center gap-[8px] pl-[12px] pr-[4px] text-left text-[13px] cursor-pointer bg-transparent border-0"
                      style={{ color: active ? 'var(--text-primary)' : 'var(--text-secondary)' }}
                    >
                      {item.kind === 'dir' ? (
                        <Folder
                          size={13.5}
                          strokeWidth={1.6}
                          className="shrink-0"
                          style={{ color: 'var(--folder-front)' }}
                        />
                      ) : (
                        <Clock
                          size={13.5}
                          strokeWidth={1.6}
                          className="shrink-0"
                          style={{ color: 'var(--text-muted)' }}
                        />
                      )}
                      <span className="truncate">{item.name}</span>
                    </button>
                    <button
                      type="button"
                      title="Remove from Recent"
                      onClick={(e) => {
                        e.stopPropagation();
                        onRemoveRecent(item.path);
                      }}
                      className="gf-focus opacity-0 group-hover:opacity-100 mr-[6px] w-[18px] h-[18px] rounded-[4px] flex items-center justify-center cursor-pointer bg-transparent border-0 transition-opacity hover:bg-[var(--bg-card)]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      <X size={11} />
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </>
      )}

      {/* This PC + expandable Drives */}
      {showDrives && (
      <>
      <div className="my-[9px] mx-[10px] h-px" style={{ background: 'var(--border)' }} />
      <div
        className="relative w-full h-[30px] flex items-center rounded-[7px] transition-colors"
        style={{
          background: isThisPc ? 'var(--bg-raised)' : 'transparent',
          boxShadow: isThisPc ? 'inset 0 1px 0 rgba(255,255,255,0.05)' : 'none',
        }}
      >
        <button
          type="button"
          title={pcExpanded ? 'Collapse' : 'Expand'}
          onClick={() => setPcExpanded((v) => !v)}
          className="gf-focus w-[20px] h-full flex items-center justify-center bg-transparent border-0 cursor-pointer shrink-0 pl-[2px]"
          style={{ color: 'var(--text-muted)' }}
        >
          {pcExpanded ? <ChevronDown size={11} /> : <ChevronRight size={11} />}
        </button>
        <button
          type="button"
          onClick={onSelectThisPc}
          className="gf-focus flex-1 min-w-0 h-full flex items-center gap-[8px] pr-[10px] text-left text-[13px] cursor-pointer bg-transparent border-0"
          style={{
            color: isThisPc ? 'var(--text-primary)' : 'var(--text-secondary)',
            fontWeight: isThisPc ? 500 : 400,
          }}
        >
          <Monitor
            size={15}
            strokeWidth={1.6}
            className="shrink-0"
            style={{ color: isThisPc ? 'var(--text-primary)' : 'var(--text-muted)' }}
          />
          <span className="truncate">This PC</span>
        </button>
      </div>

      {pcExpanded && (
        <div className="flex flex-col gap-[2px] mt-[2px]">
          {drives.map((drive) => {
            const key = normalizePath(drive.mount_point);
            const active = !isThisPc && curNorm === key;
            const isOpen = expanded.has(key);
            const pct = Math.round(drive.used_fraction * 100);
            const isLow = drive.used_fraction > 0.88;
            return (
              <div key={drive.mount_point}>
                  <div
                    data-drop-dir={isDragging ? drive.mount_point : undefined}
                    data-drop-label={isDragging ? drive.name : undefined}
                    className="relative w-full py-[6px] pr-[8px] rounded-[7px] transition-colors flex items-start"
                    style={{
                      paddingLeft: 10,
                      background: active ? 'var(--bg-raised)' : 'transparent',
                      boxShadow: active ? 'inset 0 1px 0 rgba(255,255,255,0.05)' : 'none',
                    }}
                    onMouseEnter={(e) => {
                      if (!isDragging && !active) {
                        e.currentTarget.style.background = 'var(--bg-hover)';
                      }
                    }}
                    onMouseLeave={(e) => {
                      if (!isDragging) {
                        e.currentTarget.style.background = active ? 'var(--bg-raised)' : 'transparent';
                      }
                    }}
                  >
                  <button
                    type="button"
                    title={isOpen ? 'Collapse' : 'Expand subfolders'}
                    onClick={() => toggleExpand(drive.mount_point)}
                    className="gf-focus w-[18px] h-[20px] flex items-center justify-center bg-transparent border-0 cursor-pointer shrink-0"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    {isOpen ? <ChevronDown size={11} /> : <ChevronRight size={11} />}
                  </button>
                  <button
                    type="button"
                    onClick={() => onNavigate(drive.mount_point)}
                    className="gf-focus flex-1 min-w-0 text-left bg-transparent border-0 cursor-pointer flex flex-col gap-[4px] p-0"
                  >
                    <div className="flex items-center gap-[7px] w-full">
                      <HardDrive
                        size={14}
                        strokeWidth={1.6}
                        className="shrink-0"
                        style={{ color: active ? 'var(--text-primary)' : 'var(--text-muted)' }}
                      />
                      <span
                        className="truncate text-[13px] flex-1"
                        style={{ color: active ? 'var(--text-primary)' : 'var(--text-secondary)' }}
                      >
                        {drive.name}
                      </span>
                      <span
                        className="font-mono-num text-[12px] shrink-0"
                        style={{ color: isLow ? 'var(--danger)' : 'var(--text-muted)' }}
                      >
                        {pct}%
                      </span>
                    </div>
                    <div className="pl-[21px] w-full flex flex-col gap-[3px]">
                      <div
                        className="w-full h-[3px] rounded-full overflow-hidden"
                        style={{ background: 'rgba(128,128,138,0.22)' }}
                      >
                        <div
                          className="h-full rounded-full origin-left transition-transform duration-200"
                          style={{
                            transform: `scaleX(${Math.max(0.02, Math.min(1, pct / 100))})`,
                            background: isLow ? 'var(--danger-muted)' : 'var(--accent)',
                          }}
                        />
                      </div>
                      <span className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                        {formatBytes(drive.available_bytes, sizeUnits)} free
                      </span>
                    </div>
                  </button>
                </div>
                {renderTreeChildren(drive.mount_point, 2)}
              </div>
            );
          })}
        </div>
      )}
      </>
      )}
    </aside>
    <div
      className="gf-resize-handle"
      data-resizing={resizing ? 'true' : undefined}
      onPointerDown={startResize}
      title="Drag to resize sidebar"
    />
    </div>
  );
}
