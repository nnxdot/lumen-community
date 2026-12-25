// r23-dictionary: the words dictation knows, made by itself from what Lumen already holds on the device that listens
// (a phone holds what its computer sent it): agent and bot names, the agents' model names, her projects, branches,
// computers, the titles of the last weeks' threads, file names in the open thread's project and Lumen's own terms,
// with her own words first. Each kind is bounded (`LIMITS`) and the whole list too (`TOTAL`), so a computer with a
// thousand threads or a catalogue of models costs the same: what is lost past a bound is the oldest or the least
// likely to be said. Kept current by being made again whenever what it reads changes (dictation.ts).
import { COMMON } from './common';
import { joinedOf } from './spoken';

export type Kind = 'own' | 'agent' | 'bot' | 'model' | 'machine' | 'project' | 'term' | 'branch' | 'file' | 'title';
export interface Entry {
  word: string;
  kind: Kind;
  /** Her own "sounds like". */
  sounds?: string[];
}

/** The order words are given to a recogniser in, which keeps only the first (`HINTS`). */
export const KINDS: Kind[] = ['own', 'agent', 'bot', 'model', 'machine', 'project', 'term', 'branch', 'file', 'title'];

/** How many of each kind: her own as the engine keeps them; the agents' model lists can be long (OpenCode's catalogue),
 *  so the first of each agent's list and at most 120 in all; titles and files are the most and the least likely. */
export const LIMITS: Record<Kind, number> = { own: 300, agent: 40, bot: 30, model: 120, machine: 30, project: 60, term: 40, branch: 60, file: 50, title: 60 };
/** The whole list. Correcting a sentence looks each stretch up in a map, so this bounds memory, not time. */
export const TOTAL = 800;
/** What a recogniser is given: Apple asks for at most 100 phrases of a word or two (SFSpeechRecognitionRequest
 *  `contextualStrings`); Android and the web view document no limit, and get the same. */
export const HINTS = 100;
/** A hint longer than this is left out: a recogniser is helped by short names, not sentences. */
export const HINT_CHARS = 40;
/** Threads whose titles count: those changed in the last three weeks, newest first. */
export const TITLE_DAYS = 21;
/** A word longer than this is not a name she says (a model id, a long path). */
const WORD_CHARS = 60;

/** The agents Lumen runs, always known, so a phone knows them before it has seen them. */
export const AGENT_NAMES = ['Claude Code', 'Claude', 'Codex', 'OpenCode', 'Antigravity', 'Muse', 'Pi', 'Devin', 'Cursor', 'Lumi', 'Lumen', 'Gemini'];
/** Lumen's own words, as the app writes them. */
export const LUMEN_TERMS = [
  'Inbox',
  'Needs you',
  'Allow once',
  'Allow always',
  'Deny',
  'Auto-edit',
  'Full access',
  'Plan mode',
  'Read only',
  'Asks first',
  'worktree',
  'Lumen Relay',
  'relay',
  'Tailscale',
  'Steer now',
  'Send later',
  'Undo this turn',
  'side chat',
  'Preview',
  'Phosphor',
  'Bring Your Own Cloud',
  'pull request',
  'MCP',
  'Lumen Server',
];

export interface Sources {
  own: { word: string; sounds?: string[] }[];
  agents: { name: string; models?: { name: string }[] }[];
  bots: { name: string }[];
  machines: { name: string }[];
  projects: { name: string; branch?: string }[];
  threads: { title: string; branch?: string; worktree?: { branch: string }; updatedAt: number }[];
  /** Paths in the open thread's project, as `files.search` gives them. */
  files: string[];
  now: number;
}

/** Names inside a title: a word with a capital inside it (OpenCode, iPad), letters with digits (r23, GPT-6), or a
 *  capitalised word that is not the title's first and not an everyday word. */
