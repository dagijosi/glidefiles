import { FOLDER_TINTS, type FolderStyleId, type UiPreferences } from './preferences';
import { api } from './api';

/**
 * Builds the exact vector SVG markup for the chosen folder style & tint
 * with a fully transparent outer background (no rounded-square tile box).
 */
function buildFolderSvg(style: FolderStyleId, front: string, back: string): string {
  let body = '';

  if (style === 'frosted') {
    body = `
      <path d="M6 16C6 12.7 8.7 10 12 10H24C25.5 10 26.9 10.6 27.9 11.7L30.8 15H52C55.3 15 58 17.7 58 21V48C58 51.3 55.3 54 52 54H12C8.7 54 6 51.3 6 48V16Z"
        fill="#23242a" stroke="rgba(255,255,255,0.2)" stroke-width="1.2"/>
      <rect x="12" y="18.5" width="40" height="10" rx="2.5" fill="rgba(255,255,255,0.28)"/>
      <rect x="6.6" y="21.5" width="50.8" height="32" rx="5.2"
        fill="${front}" fill-opacity="0.30" stroke="${front}" stroke-opacity="0.82" stroke-width="1.2"/>
      <line x1="12" y1="22.5" x2="52" y2="22.5" stroke="rgba(255,255,255,0.42)" stroke-width="0.9" stroke-linecap="round"/>`;
  } else if (style === 'graphite') {
    body = `
      <defs>
        <linearGradient id="alloy" x1="32" y1="20" x2="32" y2="54" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stop-color="#383a42"/>
          <stop offset="100%" stop-color="#222328"/>
        </linearGradient>
      </defs>
      <path d="M6 16C6 12.7 8.7 10 12 10H24C25.5 10 26.9 10.6 27.9 11.7L30.8 15H52C55.3 15 58 17.7 58 21V48C58 51.3 55.3 54 52 54H12C8.7 54 6 51.3 6 48V16Z"
        fill="#1a1b1f" stroke="rgba(255,255,255,0.12)" stroke-width="1"/>
      <rect x="12" y="18.5" width="40" height="9" rx="2" fill="${front}" fill-opacity="0.86"/>
      <rect x="6" y="21" width="52" height="33" rx="5.5" fill="url(#alloy)" stroke="rgba(255,255,255,0.16)" stroke-width="1"/>
      <rect x="24" y="36" width="16" height="2.4" rx="1.2" fill="rgba(255,255,255,0.26)"/>`;
  } else if (style === 'obsidian') {
    body = `
      <path d="M6 16C6 12.7 8.7 10 12 10H24C25.5 10 26.9 10.6 27.9 11.7L30.8 15H52C55.3 15 58 17.7 58 21V48C58 51.3 55.3 54 52 54H12C8.7 54 6 51.3 6 48V16Z"
        fill="#16171a"/>
      <rect x="13" y="18" width="38" height="8" rx="2" fill="rgba(255,255,255,0.18)"/>
      <rect x="6" y="21" width="52" height="33" rx="5.5" fill="#232429" stroke="rgba(255,255,255,0.12)" stroke-width="1"/>
      <rect x="11" y="21" width="42" height="3.2" rx="1.6" fill="${front}"/>`;
  } else if (style === 'duotone') {
    body = `
      <path d="M6 16C6 12.7 8.7 10 12 10H24C25.5 10 26.9 10.6 27.9 11.7L30.8 15H52C55.3 15 58 17.7 58 21V48C58 51.3 55.3 54 52 54H12C8.7 54 6 51.3 6 48V16Z"
        fill="${back}"/>
      <rect x="12" y="16.5" width="40" height="12" rx="2.5" fill="#f3f1eb"/>
      <rect x="6" y="21.5" width="52" height="32.5" rx="5.5" fill="${front}"/>
      <line x1="12" y1="22.3" x2="52" y2="22.3" stroke="rgba(255,255,255,0.34)" stroke-width="1" stroke-linecap="round"/>`;
  } else if (style === 'monolith') {
    body = `
      <path d="M7 17C7 13.7 9.7 11 13 11H24.5C26 11 27.4 11.6 28.4 12.7L31 15.5H51C54.3 15.5 57 18.2 57 21.5V48C57 51.3 54.3 54 51 54H13C9.7 54 7 51.3 7 48V17Z"
        fill="${back}"/>
      <rect x="7" y="19" width="50" height="35" rx="4.5" fill="${front}"/>
      <circle cx="15" cy="27" r="2.2" fill="rgba(0,0,0,0.28)"/>
      <line x1="21" y1="27" x2="36" y2="27" stroke="rgba(0,0,0,0.22)" stroke-width="2" stroke-linecap="round"/>`;
  } else {
    // anodized (default)
    body = `
      <defs>
        <linearGradient id="frontGrad" x1="32" y1="18" x2="32" y2="54" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stop-color="${front}"/>
          <stop offset="100%" stop-color="${back}"/>
        </linearGradient>
      </defs>
      <path d="M6 16C6 12.7 8.7 10 12 10H24.2C25.6 10 26.9 10.6 27.8 11.7L30.8 15.2C31.3 15.7 32 16 32.7 16H52C55.3 16 58 18.7 58 22V48C58 51.3 55.3 54 52 54H12C8.7 54 6 51.3 6 48V16Z"
        fill="${back}"/>
      <rect x="12" y="18" width="40" height="9.5" rx="2.5" fill="rgba(255,255,255,0.68)"/>
      <rect x="6" y="20.5" width="52" height="33.5" rx="5.5" fill="url(#frontGrad)"/>
      <line x1="12" y1="21.4" x2="52" y2="21.4" stroke="rgba(255,255,255,0.38)" stroke-width="1" stroke-linecap="round"/>`;
  }

  return `<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 64 64" fill="none">${body}</svg>`;
}

/**
 * Renders the chosen folder style & tint onto a transparent 256×256 canvas
 * and applies it as the live window/taskbar icon (and optionally refreshes shortcuts).
 */
export function syncDynamicAppIcon(
  folderStyle: FolderStyleId,
  folderTint: UiPreferences['folderTint'],
  updateShortcuts: boolean
): Promise<void> {
  const tint = FOLDER_TINTS.find((t) => t.id === folderTint) ?? FOLDER_TINTS[0];
  const svg = buildFolderSvg(folderStyle, tint.front, tint.back);
  const encoded = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;

  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      try {
        const canvas = document.createElement('canvas');
        canvas.width = 256;
        canvas.height = 256;
        const ctx = canvas.getContext('2d');
        if (!ctx) {
          resolve();
          return;
        }
        ctx.clearRect(0, 0, 256, 256);
        ctx.drawImage(img, 0, 0, 256, 256);
        const pngDataUrl = canvas.toDataURL('image/png');
        api
          .setAppIcon(pngDataUrl, updateShortcuts)
          .catch(() => {})
          .finally(() => resolve());
      } catch {
        resolve();
      }
    };
    img.onerror = () => resolve();
    img.src = encoded;
  });
}
