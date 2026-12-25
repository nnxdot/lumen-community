// Round 27 (lane motion, item 84; drawing r27-notes/16-dictation.html): what she says comes into the box one word at a
// time with a soft fade. A text box draws all its words in one colour, so the fade is drawn over it: a copy of the box's
// text laid out exactly as the box lays it out, transparent but for the newest words, which are drawn in the box's own
// ground and fade away (260 ms) to show the words under them. Nothing of it is there under Reduce motion or Effects
// off, or while nothing new has come.

/** What the copy takes from the box so its lines break where the box's do. */
const COPY = [
  'boxSizing',
  'fontFamily',
  'fontSize',
  'fontWeight',
  'fontStyle',
  'fontStretch',
  'fontVariantLigatures',
  'fontFeatureSettings',
  'lineHeight',
  'letterSpacing',
  'wordSpacing',
  'textTransform',
  'textIndent',
  'textAlign',
  'direction',
  'tabSize',
  'paddingTop',
  'paddingRight',
  'paddingBottom',
  'paddingLeft',
  'borderTopWidth',
  'borderRightWidth',
  'borderBottomWidth',
  'borderLeftWidth',
] as const;

export const VEIL_MS = 260;

/** The length the two texts share from their start. */
export function shared(a: string, b: string): number {
  const n = Math.min(a.length, b.length);
  let i = 0;
  while (i < n && a.charCodeAt(i) === b.charCodeAt(i)) i++;
  return i;
}

export interface Part {
  start: number;
  end: number;
  at: number;
}
/** The parts still fading once the text has become `next` (it shares `keep` letters with the text before) and the words
 *  from `keep` to `end` have just come. */
export function parts(was: Part[], keep: number, end: number, now: number): Part[] {
  const out = was.filter((p) => now - p.at < VEIL_MS && p.start < keep).map((p) => ({ ...p, end: Math.min(p.end, keep) }));
  if (end > keep) out.push({ start: keep, end, at: now });
  return out;
}

/** The first ground behind the box that is drawn (the box itself is usually see-through). */
function groundOf(el: Element | null): string {
  for (let x = el; x; x = x.parentElement) {
    const c = getComputedStyle(x).backgroundColor;
    const m = /rgba?\(([^)]+)\)/.exec(c);
    if (c && c !== 'transparent' && !(m && m[1].split(',').length === 4 && parseFloat(m[1].split(',')[3]) === 0)) return c;
  }
  return getComputedStyle(document.body).backgroundColor;
}

export class Veil {
  private el: HTMLDivElement | null = null;
  private list: Part[] = [];
  private text = '';
  private gone: ReturnType<typeof setTimeout> | null = null;
  private sync = () => {
    if (this.el) this.el.scrollTop = this.field.scrollTop;
  };
  constructor(readonly field: HTMLTextAreaElement) {}

  /** The box's text went from `was` to `next`; what she said ends at `end`. */
  show(was: string, next: string, end: number) {
    if (quiet()) return;
    const now = performance.now();
    this.list = parts(this.list, shared(was, next), end, now);
    this.text = next;
    if (!this.list.length) return;
    this.draw(now);
    if (this.gone) clearTimeout(this.gone);
    this.gone = setTimeout(() => this.clear(), VEIL_MS + 40);
  }

  private draw(now: number) {
    const f = this.field;
    if (!f.isConnected || !f.parentElement) return;
    let el = this.el;
    if (!el) {
      el = this.el = document.createElement('div');
      el.className = 'vdveil';
      el.setAttribute('aria-hidden', 'true');
      f.after(el);
      f.addEventListener('scroll', this.sync, { passive: true });
    }
    const cs = getComputedStyle(f);
    for (const k of COPY) el.style[k] = cs[k];
    el.style.left = `${f.offsetLeft}px`;
    el.style.top = `${f.offsetTop}px`;
    el.style.width = `${f.offsetWidth}px`;
    el.style.height = `${f.offsetHeight}px`;
    el.style.setProperty('--vd-ground', groundOf(f.parentElement));
    el.replaceChildren();
    let at = 0;
    for (const p of [...this.list].sort((a, b) => a.start - b.start)) {
      if (p.start > at) el.append(this.text.slice(at, p.start));
      const s = document.createElement('span');
      s.textContent = this.text.slice(p.start, p.end);
      s.style.animationDelay = `${-(now - p.at)}ms`;
      el.append(s);
      at = Math.max(at, p.end);
    }
    // The rest too, so a word the box carries to the next line is carried here as well.
    el.append(this.text.slice(at) + '​');
    el.scrollTop = f.scrollTop;
  }

  clear() {
    if (this.gone) clearTimeout(this.gone);
    this.gone = null;
    this.list = [];
    this.field.removeEventListener('scroll', this.sync);
    this.el?.remove();
    this.el = null;
  }
}

function quiet(): boolean {
  if (document.documentElement.getAttribute('data-effects') === 'off') return true;
  return typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
}