export function namesIn(title: string): string[] {
  const out: string[] = [];
  const words = title.split(/\s+/).map((w) => w.replace(/^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu, ''));
  words.forEach((w, i) => {
    if (w.length < 3) return;
    const inner = /\p{Ll}\p{Lu}/u.test(w);
    const mixed = /\p{L}/u.test(w) && /\d/.test(w);
    const capital = i > 0 && /^\p{Lu}\p{Ll}+$/u.test(w) && !COMMON.has(w.toLowerCase());
    if (inner || mixed || capital) out.push(w);
  });
  return out;
}

/** The base name of a path. */
const base = (p: string) => p.split(/[\\/]/).filter(Boolean).pop() ?? '';

/** The list, her words first, each word once (the first kind it came as keeps it; sounds are joined). */
export function buildWords(s: Sources): Entry[] {
  const by = new Map<string, Entry>();
  const counts = new Map<Kind, number>();
  const add = (word: string | undefined, kind: Kind, sounds?: string[]) => {
    const w = word?.trim().replace(/\s+/g, ' ');
    if (!w || w.length > WORD_CHARS || /\p{Cc}/u.test(w) || by.size >= TOTAL) return;
    if (!joinedOf(w)) return;
    const key = w.toLowerCase();
    const had = by.get(key);
    if (had) {
      if (sounds?.length) had.sounds = [...new Set([...(had.sounds ?? []), ...sounds])];
      return;
    }
    const n = counts.get(kind) ?? 0;
    if (n >= LIMITS[kind]) return;
    counts.set(kind, n + 1);
    by.set(key, sounds?.length ? { word: w, kind, sounds: [...sounds] } : { word: w, kind });
  };
  for (const o of s.own) add(o.word, 'own', o.sounds?.map((x) => x.trim()).filter(Boolean));
  for (const a of AGENT_NAMES) add(a, 'agent');
  for (const a of s.agents) add(a.name, 'agent');
  for (const b of s.bots) add(b.name, 'bot');
  // Each agent's first models, then the next of each, so one long catalogue cannot crowd the others out.
  const lists = s.agents.map((a) => a.models ?? []);
  for (let i = 0; lists.some((l) => i < l.length); i++) for (const l of lists) if (i < l.length) add(l[i].name, 'model');
  for (const m of s.machines) add(m.name, 'machine');
  for (const p of s.projects) add(p.name, 'project');
  for (const t of LUMEN_TERMS) add(t, 'term');
  const since = s.now - TITLE_DAYS * 86_400_000;
  const recent = s.threads.filter((t) => t.updatedAt >= since).sort((a, b) => b.updatedAt - a.updatedAt);
  for (const p of s.projects) add(p.branch, 'branch');
  for (const t of recent) {
    add(t.worktree?.branch, 'branch');
    add(t.branch, 'branch');
  }
  for (const f of s.files) add(base(f), 'file');
  for (const t of recent) for (const n of namesIn(t.title)) add(n, 'title');
  const order = new Map(KINDS.map((k, i) => [k, i]));
  return [...by.values()].sort((a, b) => order.get(a.kind)! - order.get(b.kind)!);
}

/** How a word is best given to a recogniser: as it is written where it is a name ("Opus 5.5", "OpenCode"), and as
 *  its words where it is an identifier ("remake r23 dictionary", "speech mac dot rs"). */
export function sayable(word: string): string {
  if (!/[/_\\]|\.[a-z]/i.test(word) && !/^[\w-]+-[\w-]+$/.test(word)) return word;
  return word
    .replace(/\.(?=[a-z])/gi, ' dot ')
    .replace(/[/_\\-]+/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

/** What a recogniser is given while it listens: her words first, then by kind; short, each once, at most `HINTS`. */
export function hintsOf(entries: Entry[], max = HINTS): string[] {
  const out: string[] = [];
  const seen = new Set<string>();
  for (const e of entries) {
    const h = sayable(e.word);
    const key = h.toLowerCase();
    if (h.length > HINT_CHARS || h.split(' ').length > 4 || seen.has(key)) continue;
    seen.add(key);
    out.push(h);
    if (out.length >= max) break;
  }
  return out;
}
