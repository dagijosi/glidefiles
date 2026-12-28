import { useEffect, useState } from 'react';
import { getCachedThumbnail, requestThumbnail } from '../api';
import type { FolderStyleId } from '../preferences';
import type { FileEntry } from '../types';

interface FileIconProps {
  entry: FileEntry;
  size: number;
  folderStyle?: FolderStyleId;
  className?: string;
}

function fileAccentColor(entry: FileEntry): string {
  if (entry.kind === 'archive') return '#d89056';
  if (entry.kind === 'symlink') return 'var(--accent)';
  const ext = entry.extension.toLowerCase();
  if (['txt', 'md', 'doc', 'docx', 'rtf', 'csv'].includes(ext)) return '#6eace8';
  if (['log', 'ini', 'cfg', 'conf'].includes(ext)) return '#9ea4b2';
  if (['exe', 'msi', 'bat', 'cmd', 'appimage'].includes(ext)) return '#8e84e0';
  if (['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'ico', 'svg'].includes(ext)) return '#58c494';
  if (['zip', 'rar', '7z', 'tar', 'gz', 'xz'].includes(ext)) return '#d89056';
  if (
    ['rs', 'py', 'js', 'ts', 'tsx', 'jsx', 'c', 'cpp', 'h', 'go', 'java', 'cs', 'toml', 'yaml', 'yml', 'json', 'html', 'css', 'sql', 'sh', 'ps1'].includes(ext)
  ) {
    return '#62b8d6';
  }
  if (ext === 'pdf') return '#de5c60';
  if (['mp4', 'mkv', 'mov', 'avi', 'webm', 'wmv', 'm4v', 'mp3', 'wav', 'flac', 'ogg'].includes(ext)) {
    return '#cc76a8';
  }
  return 'var(--file-fold)';
}

function isVideoExt(ext: string): boolean {
  return ['mp4', 'mkv', 'mov', 'avi', 'webm', 'wmv', 'm4v'].includes(ext.toLowerCase());
}

function wantsNativeThumbnail(entry: FileEntry): boolean {
  if (entry.kind === 'dir' || entry.archive_root) return false;
  const ext = entry.extension.toLowerCase();
  return [
    'exe', 'msi', 'lnk', 'ico',
    'png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp',
    'mp4', 'mkv', 'mov', 'avi', 'webm', 'wmv', 'm4v',
  ].includes(ext);
}

/**
 * Reusable vector folder glyph supporting all 6 selectable styles.
 * Uses CSS variables (`--folder-front`, `--folder-back`) so tint and theme changes apply live.
 */
export function FolderGlyph({
  style = 'anodized',
  size,
  className = '',
  opacity = 1,
}: {
  style?: FolderStyleId;
  size: number;
  className?: string;
  opacity?: number;
}) {
  const uid = `gf-${style}-${size >= 32 ? 'lg' : 'sm'}`;
  const shadow = size >= 32 ? 'drop-shadow(0 3px 6px rgba(0, 0, 0, 0.30))' : undefined;

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      className={`gf-folder-svg shrink-0 ${className}`}
      style={{ opacity, filter: shadow }}
      aria-hidden="true"
    >
      {style === 'frosted' && (
        <>
          <path
            d="M6 16C6 12.7 8.7 10 12 10H24C25.5 10 26.9 10.6 27.9 11.7L30.8 15H52C55.3 15 58 17.7 58 21V48C58 51.3 55.3 54 52 54H12C8.7 54 6 51.3 6 48V16Z"
            fill="#23242a"
            stroke="rgba(255,255,255,0.16)"
            strokeWidth="1.2"
          />
          <rect className="gf-folder-sheet" x="12" y="18.5" width="40" height="10" rx="2.5" fill="rgba(255,255,255,0.26)" />
          <g className="gf-folder-front">
            <rect
              x="6.6"
              y="21.5"
              width="50.8"
              height="32"
              rx="5.2"
              style={{ fill: 'var(--folder-front)', fillOpacity: 0.22, stroke: 'var(--folder-front)', strokeOpacity: 0.72 }}
              strokeWidth="1.2"
            />
            <line x1="12" y1="22.5" x2="52" y2="22.5" stroke="rgba(255,255,255,0.38)" strokeWidth="0.9" strokeLinecap="round" />
          </g>
        </>
      )}

      {style === 'graphite' && (
        <>
          <defs>
            <linearGradient id={`${uid}-alloy`} x1="32" y1="20" x2="32" y2="54" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="#383a42" />
              <stop offset="100%" stopColor="#222328" />
            </linearGradient>
          </defs>
          <path
            d="M6 16C6 12.7 8.7 10 12 10H24C25.5 10 26.9 10.6 27.9 11.7L30.8 15H52C55.3 15 58 17.7 58 21V48C58 51.3 55.3 54 52 54H12C8.7 54 6 51.3 6 48V16Z"
            fill="#1a1b1f"
            stroke="rgba(255,255,255,0.09)"
            strokeWidth="1"
          />
          <rect
            className="gf-folder-sheet"
            x="12"
            y="18.5"
            width="40"
            height="9"
            rx="2"
            style={{ fill: 'var(--folder-front)', fillOpacity: 0.78 }}
          />
          <g className="gf-folder-front">
            <rect
              x="6"
              y="21"
              width="52"
              height="33"
              rx="5.5"
              fill={`url(#${uid}-alloy)`}
              stroke="rgba(255,255,255,0.13)"
              strokeWidth="1"
            />
            <rect x="24" y="36" width="16" height="2.4" rx="1.2" fill="rgba(255,255,255,0.22)" />
          </g>
        </>
      )}

      {style === 'obsidian' && (
        <>
          <path
            d="M6 16C6 12.7 8.7 10 12 10H24C25.5 10 26.9 10.6 27.9 11.7L30.8 15H52C55.3 15 58 17.7 58 21V48C58 51.3 55.3 54 52 54H12C8.7 54 6 51.3 6 48V16Z"
            fill="#16171a"
          />
          <rect className="gf-folder-sheet" x="13" y="18" width="38" height="8" rx="2" fill="rgba(255,255,255,0.16)" />
          <g className="gf-folder-front">
            <rect
              x="6"
              y="21"
              width="52"
              height="33"
              rx="5.5"
              fill="#232429"
              stroke="rgba(255,255,255,0.10)"
              strokeWidth="1"
            />
            <rect x="11" y="21" width="42" height="3.2" rx="1.6" style={{ fill: 'var(--folder-front)' }} />
          </g>
        </>
      )}

      {style === 'duotone' && (
        <>
          <path
            d="M6 16C6 12.7 8.7 10 12 10H24C25.5 10 26.9 10.6 27.9 11.7L30.8 15H52C55.3 15 58 17.7 58 21V48C58 51.3 55.3 54 52 54H12C8.7 54 6 51.3 6 48V16Z"
            style={{ fill: 'var(--folder-back)' }}
          />
          <rect className="gf-folder-sheet" x="12" y="16.5" width="40" height="12" rx="2.5" fill="#f3f1eb" />
          <g className="gf-folder-front">
            <rect x="6" y="21.5" width="52" height="32.5" rx="5.5" style={{ fill: 'var(--folder-front)' }} />
            <line x1="12" y1="22.3" x2="52" y2="22.3" stroke="rgba(255,255,255,0.34)" strokeWidth="1" strokeLinecap="round" />
          </g>
        </>
      )}

      {style === 'monolith' && (
        <>
          <path
            d="M7 17C7 13.7 9.7 11 13 11H24.5C26 11 27.4 11.6 28.4 12.7L31 15.5H51C54.3 15.5 57 18.2 57 21.5V48C57 51.3 54.3 54 51 54H13C9.7 54 7 51.3 7 48V17Z"
            style={{ fill: 'var(--folder-back)' }}
          />
          <g className="gf-folder-front">
            <rect x="7" y="19" width="50" height="35" rx="4.5" style={{ fill: 'var(--folder-front)' }} />
            <circle cx="15" cy="27" r="2.2" fill="rgba(0,0,0,0.28)" />
            <line x1="21" y1="27" x2="36" y2="27" stroke="rgba(0,0,0,0.22)" strokeWidth="2" strokeLinecap="round" />
          </g>
        </>
      )}

      {style === 'anodized' && (
        <>
          <defs>
            <linearGradient id={`${uid}-front`} x1="32" y1="18" x2="32" y2="54" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="var(--folder-front)" />
              <stop offset="100%" stopColor="var(--folder-back)" />
            </linearGradient>
          </defs>
          <path
            d="M6 16C6 12.7 8.7 10 12 10H24.2C25.6 10 26.9 10.6 27.8 11.7L30.8 15.2C31.3 15.7 32 16 32.7 16H52C55.3 16 58 18.7 58 22V48C58 51.3 55.3 54 52 54H12C8.7 54 6 51.3 6 48V16Z"
            style={{ fill: 'var(--folder-back)' }}
          />
          <rect className="gf-folder-sheet" x="12" y="18" width="40" height="9.5" rx="2.5" fill="rgba(255,255,255,0.68)" />
          <g className="gf-folder-front">
            <rect x="6" y="20.5" width="52" height="33.5" rx="5.5" fill={`url(#${uid}-front)`} />
            <line x1="12" y1="21.4" x2="52" y2="21.4" stroke="rgba(255,255,255,0.38)" strokeWidth="1" strokeLinecap="round" />
          </g>
        </>
      )}
    </svg>
  );
}

/**
 * Renders real Windows Explorer thumbnails/icons for photos, videos (with play badge),
 * and executables/shortcuts. All other files and folders use our consistent matte-tuned
 * vector icons so the grid never mixes jarring white page bitmaps.
 */
export function FileIcon({ entry, size, folderStyle = 'anodized', className = '' }: FileIconProps) {
  const isDir = entry.kind === 'dir';
  const fetchSize = size >= 32 ? 96 : 32;
  const shouldFetch = wantsNativeThumbnail(entry);

  const [thumb, setThumb] = useState<string | null>(() => {
    if (!shouldFetch) return null;
    return getCachedThumbnail(entry.path, fetchSize, isDir) ?? null;
  });

  useEffect(() => {
    if (!shouldFetch) {
      setThumb(null);
      return;
    }
    const cached = getCachedThumbnail(entry.path, fetchSize, isDir);
    if (cached !== undefined) {
      setThumb(cached);
      return;
    }
    let alive = true;
    requestThumbnail(entry.path, fetchSize, isDir).then((res) => {
      if (alive) setThumb(res);
    });
    return () => {
      alive = false;
    };
  }, [entry.path, fetchSize, isDir, shouldFetch]);

  const opacity = entry.is_hidden ? undefined : 1;
  const hiddenStyle = entry.is_hidden ? { opacity: 'var(--hidden-opacity, 0.62)' } : {};

  if (thumb && !isDir) {
    const isMedia = isVideoExt(entry.extension);
    return (
      <div
        className={`relative shrink-0 flex items-center justify-center ${className}`}
        style={{ width: size, height: size, ...hiddenStyle }}
      >
        <img
          src={thumb}
          alt=""
          draggable={false}
          className="gf-thumb-img"
          style={{ filter: 'drop-shadow(0 2px 5px rgba(0, 0, 0, 0.35))' }}
        />
        {isMedia && size >= 32 && (
          <div
            className="absolute inset-0 flex items-center justify-center pointer-events-none"
            aria-hidden="true"
          >
            <div
              className="w-5 h-5 rounded-full flex items-center justify-center"
              style={{
                background: 'rgba(10, 10, 12, 0.72)',
                border: '1px solid rgba(255, 255, 255, 0.25)',
              }}
            >
              <svg width="8" height="8" viewBox="0 0 10 10" fill="#fff">
                <polygon points="2.5,1.5 8.5,5 2.5,8.5" />
              </svg>
            </div>
          </div>
        )}
      </div>
    );
  }

  if (isDir) {
    return (
      <span className="inline-flex shrink-0" style={hiddenStyle}>
        <FolderGlyph style={folderStyle} size={size} className={className} opacity={opacity ?? 1} />
      </span>
    );
  }

  const accent = fileAccentColor(entry);
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 48 48"
      fill="none"
      className={`shrink-0 ${className}`}
      style={hiddenStyle}
      aria-hidden="true"
    >
      <path
        d="M11 6C9.89543 6 9 6.89543 9 8V40C9 41.1046 9.89543 42 11 42H37C38.1046 42 39 41.1046 39 40V16L29 6H11Z"
        style={{ fill: 'var(--file-base)' }}
      />
      <path d="M29 6L39 16H31C29.8954 16 29 15.1046 29 14V6Z" style={{ fill: 'var(--file-fold)' }} />
      <rect x="14" y="26" width="20" height="7" rx="2.5" fill={accent} />
      {entry.kind === 'symlink' && <circle cx="16" cy="14" r="3" style={{ fill: 'var(--accent)' }} />}
    </svg>
  );
}
