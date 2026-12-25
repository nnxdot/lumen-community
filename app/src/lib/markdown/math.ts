// Math in a reply (THREAD-16): TeX, as agents write it ($$…$$, \[…\], a math, latex, tex or katex fence, and $…$ in
// running text), read by Lumen's own reader into MathML, the web's own way of setting formulas (MathML Core: every
// web view Lumen runs in draws it). As the current Lumen (MathView.kt), it reads what agents write: fractions, roots,
// scripts, big operators with limits, accents, delimiters that grow, matrices and cases, Greek, the usual symbols and
// the named functions. It makes plain objects; Math.svelte builds the elements from them by name, so nothing written
// can become markup or run. Past its limits (length, depth, size) it gives up, and the TeX shows as written.

export type MNode = { tag: string; attrs?: Record<string, string>; kids: (MNode | string)[] };

export const MATH_LIMITS = { chars: 6000, depth: 40, nodes: 6000 };

class TooMuch extends Error {}

const GREEK: Record<string, string> = {
  alpha: 'α', beta: 'β', gamma: 'γ', delta: 'δ', epsilon: 'ϵ', varepsilon: 'ε', zeta: 'ζ', eta: 'η', theta: 'θ', vartheta: 'ϑ',
  iota: 'ι', kappa: 'κ', lambda: 'λ', mu: 'μ', nu: 'ν', xi: 'ξ', omicron: 'ο', pi: 'π', varpi: 'ϖ', rho: 'ρ', varrho: 'ϱ',
  sigma: 'σ', varsigma: 'ς', tau: 'τ', upsilon: 'υ', phi: 'ϕ', varphi: 'φ', chi: 'χ', psi: 'ψ', omega: 'ω',
  Gamma: 'Γ', Delta: 'Δ', Theta: 'Θ', Lambda: 'Λ', Xi: 'Ξ', Pi: 'Π', Sigma: 'Σ', Upsilon: 'Υ', Phi: 'Φ', Psi: 'Ψ', Omega: 'Ω',
};
/** Relations and operators: an `mo`, spaced as one. */
const OPS: Record<string, string> = {
  cdot: '⋅', times: '×', div: '÷', pm: '±', mp: '∓', leq: '≤', le: '≤', geq: '≥', ge: '≥', neq: '≠', ne: '≠', approx: '≈',
  equiv: '≡', sim: '∼', simeq: '≃', cong: '≅', propto: '∝', in: '∈', notin: '∉', ni: '∋', subset: '⊂', subseteq: '⊆', supset: '⊃',
  supseteq: '⊇', cup: '∪', cap: '∩', setminus: '∖', to: '→', rightarrow: '→', leftarrow: '←', gets: '←', Rightarrow: '⇒',
  Leftarrow: '⇐', leftrightarrow: '↔', Leftrightarrow: '⇔', iff: '⟺', implies: '⟹', mapsto: '↦', longrightarrow: '⟶',
  longmapsto: '⟼', uparrow: '↑', downarrow: '↓', circ: '∘', ast: '∗', star: '⋆', bullet: '∙', land: '∧', wedge: '∧', lor: '∨',
  vee: '∨', neg: '¬', lnot: '¬', oplus: '⊕', otimes: '⊗', ll: '≪', gg: '≫', mid: '∣', parallel: '∥', perp: '⊥', vdash: '⊢',
  models: '⊨', prec: '≺', succ: '≻', preceq: '⪯', succeq: '⪰', coloneqq: '≔', triangleq: '≜', doteq: '≐', lt: '<', gt: '>',
};
/** Symbols that are not operators: an `mi` (or `mo` for the dots), drawn upright. */
const SYMS: Record<string, string> = {
  infty: '∞', partial: '∂', nabla: '∇', forall: '∀', exists: '∃', nexists: '∄', emptyset: '∅', varnothing: '∅', angle: '∠',
  hbar: 'ℏ', ell: 'ℓ', Re: 'ℜ', Im: 'ℑ', aleph: 'ℵ', wp: '℘', prime: '′', degree: '°', triangle: '△', square: '□', top: '⊤',
  bot: '⊥', ldots: '…', dots: '…', cdots: '⋯', vdots: '⋮', ddots: '⋱', langle: '⟨', rangle: '⟩', lfloor: '⌊', rfloor: '⌋',
  lceil: '⌈', rceil: '⌉', lvert: '|', rvert: '|', lVert: '‖', rVert: '‖', vert: '|', Vert: '‖', backslash: '∖', '{': '{', '}': '}',
  '%': '%', $: '$', '&': '&', _: '_', '#': '#', '|': '‖', checkmark: '✓', dagger: '†', ddagger: '‡', S: '§', P: '¶',
};
const BIG: Record<string, string> = {
  sum: '∑', prod: '∏', coprod: '∐', int: '∫', iint: '∬', iiint: '∭', oint: '∮', bigcup: '⋃', bigcap: '⋂', bigoplus: '⨁',
  bigotimes: '⨂', bigvee: '⋁', bigwedge: '⋀',
};
const INTEGRALS = new Set(['int', 'iint', 'iiint', 'oint']);
/** Named functions, upright; those with limits under them in a display. */
const FUNCS = new Set(['sin', 'cos', 'tan', 'cot', 'sec', 'csc', 'arcsin', 'arccos', 'arctan', 'sinh', 'cosh', 'tanh', 'coth', 'log', 'ln', 'lg', 'exp', 'det', 'dim', 'ker', 'hom', 'deg', 'arg', 'gcd', 'Pr', 'mod', 'bmod']);
const LIMFUNCS = new Set(['lim', 'liminf', 'limsup', 'max', 'min', 'sup', 'inf', 'argmax', 'argmin']);
const ACCENTS: Record<string, [string, 'over' | 'under']> = {
  hat: ['^', 'over'], widehat: ['^', 'over'], bar: ['¯', 'over'], overline: ['‾', 'over'], vec: ['→', 'over'], dot: ['˙', 'over'],
  ddot: ['¨', 'over'], tilde: ['~', 'over'], widetilde: ['~', 'over'], acute: ['´', 'over'], grave: ['`', 'over'], check: ['ˇ', 'over'],
  breve: ['˘', 'over'], overrightarrow: ['→', 'over'], overleftarrow: ['←', 'over'], underline: ['_', 'under'], overbrace: ['⏞', 'over'],
  underbrace: ['⏟', 'under'],
};
const SPACES: Record<string, string> = { ',': '0.1667em', ':': '0.2222em', '>': '0.2222em', ';': '0.2778em', ' ': '0.25em', quad: '1em', qquad: '2em', enspace: '0.5em', thinspace: '0.1667em', '!': '0em' };
const ENVS: Record<string, [string, string]> = { matrix: ['', ''], smallmatrix: ['', ''], pmatrix: ['(', ')'], bmatrix: ['[', ']'], Bmatrix: ['{', '}'], vmatrix: ['|', '|'], Vmatrix: ['‖', '‖'], cases: ['{', ''], rcases: ['', '}'], aligned: ['', ''], align: ['', ''], 'align*': ['', ''], gathered: ['', ''], gather: ['', ''], 'gather*': ['', ''], split: ['', ''], array: ['', ''], eqnarray: ['', ''], 'eqnarray*': ['', ''] };

