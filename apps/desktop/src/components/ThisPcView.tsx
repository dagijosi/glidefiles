import { HardDrive } from 'lucide-react';
import type { DriveInfo } from '../types';
import { formatBytes } from '../utils';

interface ThisPcViewProps {
  drives: DriveInfo[];
  onOpenDrive: (mountPoint: string) => void;
}

export function ThisPcView({ drives, onOpenDrive }: ThisPcViewProps) {
  return (
    <div
      className="h-full w-full overflow-y-auto px-[24px] py-[20px]"
      style={{ background: 'var(--bg-panel)' }}
    >
      <div className="text-[12.5px] mb-[12px]" style={{ color: 'var(--text-secondary)' }}>
        Devices and drives
      </div>
      <div
        className="grid gap-[12px]"
        style={{ gridTemplateColumns: 'repeat(auto-fill, minmax(260px, 320px))' }}
      >
        {drives.map((drive) => {
          const pct = Math.round(drive.used_fraction * 100);
          const isLow = drive.used_fraction > 0.88;
          return (
            <button
              key={drive.mount_point}
              type="button"
              onClick={() => onOpenDrive(drive.mount_point)}
              className="gf-press gf-focus p-[14px] rounded-[10px] text-left cursor-pointer flex items-center gap-[14px] transition-colors"
              style={{
                background: 'var(--bg-card)',
                border: '1px solid var(--border)',
              }}
              onMouseEnter={(e) => {
                e.currentTarget.style.background = 'var(--bg-raised)';
                e.currentTarget.style.borderColor = 'var(--border-strong)';
              }}
              onMouseLeave={(e) => {
                e.currentTarget.style.background = 'var(--bg-card)';
                e.currentTarget.style.borderColor = 'var(--border)';
              }}
            >
              <div
                className="w-[44px] h-[44px] rounded-[10px] flex items-center justify-center shrink-0"
                style={{ background: 'var(--bg-window)' }}
              >
                <HardDrive
                  size={22}
                  strokeWidth={1.6}
                  style={{ color: isLow ? 'var(--danger)' : 'var(--accent)' }}
                />
              </div>
              <div className="flex-1 min-w-0 flex flex-col gap-[6px]">
                <div className="flex items-center justify-between gap-[8px]">
                  <span className="truncate text-[13px] font-medium" style={{ color: 'var(--text-primary)' }}>
                    {drive.name}
                  </span>
                  <span
                    className="font-mono-num text-[12px] shrink-0"
                    style={{ color: isLow ? 'var(--danger)' : 'var(--text-muted)' }}
                  >
                    {pct}%
                  </span>
                </div>
                <div
                  className="w-full h-[5px] rounded-full overflow-hidden"
                  style={{ background: 'rgba(128,128,138,0.22)' }}
                >
                  <div
                    className="h-full rounded-full"
                    style={{
                      width: `${Math.max(2, pct)}%`,
                      background: isLow ? 'var(--danger)' : 'var(--accent)',
                    }}
                  />
                </div>
                <span className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                  {formatBytes(drive.available_bytes)} free of {formatBytes(drive.total_bytes)}
                </span>
              </div>
            </button>
          );
        })}
      </div>
    </div>
  );
}
