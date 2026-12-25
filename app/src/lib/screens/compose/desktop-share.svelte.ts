import type { App } from '../../state/app.svelte';

export type Offer = { id: number; paths: string[]; text: string };
export type Reviewed = { text: string; files: File[] };
class Inbox {
  offer = $state.raw<Offer | null>(null);
}
const pending = new WeakMap<App, Inbox>();
export function desktopShare(app: App) {
  let inbox = pending.get(app);
  if (!inbox) pending.set(app, inbox = new Inbox());
  return inbox;
}

export async function takeDesktopShare(app: App) {
  const { invoke } = await import('@tauri-apps/api/core');
  const offer = await invoke<Offer | null>('shell_take_share');
  if (offer) desktopShare(app).offer = offer;
}

export async function fileBytes(id: number, discard = false) {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<ArrayBuffer>('desktop_share_files', { id, discard });
}

function mime(ext: string, data: Uint8Array) {
  const header = String.fromCharCode(...data.subarray(0, 16));
  if (ext === 'pdf' && header.startsWith('%PDF-')) return 'application/pdf';
  if (ext === 'png' && header.startsWith('\x89PNG\r\n\x1a\n')) return 'image/png';
  if (/^jpe?g$/.test(ext) && header.startsWith('\xff\xd8\xff')) return 'image/jpeg';
  if (ext === 'gif' && /^GIF8[79]a/.test(header)) return 'image/gif';
  if (ext === 'webp' && header.startsWith('RIFF') && header.slice(8, 12) === 'WEBP') return 'image/webp';
  if (header.slice(4, 8) === 'ftyp') {
    const brand = header.slice(8, 12);
    if (ext === 'avif' && /^(avif|avis)$/.test(brand)) return 'image/avif';
    if (/^hei[cf]$/.test(ext) && /^(hei[csx]|hevc|mif1|msf1)$/.test(brand)) return 'image/' + ext;
  }
  throw Error();
}

// Length-prefixed binary response, in the same order as the paths in the reviewed offer.
export function decodeShare(paths: string[], buffer: ArrayBuffer): Reviewed {
  if (!paths.length || paths.length > 10 || buffer.byteLength > 20 * 1024 * 1024 + paths.length * 4) throw Error();
  const view = new DataView(buffer);
  const files: File[] = [];
  const lines: string[] = [];
  let offset = 0;
  for (const path of paths) {
    const size = view.getUint32(offset, true);
    offset += 4;
    if (!size || offset + size > buffer.byteLength) throw Error();
    const bytes = new Uint8Array(buffer, offset, size);
    offset += size;
    const name = path.split(/[\\/]/).pop()!;
    const ext = name.split('.').pop()!.toLowerCase();
    if (ext === 'txt' || ext === 'url') {
      if (size > 4 * 65536) throw Error();
      let text = new TextDecoder('utf-8', { fatal: true }).decode(bytes).trim();
      if (!text || /[\x00-\x08\x0b\x0c\x0e-\x1f\x7f\u202a-\u202e\u2066-\u2069]/.test(text)) throw Error();
      if (ext === 'url') {
        const links = text.split(/\r?\n/).filter(line => /^URL=/i.test(line));
        if (links.length !== 1) throw Error();
        text = links[0].slice(4);
        if (!/^https?:\/\/\S+$/i.test(text) || !new URL(text).hostname) throw Error();
      }
      lines.push(text);
    } else {
      files.push(new File([bytes], name, { type: mime(ext, bytes) }));
    }
  }
  const text = lines.join('\n\n');
  if (offset !== buffer.byteLength || text.length > 65536) throw Error();
  return { text, files };
}

export function currentThread(app: App) {
  const v = app.detail;
  return !app.newOpen && v?.loaded && v.id === app.chat && v.id === app.sel && !v.closed ? v : null;
}

export function addToDraft(app: App, review: Reviewed, current: boolean,
  upload: (app: App, key: string, files: File[]) => void) {
  if (app.guest || app.creating || app.status !== 'open' || (review.files.length && !app.has('attachments'))) return false;
  let key: string;
  if (current) {
    const v = currentThread(app);
    if (!v) return false;
    if (review.text) v.composer.edit(v.draft ? v.draft + '\n\n' + review.text : review.text);
    key = v.id;
  } else {
    app.startNew();
    if (!app.newThread || !app.newKey) return false;
    app.newThread.text = review.text;
    key = 'new:' + app.newKey;
  }
  if (review.files.length) upload(app, key, review.files);
  app.focusComposer++;
  return true;
}
