import { ClipboardPaste, Copy, Scissors, Trash2, X } from 'lucide-react';
import type { ClipboardHistoryEntry } from '../types';
import { pathTitle } from '../utils';

function formatRelativeTime(ts: number): string {
  const diffSec = Math.max(0, Math.floor((Date.now() - ts) / 1000));
  if (diffSec < 60) return 'just now';
  if (diffSec < 3600) return `${Math.floor(diffSec / 60)}m ago`;
  if (diffSec < 86400) return `${Math.floor(diffSec / 3600)}h ago`;
  return `${Math.floor(diffSec / 86400)}d ago`;
}

export function ClipboardHistoryPanel({
  items,
  canPasteHere,
  onPasteItem,
  onCopyToClipboard,
  onRemoveItem,
  onClearAll,
  onClose,
}: {
  items: ClipboardHistoryEntry[];
  canPasteHere: boolean;
  onPasteItem: (entry: ClipboardHistoryEntry) => void;
  onCopyToClipboard: (entry: ClipboardHistoryEntry) => void;
  onRemoveItem: (id: string) => void;
  onClearAll: () => void;
  onClose: () => void;
}) {
  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-[20px]"
      style={{ background: 'var(--scrim)' }}
      onMouseDown={onClose}
    >
      <div
        className="gf-popover-enter w-full max-w-[460px] max-h-[75vh] rounded-[12px] flex flex-col overflow-hidden"
        style={{
          background: 'var(--bg-card)',
          border: '1px solid var(--border-strong)',
          boxShadow: 'var(--shadow-float)',
        }}
        onMouseDown={(e) => e.stopPropagation()}
      >
        <div
          className="h-[44px] px-[14px] flex items-center justify-between gap-[10px] shrink-0"
          style={{ borderBottom: '1px solid var(--border)' }}
        >
          <div className="flex items-center gap-[8px] min-w-0">
            <ClipboardPaste size={15} style={{ color: 'var(--accent)' }} />
            <span className="text-[13px] font-medium" style={{ color: 'var(--text-primary)' }}>
              Clipboard history
            </span>
            <span
              className="font-mono-num text-[12px]"
              style={{ color: 'var(--text-muted)' }}
            >
              ({items.length})
            </span>
          </div>
          <div className="flex items-center gap-[6px]">
            {items.length > 0 && (
              <button
                type="button"
                onClick={onClearAll}
                className="gf-press gf-focus h-[24px] px-[8px] rounded-[5px] text-[12px] cursor-pointer bg-transparent border-0 hover:bg-[var(--bg-hover)]"
                style={{ color: 'var(--text-muted)' }}
              >
                Clear all
              </button>
            )}
            <button
              type="button"
              title="Close (Esc)"
              onClick={onClose}
              className="gf-press gf-focus w-[26px] h-[26px] rounded-[6px] flex items-center justify-center cursor-pointer bg-transparent border-0 hover:bg-[var(--bg-hover)]"
              style={{ color: 'var(--text-muted)' }}
            >
              <X size={14} />
            </button>
          </div>
        </div>

        <div className="flex-1 min-h-0 overflow-y-auto p-[10px] flex flex-col gap-[6px]">
          {items.length === 0 ? (
            <div className="py-[34px] text-center flex flex-col items-center gap-[8px]">
              <div
                className="w-[38px] h-[38px] rounded-[10px] flex items-center justify-center"
                style={{ background: 'var(--bg-raised)', color: 'var(--text-muted)' }}
              >
                <Copy size={18} strokeWidth={1.5} />
              </div>
              <div className="text-[13px]" style={{ color: 'var(--text-secondary)' }}>
                No clipboard history yet
              </div>
              <div className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                Press Ctrl+C or Ctrl+X on files to save them here.
              </div>
            </div>
          ) : (
            items.map((entry) => {
              const firstName = pathTitle(entry.paths[0] ?? '', null);
              const extraCount = entry.paths.length - 1;
              return (
                <div
                  key={entry.id}
                  className="p-[9px] rounded-[8px] flex items-center justify-between gap-[10px]"
                  style={{
                    background: 'var(--bg-raised)',
                    border: '1px solid var(--border)',
                  }}
                >
                  <div className="flex items-start gap-[9px] min-w-0 flex-1">
                    <div
                      className="w-[26px] h-[26px] rounded-[6px] flex items-center justify-center shrink-0 mt-[1px]"
                      style={{ background: 'var(--bg-card)', color: 'var(--accent)' }}
                    >
                      {entry.isCut ? <Scissors size={13} /> : <Copy size={13} />}
                    </div>
                    <div className="min-w-0 flex-1">
                      <div
                        className="text-[13px] font-medium truncate"
                        style={{ color: 'var(--text-primary)' }}
                      >
                        {firstName}
                        {extraCount > 0 ? ` + ${extraCount} more` : ''}
                      </div>
                      <div
                        className="text-[12px] font-mono-num truncate mt-[1px]"
                        style={{ color: 'var(--text-muted)' }}
                      >
                        {entry.isCut ? 'Cut' : 'Copied'} · {entry.paths.length}{' '}
                        {entry.paths.length === 1 ? 'item' : 'items'} ·{' '}
                        {formatRelativeTime(entry.timestamp)}
                      </div>
                    </div>
                  </div>
                  <div className="flex items-center gap-[4px] shrink-0">
                    {canPasteHere && (
                      <button
                        type="button"
                        onClick={() => onPasteItem(entry)}
                        className="gf-press gf-focus h-[26px] px-[9px] rounded-[6px] text-[12px] font-medium cursor-pointer border-0"
                        style={{ background: 'var(--accent)', color: 'var(--on-accent)' }}
                      >
                        Paste
                      </button>
                    )}
                    <button
                      type="button"
                      title="Set as active clipboard"
                      onClick={() => onCopyToClipboard(entry)}
                      className="gf-press gf-focus w-[26px] h-[26px] rounded-[6px] flex items-center justify-center cursor-pointer bg-transparent border-0 hover:bg-[var(--bg-hover)]"
                      style={{ color: 'var(--text-secondary)' }}
                    >
                      <Copy size={13} />
                    </button>
                    <button
                      type="button"
                      title="Remove from history"
                      onClick={() => onRemoveItem(entry.id)}
                      className="gf-press gf-focus w-[26px] h-[26px] rounded-[6px] flex items-center justify-center cursor-pointer bg-transparent border-0 hover:bg-[var(--bg-hover)] hover:text-[var(--danger)]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      <Trash2 size={12.5} />
                    </button>
                  </div>
                </div>
              );
            })
          )}
        </div>

        <div
          className="h-[34px] px-[14px] flex items-center justify-between text-[12px] shrink-0"
          style={{ borderTop: '1px solid var(--border)', color: 'var(--text-muted)' }}
        >
          <span>Synced with Windows clipboard</span>
          <span className="font-mono-num">Ctrl+Shift+V</span>
        </div>
      </div>
    </div>
  );
}
