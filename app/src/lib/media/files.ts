// A file a reply points to, read for showing (PROTOCOL-2.md, "A file a reply points to"). A picture on the thread's
// computer is read through the engine's `thread.file` in pieces, which reads only inside the thread's own folders and
// only pictures and models; an SVG is then made anew by the strict reader (svg.ts) before it is drawn, and only ever
// as a picture. A picture on the web is never fetched: nothing from a reply reaches the network. A `data:` picture is
// read here, its bytes only.
import type { App } from '../state/app.svelte';
import { EngineError, type Attachment } from '../protocol/types';
import { cleanSvg } from './svg';

export type Shown = {
  /** An object URL of what is drawn (for an SVG, the SVG made anew). */
  url: string;
  blob: Blob;
  mime: string;
  name: string;
  /** Where it is on the thread's computer (for Open in its app there), when it came from a file. */
  path?: string;
  /** What the picture was drawn without (an SVG's filters, its masks). */
  notes: string[];
};
export type Why = 'web' | 'outside' | 'missing' | 'kind' | 'big' | 'old' | 'svg' | 'failed';
export class Unshown extends Error {
  constructor(readonly why: Why) {
    super(why);
  }
}

const PIECE = 256 * 1024;
const RASTER = /^data:(image\/(?:png|jpeg|gif|webp));base64,([A-Za-z0-9+/=\s]+)$/;
const SVG_DATA = /^data:image\/svg\+xml(;charset=[\w-]+)?(;base64)?,([\s\S]*)$/;

/** Kept while it is one of the last 32 asked for: scrolling back draws it from here, nothing read again. */
const kept = new Map<string, Promise<Shown>>();

export const isWeb = (src: string) => /^https?:\/\//i.test(src.trim());

export function show(app: App, thread: string | undefined, src: string): Promise<Shown> {
  const key = `${thread ?? ''}\n${src}`;
  let p = kept.get(key);
  if (p) {
    kept.delete(key);
    kept.set(key, p);
    return p;
  }
  p = read(app, thread, src.trim());
  kept.set(key, p);
  p.catch(() => kept.delete(key));
  if (kept.size > 32) {
    const [k, old] = kept.entries().next().value!;
    kept.delete(k);
    void old.then((s) => URL.revokeObjectURL(s.url), () => {});
  }
  return p;
}

/** A message's attached picture, read back from the engine in pieces (attachment.read), for the viewer. */
export function attachmentShown(app: App, a: Attachment): Promise<Shown> {
  const key = 'a:' + a.id;
  let p = kept.get(key);
  if (!p) {
    p = (async () => {
      const parts: Uint8Array[] = [];
      let from = 0,
        total = Infinity;
      while (from < total) {
        const r = await app.engine.call('attachment.read', { id: a.id, from, limit: PIECE });
        total = r.total;
        if (!r.data) break;
        const u = bytes(r.data);
        parts.push(u);
        from += u.length;
      }
      if (!parts.length) throw new Unshown('failed');
      return finish(new Blob(parts as BlobPart[], { type: a.mime }), a.mime, a.name);
    })();
    kept.set(key, p);
    p.catch(() => kept.delete(key));
  }
  return p;
}

/** Forgets what was read for this thread (its files may have changed: the agent wrote them again). */
export function forget(thread: string) {
  for (const [k, p] of kept)
    if (k.startsWith(thread + '\n')) {
      kept.delete(k);
      void p.then((s) => URL.revokeObjectURL(s.url), () => {});
    }
}

