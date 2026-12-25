// An SVG a reply points to, made safe to show (THREAD-01; the current Lumen's SvgReader.kt and SvgWriter.kt). Two
// halves, as there:
//
// The reader: the file into a small tree, expanding nothing. No DTD is read (a DOCTYPE without an internal subset is
// passed by; one with a subset, an ENTITY or any other declaration refuses the file); no entity but XML's five and
// numeric references, each decoded once. Namespaces are resolved, so an element is what its namespace says, whatever
// its prefix. One index that only moves forward, limits on elements, depth and attributes, and a deadline.
//
// The writer: a new SVG from that tree, of only what is on its lists, each value parsed by its own small grammar and
// written back from what was parsed, never copied through. No script, no event attribute, no link, no picture, no
// foreign object, no animation, no style sheet: the properties allowed are read from `style="…"` and from plain
// `.class` and element rules of a `<style>`, and written as attributes. Every reference is `#id` to an element written
// here, of the right kind; a `<use>` that loops is refused, and the elements its references multiply into are
// counted. A filter, a mask, a marker or a pattern is left out and said; an element clipped by a clip that cannot be
// written is left out whole, never drawn bare, so nothing its author hid is shown.
//
// What comes out is drawn only as a picture (an <img> of a blob), where a browser runs nothing and fetches nothing
// even if something were missed: two locks, not one.

const SVG_NS = 'http://www.w3.org/2000/svg';
const XLINK_NS = 'http://www.w3.org/1999/xlink';
const XML_NS = 'http://www.w3.org/XML/1998/namespace';

type Attr = { ns: string | null; local: string; value: string };
type El = { ns: string | null; local: string; attrs: Attr[]; kids: (El | string)[] };

export const LIMITS = { bytes: 8 << 20, elements: 20000, depth: 64, attrs: 64, allAttrs: 200000, ms: 400, written: 50000 };

class Refused extends Error {}
const no = (why = 'unreadable'): never => {
  throw new Refused(why);
};

/** The strict reader. Null when the text is not an SVG it can read so. */
export function readXml(s: string): El | null {
  try {
    return new Reader(s).document();
  } catch (e) {
    if (e instanceof Refused) return null;
    throw e;
  }
}

