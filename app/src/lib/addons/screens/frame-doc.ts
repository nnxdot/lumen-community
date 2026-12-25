// Round 19, lane addons-screens (ADDONS.md §1.1, §2, Amendment 1): the page an add-on's screen runs as. Made here from
// the files the engine synced (never fetched): the contract's policy first, then the theme kit (`lumen.css`), then
// `lumen.js` with the frame's first state, then the add-on's own page with its styles, scripts, pictures and fonts
// written into it from the bundle (styles and scripts inline, pictures and fonts as data: URLs), so the frame needs no
// address of its own and asks the network for nothing. The page is read with DOMParser, which runs nothing.
import { frameMain, type FrameInit } from './lumen-js';

/** ADDONS.md §1.1, word for word. */
export const FRAME_CSP = "default-src 'none'; script-src blob: 'unsafe-inline'; style-src blob: 'unsafe-inline'; img-src blob: data:; font-src blob: data:";
/** §1.1: scripts, and nothing else: never allow-same-origin, never forms, pop-ups, top navigation or downloads. */
export const FRAME_SANDBOX = 'allow-scripts';

const MIME: Record<string, string> = {
  png: 'image/png',
  svg: 'image/svg+xml',
  webp: 'image/webp',
  woff2: 'font/woff2',
  json: 'application/json',
  css: 'text/css',
  js: 'text/javascript',
  html: 'text/html',
  md: 'text/markdown',
};
const extOf = (p: string) => p.split('.').pop()?.toLowerCase() ?? '';

/** A path the page names, as a key of the bundle (relative to the page's own folder), or null: an address, an
 *  absolute path or one that climbs out is never a bundle file (and the policy stops it anyway). */
export function bundlePath(from: string, ref: string): string | null {
  const r = ref.trim().split(/[?#]/)[0];
  if (!r || /^[a-z][a-z0-9+.-]*:/i.test(r) || r.startsWith('/') || r.startsWith('//')) return null;
  const parts = from.split('/').slice(0, -1);
  for (const seg of r.split('/')) {
    if (seg === '' || seg === '.') continue;
    if (seg === '..') {
      if (!parts.length) return null;
      parts.pop();
    } else parts.push(seg);
  }
  return parts.join('/');
}

/** Base64 of a file as text. */
function text(b64: string): string {
  const s = atob(b64);
  const u = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) u[i] = s.charCodeAt(i);
  return new TextDecoder().decode(u);
}
const dataUrl = (path: string, b64: string) => `data:${MIME[extOf(path)] ?? 'application/octet-stream'};base64,${b64}`;

/** A stylesheet's url(…) of bundle files as data: URLs; @import is dropped (the check refuses it too). */
function cssWithFiles(css: string, from: string, files: Record<string, string>): string {
  return css.replace(/@import[^;]*;/gi, '').replace(/url\(\s*(['"]?)([^'")]+)\1\s*\)/gi, (m, _q, ref: string) => {
    const p = bundlePath(from, ref);
    return p && files[p] !== undefined ? `url("${dataUrl(p, files[p])}")` : /^data:/i.test(ref.trim()) ? m : 'url("")';
  });
}

/** `</script` can't end a script written inline. */
const scriptSafe = (s: string) => s.replace(/<\/(script)/gi, '<\\/$1');
const styleSafe = (s: string) => s.replace(/<\/(style)/gi, '<\\/$1');

/** The whole page of a part: `entry` from the bundle, made whole as above. */
export function frameDoc(o: { entry: string; files: Record<string, string>; kitCss: string; init: FrameInit }): string {
  const { entry, files } = o;
  const raw = files[entry] !== undefined ? text(files[entry]) : `<p>${entry} is not in this add-on.</p>`;
  const doc = new DOMParser().parseFromString(raw, 'text/html');
  // Nothing the page says can widen what Lumen gives it.
  doc.querySelectorAll('base, meta[http-equiv]').forEach((n) => n.remove());
  doc.querySelectorAll('link').forEach((n) => {
    const rel = (n.getAttribute('rel') ?? '').toLowerCase();
    const p = bundlePath(entry, n.getAttribute('href') ?? '');
    if (rel.includes('stylesheet') && p && files[p] !== undefined) {
      const st = doc.createElement('style');
      st.textContent = styleSafe(cssWithFiles(text(files[p]), p, files));
      n.replaceWith(st);
    } else n.remove();
  });
  doc.querySelectorAll('style').forEach((n) => (n.textContent = styleSafe(cssWithFiles(n.textContent ?? '', entry, files))));
  doc.querySelectorAll('script').forEach((n) => {
    const src = n.getAttribute('src');
    if (src === null) return void (n.textContent = scriptSafe(n.textContent ?? ''));
    const p = bundlePath(entry, src);
    const s = doc.createElement('script');
    for (const a of Array.from(n.attributes)) if (a.name !== 'src' && a.name !== 'integrity' && a.name !== 'crossorigin') s.setAttribute(a.name, a.value);
    s.textContent = p && files[p] !== undefined ? scriptSafe(text(files[p])) : '';
    n.replaceWith(s);
  });
  for (const [sel, at] of [
    ['img', 'src'],
    ['source', 'src'],
    ['video', 'poster'],
    ['image', 'href'],
    ['use', 'href'],
    ['input[type=image]', 'src'],
  ] as const) {
    doc.querySelectorAll(sel).forEach((n) => {
      const v = n.getAttribute(at);
      if (v === null || /^data:/i.test(v.trim())) return;
      const p = bundlePath(entry, v);
      n.setAttribute(at, p && files[p] !== undefined ? dataUrl(p, files[p]) : '');
    });
  }
  doc.querySelectorAll('[srcset]').forEach((n) => n.removeAttribute('srcset'));
  doc.querySelectorAll('[style]').forEach((n) => n.setAttribute('style', cssWithFiles(n.getAttribute('style') ?? '', entry, files)));
  // Lumen's own first: the policy, the kit (before the add-on's styles), lumen.js with the frame's first state.
  const head = doc.head;
  const first = head.firstChild;
  const add = (n: Node) => head.insertBefore(n, first);
  const charset = doc.createElement('meta');
  charset.setAttribute('charset', 'utf-8');
  const csp = doc.createElement('meta');
  csp.setAttribute('http-equiv', 'Content-Security-Policy');
  csp.setAttribute('content', FRAME_CSP);
  const ref = doc.createElement('meta');
  ref.setAttribute('name', 'referrer');
  ref.setAttribute('content', 'no-referrer');
  const vp = doc.createElement('meta');
  vp.setAttribute('name', 'viewport');
  vp.setAttribute('content', 'width=device-width, initial-scale=1');
  const kit = doc.createElement('style');
  kit.id = 'lumen-kit';
  kit.textContent = styleSafe(o.kitCss);
  const js = doc.createElement('script');
  js.textContent = scriptSafe(`(${frameMain.toString()})(${JSON.stringify(o.init)});`);
  for (const n of [charset, csp, ref, vp, kit, js]) add(n);
  doc.querySelectorAll('head > meta[charset]').forEach((n, i) => i > 0 && n.remove());
  return '<!doctype html>\n' + doc.documentElement.outerHTML;
}