// Letters in the faces \mathbb, \mathbf, \mathcal, \mathsf, \mathtt, \mathfrak (MathML Core draws only plain and
// italic, so these are Unicode's own letters).
const FACE_BASE: Record<string, [number, number, number | null]> = {
  bf: [0x1d400, 0x1d41a, 0x1d7ce],
  cal: [0x1d49c, 0x1d4b6, null],
  sf: [0x1d5a0, 0x1d5ba, 0x1d7e2],
  tt: [0x1d670, 0x1d68a, 0x1d7f6],
  frak: [0x1d504, 0x1d51e, null],
  bb: [0x1d538, 0x1d552, 0x1d7d8],
};
const HOLES: Record<string, string> = { calB: 'ℬ', calE: 'ℰ', calF: 'ℱ', calH: 'ℋ', calI: 'ℐ', calL: 'ℒ', calM: 'ℳ', calR: 'ℛ', cale: 'ℯ', calg: 'ℊ', calo: 'ℴ', frakC: 'ℭ', frakH: 'ℌ', frakI: 'ℑ', frakR: 'ℜ', frakZ: 'ℨ', bbC: 'ℂ', bbH: 'ℍ', bbN: 'ℕ', bbP: 'ℙ', bbQ: 'ℚ', bbR: 'ℝ', bbZ: 'ℤ' };
function face(f: string, s: string) {
  const b = FACE_BASE[f];
  let o = '';
  for (const ch of s) {
    const hole = HOLES[f + ch];
    const c = ch.charCodeAt(0);
    if (hole) o += hole;
    else if (c >= 65 && c <= 90) o += String.fromCodePoint(b[0] + c - 65);
    else if (c >= 97 && c <= 122) o += String.fromCodePoint(b[1] + c - 97);
    else if (c >= 48 && c <= 57 && b[2] !== null) o += String.fromCodePoint(b[2] + c - 48);
    else o += ch;
  }
  return o;
}

