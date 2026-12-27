import { useState } from 'react';
import { FolderCheck, X } from 'lucide-react';
import { api } from '../api';

export function DefaultExplorerBanner({
  onSetDefault,
  onDismiss,
  onDontAskAgain,
}: {
  onSetDefault: () => void;
  onDismiss: () => void;
  onDontAskAgain: () => void;
}) {
  const [busy, setBusy] = useState(false);

  const handleEnable = async () => {
    setBusy(true);
    try {
      await api.setDefaultExplorer(true);
      onSetDefault();
    } catch {
      onDismiss();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className="gf-popover-enter fixed left-[18px] bottom-[40px] z-40 w-[min(360px,calc(100vw-36px))] p-[14px] rounded-[11px] flex flex-col gap-[10px]"
      style={{
        background: 'var(--bg-toolbar)',
        border: '1px solid var(--border-strong)',
        boxShadow: 'var(--shadow-float)',
      }}
      role="dialog"
      aria-label="Default folder explorer prompt"
    >
      <div className="flex items-start justify-between gap-[10px]">
        <div className="flex items-start gap-[10px] min-w-0">
          <div
            className="w-[30px] h-[30px] rounded-[8px] flex items-center justify-center shrink-0 mt-[1px]"
            style={{
              background: 'var(--accent-soft)',
              color: 'var(--accent)',
            }}
          >
            <FolderCheck size={16} strokeWidth={1.7} />
          </div>
          <div className="min-w-0">
            <div className="text-[13px] font-medium" style={{ color: 'var(--text-primary)' }}>
              Make GlideFiles your default folder explorer?
            </div>
            <div className="text-[12px] mt-[2px]" style={{ color: 'var(--text-muted)' }}>
              Folders will open in GlideFiles. You can restore Windows Explorer anytime in Settings.
            </div>
          </div>
        </div>
        <button
          type="button"
          aria-label="Dismiss"
          onClick={onDismiss}
          className="gf-press gf-focus w-[22px] h-[22px] rounded-[5px] flex items-center justify-center bg-transparent border-0 cursor-pointer hover:bg-[var(--bg-hover)] shrink-0"
          style={{ color: 'var(--text-muted)' }}
        >
          <X size={13} />
        </button>
      </div>

      <div className="flex items-center justify-between gap-[8px]">
        <button
          type="button"
          onClick={onDontAskAgain}
          className="gf-focus text-[11.5px] bg-transparent border-0 cursor-pointer px-[4px] py-[2px] rounded-[4px] hover:underline"
          style={{ color: 'var(--text-muted)' }}
        >
          Don&apos;t ask again
        </button>
        <div className="flex items-center gap-[6px]">
          <button
            type="button"
            onClick={onDismiss}
            className="gf-press gf-focus h-[28px] px-[10px] rounded-[6px] text-[12px] cursor-pointer"
            style={{
              background: 'var(--bg-card)',
              border: '1px solid var(--border)',
              color: 'var(--text-secondary)',
            }}
          >
            Not now
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={handleEnable}
            className="gf-press gf-focus h-[28px] px-[12px] rounded-[6px] text-[12px] font-medium cursor-pointer border-0 disabled:opacity-60"
            style={{
              background: 'var(--accent)',
              color: 'var(--on-accent)',
            }}
          >
            {busy ? 'Applying…' : 'Set as default'}
          </button>
        </div>
      </div>
    </div>
  );
}
