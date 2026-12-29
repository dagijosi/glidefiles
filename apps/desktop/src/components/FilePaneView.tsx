import { useEffect, useMemo, useRef, useState } from 'react';
import { useVirtualizer } from '@tanstack/react-virtual';
import { Archive, ChevronDown, ChevronUp, Folder, Search } from 'lucide-react';
import type {
  DateFormatMode,
  FileTagDef,
  FolderStyleId,
  SelectionStyleId,
  SizeUnitsMode,
} from '../preferences';
import { DEFAULT_TAGS } from '../preferences';
import type { FileEntry, SortColumn, SortDirection, ViewMode } from '../types';
import { entryTypeLabel, formatBytes, formatGridName, formatTimestamp } from '../utils';
import { FileIcon } from './FileIcon';

interface FilePaneViewProps {
  entries: FileEntry[];
  viewMode: ViewMode;
  iconSize: 'medium' | 'large';
  folderStyle?: FolderStyleId;
  rowHeight?: number;
  zebraRows?: boolean;
  showExtensions?: boolean;
  singleClickOpen?: boolean;
  dateFormat?: DateFormatMode;
  sizeUnits?: SizeUnitsMode;
  selectionStyle?: SelectionStyleId;
  gridLabelLines?: 1 | 2;
  gridGap?: number;
  tags?: FileTagDef[];
  fileTags?: Record<string, string>;
  draggingPaths?: string[];
  onStartDrag?: (e: React.PointerEvent, entry: FileEntry) => void;
  selectedPaths: Set<string>;
  lastSelectedPath: string | null;
  sortCol: SortColumn;
  sortDir: SortDirection;
  isLoading: boolean;
  isSearching: boolean;
  error: string | null;
  hasFilter: boolean;
  archiveInner: string | null;
  onExitArchive: () => void;
  onSort: (col: SortColumn) => void;
  onSelect: (entry: FileEntry, ctrl: boolean, shift: boolean) => void;
  onOpen: (entry: FileEntry) => void;
  onContextMenu: (e: React.MouseEvent, entry: FileEntry) => void;
  onBgContextMenu?: (e: React.MouseEvent) => void;
  onClearSelection: () => void;
}

const GRID_PAD_X = 10;
const GRID_PAD_TOP = 10;