class Reader {
  i = 0;
  steps = 0;
  count = 0;
  attrsAll = 0;
  readonly deadline = performance.now() + LIMITS.ms;
  constructor(readonly s: string) {
    if (s.length > LIMITS.bytes) no('too big');
  }
  tick() {
    if ((++this.steps & 0xff) === 0 && performance.now() > this.deadline) no('too slow');
  }
  at(p: string) {
    return this.s.startsWith(p, this.i);
  }
  find(p: string) {
    const k = this.s.indexOf(p, this.i);
    return k < 0 ? no() : k;
  }
  space() {
    while (this.i < this.s.length && ' \t\r\n'.includes(this.s[this.i])) this.i++;
  }
  document(): El {
    if (this.s.charCodeAt(0) === 0xfeff) this.i = 1;
    let root: El | null = null;
    for (;;) {
      this.space();
      if (this.i >= this.s.length) break;
      if (this.at('<?')) this.i = this.find('?>') + 2;
      else if (this.at('<!--')) this.i = this.find('-->') + 3;
      else if (this.at('<!DOCTYPE')) {
        // Passed by only without an internal subset: no entity it could declare is ever read.
        const end = this.find('>');
        if (this.s.slice(this.i, end).includes('[')) no('a DTD');
        this.i = end + 1;
      } else if (this.at('<!')) no('a declaration');
      else if (this.at('<')) {
        if (root) no('two roots');
        root = this.element(new Map([['xml', XML_NS]]), 0);
      } else no('text outside the root');
    }
    if (!root || root.ns !== SVG_NS || root.local !== 'svg') no('not an SVG');
    return root!;
  }
  name(): string {
    const m = /^[A-Za-z_][\w.\-]*(:[A-Za-z_][\w.\-]*)?/.exec(this.s.slice(this.i, this.i + 200));
    if (!m) no();
    this.i += m![0].length;
    return m![0];
  }
  element(scope: Map<string, string>, depth: number): El {
    if (depth > LIMITS.depth || ++this.count > LIMITS.elements) no('too many elements');
    this.i++; // <
    const qname = this.name();
    const raw: [string, string][] = [];
    for (;;) {
      this.tick();
      this.space();
      if (this.at('/>') || this.at('>')) break;
      const an = this.name();
      this.space();
      if (this.s[this.i] !== '=') no();
      this.i++;
      this.space();
      const q = this.s[this.i];
      if (q !== '"' && q !== "'") no();
      const end = this.s.indexOf(q, this.i + 1);
      if (end < 0) no();
      const v = this.s.slice(this.i + 1, end);
      if (v.includes('<')) no();
      raw.push([an, decode(v)]);
      this.i = end + 1;
      if (raw.length > LIMITS.attrs || ++this.attrsAll > LIMITS.allAttrs) no('too many attributes');
    }
    // Namespaces first: what this element declares holds for it and its attributes.
    let inner = scope;
    for (const [an, v] of raw) {
      if (an === 'xmlns' || an.startsWith('xmlns:')) {
        if (inner === scope) inner = new Map(scope);
        inner.set(an === 'xmlns' ? '' : an.slice(6), v);
      }
    }
    const resolve = (q: string, el: boolean) => {
      const k = q.indexOf(':');
      if (k < 0) return { ns: el ? (inner.get('') ?? null) : null, local: q };
      const ns = inner.get(q.slice(0, k));
      if (ns === undefined) no('an unknown prefix');
      return { ns: ns!, local: q.slice(k + 1) };
    };
    const n = resolve(qname, true);
    const attrs: Attr[] = [];
    for (const [an, v] of raw) if (an !== 'xmlns' && !an.startsWith('xmlns:')) attrs.push({ ...resolve(an, false), value: v });
    const el: El = { ns: n.ns, local: n.local, attrs, kids: [] };
    if (this.at('/>')) {
      this.i += 2;
      return el;
    }
    this.i++; // >
    for (;;) {
      this.tick();
      if (this.i >= this.s.length) no('not closed');
      if (this.at('</')) {
        this.i += 2;
        if (this.name() !== qname) no('closed by another');
        this.space();
        if (this.s[this.i] !== '>') no();
        this.i++;
        return el;
      }
      if (this.at('<!--')) this.i = this.find('-->') + 3;
      else if (this.at('<![CDATA[')) {
        const end = this.find(']]>');
        el.kids.push(this.s.slice(this.i + 9, end));
        this.i = end + 3;
      } else if (this.at('<?')) this.i = this.find('?>') + 2;
      else if (this.at('<!')) no('a declaration');
      else if (this.at('<')) el.kids.push(this.element(inner, depth + 1));
      else {
        const end = this.s.indexOf('<', this.i);
        const text = this.s.slice(this.i, end < 0 ? this.s.length : end);
        el.kids.push(decode(text));
        this.i = end < 0 ? this.s.length : end;
      }
    }
  }
}

/** XML's five entities and numeric references, decoded once; any other `&` refuses the file. */
function decode(v: string): string {
  if (!v.includes('&')) return v;
  return v.replace(/&(#x[0-9a-fA-F]{1,6}|#[0-9]{1,7}|[A-Za-z0-9]+);|&/g, (m, e: string | undefined) => {
    if (!e) return no('a bare &');
    if (e === 'amp') return '&';
    if (e === 'lt') return '<';
    if (e === 'gt') return '>';
    if (e === 'quot') return '"';
    if (e === 'apos') return "'";
    if (e[0] === '#') {
      const code = e[1] === 'x' ? parseInt(e.slice(2), 16) : parseInt(e.slice(1), 10);
      if (!(code > 0 && code <= 0x10ffff) || (code >= 0xd800 && code <= 0xdfff)) no('a bad character');
      return String.fromCodePoint(code);
    }
    return no('an entity');
  });
}

