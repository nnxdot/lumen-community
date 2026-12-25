// Search filters (audit SHELL-03, as the current Lumen's ListFilters.kt has them): `agent:`, `project:`, `on:`, `is:`
// and `has:` narrow a search; the rest of what is typed is searched as words. The keys are syntax, never translated.
// `is:` and `has:` take only their own words (or the one a beginning spells: `is:fai`); the others take any name, and
// match a name called exactly that, or else any that holds it. A key with nothing after it filters nothing: it is being
// typed, and the hints under the field offer its values. Anything else (`foo:bar`, `is:bogus`) is words. `#tag` (a word
// that starts with #) narrows to threads with that tag, and `is:archived` to archived threads; as in the current Lumen,
// a search with any filter leaves archived threads out unless it asks for them.
import type { ThreadShell } from '../protocol/types';

/** `tag` is written `#name`, not `tag:name`, so it is not one of the KEYS offered as `key:`. */
export type FilterKey = 'agent' | 'project' | 'on' | 'is' | 'has' | 'tag';
export const KEYS: FilterKey[] = ['agent', 'project', 'on', 'is', 'has'];
export const STATES = ['unread', 'working', 'needs-you', 'failed', 'done', 'archived'] as const;
export const HAVES = ['changes', 'pr'] as const;

export interface Filter {
  key: FilterKey;
  value: string;
  /** Where it is in what was typed. */
  start: number;
  end: number;
}
export interface Query {
  raw: string;
  /** What is searched as words. */
  words: string;
  filters: Filter[];
  /** The last word is a filter still being typed (`is:`, `agent:cl`): its key and what is typed of its value. */
  completing: { key: FilterKey; value: string } | null;
}

