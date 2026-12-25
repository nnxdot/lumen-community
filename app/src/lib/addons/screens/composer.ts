// Round 19, lane addons-screens (ADDONS.md §3.1 command, template): an add-on's slash commands and templates in the
// composer's "/" list, beside the agent's commands and the saved prompts. A command typed whole and sent becomes its
// words: its template filled in here ({{args}}, {{thread.title}}, {{project.name}}, {{date}}), or its handler's answer
// from the add-on's logic (`addon.call`, in the engine; 2 s there). An agent's or Lumen's own command of the same name
// wins. Nothing is sent for the add-on itself: the words go as hers, as a saved prompt's do.
import type { App } from '../../state/app.svelte';
import type { PopItem } from '../../screens/ComposerPop.svelte';
import type { PartInfo } from './contract';
import { partsHere } from './live.svelte';
import { partFields } from './store.svelte';
import { WAS } from './words';

/** Each command's and template's whole part (its manifest's fields), read once per add-on version. */
const full = new Map<string, PartInfo>();
const key = (aid: string, hash: string, pid: string) => `${aid}@${hash}/${pid}`;

/** Reads what the "/" list will need (called as it opens). */
export function primeAddonSlash(app: App) {
  for (const kind of ['command', 'template'] as const)
    for (const { a, p } of partsHere(app, kind)) {
      const k = key(a.id, a.hash, p.id);
      if (!full.has(k)) {
        full.set(k, p);
        void partFields(app, a, p.id).then((q) => q && full.set(k, q));
      }
    }
}
export const hasAddonSlash = (app: App) => partsHere(app, 'command').length + partsHere(app, 'template').length > 0;

const cmdName = (p: PartInfo) => (p.name ?? p.id).toLowerCase().replace(/[^a-z0-9-]/g, '');

/** The "/" list's rows from add-ons, for what is typed after "/". */
export function addonSlashItems(app: App, q: string, taken: string[]): PopItem[] {
  const l = q.toLowerCase();
  const out: PopItem[] = [];
  for (const { a, p } of partsHere(app, 'command')) {
    const n = cmdName(p);
    if (!n || taken.includes(n) || !n.includes(l)) continue;
    const f = full.get(key(a.id, a.hash, p.id)) ?? p;
    out.push({ key: `a:${a.id}/${p.id}`, label: '/' + n, detail: f.description ? `${f.description} · ${a.name}` : WAS.command(a.name), kind: 'cmd' });
  }
  for (const { a, p } of partsHere(app, 'template')) {
    const f = full.get(key(a.id, a.hash, p.id)) ?? p;
    const title = f.title || p.id;
    if (!title.toLowerCase().includes(l) && !(f.text ?? '').toLowerCase().includes(l)) continue;
    out.push({ key: `at:${a.id}/${p.id}`, label: title, detail: f.text ? `${fill(app, undefined, f.text, '').slice(0, 120)} · ${a.name}` : a.name, kind: 'prompt' });
  }
  return out;
}

const two = (n: number) => String(n).padStart(2, '0');
/** A template's fields filled (§3.1): what isn't known is left empty, never the field's name. */
export function fill(app: App, threadId: string | undefined, text: string, args: string): string {
  const s = threadId ? app.shells.get(threadId) : undefined;
  const d = new Date();
  const vals: Record<string, string> = {
    args,
    'thread.title': s?.title ?? '',
    'project.name': app.project(s?.projectId)?.name ?? '',
    date: `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`,
  };
  return text.replace(/\{\{\s*([a-z.]+)\s*\}\}/g, (m, k: string) => (k in vals ? vals[k] : m));
}

/** What a chosen row puts in the composer: a command's name (its words come when it is sent), a template's text. */
export function addonPut(app: App, threadId: string | undefined, it: PopItem): string | null {
  const m = /^(a|at):([a-z0-9-]+)\/([a-z0-9-]+)$/.exec(it.key);
  if (!m) return null;
  if (m[1] === 'a') return it.label + ' ';
  const t = partsHere(app, 'template').find((x) => x.a.id === m[2] && x.p.id === m[3]);
  if (!t) return '';
  const f = full.get(key(t.a.id, t.a.hash, t.p.id)) ?? t.p;
  return fill(app, threadId, f.text ?? '', '');
}

/** A message that is an add-on's command: its words (string), not one (null), or a failure already said (false). */
export async function addonExpand(app: App, threadId: string | undefined, text: string, taken: string[]): Promise<string | null | false> {
  const m = /^\/([a-z0-9-]+)(?:\s+([\s\S]*))?$/.exec(text.trim());
  if (!m || taken.includes(m[1])) return null;
  const hit = partsHere(app, 'command').find(({ p }) => cmdName(p) === m[1]);
  if (!hit) return null;
  const args = (m[2] ?? '').trim();
  const f = (await partFields(app, hit.a, hit.p.id)) ?? hit.p;
  try {
    if (f.template !== undefined && !f.handler) return fill(app, threadId, f.template, args);
    if (!f.handler) throw new Error('it has no words');
    const r = (await app.engine.call('addon.call' as never, { id: hit.a.id, handler: f.handler, args: { args, threadId: threadId ?? null } } as never)) as unknown;
    // The engine answers `{value}` (ADDONS.md §11).
    const v = r && typeof r === 'object' && 'value' in (r as object) ? (r as { value: unknown }).value : r;
    const w = typeof v === 'string' ? v : v && typeof (v as { text?: unknown }).text === 'string' ? (v as { text: string }).text : '';
    if (!w.trim()) throw new Error('its answer was empty');
    return w.slice(0, 100_000);
  } catch (e) {
    app.warn(WAS.commandFailed(m[1], e instanceof Error ? e.message : String(e)));
    return false;
  }
}
