import {
  AlertTriangle,
  Archive,
  ExternalLink,
  FileText,
  Film,
  Folder,
  Image as ImageIcon,
  Music,
  PanelRight,
  X,
} from 'lucide-react';
import { api } from '../api';
import type { PreviewContent } from '../types';
import { formatBytes } from '../utils';

interface PreviewPaneProps {
  content: PreviewContent | null;
  onClose?: () => void;
  title?: string;
}

export function PreviewPane({ content, onClose, title = 'Preview' }: PreviewPaneProps) {
  return (
    <div
      className="h-full flex flex-col min-w-0"
      style={{ background: 'var(--bg-sidebar)' }}
    >
      <div className="h-[42px] px-[14px] flex items-center justify-between shrink-0">
        <span className="text-[13px] font-medium" style={{ color: 'var(--text-primary)' }}>
          {title}
        </span>
        {onClose && (
          <button
            type="button"
            title="Close preview"
            onClick={onClose}
            className="gf-press gf-focus w-[24px] h-[24px] rounded-[6px] flex items-center justify-center cursor-pointer bg-transparent border-0 hover:bg-[var(--bg-hover)]"
            style={{ color: 'var(--text-muted)' }}
          >
            <X size={14} />
          </button>
        )}
      </div>

      <div className="flex-1 min-h-0 overflow-auto px-[14px] pb-[14px] flex flex-col gap-[10px]">
        {!content ? (
          <div className="h-full flex flex-col items-center justify-center text-center gap-[10px]">
            <div
              className="w-[40px] h-[40px] rounded-[10px] flex items-center justify-center"
              style={{ background: 'var(--bg-card)', color: 'var(--text-muted)' }}
            >
              <PanelRight size={20} strokeWidth={1.5} />
            </div>
            <div className="text-[13px]" style={{ color: 'var(--text-secondary)' }}>
              Select a file to preview
            </div>
            <div className="flex items-center gap-[6px] text-[12px]" style={{ color: 'var(--text-muted)' }}>
              <kbd
                className="font-mono-num px-[6px] py-[2px] rounded-[4px] text-[12px]"
                style={{ background: 'var(--bg-raised)', border: '1px solid var(--border)' }}
              >
                Space
              </kbd>
              <span>for Quick Look</span>
            </div>
          </div>
        ) : content.type === 'Video' ? (
          <>
            <PreviewHeader
              icon={<Film size={16} />}
              title={content.title}
              meta={formatBytes(content.size_bytes)}
              actionPath={content.path}
            />
            <div
              className="flex-1 min-h-0 flex items-center justify-center rounded-[10px] overflow-hidden"
              style={{ background: '#000', border: '1px solid var(--border)' }}
            >
              <video
                key={content.src}
                src={content.src}
                controls
                autoPlay
                playsInline
                className="max-w-full max-h-full outline-none"
              />
            </div>
          </>
        ) : content.type === 'Audio' ? (
          <>
            <PreviewHeader
              icon={<Music size={16} />}
              title={content.title}
              meta={formatBytes(content.size_bytes)}
              actionPath={content.path}
            />
            <div
              className="flex-1 min-h-0 flex flex-col items-center justify-center gap-[16px] rounded-[10px] p-[24px]"
              style={{ background: 'var(--bg-window)', border: '1px solid var(--border)' }}
            >
              <div
                className="w-[64px] h-[64px] rounded-[16px] flex items-center justify-center"
                style={{ background: 'var(--bg-card)', color: 'var(--accent)' }}
              >
                <Music size={30} strokeWidth={1.5} />
              </div>
              <div className="text-[13.5px] font-medium text-center" style={{ color: 'var(--text-primary)' }}>
                {content.title}
              </div>
              <audio key={content.src} src={content.src} controls autoPlay className="w-full max-w-[420px]" />
            </div>
          </>
        ) : content.type === 'Text' ? (
          <>
            <PreviewHeader
              icon={<FileText size={16} />}
              title={content.title}
              meta={content.truncated ? 'First 64 KB' : 'Text'}
            />
            <pre
              className="flex-1 min-h-0 overflow-auto m-0 p-[12px] rounded-[8px] font-mono-num text-[12px] leading-[1.55] select-text whitespace-pre-wrap break-words"
              style={{
                background: 'var(--bg-window)',
                border: '1px solid var(--border)',
                color: 'var(--text-primary)',
              }}
            >
              {content.body}
            </pre>
          </>
        ) : content.type === 'Image' ? (
          <>
            <PreviewHeader
              icon={<ImageIcon size={16} />}
              title={content.title}
              meta={formatBytes(content.size_bytes)}
            />
            {content.data_url ? (
              <div
                className="flex-1 min-h-0 flex items-center justify-center rounded-[8px] overflow-hidden p-[8px]"
                style={{ background: 'var(--bg-window)', border: '1px solid var(--border)' }}
              >
                <img
                  src={content.data_url}
                  alt={content.title}
                  className="max-w-full max-h-full object-contain rounded-[4px]"
                />
              </div>
            ) : (
              <div className="text-[12px]" style={{ color: 'var(--text-muted)' }}>
                Image too large for inline preview
              </div>
            )}
          </>
        ) : content.type === 'ArchiveList' ? (
          <>
            <PreviewHeader
              icon={<Archive size={16} />}
              title={content.title}
              meta={`${content.total_items} top-level items`}
            />
            <div
              className="flex-1 min-h-0 overflow-auto p-[10px] rounded-[8px] font-mono-num text-[12px] flex flex-col gap-[3px]"
              style={{
                background: 'var(--bg-window)',
                border: '1px solid var(--border)',
                color: 'var(--text-secondary)',
              }}
            >
              {content.items.map((line, i) => (
                <div key={i} className="truncate">
                  {line}
                </div>
              ))}
            </div>
          </>
        ) : content.type === 'DirectoryInfo' ? (
          <PreviewHeader
            icon={<Folder size={16} />}
            title={content.title}
            meta={`${content.child_count} direct items`}
          />
        ) : content.type === 'BinaryInfo' ? (
          <>
            <PreviewHeader
              icon={<FileText size={16} />}
              title={content.title}
              meta={`${content.kind} · ${formatBytes(content.size_bytes)}`}
              actionPath={content.path}
            />
            <div
              className="flex-1 min-h-0 flex flex-col items-center justify-center gap-[10px] rounded-[10px] p-[24px] text-center"
              style={{ background: 'var(--bg-window)', border: '1px solid var(--border)' }}
            >
              <div
                className="w-[48px] h-[48px] rounded-[12px] flex items-center justify-center"
                style={{ background: 'var(--bg-card)', color: 'var(--text-muted)' }}
              >
                <FileText size={22} strokeWidth={1.5} />
              </div>
              <div className="text-[13px]" style={{ color: 'var(--text-secondary)' }}>
                No inline preview for this file type
              </div>
              {content.path && (
                <button
                  type="button"
                  onClick={() => api.openEntry(content.path!)}
                  className="gf-press gf-focus mt-[4px] h-[30px] px-[12px] rounded-[7px] flex items-center gap-[6px] text-[12.5px] cursor-pointer border-0"
                  style={{ background: 'var(--bg-raised)', color: 'var(--text-primary)' }}
                >
                  <ExternalLink size={13} />
                  <span>Open in default app</span>
                </button>
              )}
            </div>
          </>
        ) : (
          <>
            <PreviewHeader icon={<AlertTriangle size={16} />} title={content.title} meta="Error" />
            <div className="text-[12.5px]" style={{ color: 'var(--danger)' }}>
              {content.message}
            </div>
          </>
        )}
      </div>
    </div>
  );
}

