import type { ThreadPreview } from '../protocol/types';
import type { PreviewCtl } from './preview.svelte';
import { SvelteMap } from 'svelte/reactivity';

export function recentPages(p?: ThreadPreview) {
  if (!p) return [];
  const urls = [...(p.noticed ?? [])];
  if (p.url && (p.by === 'agent' || !urls.includes(p.url))) urls.unshift(p.url);
  return [...new Set(urls)];
}

// Keep URLs, including any query parameters, out of device preferences.
export function stamp(text: string) {
  let a = 5381, b = 2166136261;
  for (const ch of text) {
    a = Math.imul(a, 33) ^ ch.codePointAt(0)!;
    b = Math.imul(b ^ ch.codePointAt(0)!, 16777619);
  }
  return (a >>> 0).toString(36) + '-' + (b >>> 0).toString(36);
}
export function newPage(p?: ThreadPreview) {
  const latest = p?.by === 'agent' ? p.url ?? p.noticed?.[0] : p?.noticed?.[0];
  return latest ? stamp(latest) : '';
}

export function pageName(url: string) {
  try {
    const u = new URL(url);
    const path = u.pathname.split('/').filter(Boolean).at(-1);
    if (!path) return u.port ? ':' + u.port : u.hostname;
    return decodeURIComponent(path).replace(/[-_]+/g, ' ').replace(/^./u, c => c.toUpperCase());
  } catch {
    return url.split(/[?#]/)[0];
  }
}

type Pref = { seen: string; pins: string[] };
function preferences(id: string) {
  try {
    const p = JSON.parse(localStorage.getItem('lumen.preview.menu.' + id) ?? 'null');
    if (typeof p?.seen === 'string' && Array.isArray(p.pins)) return p as Pref;
  } catch { /* optional storage */ }
  return { seen: '', pins: [] };
}

export class PagePrefs {
  // A recent full-list check can order shortcuts without probing on every + tap.
  // Session memory only. Never save URLs, health or thumbnails with pin preferences.
  health = $state<{at:number; byPage:Record<string,string>}>({ at:0, byPage:{} });
  value = $state<Pref>({ seen: '', pins: [] });
  constructor(private key: string) {
    this.value = preferences(key);
  }
  save(seen: string, pins = this.value.pins) {
    this.value = { seen, pins };
    try { localStorage.setItem('lumen.preview.menu.' + this.key, JSON.stringify(this.value)); } catch { /* session only */ }
  }
}

// Only sample a page already on screen. No extra navigation, no background
// forwards and no persisted screenshots. Release older thumbnails on eviction.
const pictures = new WeakMap<object, SvelteMap<string, string>>();
export function thumbnails(app: object) {
  let found = pictures.get(app);
  if (!found) pictures.set(app, found = new SvelteMap());
  return found;
}
export async function thumbnail(app: object, ctl: PreviewCtl, url: string) {
  try {
    const { blob } = await ctl.picture();
    if (!blob || blob.size > 8_000_000 || ctl.shown !== url) return;
    const image = await createImageBitmap(blob, { resizeWidth: 180, resizeQuality: 'medium' });
    try {
      const canvas = document.createElement('canvas');
      canvas.width = 180;
      canvas.height = 120;
      const scale = Math.max(180 / image.width, 120 / image.height);
      canvas.getContext('2d')!.drawImage(image, (180 - image.width * scale) / 2, 0, image.width * scale, image.height * scale);
      const cache = thumbnails(app);
      const key = ctl.id + ':' + url;
      cache.delete(key);
      cache.set(key, canvas.toDataURL('image/jpeg', 0.8));
      if (cache.size > 48) cache.delete(cache.keys().next().value!);
    } finally { image.close(); }
  } catch { /* Use the address tile on pages that cannot be drawn. */ }
}

// Bits opens on mouse down but on touch release. A hold selects the history
// view without taking over its focus handling, tap or keyboard behaviour.
export function previewHold(node: HTMLElement, show: () => void) {
  let timer: ReturnType<typeof setTimeout>;
  let cancelEnd: (() => void) | undefined;
  function clear() {
    cancelEnd?.();
    cancelEnd = undefined;
    clearTimeout(timer);
    window.removeEventListener('pointerup', clear, true);
    window.removeEventListener('pointercancel', clear, true);
  }
  function start(e: PointerEvent) {
    if (e.button !== 0 || !e.isPrimary || !(e.target as Element).closest('.catt')) return;
    clear();
    // Touch menus open on release. Do not leave a pending shortcut
    // behind if a drag or system gesture cancels the touch.
    if (e.pointerType === 'touch') {
      const startTime = e.timeStamp;
      const end = (up: PointerEvent) => {
        if (up.pointerId === e.pointerId && up.timeStamp - startTime >= 450) show();
      };
      window.addEventListener('pointerup', end, { once: true, capture: true });
      cancelEnd = () => window.removeEventListener('pointerup', end, true);
    } else timer = setTimeout(show, 450);
    window.addEventListener('pointerup', clear, true);
    window.addEventListener('pointercancel', clear, true);
  }
  node.addEventListener('pointerdown', start, true);
  return { destroy() { clear(); node.removeEventListener('pointerdown', start, true); } };
}
