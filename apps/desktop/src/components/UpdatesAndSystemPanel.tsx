import { useEffect, useState } from 'react';
import {
  Check,
  Download,
  ExternalLink,
  FolderCheck,
  Pause,
  Play,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Trash2,
  AlertTriangle,
} from 'lucide-react';
import { api } from '../api';
import type {
  SystemIntegrationStatus,
  UpdateReleaseInfo,
  UpdateStatusSnapshot,
} from '../types';
import { formatBytes } from '../utils';

export function SystemIntegrationSection({
  onToast,
}: {
  onToast?: (msg: string, isError?: boolean) => void;
}) {
  const [status, setStatus] = useState<SystemIntegrationStatus | null>(null);
  const [busyExplorer, setBusyExplorer] = useState(false);
  const [busyShortcut, setBusyShortcut] = useState(false);
  const [feedback, setFeedback] = useState<string | null>(null);

  const refresh = () => {
    api
      .getSystemIntegrationStatus()
      .then(setStatus)
      .catch(() => {});
  };

  useEffect(() => {
    refresh();
  }, []);

  const flash = (msg: string, isError = false) => {
    setFeedback(msg);
    onToast?.(msg, isError);
    window.setTimeout(() => setFeedback(null), 3000);
  };

  const toggleDefaultExplorer = async () => {
    if (!status) return;
    setBusyExplorer(true);
    try {
      const next = await api.setDefaultExplorer(!status.is_default_explorer);
      setStatus({ ...status, is_default_explorer: next });
      flash(
        next
          ? 'GlideFiles is now your default folder explorer.'
          : 'Restored Windows Explorer as default.'
      );
    } catch (e) {
      flash(String(e), true);
    } finally {
      setBusyExplorer(false);
    }
  };

  const handleCreateShortcuts = async (desktop: boolean, startMenu: boolean) => {
    setBusyShortcut(true);
    try {
      const res = await api.createShortcuts(desktop, startMenu);
      flash(res.message);
      refresh();
    } catch (e) {
      flash(String(e), true);
    } finally {
      setBusyShortcut(false);
    }
  };

  if (status && !status.supported) {
    return null;
  }

  return (
    <section className="flex flex-col gap-[10px]">
      <h3 className="m-0 text-[12px] font-medium" style={{ color: 'var(--text-muted)' }}>
        System integration
      </h3>
      <div
        className="p-[12px] rounded-[9px] flex flex-col gap-[12px]"
        style={{ background: 'var(--bg-card)', border: '1px solid var(--border)' }}
      >
        <div className="flex items-center justify-between gap-[12px] flex-wrap">
          <div className="flex items-start gap-[9px] min-w-0">
            <FolderCheck
              size={15}
              className="shrink-0 mt-[2px]"
              style={{
                color: status?.is_default_explorer ? 'var(--success)' : 'var(--text-muted)',
              }}
            />
            <div className="min-w-0">
              <div className="text-[12.5px] font-medium" style={{ color: 'var(--text-primary)' }}>
                Default folder explorer
              </div>
              <div className="text-[11.5px]" style={{ color: 'var(--text-muted)' }}>
                {status?.is_default_explorer
                  ? 'Active — opening folders launches GlideFiles.'
                  : 'Windows Explorer opens folders by default.'}
              </div>
            </div>
          </div>
          <button
            type="button"
            disabled={busyExplorer || !status}
            onClick={toggleDefaultExplorer}
            className="gf-press gf-focus h-[28px] px-[11px] rounded-[6px] text-[12px] cursor-pointer shrink-0 disabled:opacity-50"
            style={{
              background: status?.is_default_explorer ? 'transparent' : 'var(--accent)',
              color: status?.is_default_explorer ? 'var(--text-secondary)' : 'var(--on-accent)',
              border: status?.is_default_explorer ? '1px solid var(--border-strong)' : 'none',
            }}
          >
            {busyExplorer
              ? 'Updating…'
              : status?.is_default_explorer
                ? 'Restore Windows Explorer'
                : 'Set as default'}
          </button>
        </div>

        <div
          className="pt-[10px] flex items-center justify-between gap-[8px] flex-wrap"
          style={{ borderTop: '1px solid var(--border)' }}
        >
          <span className="text-[12px]" style={{ color: 'var(--text-secondary)' }}>
            Shortcuts
          </span>
          <div className="flex items-center gap-[6px] flex-wrap">
            <button
              type="button"
              disabled={busyShortcut}
              onClick={() => handleCreateShortcuts(true, false)}
              className="gf-press gf-focus h-[27px] px-[10px] rounded-[6px] text-[12px] cursor-pointer disabled:opacity-50"
              style={{
                background: 'var(--bg-raised)',
                border: '1px solid var(--border)',
                color: 'var(--text-secondary)',
              }}
            >
              {status?.has_desktop_shortcut ? 'Update Desktop shortcut' : 'Create Desktop shortcut'}
            </button>
            <button
              type="button"
              disabled={busyShortcut}
              onClick={() => handleCreateShortcuts(false, true)}
              className="gf-press gf-focus h-[27px] px-[10px] rounded-[6px] text-[12px] cursor-pointer disabled:opacity-50"
              style={{
                background: 'var(--bg-raised)',
                border: '1px solid var(--border)',
                color: 'var(--text-secondary)',
              }}
            >
              {status?.has_start_menu_shortcut ? 'Update Start Menu' : 'Add to Start Menu'}
            </button>
          </div>
        </div>

        {feedback && (
          <div className="text-[11.5px]" style={{ color: 'var(--accent)' }}>
            {feedback}
          </div>
        )}
      </div>
    </section>
  );
}