// ---------- the writer ----------
const NUM = '[-+]?(?:\\d+\\.?\\d*|\\.\\d+)(?:[eE][-+]?\\d+)?';
const reNum = new RegExp(`^${NUM}$`);
const reLen = new RegExp(`^(${NUM})(px|pt|pc|mm|cm|in|em|ex|%)?$`);
const reNums = new RegExp(`^\\s*${NUM}(?:(?:\\s*,\\s*|\\s+)${NUM})*\\s*$`);
const reId = /^[A-Za-z_][\w.\-]{0,99}$/;
const rePath = /^[MmLlHhVvCcSsQqTtAaZz0-9eE.,+\-\s]*$/;
const reTransform = new RegExp(`^\\s*(?:(?:matrix|translate|scale|rotate|skewX|skewY)\\s*\\(\\s*${NUM}(?:(?:\\s*,\\s*|\\s+)${NUM}){0,5}\\s*\\)\\s*,?\\s*)+$`);
const COLOURS = /^(?:#[0-9a-fA-F]{3,4}|#[0-9a-fA-F]{6}|#[0-9a-fA-F]{8}|(?:rgb|rgba|hsl|hsla)\(\s*[\d.%\s,/+-]{1,60}\)|[a-zA-Z]{3,24})$/;

type Grammar = (v: string) => string | null;
const num: Grammar = (v) => (reNum.test(v.trim()) ? String(+v) : null);
const len: Grammar = (v) => {
  const m = reLen.exec(v.trim());
  return m ? +m[1] + (m[2] ?? '') : null;
};
const nums: Grammar = (v) => (reNums.test(v) && v.length < 200000 ? v.trim().split(/\s*,\s*|\s+/).map((x) => +x).join(' ') : null);
const pathData: Grammar = (v) => (v.length < 1000000 && rePath.test(v) ? v.replace(/\s+/g, ' ').trim() : null);
const transform: Grammar = (v) => (v.length < 2000 && reTransform.test(v) ? v.replace(/\s+/g, ' ').trim() : null);
const oneOf = (...ok: string[]): Grammar => (v) => (ok.includes(v.trim()) ? v.trim() : null);
const colour: Grammar = (v) => {
  const t = v.trim();
  if (t === 'none' || t === 'currentColor' || t === 'transparent') return t;
  if (/^url\(/.test(t)) return ref(t);
  return COLOURS.test(t) ? t : null;
};
const unit: Grammar = (v) => (/^\s*(?:\d*\.?\d+)\s*%?\s*$/.test(v) ? v.trim() : null);
const fontFamily: Grammar = (v) => (/^[\w\s,'"\-]{1,120}$/.test(v) ? v.replace(/["]/g, "'").trim() : null);
const text: Grammar = (v) => v;
/** `url(#id)`: a reference, checked once everything is written. */
function ref(v: string): string | null {
  const m = /^url\(\s*['"]?#([A-Za-z_][\w.\-]{0,99})['"]?\s*\)$/.exec(v.trim());
  return m ? `url(#${m[1]})` : null;
}

const PROPS: Record<string, Grammar> = {
  fill: colour,
  stroke: colour,
  'stop-color': colour,
  color: colour,
  'fill-opacity': unit,
  'stroke-opacity': unit,
  'stop-opacity': unit,
  opacity: unit,
  'stroke-width': len,
  'stroke-linecap': oneOf('butt', 'round', 'square'),
  'stroke-linejoin': oneOf('miter', 'round', 'bevel', 'arcs', 'miter-clip'),
  'stroke-miterlimit': num,
  'stroke-dasharray': (v) => (v.trim() === 'none' ? 'none' : nums(v)),
  'stroke-dashoffset': len,
  'fill-rule': oneOf('nonzero', 'evenodd'),
  'clip-rule': oneOf('nonzero', 'evenodd'),
  'clip-path': (v) => (v.trim() === 'none' ? null : ref(v)),
  display: oneOf('none', 'inline', 'block'),
  visibility: oneOf('visible', 'hidden', 'collapse'),
  'font-family': fontFamily,
  'font-size': len,
  'font-weight': oneOf('normal', 'bold', 'bolder', 'lighter', '100', '200', '300', '400', '500', '600', '700', '800', '900'),
  'font-style': oneOf('normal', 'italic', 'oblique'),
  'text-anchor': oneOf('start', 'middle', 'end'),
  'dominant-baseline': oneOf('auto', 'middle', 'central', 'hanging', 'alphabetic', 'mathematical', 'text-top', 'text-bottom'),
  'letter-spacing': len,
  'vector-effect': oneOf('none', 'non-scaling-stroke'),
};
/** What each element may carry beyond the properties, and how each is read. */
const GEOMETRY: Record<string, Record<string, Grammar>> = {
  svg: { x: len, y: len, width: len, height: len, viewBox: nums, preserveAspectRatio: (v) => (/^[\w\s]{1,40}$/.test(v) ? v.trim() : null) },
  g: {},
  defs: {},
  symbol: { viewBox: nums, preserveAspectRatio: (v) => (/^[\w\s]{1,40}$/.test(v) ? v.trim() : null) },
  use: { x: len, y: len, width: len, height: len },
  path: { d: pathData },
  rect: { x: len, y: len, width: len, height: len, rx: len, ry: len },
  circle: { cx: len, cy: len, r: len },
  ellipse: { cx: len, cy: len, rx: len, ry: len },
  line: { x1: len, y1: len, x2: len, y2: len },
  polyline: { points: nums },
  polygon: { points: nums },
  linearGradient: { x1: len, y1: len, x2: len, y2: len, gradientUnits: oneOf('userSpaceOnUse', 'objectBoundingBox'), gradientTransform: transform, spreadMethod: oneOf('pad', 'reflect', 'repeat') },
  radialGradient: { cx: len, cy: len, r: len, fx: len, fy: len, gradientUnits: oneOf('userSpaceOnUse', 'objectBoundingBox'), gradientTransform: transform, spreadMethod: oneOf('pad', 'reflect', 'repeat') },
  stop: { offset: unit },
  clipPath: { clipPathUnits: oneOf('userSpaceOnUse', 'objectBoundingBox') },
  text: { x: nums, y: nums, dx: nums, dy: nums, rotate: nums },
  tspan: { x: nums, y: nums, dx: nums, dy: nums },
};
const TRANSFORMED = new Set(['g', 'use', 'path', 'rect', 'circle', 'ellipse', 'line', 'polyline', 'polygon', 'clipPath', 'text']);
const GRADIENTS = new Set(['linearGradient', 'radialGradient']);
/** Left out and said: these draw, so a picture without them is not the whole picture. */
const UNHONOURED: Record<string, string> = { filter: 'filters', mask: 'masks', pattern: 'patterns', marker: 'markers', image: 'pictures inside it', foreignObject: 'a page inside it', a: 'links' };
/** Left out quietly: they draw nothing here. */
const QUIET = new Set(['title', 'desc', 'metadata', 'script', 'style', 'animate', 'animateTransform', 'animateMotion', 'set', 'view', 'cursor', 'font', 'font-face']);

type Out = { name: string; attrs: [string, string][]; kids: (Out | string)[]; id?: string; refs: string[]; clip?: string };

export type Clean = { svg: string; notes: string[]; width?: number; height?: number };

/** The SVG's text made anew from what is allowed, or null when it is refused (unreadable, too big, a loop). */
export function cleanSvg(source: string): Clean | null {
  const root = readXml(source);
  if (!root) return null;
  try {
    return write(root);
  } catch (e) {
    if (e instanceof Refused) return null;
    throw e;
  }
}

function write(root: El): Clean {
  const notes = new Set<string>();
  const rules = sheetRules(root);
  const ids = new Map<string, Out>();
  let written = 0;
  const one = (el: El, inText: boolean): Out | null => {
    if (el.ns !== SVG_NS) {
      notes.add('what is not SVG in it');
      return null;
    }
    if (UNHONOURED[el.local]) {
      notes.add(UNHONOURED[el.local]);
      return null;
    }
    if (QUIET.has(el.local) || !(el.local in GEOMETRY)) return null;
    if (inText && el.local !== 'tspan') return null;
    if (++written > LIMITS.written) no('too much to draw');
    const o: Out = { name: el.local, attrs: [], kids: [], refs: [] };
    const geo = GEOMETRY[el.local];
    const props = new Map<string, string>();
    // Rules of a <style> first, then attributes, then style="…" (the later wins, as in a browser).
    const cls = attr(el, 'class')?.split(/\s+/) ?? [];
    for (const r of rules) if (r.sel === el.local || cls.some((c) => r.sel === '.' + c)) for (const [k, v] of r.props) props.set(k, v);
    for (const a of el.attrs) {
      if (a.ns === null && a.local in PROPS) props.set(a.local, a.value);
    }
    for (const [k, v] of styleProps(attr(el, 'style') ?? '')) props.set(k, v);
    for (const a of el.attrs) {
      if (a.ns !== null) continue;
      const g = geo[a.local];
      if (g) {
        const v = g(a.value);
        if (v !== null) o.attrs.push([a.local, v]);
      } else if (a.local === 'transform' && TRANSFORMED.has(el.local)) {
        const v = transform(a.value);
        if (v !== null) o.attrs.push(['transform', v]);
      } else if (a.local === 'id' && reId.test(a.value)) {
        o.id = a.value;
      }
    }
    for (const [k, raw] of props) {
      const v = PROPS[k](raw);
      if (v === null) continue;
      if (k === 'clip-path') o.clip = v.slice(5, -1);
      else {
        if (v.startsWith('url(#')) o.refs.push(v.slice(5, -1));
        o.attrs.push([k, v]);
      }
    }
    if (el.local === 'use' || GRADIENTS.has(el.local)) {
      const href = el.attrs.find((a) => a.local === 'href' && (a.ns === null || a.ns === XLINK_NS))?.value.trim();
      const m = href && /^#([A-Za-z_][\w.\-]{0,99})$/.exec(href);
      if (m) {
        o.attrs.push(['href', '#' + m[1]]);
        o.refs.push(m[1]);
      } else if (el.local === 'use') return null;
    }
    const textual = el.local === 'text' || el.local === 'tspan';
    for (const k of el.kids) {
      if (typeof k === 'string') {
        if (textual) o.kids.push(k);
      } else {
        const w = one(k, textual);
        if (w) o.kids.push(w);
      }
    }
    if (o.id && !ids.has(o.id)) ids.set(o.id, o);
    else delete o.id;
    return o;
  };
  const top = one(root, false)!;
  // References: every #id must name an element written here, of the right kind; a clip that names nothing leaves its
  // element out whole; a <use> must not reach itself; and what references multiply into is counted.
  const kindOk = (o: Out, target: Out) => (o.name === 'use' ? !['linearGradient', 'radialGradient', 'stop', 'clipPath'].includes(target.name) : GRADIENTS.has(o.name) ? GRADIENTS.has(target.name) : GRADIENTS.has(target.name));
  const cost = new Map<Out, number>();
  const visiting = new Set<Out>();
  const weigh = (o: Out): number => {
    const known = cost.get(o);
    if (known !== undefined) return known;
    if (visiting.has(o)) no('a loop');
    visiting.add(o);
    let n = 1;
    for (const k of o.kids) if (typeof k !== 'string') n += weigh(k);
    if (o.name === 'use') for (const r of o.refs) {
      const t = ids.get(r);
      if (t) n += weigh(t);
    }
    if (o.clip) {
      const t = ids.get(o.clip);
      if (t) n += weigh(t);
    }
    visiting.delete(o);
    cost.set(o, n);
    if (n > LIMITS.written * 4) no('too much to draw');
    return n;
  };
  weigh(top);
  for (const o of ids.values()) weigh(o);
  const prune = (o: Out): Out | null => {
    if (o.clip) {
      const t = ids.get(o.clip);
      if (!t || t.name !== 'clipPath') {
        notes.add('a part its author clipped');
        return null;
      }
      o.attrs.push(['clip-path', `url(#${o.clip})`]);
    }
    for (const r of o.refs) {
      const t = ids.get(r);
      if (!t || !kindOk(o, t)) {
        if (o.name === 'use') return null;
        o.attrs = o.attrs.filter(([, v]) => v !== `url(#${r})` && v !== '#' + r);
      }
    }
    o.kids = o.kids.map((k) => (typeof k === 'string' ? k : prune(k))).filter((k): k is Out | string => k !== null);
    return o;
  };
  prune(top);
  let svg = '';
  const esc = (v: string) => v.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  const emit = (o: Out, root = false) => {
    svg += '<' + o.name + (root ? ` xmlns="${SVG_NS}"` : '');
    if (o.id) svg += ` id="${esc(o.id)}"`;
    for (const [k, v] of o.attrs) svg += ` ${k}="${esc(v)}"`;
    if (!o.kids.length) {
      svg += '/>';
      return;
    }
    svg += '>';
    for (const k of o.kids) if (typeof k === 'string') svg += esc(k);
    else emit(k);
    svg += '</' + o.name + '>';
  };
  emit(top, true);
  const size = (k: string) => {
    const v = top.attrs.find(([a]) => a === k)?.[1];
    return v && /^[\d.]+(px)?$/.test(v) ? parseFloat(v) : undefined;
  };
  let width = size('width'),
    height = size('height');
  const vb = top.attrs.find(([a]) => a === 'viewBox')?.[1].split(' ').map(Number);
  if ((!width || !height) && vb?.length === 4 && vb[2] > 0 && vb[3] > 0) {
    width ??= height ? (height * vb[2]) / vb[3] : vb[2];
    height ??= (width * vb[3]) / vb[2];
  }
  return { svg, notes: [...notes], width, height };
}

function attr(el: El, local: string) {
  return el.attrs.find((a) => a.ns === null && a.local === local)?.value;
}
function styleProps(style: string): [string, string][] {
  const out: [string, string][] = [];
  for (const part of style.split(';')) {
    const k = part.indexOf(':');
    if (k < 0) continue;
    const name = part.slice(0, k).trim().toLowerCase();
    const value = part.slice(k + 1).replace(/!important/i, '').trim();
    if (name in PROPS) out.push([name, value]);
  }
  return out;
}
/** A <style>'s plain rules: `.class` and element selectors, a comma list of them; anything else is passed by. */
function sheetRules(root: El): { sel: string; props: [string, string][] }[] {
  const out: { sel: string; props: [string, string][] }[] = [];
  const walk = (el: El) => {
    if (el.ns === SVG_NS && el.local === 'style') {
      // Comments and at-rules (an @import, an @font-face) out first; what is left is plain rules or nothing.
      const css = el.kids
        .filter((k): k is string => typeof k === 'string')
        .join('')
        .replace(/\/\*[\s\S]*?\*\//g, '')
        .replace(/@[^;{}]*;/g, '')
        .replace(/@[^{}]*\{[^{}]*\}/g, '');
      if (css.length > 200000) return;
      for (const m of css.matchAll(/([^{}@]+)\{([^{}]*)\}/g)) {
        const props = styleProps(m[2]);
        for (const sel of m[1].split(',').map((x) => x.trim())) if (/^\.?[A-Za-z_][\w\-]*$/.test(sel)) out.push({ sel, props });
        if (out.length > 2000) return;
      }
    }
    for (const k of el.kids) if (typeof k !== 'string') walk(k);
  };
  walk(root);
  return out;
}
