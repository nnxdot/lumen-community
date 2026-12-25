// Mentioning a thread with "@" (audit THREAD-09; PROTOCOL-2.md "Mentioning a thread"). Typing "@" and two letters of
// a thread's title lists up to four threads beside the folder's files, as the current Lumen does (ComposerContext.kt
// `Mentions.candidates`): titles holding the letters, this thread's project first, a word starting with them first,
// then the newest; never this thread or a bot's chat. Chosen, it goes in as "@its title" in plain words; as the
// message is sent each such mention becomes its link, `@[title](lumen:thread/<id>)`, which the engine reads (the
// agent gets the thread's last answer and changed files) and the conversation draws as a chip.
import type { App } from '../state/app.svelte';
import type { PopItem } from '../screens/ComposerPop.svelte';
import { age } from '../time';
import { WN } from '../words-newthread';

/** Threads offered for one "@", at most. */
export const OFFERED = 4;
const LINK = /@\[([^\]\n]+)\]\(lumen:thread\/([A-Za-z0-9_-]+)\)/g;

/** A thread's state in a few words, for its row. */
function stateWord(app: App, id: string): string {
  const s = app.shells.get(id);
  if (!s) return '';
  if (s.run === 'working' || s.run === 'waiting') return WN.stateWorking;
  if (!s.done && (s.attention.kind === 'request' || s.attention.kind === 'question')) return WN.stateNeeds;
  if (s.done) return WN.stateDone;
  return '';
}

export function threadItems(app: App, here: string | undefined, query: string): PopItem[] {
  if (!app.has('mentions')) return [];
  const want = query.trim().toLowerCase();
  if (want.length < 2) return [];
  const homeProject = here ? app.shells.get(here)?.projectId : app.newThread?.projectId;
  const startsWord = (t: string) => t.toLowerCase().split(/[^\p{L}\p{N}]+/u).some((w) => w.startsWith(want));
  const found = [];
  for (const tid of app.all) {
    const s = app.shells.get(tid);
    if (!s || tid === here || app.isBot(s.agentId) || !s.title.toLowerCase().includes(want)) continue;
    found.push(s);
  }
  found.sort((a, b) => Number(a.projectId !== homeProject) - Number(b.projectId !== homeProject) || Number(!startsWord(a.title)) - Number(!startsWord(b.title)) || b.updatedAt - a.updatedAt);
  return found.slice(0, OFFERED).map((s) => ({
    key: 't:' + s.id,
    label: s.title,
    detail: WN.mentionDetail([app.project(s.projectId)?.name ?? '', age(s.updatedAt, app.minute), stateWord(app, s.id)]),
    kind: 'thread' as const,
  }));
}

/** The threads named in each box (a thread's id, or "new"), by the title put in. */
const named = new Map<string, Map<string, string>>();
/** A title as a mention can hold it: no brackets, on one line. */
const safe = (t: string) => t.replace(/[[\]]/g, '').replace(/\s+/g, ' ').trim();

/** What goes in the box for a thread chosen from the list: "@its title " in plain words. */
export function mentionPut(box: string, it: PopItem): string {
  const title = safe(it.label) || WN.threadItem;
  let m = named.get(box);
  if (!m) named.set(box, (m = new Map()));
  m.set(title, it.key.slice(2));
  return '@' + title + ' ';
}

/** The text with each mention still in it as its link; a mention whose words were edited away stays words. */
export function linkMentions(box: string, text: string): string {
  const m = named.get(box);
  if (!m?.size) return text;
  let out = text;
  // Longer titles first, so one that begins another is not taken for it.
  for (const [title, id] of [...m].sort((a, b) => b[0].length - a[0].length)) {
    const at = out.indexOf('@' + title);
    if (at < 0 || out.startsWith('@[', at)) continue;
    out = out.slice(0, at) + `@[${title}](lumen:thread/${id})` + out.slice(at + 1 + title.length);
  }
  return out;
}

/** The text with each link read as words again: "@its title". */
export const unlinkMentions = (text: string) => (text.includes('](lumen:thread/') ? text.replace(LINK, '@$1') : text);

/** A message's text in parts: words, and the threads it names. */
export type Part = { text: string; threadId?: string };
export function parts(text: string): Part[] {
  if (!text.includes('](lumen:thread/')) return [{ text }];
  const out: Part[] = [];
  let at = 0;
  for (const m of text.matchAll(LINK)) {
    if (m.index! > at) out.push({ text: text.slice(at, m.index) });
    out.push({ text: '@' + m[1], threadId: m[2] });
    at = m.index! + m[0].length;
  }
  if (at < text.length) out.push({ text: text.slice(at) });
  return out;
}

/** Same choices used by linkMentions. Typed lookalikes never acquire a thread id. */
export function chosenThreads(box: string) {
  return Array.from(named.get(box) ?? []);
}