async function read(app: App, thread: string | undefined, src: string, signal?: AbortSignal, cap = Infinity): Promise<Shown> {
  if (isWeb(src) || /^\/\//.test(src) || (/^[a-z][\w+.-]*:\/\//i.test(src) && !/^file:\/\//i.test(src))) throw new Unshown('web');
  if (/^data:/i.test(src)) return fromData(src);
  if (!thread) throw new Unshown('missing');
  if (!app.has('reply-files')) throw new Unshown('old');
  const parts: Uint8Array[] = [];
  let from = 0,
    total = Infinity,
    mime = '',
    name = '',
    path = '';
  try {
    while (from < total) {
      signal?.throwIfAborted();
      const r = await app.engine.call('thread.file', { threadId: thread, path: src, from, limit: PIECE });
      signal?.throwIfAborted();
      if (r.total > cap) throw new Unshown('big');
      total = r.total;
      mime = r.mime;
      name = r.name;
      path = r.path;
      if (!r.data) break;
      const u = bytes(r.data);
      parts.push(u);
      from += u.length;
    }
  } catch (e) {
    if (e instanceof Unshown || signal?.aborted) throw e;
    const m = e instanceof Error ? e.message : String(e);
    if (e instanceof EngineError && e.code === 'not-found') throw new Unshown('missing');
    if (/inside the thread/.test(m)) throw new Unshown('outside');
    if (/not a picture|folder/.test(m)) throw new Unshown('kind');
    if (/20 MB/.test(m)) throw new Unshown('big');
    throw new Unshown('failed');
  }
  const blob = new Blob(parts as BlobPart[], { type: mime });
  return finish(blob, mime, name, path);
}

async function finish(blob: Blob, mime: string, name: string, path?: string): Promise<Shown> {
  if (mime === 'image/svg+xml') {
    const clean = cleanSvg(await blob.text());
    if (!clean) throw new Unshown('svg');
    const b = new Blob([clean.svg], { type: 'image/svg+xml' });
    return { url: URL.createObjectURL(b), blob: b, mime, name, path, notes: clean.notes };
  }
  if (!mime.startsWith('image/')) {
    // A model or a page: its bytes for its reader (Model.svelte, HtmlCard.svelte); no picture of its own.
    return { url: '', blob, mime, name, path, notes: [] };
  }
  return { url: URL.createObjectURL(blob), blob, mime, name, path, notes: [] };
}

function fromData(src: string): Promise<Shown> {
  const r = RASTER.exec(src);
  if (r) return finish(new Blob([bytes(r[2].replace(/\s+/g, '')) as BlobPart], { type: r[1] }), r[1], 'picture.' + r[1].slice(6));
  const s = SVG_DATA.exec(src);
  if (s) {
    let text: string;
    try {
      text = s[2] ? new TextDecoder().decode(bytes(s[3])) : decodeURIComponent(s[3]);
    } catch {
      throw new Unshown('svg');
    }
    return finish(new Blob([text], { type: 'image/svg+xml' }), 'image/svg+xml', 'picture.svg');
  }
  throw new Unshown('kind');
}

function bytes(b64: string): Uint8Array {
  const bin = atob(b64);
  const u = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) u[i] = bin.charCodeAt(i);
  return u;
}

/** The name a picture is shown by: its file's own, or the last part of what the reply wrote. */
export const nameOf = (src: string) => {
  const last = src.split(/[?#]/)[0].split(/[\\/]/).pop() || src;
  try {
    return decodeURIComponent(last).slice(0, 120);
  } catch {
    return last.slice(0, 120);
  }
};

// Stream pictures have shorter lifetimes than user attachments and Markdown.
// A remote preview never enters the normal file cache. A viewer owns its own
// URL so closing a preview cannot invalidate a picture still being inspected.
export async function streamPicture(app: App, thread: string, path: string, signal: AbortSignal, preview = false, from?: Shown) {
  if (app.guest || !app.has('reply-files')) throw new Unshown('outside');
  signal.throwIfAborted();
  const remote = app.client || app.shells.get(thread)?.machineId !== app.info?.machineId;
  const pic = from ? { ...from, url: URL.createObjectURL(from.blob) }
    : await read(app, thread, path, signal, remote && preview ? 4 * 1024 * 1024 : Infinity);
  const release = () => URL.revokeObjectURL(pic.url);
  if (signal.aborted || !pic.mime.startsWith('image/')) {
    release();
    throw new Unshown('kind');
  }
  signal.addEventListener('abort', release, { once: true });
  return pic;
}