const el = (tag: string, kids: (MNode | string)[] = [], attrs?: Record<string, string>): MNode => ({ tag, kids, ...(attrs ? { attrs } : {}) });
const mo = (v: string, attrs?: Record<string, string>) => el('mo', [v], attrs);
const row = (kids: MNode[]) => (kids.length === 1 ? kids[0] : el('mrow', kids));

const isAsciiLetter = (cc: number) => (cc >= 65 && cc <= 90) || (cc >= 97 && cc <= 122);
const isAsciiWordEnd = (cc: number) => !((cc >= 65 && cc <= 90) || (cc >= 97 && cc <= 122) || (cc >= 48 && cc <= 57) || cc === 95);

class Reader {
  i = 0;
  depth = 0;
  nodes = 0;
  constructor(readonly s: string, readonly display: boolean) {}
  get c() {
    return this.s[this.i];
  }
  made(n: MNode) {
    if (++this.nodes > MATH_LIMITS.nodes) throw new TooMuch();
    return n;
  }
  space() {
    const s = this.s;
    const len = s.length;
    let i = this.i;
    while (i < len) {
      const cc = s.charCodeAt(i);
      if (cc === 32 || cc === 9 || cc === 10 || cc === 13 || cc === 12 || cc === 11 || (cc >= 128 && /\s/.test(s[i]))) i++;
      else break;
    }
    this.i = i;
  }
  /** A command's name after its backslash: letters, or one other character. */
  name() {
    const s = this.s;
    const start = ++this.i;
    const len = s.length;
    if (start >= len) {
      this.i = start + 1;
      return '';
    }
    const max = start + 40 < len ? start + 40 : len;
    let j = start;
    while (j < max && isAsciiLetter(s.charCodeAt(j))) j++;
    if (j > start) {
      if (j < max && s.charCodeAt(j) === 42) j++;
      this.i = j;
      return s.slice(start, j);
    }
    const ch = s[start];
    this.i = start + 1;
    return ch;
  }
  peekName() {
    const at = this.i;
    const n = this.c === '\\' ? this.name() : '';
    this.i = at;
    return n;
  }
  /** Items up to `end` (`}`, `]`), or to the end; in a table, also to `&` and `\\`. */
  list(end: string | null, table = false): MNode[] {
    if (++this.depth > MATH_LIMITS.depth) throw new TooMuch();
    const out: MNode[] = [];
    const s = this.s;
    const len = s.length;
    for (;;) {
      this.space();
      const c = this.c;
      // A group never closed: the TeX is not whole, and shows as written.
      if (c === undefined) {
        if (end) throw new TooMuch();
        break;
      }
      if (end && c === end) {
        this.i++;
        break;
      }
      if (table && (c === '&' || (c === '\\' && s[this.i + 1] === '\\'))) break;
      if (c === '\\') {
        const i1 = this.i + 1;
        if (
          (s.startsWith('right', i1) && (i1 + 5 >= len || isAsciiWordEnd(s.charCodeAt(i1 + 5)))) ||
          (s.startsWith('end', i1) && (i1 + 3 >= len || isAsciiWordEnd(s.charCodeAt(i1 + 3))))
        ) break;
      }
      if (c === '^' || c === '_') {
        this.i++;
        const base = out.pop() ?? el('mrow');
        out.push(this.scripts(base, c));
        continue;
      }
      if (c === "'") {
        this.i++;
        const base = out.pop() ?? el('mrow');
        out.push(this.made(el('msup', [base, mo('′')])));
        continue;
      }
      if (c === '\\' && this.s[this.i + 1] === '\\') {
        this.i += 2;
        out.push(this.made(el('mspace', [], { linebreak: 'newline' })));
        continue;
      }
      const a = this.atom();
      if (a) out.push(a);
    }
    this.depth--;
    return out;
  }
  /** One `^` or `_` after `base`, and the other one after it. */
  scripts(base: MNode, first: string): MNode {
    let sub: MNode | null = null,
      sup: MNode | null = null;
    const read = (k: string) => {
      const a = this.arg();
      if (k === '^') sup = a;
      else sub = a;
    };
    read(first);
    this.space();
    if ((this.c === '^' && !sup) || (this.c === '_' && !sub)) {
      const k = this.c;
      this.i++;
      read(k);
    }
    const under = base.attrs?.['data-limits'] === 'under' && this.display;
    if (base.attrs) delete base.attrs['data-limits'];
    if (under) return this.made(sub && sup ? el('munderover', [base, sub, sup]) : sub ? el('munder', [base, sub]) : el('mover', [base, sup!]));
    return this.made(sub && sup ? el('msubsup', [base, sub, sup]) : sub ? el('msub', [base, sub]) : el('msup', [base, sup!]));
  }
  /** A command's argument: a group in braces, or one atom. */
  arg(): MNode {
    this.space();
    if (this.c === '{') {
      this.i++;
      return row(this.list('}'));
    }
    return this.atom() ?? el('mrow');
  }
  /** An argument's text as written (for \text and the faces). */
  raw(): string {
    this.space();
    if (this.c !== '{') {
      const ch = this.c ?? '';
      this.i++;
      return ch;
    }
    let depth = 0;
    const start = ++this.i;
    for (; this.i < this.s.length; this.i++) {
      const ch = this.s[this.i];
      if (ch === '\\') this.i++;
      else if (ch === '{') depth++;
      else if (ch === '}' && depth-- === 0) break;
    }
    const t = this.s.slice(start, this.i);
    this.i++;
    return t;
  }
  delim(): string {
    this.space();
    if (this.c === '\\') {
      const n = this.name();
      return SYMS[n] ?? OPS[n] ?? (n === '{' || n === '}' ? n : '');
    }
    const ch = this.c ?? '';
    this.i++;
    return ch === '.' ? '' : ch;
  }
  atom(): MNode | null {
    const c = this.c;
    if (c === undefined) return null;
    if (c === '{') {
      this.i++;
      return this.made(el('mrow', this.list('}')));
    }
    if (c === '}') {
      this.i++;
      return null;
    }
    if (c !== '\\') {
      const cc = c.charCodeAt(0);
      this.i++;
      if (isAsciiLetter(cc)) return this.made(el('mi', [c]));
      if ((cc >= 48 && cc <= 57) || cc === 46) {
        const start = this.i - 1;
        const s = this.s;
        const len = s.length;
        while (this.i < len) {
          const d = s.charCodeAt(this.i);
          if ((d >= 48 && d <= 57) || d === 46) this.i++;
          else break;
        }
        return this.made(el('mn', [s.slice(start, this.i)]));
      }
      if (cc === 45) return this.made(mo('−'));
      if (cc === 126) return this.made(el('mspace', [], { width: '0.25em' }));
      if (cc === 38) return null;
      if ('+=<>,;:!?/|()[]*'.includes(c)) return this.made(mo(c));
      return this.made(el(/\p{L}/u.test(c) ? 'mi' : 'mo', [c]));
    }
    const n = this.name();
    if (n in SPACES) return this.made(el('mspace', [], { width: SPACES[n] }));
    switch (n) {
      case 'frac':
      case 'dfrac':
      case 'tfrac':
      case 'cfrac': {
        const a = this.arg();
        return this.made(el('mfrac', [a, this.arg()]));
      }
      case 'binom':
      case 'dbinom':
      case 'tbinom': {
        const a = this.arg();
        return this.made(el('mrow', [mo('('), el('mfrac', [a, this.arg()], { linethickness: '0' }), mo(')')]));
      }
      case 'sqrt': {
        this.space();
        if (this.c === '[') {
          this.i++;
          const deg = row(this.list(']'));
          return this.made(el('mroot', [this.arg(), deg]));
        }
        return this.made(el('msqrt', [this.arg()]));
      }
      case 'text':
      case 'textrm':
      case 'textit':
      case 'textbf':
      case 'mbox':
      case 'textsf':
      case 'texttt':
        return this.made(el('mtext', [this.raw().replace(/\\([{}%$&_#])/g, '$1')]));
      case 'operatorname':
      case 'mathrm':
      case 'rm':
        return this.made(el('mi', [this.raw().replace(/\\,/g, ' ')], { mathvariant: 'normal' }));
      case 'mathit':
        return this.made(el('mi', [this.raw()]));
      case 'mathbf':
      case 'boldsymbol':
      case 'bm':
      case 'bf':
        return this.made(el('mi', [face('bf', this.raw())], { mathvariant: 'normal' }));
      case 'mathbb':
      case 'mathcal':
      case 'mathscr':
      case 'mathsf':
      case 'mathtt':
      case 'mathfrak': {
        const f = n === 'mathscr' ? 'cal' : n.slice(4);
        return this.made(el('mi', [face(f, this.raw())], { mathvariant: 'normal' }));
      }
      case 'left': {
        const open = this.delim();
        const inner = this.list(null);
        let close = '';
        if (this.peekName() === 'right') {
          this.name();
          close = this.delim();
        }
        return this.made(el('mrow', [mo(open, { fence: 'true', stretchy: 'true' }), row(inner), mo(close, { fence: 'true', stretchy: 'true' })]));
      }
      case 'right':
        this.delim();
        return null;
      case 'big':
      case 'Big':
      case 'bigg':
      case 'Bigg':
      case 'bigl':
      case 'bigr':
      case 'Bigl':
      case 'Bigr':
      case 'biggl':
      case 'biggr':
      case 'Biggl':
      case 'Biggr':
        return this.made(mo(this.delim(), { stretchy: 'false' }));
      case 'begin':
        return this.env(this.raw().trim());
      case 'end':
        this.raw();
        return null;
      case 'color':
      case 'textcolor':
      case 'colorbox':
        // A colour is a reply's own wish; Lumen draws math in its ink.
        this.raw();
        return n === 'color' ? null : this.arg();
      case 'displaystyle':
      case 'textstyle':
      case 'limits':
      case 'nolimits':
      case 'nonumber':
      case 'notag':
        return null;
      case 'not':
        return this.made(mo('̸'));
      case 'over':
        return this.made(mo('/'));
    }
    if (n in ACCENTS) {
      const [mark, where] = ACCENTS[n];
      const base = this.arg();
      return this.made(where === 'over' ? el('mover', [base, mo(mark)], { accent: 'true' }) : el('munder', [base, mo(mark)], { accentunder: 'true' }));
    }
    if (n in BIG) return this.made(mo(BIG[n], { largeop: 'true', 'data-limits': INTEGRALS.has(n) ? 'side' : 'under' }));
    if (LIMFUNCS.has(n)) return this.made(el('mi', [n.replace(/^arg(max|min)$/, 'arg $1')], { mathvariant: 'normal', 'data-limits': 'under' }));
    if (FUNCS.has(n)) return this.made(el('mrow', [el('mi', [n], { mathvariant: 'normal' }), el('mspace', [], { width: '0.1667em' })]));
    if (n in GREEK) return this.made(el('mi', [GREEK[n]], /^[A-Z]/.test(n) ? { mathvariant: 'normal' } : undefined));
    if (n in OPS) return this.made(mo(OPS[n]));
    if (n in SYMS) return this.made(/dots$/.test(n) ? mo(SYMS[n]) : el('mi', [SYMS[n]], { mathvariant: 'normal' }));
    // A command Lumen does not know: shown as written.
    return this.made(el('mtext', ['\\' + n]));
  }
  env(name: string): MNode {
    if (name === 'array') this.raw();
    const rows: MNode[][] = [[]];
    for (let guard = 0; guard < 10000; guard++) {
      const before = this.i;
      const cell = this.list(null, true);
      rows[rows.length - 1].push(this.made(el('mtd', [row(cell)])));
      this.space();
      if (this.c === '&') {
        this.i++;
        continue;
      }
      if (this.c === '\\' && this.s[this.i + 1] === '\\') {
        this.i += 2;
        rows.push([]);
        continue;
      }
      if (this.peekName() === 'end') {
        this.name();
        this.raw();
        break;
      }
      if (this.i >= this.s.length) break;
      if (this.i === before) this.i++;
    }
    while (rows.length && rows[rows.length - 1].every((td) => !td.kids.length || (td.kids[0] as MNode).tag === 'mrow' && !(td.kids[0] as MNode).kids.length)) rows.pop();
    const aligned = /^(aligned|align\*?|split|eqnarray\*?)$/.test(name);
    const attrs: Record<string, string> = aligned ? { columnalign: 'right left', columnspacing: '0.2em' } : name === 'cases' ? { columnalign: 'left left' } : {};
    const table = this.made(el('mtable', rows.map((r) => el('mtr', r)), Object.keys(attrs).length ? attrs : undefined));
    const [l, r] = ENVS[name] ?? ['', ''];
    return l || r ? this.made(el('mrow', [mo(l, { fence: 'true', stretchy: 'true' }), table, mo(r, { fence: 'true', stretchy: 'true' })])) : table;
  }
}

/** The formula as MathML's tree, or null when Lumen cannot read it within its limits. */
export function texToMathml(tex: string, display: boolean): MNode | null {
  if (tex.length > MATH_LIMITS.chars) return null;
  try {
    const r = new Reader(tex, display);
    const items = r.list(null);
    // A stray \right or \end at the top: passed by, and the rest read.
    while (r.i < tex.length) {
      const at = r.i;
      r.name();
      if (tex[at + 1] === 'e') r.raw();
      else r.delim();
      items.push(...r.list(null));
      if (r.i === at) break;
    }
    // Lines a display breaks with \\ outside an environment: one row each.
    const lines: MNode[][] = [[]];
    for (const x of items) {
      if (x.tag === 'mspace' && x.attrs?.linebreak) lines.push([]);
      else lines[lines.length - 1].push(x);
    }
    const body = lines.length > 1 ? el('mtable', lines.filter((l) => l.length).map((l) => el('mtr', [el('mtd', [row(l)])]))) : row(lines[0]);
    const clean = (n: MNode) => {
      if (n.attrs) delete n.attrs['data-limits'];
      for (const k of n.kids) if (typeof k !== 'string') clean(k);
    };
    clean(body);
    return el('math', [body], display ? { display: 'block' } : undefined);
  } catch (e) {
    if (e instanceof TooMuch) return null;
    throw e;
  }
}

/** The MathML elements and attributes Math.svelte makes: nothing else is ever made from a reply's TeX. */
export const MATHML_TAGS = new Set(['math', 'mrow', 'mi', 'mn', 'mo', 'mtext', 'mspace', 'mfrac', 'msqrt', 'mroot', 'msup', 'msub', 'msubsup', 'munder', 'mover', 'munderover', 'mtable', 'mtr', 'mtd']);
export const MATHML_ATTRS = new Set(['display', 'mathvariant', 'stretchy', 'fence', 'largeop', 'accent', 'accentunder', 'linethickness', 'width', 'linebreak', 'columnalign', 'columnspacing']);