export function FilePaneView({
  entries,
  viewMode,
  iconSize,
  folderStyle = 'anodized',
  rowHeight = 32,
  zebraRows = true,
  showExtensions = true,
  singleClickOpen = false,
  dateFormat = 'absolute',
  sizeUnits = 'binary',
  selectionStyle = 'bar',
  gridLabelLines = 2,
  gridGap: gridGapPref = 8,
  tags = DEFAULT_TAGS,
  fileTags = {},
  draggingPaths = [],
  onStartDrag,
  selectedPaths,
  lastSelectedPath,
  sortCol,
  sortDir,
  isLoading,
  isSearching,
  error,
  hasFilter,
  archiveInner,
  onExitArchive,
  onSort,
  onSelect,
  onOpen,
  onContextMenu,
  onBgContextMenu,
  onClearSelection,
}: FilePaneViewProps) {
  const displayLabel = (entry: FileEntry) => {
    if (showExtensions || entry.kind === 'dir') return entry.name;
    const dot = entry.name.lastIndexOf('.');
    return dot > 0 ? entry.name.slice(0, dot) : entry.name;
  };
  const tagColorFor = (path: string): string | null => {
    const id = fileTags[path];
    if (!id) return null;
    return tags.find((t) => t.id === id)?.color ?? null;
  };
  const isDragging = draggingPaths.length > 0;
  const isLarge = iconSize === 'large';
  const tileW = isLarge ? 120 : 98;
  const gridTileH = isLarge ? (gridLabelLines === 1 ? 94 : 124) : gridLabelLines === 1 ? 74 : 106;
  const gridIconPx = isLarge ? 68 : 52;
  const minGap = Math.max(4, gridGapPref - 2);
  const maxGap = Math.max(minGap, gridGapPref + 10);
  const gridRowGap = Math.max(4, Math.min(20, gridGapPref));
  const scrollRef = useRef<HTMLDivElement>(null);
  const [containerW, setContainerW] = useState(960);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const update = () => {
      const w = el.clientWidth;
      if (w > 0) setContainerW(w);
    };
    const ro = new ResizeObserver(update);
    ro.observe(el);
    update();
    return () => ro.disconnect();
  }, []);

  const showType = containerW >= 620;
  const showModified = containerW >= 440;

  // Windows Explorer-style distributed gutters:
  // Keeps each tile compact & snug while dividing leftover width evenly between columns
  // (capped so items never drift too far apart on ultrawide windows).
  const { gridCols, gridGap } = useMemo(() => {
    const avail = Math.max(tileW, containerW - GRID_PAD_X * 2);
    const cols = Math.max(1, Math.floor((avail + minGap) / (tileW + minGap)));
    if (cols <= 1) return { gridCols: 1, gridGap: minGap };
    const leftover = avail - cols * tileW;
    const gap = Math.min(maxGap, Math.max(minGap, Math.floor(leftover / (cols - 1))));
    return { gridCols: cols, gridGap: gap };
  }, [containerW, tileW, minGap, maxGap]);

  const gridRowCount = Math.ceil(entries.length / gridCols);

  const listVirtualizer = useVirtualizer({
    count: viewMode === 'list' ? entries.length : 0,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => rowHeight,
    overscan: 14,
  });

  const gridVirtualizer = useVirtualizer({
    count: viewMode === 'grid' ? gridRowCount : 0,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => gridTileH + gridRowGap,
    overscan: 6,
  });

  // Re-measure cleanly whenever columns, icon size, or view change so resizing never leaves blank vertical gaps.
  useEffect(() => {
    if (viewMode === 'grid') gridVirtualizer.measure();
    else listVirtualizer.measure();
  }, [gridCols, gridTileH, gridRowGap, rowHeight, viewMode, entries.length, gridVirtualizer, listVirtualizer]);

  // Full arrow-key navigation inside the file pane (Up/Down/Left/Right/Home/End/Enter).
  const handlePaneKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (entries.length === 0) return;
    const tag = (e.target as HTMLElement | null)?.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA') return;

    let idx = lastSelectedPath ? entries.findIndex((x) => x.path === lastSelectedPath) : -1;
    let nextIdx = idx;

    if (e.key === 'ArrowDown') {
      e.preventDefault();
      nextIdx = idx < 0 ? 0 : Math.min(entries.length - 1, idx + (viewMode === 'grid' ? gridCols : 1));
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      nextIdx = idx < 0 ? 0 : Math.max(0, idx - (viewMode === 'grid' ? gridCols : 1));
    } else if (e.key === 'ArrowRight' && viewMode === 'grid') {
      e.preventDefault();
      nextIdx = idx < 0 ? 0 : Math.min(entries.length - 1, idx + 1);
    } else if (e.key === 'ArrowLeft' && viewMode === 'grid') {
      e.preventDefault();
      nextIdx = idx < 0 ? 0 : Math.max(0, idx - 1);
    } else if (e.key === 'Home') {
      e.preventDefault();
      nextIdx = 0;
    } else if (e.key === 'End') {
      e.preventDefault();
      nextIdx = entries.length - 1;
    } else if (e.key === 'Enter' && idx >= 0) {
      e.preventDefault();
      onOpen(entries[idx]);
      return;
    } else {
      return;
    }

    if (nextIdx !== idx && entries[nextIdx]) {
      onSelect(entries[nextIdx], false, e.shiftKey);
      if (viewMode === 'list') {
        listVirtualizer.scrollToIndex(nextIdx, { align: 'auto' });
      } else {
        gridVirtualizer.scrollToIndex(Math.floor(nextIdx / gridCols), { align: 'auto' });
      }
    }
  };

  const SortChevron = ({ col }: { col: SortColumn }) =>
    sortCol === col ? (
      sortDir === 'asc' ? (
        <ChevronUp size={13} style={{ color: 'var(--accent)' }} />
      ) : (
        <ChevronDown size={13} style={{ color: 'var(--accent)' }} />
      )
    ) : null;

  return (
    <div
      className="h-full w-full flex flex-col min-h-0 outline-none relative overflow-hidden"
      style={{ background: 'var(--bg-panel)' }}
      tabIndex={0}
      onKeyDown={handlePaneKeyDown}
    >
      {/* Subtle optional background image + CSS pattern layer (auto-disabled on High Contrast) */}
      <div className="gf-file-area-bg" aria-hidden="true">
        <div className="gf-file-area-bg-image" />
        <div className="gf-file-area-bg-pattern" />
      </div>
      {/* Archive banner */}
      {archiveInner !== null && (
        <div
          className="mx-[12px] mt-[8px] px-[12px] py-[6px] rounded-[7px] flex items-center justify-between shrink-0"
          style={{
            background: 'var(--accent-soft)',
            border: '1px solid var(--border-strong)',
          }}
        >
          <div className="flex items-center gap-[8px] text-[13px]">
            <Archive size={14} style={{ color: 'var(--accent)' }} />
            <span>Reading archive (read-only)</span>
          </div>
          <button
            type="button"
            onClick={onExitArchive}
            className="gf-press gf-focus text-[12px] px-[8px] py-[2px] rounded-[5px] cursor-pointer border-0"
            style={{ background: 'var(--bg-raised)', color: 'var(--text-primary)' }}
          >
            Exit archive
          </button>
        </div>
      )}

      {/* List view solid opaque header (never collides with scrolled rows) */}
      {viewMode === 'list' && !error && entries.length > 0 && (
        <div
          className="h-[32px] px-[12px] flex items-center gap-[12px] shrink-0 text-[12px]"
          style={{
            background: 'var(--bg-header)',
            borderBottom: '1px solid var(--border)',
            color: 'var(--text-secondary)',
          }}
        >
          <button
            type="button"
            onClick={() => onSort('name')}
            className="gf-focus flex-1 min-w-0 h-full flex items-center gap-[5px] text-left bg-transparent border-0 cursor-pointer"
            style={{ color: sortCol === 'name' ? 'var(--text-primary)' : 'var(--text-secondary)' }}
          >
            <span>Name</span>
            <SortChevron col="name" />
          </button>
          <button
            type="button"
            onClick={() => onSort('size')}
            className="gf-focus w-[92px] shrink-0 h-full flex items-center justify-end gap-[5px] bg-transparent border-0 cursor-pointer"
            style={{ color: sortCol === 'size' ? 'var(--text-primary)' : 'var(--text-secondary)' }}
          >
            <SortChevron col="size" />
            <span>Size</span>
          </button>
          {showType && (
            <button
              type="button"
              onClick={() => onSort('type')}
              className="gf-focus w-[112px] shrink-0 h-full flex items-center gap-[5px] text-left bg-transparent border-0 cursor-pointer"
              style={{ color: sortCol === 'type' ? 'var(--text-primary)' : 'var(--text-secondary)' }}
            >
              <span>Type</span>
              <SortChevron col="type" />
            </button>
          )}
          {showModified && (
            <button
              type="button"
              onClick={() => onSort('modified')}
              className="gf-focus w-[144px] shrink-0 h-full flex items-center gap-[5px] text-left bg-transparent border-0 cursor-pointer"
              style={{
                color: sortCol === 'modified' ? 'var(--text-primary)' : 'var(--text-secondary)',
              }}
            >
              <span>Modified</span>
              <SortChevron col="modified" />
            </button>
          )}
        </div>
      )}

      {/* Main scrollable virtualized content */}
      <div
        ref={scrollRef}
        className="flex-1 min-h-0 overflow-auto relative z-[1]"
        onClick={(e) => {
          if (e.target === e.currentTarget) onClearSelection();
        }}
        onContextMenu={(e) => {
          if (e.defaultPrevented) return;
          e.preventDefault();
          onBgContextMenu?.(e);
        }}
      >
        {error ? (
          <div className="p-[24px] text-[13px]" style={{ color: 'var(--danger)' }}>
            {error}
          </div>
        ) : entries.length === 0 ? (
          <div className="h-full w-full flex flex-col items-center justify-center gap-[10px]">
            {isLoading || isSearching ? (
              <div className="text-[13px]" style={{ color: 'var(--text-secondary)' }}>
                {isSearching ? 'Searching subfolders…' : 'Loading folder…'}
              </div>
            ) : (
              <>
                <div
                  className="w-[40px] h-[40px] rounded-[10px] flex items-center justify-center"
                  style={{ background: 'var(--bg-card)', color: 'var(--text-muted)' }}
                >
                  {hasFilter ? <Search size={19} strokeWidth={1.5} /> : <Folder size={19} strokeWidth={1.5} />}
                </div>
                <div className="text-[13px]" style={{ color: 'var(--text-secondary)' }}>
                  {hasFilter ? 'No results found' : 'This folder is empty'}
                </div>
              </>
            )}
          </div>
        ) : viewMode === 'list' ? (
          <div
            style={{
              height: listVirtualizer.getTotalSize(),
              width: '100%',
              position: 'relative',
            }}
          >
            {listVirtualizer.getVirtualItems().map((vRow) => {
              const entry = entries[vRow.index];
              const selected = selectedPaths.has(entry.path);
              const alt = zebraRows && vRow.index % 2 === 1;
              const tagColor = tagColorFor(entry.path);
              const canDropHere =
                isDragging &&
                entry.kind === 'dir' &&
                !entry.archive_root &&
                !draggingPaths.includes(entry.path);
              const isDraggedSource = isDragging && draggingPaths.includes(entry.path);
              return (
                <div
                  key={entry.path}
                  role="row"
                  tabIndex={0}
                  title={entry.name}
                  data-drop-dir={canDropHere ? entry.path : undefined}
                  data-drop-label={canDropHere ? entry.name : undefined}
                  onPointerDown={(e) => {
                    if (e.button === 0 && !entry.archive_root && onStartDrag) {
                      onStartDrag(e, entry);
                    }
                  }}
                  onClick={(e) => {
                    e.stopPropagation();
                    if (singleClickOpen && !e.ctrlKey && !e.metaKey && !e.shiftKey) {
                      onOpen(entry);
                    } else {
                      onSelect(entry, e.ctrlKey || e.metaKey, e.shiftKey);
                    }
                  }}
                  onDoubleClick={() => {
                    if (!singleClickOpen) onOpen(entry);
                  }}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    e.stopPropagation();
                    onContextMenu(e, entry);
                  }}
                  className={`gf-focus absolute left-[4px] right-[4px] px-[8px] flex items-center gap-[12px] rounded-[6px] cursor-pointer transition-colors ${isDraggedSource ? 'gf-drag-source' : ''}`}
                  style={{
                    top: vRow.start,
                    height: rowHeight - 1,
                    background:
                      selected && selectionStyle !== 'outline'
                        ? 'var(--accent-selected)'
                        : alt
                        ? 'var(--bg-row-alt)'
                        : 'transparent',
                    boxShadow:
                      selected && selectionStyle === 'outline'
                        ? 'inset 0 0 0 1.5px var(--accent)'
                        : 'none',
                  }}
                  onMouseEnter={(e) => {
                    if (!isDragging && !selected) {
                      e.currentTarget.style.background = 'var(--bg-hover)';
                    }
                  }}
                  onMouseLeave={(e) => {
                    if (!isDragging) {
                      e.currentTarget.style.background =
                        selected && selectionStyle !== 'outline'
                          ? 'var(--accent-selected)'
                          : alt
                          ? 'var(--bg-row-alt)'
                          : 'transparent';
                    }
                  }}
                >
                  {selected && selectionStyle === 'bar' && (
                    <span
                      className="absolute left-0 top-[6px] bottom-[6px] w-[3px] rounded-full"
                      style={{ background: 'var(--accent)' }}
                    />
                  )}
                  <div className="flex-1 min-w-0 flex items-center gap-[10px]">
                    <FileIcon entry={entry} size={18} folderStyle={folderStyle} />
                    {tagColor && (
                      <span
                        className="w-[7px] h-[7px] rounded-full shrink-0"
                        style={{ background: tagColor }}
                      />
                    )}
                    <span
                      className="truncate text-[13px]"
                      style={{ color: entry.is_hidden ? 'var(--text-muted)' : 'var(--text-primary)' }}
                    >
                      {displayLabel(entry)}
                    </span>
                  </div>
                  <div
                    className="w-[92px] shrink-0 text-right font-mono-num text-[12px]"
                    style={{ color: 'var(--text-secondary)' }}
                  >
                    {entry.kind === 'dir' ? '—' : formatBytes(entry.size, sizeUnits)}
                  </div>
                  {showType && (
                    <div
                      className="w-[112px] shrink-0 truncate text-[12px]"
                      style={{ color: 'var(--text-secondary)' }}
                    >
                      {entryTypeLabel(entry)}
                    </div>
                  )}
                  {showModified && (
                    <div
                      className="w-[144px] shrink-0 font-mono-num text-[12px]"
                      style={{ color: 'var(--text-secondary)' }}
                    >
                      {formatTimestamp(entry.modified_epoch_secs, dateFormat)}
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        ) : (
          <div
            style={{
              height: gridVirtualizer.getTotalSize() + GRID_PAD_TOP + 8,
              width: '100%',
              position: 'relative',
            }}
          >
            {gridVirtualizer.getVirtualItems().map((vRow) => {
              const startIdx = vRow.index * gridCols;
              const slice = entries.slice(startIdx, startIdx + gridCols);
              return (
                <div
                  key={vRow.index}
                  className="flex items-start absolute"
                  style={{
                    top: GRID_PAD_TOP + vRow.start,
                    left: GRID_PAD_X,
                    gap: gridGap,
                  }}
                >
                  {slice.map((entry) => {
                    const selected = selectedPaths.has(entry.path);
                    const tagColor = tagColorFor(entry.path);
                    const canDropHere =
                      isDragging &&
                      entry.kind === 'dir' &&
                      !entry.archive_root &&
                      !draggingPaths.includes(entry.path);
                    const isDraggedSource = isDragging && draggingPaths.includes(entry.path);
                    return (
                      <div
                        key={entry.path}
                        role="gridcell"
                        tabIndex={0}
                        title={entry.name}
                        data-drop-dir={canDropHere ? entry.path : undefined}
                        data-drop-label={canDropHere ? entry.name : undefined}
                        onPointerDown={(e) => {
                          if (e.button === 0 && !entry.archive_root && onStartDrag) {
                            onStartDrag(e, entry);
                          }
                        }}
                        onClick={(e) => {
                          e.stopPropagation();
                          if (singleClickOpen && !e.ctrlKey && !e.metaKey && !e.shiftKey) {
                            onOpen(entry);
                          } else {
                            onSelect(entry, e.ctrlKey || e.metaKey, e.shiftKey);
                          }
                        }}
                        onDoubleClick={() => {
                          if (!singleClickOpen) onOpen(entry);
                        }}
                        onContextMenu={(e) => {
                          e.preventDefault();
                          e.stopPropagation();
                          onContextMenu(e, entry);
                        }}
                        className={`group gf-focus relative flex flex-col items-center rounded-[8px] px-[3px] pt-[4px] pb-[3px] cursor-pointer transition-colors shrink-0 ${isDraggedSource ? 'gf-drag-source' : ''}`}
                        style={{
                          width: tileW,
                          height: gridTileH,
                          background: selected ? 'var(--accent-selected)' : 'transparent',
                          boxShadow: selected ? 'inset 0 0 0 1px var(--accent)' : 'none',
                        }}
                        onMouseEnter={(e) => {
                          if (!isDragging && !selected) {
                            e.currentTarget.style.background = 'var(--bg-hover)';
                          }
                        }}
                        onMouseLeave={(e) => {
                          if (!isDragging) {
                            if (!selected) {
                              e.currentTarget.style.background = 'transparent';
                              e.currentTarget.style.boxShadow = 'none';
                            } else {
                              e.currentTarget.style.background = 'var(--accent-selected)';
                              e.currentTarget.style.boxShadow = 'inset 0 0 0 1px var(--accent)';
                            }
                          }
                        }}
                      >
                        {tagColor && (
                          <span
                            className="absolute top-[6px] right-[6px] w-[7px] h-[7px] rounded-full"
                            style={{ background: tagColor }}
                          />
                        )}
                        <FileIcon entry={entry} size={gridIconPx} folderStyle={folderStyle} />
                        <span
                          className={`${gridLabelLines === 1 ? 'grid-clamp-1' : 'grid-clamp-2'} text-center text-[12px] w-full px-[2px]`}
                          style={{
                            marginTop: isLarge ? 5 : 4,
                            color: entry.is_hidden ? 'var(--text-muted)' : 'var(--text-primary)',
                          }}
                        >
                          {gridLabelLines === 1
                            ? formatGridName(displayLabel(entry), isLarge ? 24 : 18)
                            : displayLabel(entry)}
                        </span>
                      </div>
                    );
                  })}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