interface Token {
  text: string;
  start: number;
  end: number;
}
/** Splits on spaces, keeping a quoted run (`project:"my app"`) in one word. */
function tokens(input: string): Token[] {
  const out: Token[] = [];
  let at = 0;
  while (at < input.length) {
    while (at < input.length && /\s/.test(input[at])) at++;
    if (at >= input.length) break;
    const start = at;
    let quoted = false;
    while (at < input.length && (quoted || !/\s/.test(input[at]))) {
      if (input[at] === '"') quoted = !quoted;
      at++;
    }
    out.push({ text: input.slice(start, at), start, end: at });
  }
  return out;
}
const unquote = (v: string) => (v.startsWith('"') ? (v.endsWith('"') && v.length > 1 ? v.slice(1, -1) : v.slice(1)) : v);
/** A value as it is typed: in quotes when it has a space in it. */
export const quoted = (v: string) => (/\s/.test(v) ? `"${v}"` : v);
const normal = (v: string) => {
  const w = v.trim().toLowerCase().replace(/[\s_]+/g, '-');
  return w === 'needsyou' ? 'needs-you' : w;
};
function oneOf(value: string, words: readonly string[]): string | null {
  const w = normal(value);
  if (words.includes(w)) return w;
  const starts = words.filter((x) => x.startsWith(w));
  return starts.length === 1 ? starts[0] : null;
}
const keyOf = (w: string): FilterKey | null => (KEYS as string[]).includes(w.toLowerCase()) ? (w.toLowerCase() as FilterKey) : null;
/** A tag as the app keeps it (filing/actions.ts `tagOf`): no #, lower case, words joined by -. */
export const tagOf = (t: string) => t.trim().replace(/^#+|#+$/g, '').trim().toLowerCase().split(/\s+/).filter(Boolean).join('-');
/** How a filter is written: `#tag`, or `key:value` (quoted when it has a space). */
export const written = (key: FilterKey, value: string) => (key === 'tag' ? `#${value}` : `${key}:${quoted(value)}`);

/** Takes a search apart into its filters and its words. */
export function parse(input: string): Query {
  const words: string[] = [];
  const filters: Filter[] = [];
  const all = tokens(input);
  const trailing = input.length > 0 && /\s$/.test(input);
  let completing: Query['completing'] = null;
  all.forEach((t, i) => {
    if (t.text.startsWith('#')) {
      const last = i === all.length - 1 && !trailing;
      if (last) completing = { key: 'tag', value: t.text.slice(1) };
      const v = tagOf(t.text);
      if (v) filters.push({ key: 'tag', value: v, start: t.start, end: t.end });
      else if (!last) words.push(t.text);
      return;
    }
    const colon = t.text.indexOf(':');
    const key = colon > 0 ? keyOf(t.text.slice(0, colon)) : null;
    if (!key) return void words.push(t.text);
    const value = unquote(t.text.slice(colon + 1));
    if (i === all.length - 1 && !trailing) completing = { key, value };
    if (!value.trim()) return;
    const v = key === 'is' ? oneOf(value, STATES) : key === 'has' ? oneOf(value, HAVES) : value.trim();
    if (v === null) words.push(t.text);
    else filters.push({ key, value: v, start: t.start, end: t.end });
  });
  return { raw: input, words: words.join(' '), filters, completing };
}

/** The search without one of its filters, the rest as typed. */
export function without(q: Query, f: Filter): string {
  return [q.raw.slice(0, f.start).trimEnd(), q.raw.slice(f.end).trimStart()].filter(Boolean).join(' ');
}
/** The search with a hint taken: a key starts a new word (`is:`); a value finishes the word being typed, then a space. */
export function taking(q: Query, key: FilterKey, value?: string): string {
  if (value === undefined) {
    const base = q.raw.trimEnd();
    const start = key === 'tag' ? '#' : `${key}:`;
    return base ? `${base} ${start}` : start;
  }
  const done = `${written(key, value)} `;
  if (!q.completing) {
    const base = q.raw.trimEnd();
    return (base ? base + ' ' : '') + done;
  }
  const last = tokens(q.raw).at(-1)!;
  return q.raw.slice(0, last.start) + done;
}

/** What a filter is matched against: the names the app knows. */
export interface World {
  agentNames(agentId: string): string[];
  projectName(projectId: string | undefined): string | undefined;
  machineName(machineId: string): string | undefined;
  projects: string[];
  machines: string[];
}
const squashed = (n: string) => n.toLowerCase().replace(/[\s\-_]/g, '');
/** A name filter: the name itself when one is called exactly that, otherwise any that has it in it. */
function named(value: string, name: string | undefined, known: string[]): boolean {
  if (!name) return false;
  const want = value.trim().toLowerCase();
  return known.some((k) => k.toLowerCase() === want) ? name.toLowerCase() === want : name.toLowerCase().includes(want);
}
export function matches(f: Filter, s: ThreadShell, w: World): boolean {
  switch (f.key) {
    case 'agent': {
      const want = squashed(f.value);
      return w.agentNames(s.agentId).some((n) => squashed(n).startsWith(want));
    }
    case 'project':
      return named(f.value, w.projectName(s.projectId), w.projects);
    case 'on':
      return named(f.value, w.machineName(s.machineId), w.machines);
    case 'is': {
      const k = s.attention.kind;
      if (f.value === 'archived') return !!s.archived;
      if (s.archived) return false;
      switch (f.value) {
        case 'unread':
          return !s.done && (s.unread || k === 'failure');
        case 'working':
          return s.run === 'working' || s.run === 'waiting';
        case 'needs-you':
          return !s.done && (k === 'request' || k === 'question');
        case 'failed':
          return !s.done && k === 'failure';
        case 'done':
          return s.done;
      }
      return false;
    }
    case 'tag':
      return (s.tags ?? []).includes(f.value);
    case 'has':
      return f.value === 'changes' ? !!s.change?.files : f.value === 'pr' ? !!s.pr : false;
  }
}
/** Whether a thread passes every filter (they combine with AND). With any filter, an archived thread is left out
 *  unless the search asks for it (`is:archived`), as the current Lumen's `matchesAll`; no filter leaves it in. */
export const matchesAll = (fs: Filter[], s: ThreadShell, w: World) =>
  (!fs.length || !s.archived || fs.some((f) => f.key === 'is' && f.value === 'archived')) && fs.every((f) => matches(f, s, w));

/** The values a hint offers for a key while `typed` is the start of one: those it begins, then those it is in. */
export function hintValues(values: string[], typed: string): string[] {
  const t = typed.trim().toLowerCase();
  const all = [...new Set(values.filter(Boolean))];
  if (!t) return all;
  const starts = all.filter((v) => v.toLowerCase().startsWith(t));
  return [...starts, ...all.filter((v) => !starts.includes(v) && v.toLowerCase().includes(t))];
}
/** The short word for an agent in a hint: `claude`, `codex`, `cursor`. */
export const agentWord = (name: string) => name.split(/\s+/)[0].toLowerCase();

/** A filter finished (a space typed after its value) leaves the words and becomes a chip: what is left to type, and
 *  the filters taken, as typed. `null` when nothing is finished. */
export function takeTags(typed: string): { rest: string; tags: string[] } | null {
  const q = parse(typed);
  const done = q.filters.filter((f) => /\s/.test(typed.slice(f.end, f.end + 1)));
  if (!done.length) return null;
  let rest = typed;
  for (const f of [...done].reverse()) rest = (rest.slice(0, f.start) + rest.slice(f.end)).replace(/^\s+/, '');
  return { rest: rest.replace(/\s{2,}/g, ' '), tags: done.map((f) => written(f.key, f.value)) };
}
