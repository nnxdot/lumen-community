export type Source = { kind: 'mention' | 'image' | 'attachment' | 'file' | 'thread' | 'pr' | 'terminal' | 'code'; label: string; key: string };
export type Piece = { from: number; to: number; raw: string; source?: Source };
type Row = { from: number; to: number; style: string; prefix: string; pieces: Piece[] };

export function wrapSelection(value: string, start: number, end: number, kind: 'terminal' | 'code') {
  if (start < 0 || start >= end || end > value.length) return;
  const selection = value.slice(start, end);
  const fence = '`'.repeat(Math.max(3, ...Array.from(selection.matchAll(/^`+/gm), m => m[0].length + 1)));
  const before = value.slice(0, start), after = value.slice(end);
  const block = (before && !before.endsWith('\n') ? '\n' : '') + fence + kind + '\n' + selection
    + (selection.endsWith('\n') ? '' : '\n') + fence + (after.startsWith('\n') ? '' : '\n');
  return { text: before + block + after, pos: before.length + block.length };
}

// Never reconstruct a draft from the formatted view. Move just this UTF-16 range,
// preserving all other text (including repeated references and whitespace).
export function reposition(text: string, piece: Piece, target: number) {
  const { from, to, raw } = piece;
  if (!Number.isInteger(target) || text.slice(from, to) !== raw || target < 0 || target > text.length) return;
  if (/[\uDC00-\uDFFF]/.test(text[target])) target--;
  if (target >= from && target <= to) return;
  const rest = text.slice(0, from) + text.slice(to);
  const pos = target > to ? target - raw.length : target;
  const before = rest.slice(0, pos), after = rest.slice(pos);
  const block = raw.startsWith('```') || raw.startsWith('~~~');
  const gap = block ? '\n' : ' ';
  const insert = (before && !(block ? /\n$/ : /\s$/).test(before) ? gap : '') + raw
    + (after && !(block ? /^\n/ : /^\s/).test(after) ? gap : '');
  return { text: before + insert + after, pos: before.length + insert.length };
}

function split(line: string, start: number, refs: Map<string, Source>, referencesOnly = false) {
  const pieces: Piece[] = [];
  let at = 0;
  function add(end: number, source?: Source) {
    if (end > at) pieces.push({ from: start + at, to: start + end, raw: line.slice(at, end), source });
    at = end;
  }
  for (const match of line.matchAll(/https:\/\/github\.com\/[\w-]+\/[\w.-]+\/pull\/[1-9]\d{0,8}\b|@|\(image \d+ [a-z0-9]+\)/g)) {
    const i = match.index;
    if (i < at) continue;
    let raw = match[0], source = refs.get(raw);
    if (raw === '@') {
      for (const [key, item] of refs) {
        if (key.length > raw.length && line.startsWith(key, i)) { raw = key; source = item; }
      }
    } else if (raw.startsWith('https:')) {
      if (referencesOnly) continue;
      source = { kind: 'pr', label: raw.slice(19).replace('/pull/', ' #'), key: raw };
    }
    if (!source || (source.kind === 'mention' && (i > 0 && !/\s/.test(line[i-1]) || (i + raw.length < line.length && /[\p{L}\p{N}_]/u.test(line[i + raw.length]))))) continue;
    add(i);
    add(i + raw.length, source);
    if (referencesOnly && pieces.length >= 256) break;
  }
  add(line.length);
  return pieces;
}

// Plain Svelte text nodes only. A pasted HTML tag, image URL or script never loads.
export function preview(text: string, refs: Map<string, Source>, rich: boolean) {
  if (!text) return [];
  const rows: Row[] = [];
  const lines = text.length > 65536 ? null : text.split('\n');
  if (!lines || lines.length > 2000) {
    // Skip Markdown and per-line DOM for large drafts, but keep real references.
    if (!refs.size) return [];
    const pieces = split(text, 0, refs, true);
    if (pieces.some(p => p.source)) rows.push({ from: 0, to: text.length, style: 'plain', prefix: '', pieces });
    return rows;
  }
  let at = 0, visible = false;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const fence = /^(`{3,}|~{3,})(.*)$/.exec(line);
    if (fence) {
      const start = at;
      const tag = fence[2].trim();
      let body = '';
      while (++i < lines.length) {
        at += lines[i - 1].length + 1;
        if (lines[i].trimEnd() === fence[1]) break;
        body += lines[i] + '\n';
      }
      const end = i === lines.length ? text.length : at + lines[i].length;
      const terminal = /^(terminal|console|shell-session)$/i.test(tag);
      const source: Source = { kind: terminal ? 'terminal' : 'code', label: terminal ? 'Terminal' : tag || 'Code', key: body };
      rows.push({ from: start, to: end, style: 'block', prefix: '', pieces: [{ from: start, to: end, raw: text.slice(start, end), source }] });
      visible = true;
      at = end + 1;
      continue;
    }
    const mark = rich && /^(\s*)(#{1,6}|>|[-*+] \[[ xX]\]|[-*+]|\d+[.)])\s+/.exec(line);
    const token = mark ? mark[2] : '';
    const style = !token ? '' : token.startsWith('#') ? 'heading' : token === '>' ? 'quote' : token.includes('[') ? 'check' : 'list';
    const skip = mark ? mark[0].length : 0;
    const prefix = (mark ? mark[1] : '') + (style === 'check' ? (/x/i.test(token) ? '☑ ' : '☐ ') : style === 'list' ? (/^\d/.test(token) ? token + ' ' : '• ') : '');
    const pieces = split(line.slice(skip), at + skip, refs);
    rows.push({ from: at + skip, to: at + line.length, style, prefix, pieces });
    visible ||= !!style || pieces.some(p => p.source) || (rich && /\*[^*\n]+\*|~~|\x60/.test(line));
    at += line.length + 1;
  }
  return visible ? rows : [];
}

// Keep every character and its native advance width, including Markdown delimiters.
// Native textarea selection, undo, IME, clipboard and dictation all use these offsets.
export function ink(raw: string, rich: boolean) {
  const spans: { raw: string; style: string; offset: number }[] = [];
  let offset = 0;
  function add(to: number, style = '') {
    if (to > offset) spans.push({ raw: raw.slice(offset, to), style, offset });
    offset = to;
  }
  if (rich) for (const m of raw.matchAll(/(\*\*|~~|\x60|\*)([^*~\x60\n]+?)\1/g)) {
    const n = m[1].length;
    add(m.index);
    add(m.index + n, 'syntax');
    add(offset + m[2].length, m[1] === '**' ? 'strong' : m[1] === '~~' ? 'strike' : m[1] === '*' ? 'emphasis' : 'literal');
    add(offset + n, 'syntax');
  }
  add(raw.length);
  return spans;
}
