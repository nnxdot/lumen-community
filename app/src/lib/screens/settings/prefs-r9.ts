// Round 9's device preferences, each kept in the browser's storage as the accent and the effects are (accent.ts,
// effects.svelte.ts), read before the first paint by static/accent.js where the page's look depends on them, and
// never sent to the engine: a phone paired with a computer chooses its own.
//
//   lumen.text    the conversation's text (PLATFORM-37, SHELL-28): {size, code, face}. On the root as
//                 data-tsize, data-csize (s, l, xl; nothing for the default), data-tface (mono, serif; nothing for
//                 Figtree). styles/text-look.css does the rest.
//   lumen.hide    Hide personal info (SHELL-35): '1' when on. On the root as data-hide; the masker
//                 (privacy-mask.ts) runs only while it is on.
//   lumen.limits  Plan limit alerts (SHELL-18): '0' when turned off (on unless turned off, as in Lumen).

export const SIZES = ['s', 'm', 'l', 'xl'] as const;
export type Size = (typeof SIZES)[number];
export const FACES = ['sans', 'mono', 'serif'] as const;
export type Face = (typeof FACES)[number];
export interface TextLook {
  size: Size;
  code: Size;
  face: Face;
}
export const TEXT_FIRST: TextLook = { size: 'm', code: 'm', face: 'sans' };

const get = (k: string) => {
  try {
    return localStorage.getItem(k);
  } catch {
    return null;
  }
};
const put = (k: string, v: string | null) => {
  try {
    if (v === null) localStorage.removeItem(k);
    else localStorage.setItem(k, v);
  } catch {
    /* a page with no storage keeps it for this visit only */
  }
};
const one = <T extends string>(list: readonly T[], v: unknown, d: T): T => (typeof v === 'string' && (list as readonly string[]).includes(v) ? (v as T) : d);

export function textNow(): TextLook {
  try {
    const o = JSON.parse(get('lumen.text') ?? '{}') as Partial<TextLook>;
    return { size: one(SIZES, o.size, 'm'), code: one(SIZES, o.code, 'm'), face: one(FACES, o.face, 'sans') };
  } catch {
    return { ...TEXT_FIRST };
  }
}
export const isFirstText = (t: TextLook) => t.size === 'm' && t.code === 'm' && t.face === 'sans';

/** Puts the look on the root (the same as static/accent.js does before the first paint). */
export function applyText(t: TextLook) {
  const r = document.documentElement;
  const set = (k: string, v: string | null) => (v === null ? r.removeAttribute(k) : r.setAttribute(k, v));
  set('data-tsize', t.size === 'm' ? null : t.size);
  set('data-csize', t.code === 'm' ? null : t.code);
  set('data-tface', t.face === 'sans' ? null : t.face);
}
export function setText(t: TextLook) {
  put('lumen.text', isFirstText(t) ? null : JSON.stringify(t));
  applyText(t);
}

export const hideNow = () => get('lumen.hide') === '1';
export async function setHide(on: boolean) {
  put('lumen.hide', on ? '1' : null);
  const m = await import('./privacy-mask');
  if (on) m.startMask();
  else m.stopMask();
}

export const limitsNow = () => get('lumen.limits') !== '0';
export function setLimits(on: boolean) {
  put('lumen.limits', on ? null : '0');
}