function PreviewHeader({
  icon,
  title,
  meta,
  actionPath,
}: {
  icon: React.ReactNode;
  title: string;
  meta: string;
  actionPath?: string;
}) {
  return (
    <div
      className="flex items-center justify-between gap-[10px] p-[10px] rounded-[8px] shrink-0"
      style={{ background: 'var(--bg-card)' }}
    >
      <div className="flex items-center gap-[10px] min-w-0">
        <div
          className="w-[32px] h-[32px] rounded-[7px] flex items-center justify-center shrink-0"
          style={{ background: 'var(--bg-raised)', color: 'var(--accent)' }}
        >
          {icon}
        </div>
        <div className="min-w-0">
          <div className="truncate text-[13px]" style={{ color: 'var(--text-primary)' }}>
            {title}
          </div>
          <div className="font-mono-num text-[12px]" style={{ color: 'var(--text-muted)' }}>
            {meta}
          </div>
        </div>
      </div>
      {actionPath && (
        <button
          type="button"
          title="Open in default app"
          onClick={() => api.openEntry(actionPath)}
          className="gf-press gf-focus h-[26px] px-[9px] rounded-[6px] flex items-center gap-[5px] text-[12px] cursor-pointer border-0 shrink-0 hover:bg-[var(--bg-raised)]"
          style={{ background: 'transparent', color: 'var(--text-secondary)' }}
        >
          <ExternalLink size={12.5} />
          <span>Open</span>
        </button>
      )}
    </div>
  );
}
