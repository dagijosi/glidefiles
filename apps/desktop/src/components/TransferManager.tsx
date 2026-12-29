import { useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { AlertTriangle, Check, ChevronDown, ChevronUp, Loader2, X } from 'lucide-react';
import { api } from '../api';
import type { JobEventPayload } from '../types';
import { formatBytes } from '../utils';

interface TrackedJob extends JobEventPayload {
  updatedAt: number;
}

export function TransferManager({
  onJobDone,
}: {
  onJobDone?: (job: JobEventPayload) => void;
}) {
  const [jobs, setJobs] = useState<TrackedJob[]>([]);
  const [collapsed, setCollapsed] = useState(false);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | null = null;

    listen<JobEventPayload>('job:event', (ev) => {
      if (disposed) return;
      const payload = ev.payload;
      setJobs((prev) => {
        const idx = prev.findIndex((j) => j.id === payload.id);
        const nextJob: TrackedJob = { ...payload, updatedAt: Date.now() };
        if (idx === -1) {
          return [...prev, nextJob];
        }
        const copy = [...prev];
        copy[idx] = nextJob;
        return copy;
      });
      if (payload.state === 'finished' || payload.state === 'failed') {
        onJobDone?.(payload);
        // Auto-clear successful jobs after 5s so the tray stays quiet.
        if (payload.state === 'finished') {
          window.setTimeout(() => {
            if (!disposed) {
              setJobs((prev) => prev.filter((j) => j.id !== payload.id));
            }
          }, 5000);
        }
      }
    })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => {});

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [onJobDone]);

  if (jobs.length === 0) return null;

  const runningCount = jobs.filter((j) => j.state === 'running').length;
  const headerLabel =
    runningCount > 0
      ? `${runningCount} active transfer${runningCount === 1 ? '' : 's'}`
      : 'Transfers';

  return (
    <div
      className="fixed right-[18px] bottom-[88px] z-40 w-[300px] rounded-[10px] overflow-hidden"
      style={{
        background: 'var(--bg-raised)',
        border: '1px solid var(--border-strong)',
        boxShadow: 'var(--shadow-float)',
      }}
    >
      <button
        type="button"
        onClick={() => setCollapsed((v) => !v)}
        className="w-full h-[32px] px-[11px] flex items-center justify-between gap-[8px] text-[12px] font-medium cursor-pointer bg-transparent border-0"
        style={{
          color: 'var(--text-primary)',
          borderBottom: collapsed ? 'none' : '1px solid var(--border)',
        }}
      >
        <div className="flex items-center gap-[7px] min-w-0">
          {runningCount > 0 ? (
            <Loader2 size={13} className="animate-spin shrink-0" style={{ color: 'var(--accent)' }} />
          ) : (
            <Check size={13} className="shrink-0" style={{ color: 'var(--success)' }} />
          )}
          <span className="truncate">{headerLabel}</span>
        </div>
        {collapsed ? <ChevronUp size={13} /> : <ChevronDown size={13} />}
      </button>

      {!collapsed && (
        <div className="max-h-[210px] overflow-y-auto p-[8px] flex flex-col gap-[8px]">
          {jobs.map((job) => {
            const hasBytes = job.bytes_total > 0;
            const fraction = hasBytes
              ? Math.min(1, Math.max(0, job.bytes_done / job.bytes_total))
              : job.total > 0
                ? Math.min(1, Math.max(0, job.done / job.total))
                : 0;
            const pct = Math.round(fraction * 100);
            const remaining = hasBytes ? Math.max(0, job.bytes_total - job.bytes_done) : 0;
            const eta =
              job.state === 'running' && job.speed_bps > 0 && remaining > 0
                ? Math.ceil(remaining / job.speed_bps)
                : null;

            return (
              <div
                key={job.id}
                className="p-[8px] rounded-[7px] flex flex-col gap-[5px]"
                style={{
                  background: 'var(--bg-card)',
                  border: '1px solid var(--border)',
                }}
              >
                <div className="flex items-center justify-between gap-[6px]">
                  <span
                    className="text-[12px] font-medium truncate"
                    style={{ color: 'var(--text-primary)' }}
                  >
                    {job.label}
                  </span>
                  {job.state === 'running' ? (
                    <button
                      type="button"
                      title="Cancel"
                      onClick={() => api.cancelJob(job.id).catch(() => {})}
                      className="gf-focus w-[20px] h-[20px] rounded-[4px] flex items-center justify-center cursor-pointer bg-transparent border-0 shrink-0 hover:bg-[var(--bg-hover)]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      <X size={12} />
                    </button>
                  ) : (
                    <button
                      type="button"
                      title="Dismiss"
                      onClick={() => setJobs((prev) => prev.filter((j) => j.id !== job.id))}
                      className="gf-focus w-[20px] h-[20px] rounded-[4px] flex items-center justify-center cursor-pointer bg-transparent border-0 shrink-0 hover:bg-[var(--bg-hover)]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      <X size={12} />
                    </button>
                  )}
                </div>

                {job.state === 'running' && (
                  <>
                    <div
                      className="h-[4px] w-full rounded-full overflow-hidden"
                      style={{ background: 'var(--bg-raised)' }}
                    >
                      <div
                        className="h-full rounded-full origin-left transition-transform duration-150"
                        style={{
                          transform: `scaleX(${fraction})`,
                          background: 'var(--accent)',
                        }}
                      />
                    </div>
                    <div
                      className="flex items-center justify-between gap-[6px] text-[12px] font-mono-num"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      <span className="truncate">
                        {job.current_item || `${job.done}/${job.total}`}
                      </span>
                      <span className="shrink-0">
                        {pct}%
                        {job.speed_bps > 0 ? ` · ${formatBytes(job.speed_bps)}/s` : ''}
                        {eta !== null ? ` · ~${eta}s` : ''}
                      </span>
                    </div>
                  </>
                )}

                {job.state === 'finished' && (
                  <div
                    className="flex items-center gap-[5px] text-[12px]"
                    style={{ color: 'var(--success)' }}
                  >
                    <Check size={12} className="shrink-0" />
                    <span className="truncate">{job.summary ?? 'Completed'}</span>
                  </div>
                )}

                {job.state === 'failed' && (
                  <div
                    className="flex items-center gap-[5px] text-[12px]"
                    style={{ color: 'var(--danger)' }}
                  >
                    <AlertTriangle size={12} className="shrink-0" />
                    <span className="truncate">{job.error ?? 'Failed'}</span>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