export function UpdatesSettingsTab() {
  const [appVersion, setAppVersion] = useState<string>('0.1.0');
  const [release, setRelease] = useState<UpdateReleaseInfo | null>(null);
  const [status, setStatus] = useState<UpdateStatusSnapshot | null>(null);
  const [checking, setChecking] = useState(false);

  const loadStatus = () => {
    api
      .getUpdateStatus()
      .then(setStatus)
      .catch(() => {});
  };

  useEffect(() => {
    api
      .getAppVersion()
      .then(setAppVersion)
      .catch(() => {});
    loadStatus();
  }, []);

  useEffect(() => {
    if (status?.state !== 'downloading' && status?.state !== 'verifying') return;
    const id = window.setInterval(() => {
      api
        .getUpdateStatus()
        .then(setStatus)
        .catch(() => {});
    }, 300);
    return () => window.clearInterval(id);
  }, [status?.state]);

  const handleCheck = async () => {
    setChecking(true);
    try {
      const info = await api.checkForUpdates();
      setRelease(info);
      loadStatus();
    } catch {
      loadStatus();
    } finally {
      setChecking(false);
    }
  };

  const handleStartOrResume = async () => {
    try {
      await api.startOrResumeUpdate(release);
      window.setTimeout(loadStatus, 100);
    } catch {
      loadStatus();
    }
  };

  const handlePause = async () => {
    await api.pauseUpdate().catch(() => {});
    window.setTimeout(loadStatus, 150);
  };

  const handleCancel = async () => {
    await api.cancelUpdate().catch(() => {});
    window.setTimeout(loadStatus, 150);
  };

  const handleInstall = async () => {
    await api.launchUpdateInstaller().catch(() => {});
  };

  const total = status?.total_bytes ?? release?.total_bytes ?? 0;
  const downloaded = status?.downloaded_bytes ?? 0;
  const fraction = total > 0 ? Math.min(1, Math.max(0, downloaded / total)) : 0;
  const percent = Math.round(fraction * 100);
  const speed = status?.speed_bps ?? 0;
  const remainingBytes = Math.max(0, total - downloaded);
  const etaSecs = speed > 0 && remainingBytes > 0 ? Math.ceil(remainingBytes / speed) : null;

  const isDownloading = status?.state === 'downloading';
  const isPaused = status?.state === 'paused';
  const isVerifying = status?.state === 'verifying';
  const isReady = status?.state === 'ready';
  const hasUpdate = Boolean(release?.has_update) || isPaused || isDownloading || isVerifying || isReady;

  return (
    <div className="flex flex-col gap-[18px]">
      <section className="flex flex-col gap-[10px]">
        <h3 className="m-0 text-[12px] font-medium" style={{ color: 'var(--text-muted)' }}>
          GlideFiles version
        </h3>
        <div
          className="p-[14px] rounded-[9px] flex items-center justify-between gap-[12px] flex-wrap"
          style={{ background: 'var(--bg-card)', border: '1px solid var(--border)' }}
        >
          <div>
            <div className="text-[13.5px] font-medium" style={{ color: 'var(--text-primary)' }}>
              Version <span className="font-mono-num">v{appVersion}</span>
            </div>
            <div className="text-[12px] mt-[2px]" style={{ color: 'var(--text-muted)' }}>
              Resumable GitHub updates with SHA-256 integrity verification.
            </div>
          </div>
          <button
            type="button"
            disabled={checking || isDownloading || isVerifying}
            onClick={handleCheck}
            className="gf-press gf-focus h-[30px] px-[12px] rounded-[7px] text-[12px] cursor-pointer flex items-center gap-[6px] disabled:opacity-50"
            style={{
              background: 'var(--bg-raised)',
              border: '1px solid var(--border-strong)',
              color: 'var(--text-primary)',
            }}
          >
            <RefreshCw size={13} className={checking ? 'animate-spin' : ''} />
            <span>{checking ? 'Checking…' : 'Check for updates'}</span>
          </button>
        </div>
      </section>

      {(status?.error || status?.message || hasUpdate) && (
        <section className="flex flex-col gap-[10px]">
          <h3 className="m-0 text-[12px] font-medium" style={{ color: 'var(--text-muted)' }}>
            Update manager
          </h3>
          <div
            className="p-[14px] rounded-[9px] flex flex-col gap-[12px]"
            style={{ background: 'var(--bg-card)', border: '1px solid var(--border)' }}
          >
            {(release?.version || status?.version) && (
              <div className="flex items-center justify-between gap-[8px] flex-wrap">
                <div className="flex items-center gap-[8px]">
                  <span className="text-[13px] font-medium" style={{ color: 'var(--text-primary)' }}>
                    {release?.has_update || isPaused || isDownloading || isVerifying || isReady
                      ? `GlideFiles v${status?.version ?? release?.version}`
                      : `Up to date (v${status?.version ?? release?.version})`}
                  </span>
                  {(status?.asset_name ?? release?.asset_name) && (
                    <span
                      className="font-mono-num text-[11px] px-[6px] py-[2px] rounded-[4px]"
                      style={{
                        background: 'var(--bg-raised)',
                        color: 'var(--text-muted)',
                        border: '1px solid var(--border)',
                      }}
                    >
                      {status?.asset_name ?? release?.asset_name}
                    </span>
                  )}
                </div>
                {release?.html_url && (
                  <button
                    type="button"
                    onClick={() => api.openEntry(release.html_url).catch(() => {})}
                    className="gf-focus text-[11.5px] bg-transparent border-0 cursor-pointer flex items-center gap-[4px] hover:underline"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    <span>Release notes</span>
                    <ExternalLink size={11} />
                  </button>
                )}
              </div>
            )}

            {(isDownloading || isPaused || isVerifying || isReady) && (
              <div className="flex flex-col gap-[6px]">
                <div
                  className="h-[6px] w-full rounded-full overflow-hidden"
                  style={{ background: 'var(--bg-raised)' }}
                >
                  <div
                    className="h-full rounded-full origin-left transition-transform duration-150"
                    style={{
                      transform: `scaleX(${isReady ? 1 : fraction})`,
                      background: isReady
                        ? 'var(--success)'
                        : isPaused
                          ? 'var(--text-muted)'
                          : 'var(--accent)',
                    }}
                  />
                </div>
                <div
                  className="flex items-center justify-between gap-[8px] text-[11.5px] font-mono-num flex-wrap"
                  style={{ color: 'var(--text-muted)' }}
                >
                  <span>
                    {formatBytes(downloaded)}
                    {total > 0 ? ` / ${formatBytes(total)} (${percent}%)` : ''}
                  </span>
                  <span>
                    {isDownloading && speed > 0
                      ? `${formatBytes(speed)}/s${etaSecs !== null ? ` · ~${etaSecs}s left` : ''}`
                      : isPaused
                        ? 'Paused (progress saved)'
                        : isVerifying
                          ? 'Verifying SHA-256…'
                          : isReady
                            ? 'Verified'
                            : ''}
                  </span>
                </div>
              </div>
            )}

            {status?.message && !status.error && (
              <div
                className="flex items-center gap-[7px] text-[12px]"
                style={{ color: isReady ? 'var(--success)' : 'var(--text-secondary)' }}
              >
                {isReady ? (
                  <ShieldCheck size={14} />
                ) : status.state === 'up_to_date' ? (
                  <Check size={14} style={{ color: 'var(--success)' }} />
                ) : null}
                <span>{status.message}</span>
              </div>
            )}

            {status?.error && (
              <div
                className="p-[9px] rounded-[7px] flex items-start gap-[8px] text-[12px]"
                style={{
                  background: 'rgba(229, 78, 84, 0.08)',
                  border: '1px solid rgba(229, 78, 84, 0.25)',
                  color: 'var(--danger)',
                }}
              >
                <AlertTriangle size={14} className="shrink-0 mt-[1px]" />
                <span>{status.error}</span>
              </div>
            )}

            <div className="flex items-center gap-[8px] flex-wrap pt-[2px]">
              {status?.state === 'available' && (
                <button
                  type="button"
                  onClick={handleStartOrResume}
                  className="gf-press gf-focus h-[30px] px-[13px] rounded-[7px] text-[12px] font-medium cursor-pointer border-0 flex items-center gap-[6px]"
                  style={{ background: 'var(--accent)', color: 'var(--on-accent)' }}
                >
                  <Download size={13} />
                  <span>Download update</span>
                </button>
              )}

              {isDownloading && (
                <button
                  type="button"
                  onClick={handlePause}
                  className="gf-press gf-focus h-[30px] px-[12px] rounded-[7px] text-[12px] cursor-pointer flex items-center gap-[6px]"
                  style={{
                    background: 'var(--bg-raised)',
                    border: '1px solid var(--border-strong)',
                    color: 'var(--text-primary)',
                  }}
                >
                  <Pause size={13} />
                  <span>Pause</span>
                </button>
              )}

              {isPaused && (
                <button
                  type="button"
                  onClick={handleStartOrResume}
                  className="gf-press gf-focus h-[30px] px-[13px] rounded-[7px] text-[12px] font-medium cursor-pointer border-0 flex items-center gap-[6px]"
                  style={{ background: 'var(--accent)', color: 'var(--on-accent)' }}
                >
                  <Play size={13} />
                  <span>Resume download</span>
                </button>
              )}

              {status?.state === 'error' && (
                <button
                  type="button"
                  onClick={handleStartOrResume}
                  className="gf-press gf-focus h-[30px] px-[12px] rounded-[7px] text-[12px] cursor-pointer flex items-center gap-[6px]"
                  style={{
                    background: 'var(--bg-raised)',
                    border: '1px solid var(--border-strong)',
                    color: 'var(--text-primary)',
                  }}
                >
                  <RotateCcw size={13} />
                  <span>{status.has_partial ? 'Resume download' : 'Retry'}</span>
                </button>
              )}

              {isReady && (
                <button
                  type="button"
                  onClick={handleInstall}
                  className="gf-press gf-focus h-[30px] px-[14px] rounded-[7px] text-[12px] font-medium cursor-pointer border-0 flex items-center gap-[6px]"
                  style={{ background: 'var(--success)', color: '#09140d' }}
                >
                  <ShieldCheck size={14} />
                  <span>{status.is_installer ? 'Install & restart' : 'Launch update'}</span>
                </button>
              )}

              {(isDownloading || isPaused || status?.has_partial) && (
                <button
                  type="button"
                  onClick={handleCancel}
                  className="gf-press gf-focus h-[30px] px-[10px] rounded-[7px] text-[12px] cursor-pointer flex items-center gap-[5px]"
                  style={{
                    background: 'transparent',
                    border: '1px solid var(--border)',
                    color: 'var(--text-muted)',
                  }}
                >
                  <Trash2 size={12.5} />
                  <span>Cancel</span>
                </button>
              )}
            </div>
          </div>
        </section>
      )}
    </div>
  );
}
