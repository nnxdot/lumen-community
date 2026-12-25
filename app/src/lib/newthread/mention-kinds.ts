// r20-mentions (PROTOCOL-2.md "Mentioning a model or a project"; TURNS.md "A model or a project named with @"): "@"
// in a message box lists models and projects beside threads, bots and files. A model is any model of any agent she
// has (the model menu's list, ModelMenu.svelte), found by its shown name and short forms ("@opus", "@gpt-6.2",
// "@gemini flash"); a project is any of hers on any computer of the set, found by its name. Chosen, it goes in as
// "@its name " in plain words, and the box keeps what it names; as the message is sent each one whose words are still
// there goes with it as data (`mentions`), never read back from the words by the engine. A model answers the message
// as a helper beside the thread; a project is read by the agent, never written.
import { offeredOn } from '../state/machine-agents.svelte';
import type { App } from '../state/app.svelte';
import type { PopItem } from '../screens/ComposerPop.svelte';
import type { Mention, Model } from '../protocol/types';
import { makerOf, modelName, providerOf } from '../models-r12';
import { WMN } from './words-mentions';

/** Models offered for one "@", at most; projects. With nothing typed yet, fewer of each. */
export const MODELS = 6;
export const PROJECTS = 4;
const FIRST = 3;

const flat = (s: string) => s.toLowerCase().replace(/[\s._-]+/g, '');

/** How well what was typed finds a model: lower is better, -1 not at all. Every word typed must be in its name, id,
 *  agent or maker (spaces, dots and dashes aside: "gpt6.2" finds "GPT-6.2"); its name starting with it is best, then a
 *  word of its name starting with the first word typed. */
export function modelRank(query: string, m: Pick<Model, 'id' | 'name'>, agentName = ''): number {
  const q = query.trim().toLowerCase();
  const name = modelName(m as Model);
  if (!q) return 3;
  const hay = `${name} ${m.id} ${agentName} ${makerOf(m as Model)}`.toLowerCase();
  const terms = q.split(/\s+/).filter(Boolean);
  if (!terms.every((t) => hay.includes(t) || flat(hay).includes(flat(t)))) return -1;
  const n = name.toLowerCase();
  if (n.startsWith(q) || flat(n).startsWith(flat(q))) return 0;
  if (n.split(/[^\p{L}\p{N}.]+/u).some((w) => w.startsWith(terms[0]))) return 1;
  return 2;
}

/** How well what was typed finds a project by its name: lower is better, -1 not at all. */
export function projectRank(query: string, name: string): number {
  const q = query.trim().toLowerCase();
  const n = name.toLowerCase();
  if (!q) return 2;
  if (n.startsWith(q) || flat(n).startsWith(flat(q))) return 0;
  if (n.includes(q) || flat(n).includes(flat(q))) return 1;
  return -1;
}

/** The computer a thread (or the new thread being written) runs on. */
function computerOf(app: App, here: string | undefined): string | undefined {
  if (here) return app.shells.get(here)?.machineId;
  const n = app.newThread;
  return n?.machineId ?? app.project(n?.projectId)?.machineId ?? app.machines.find((m) => m.self)?.id;
}

const SEP = '\u0000';

export function modelItems(app: App, here: string | undefined, query: string): PopItem[] {
  if (!app.has('mentions-typed')) return [];
  const own = here ? app.shells.get(here)?.agentId : app.newThread?.agentId;
  const found: { it: PopItem; rank: number; own: boolean; i: number }[] = [];
  let i = 0;
  const routes = new Map<string, number>();
  // Round 22: the models of the agents the thread's computer has.
  for (const a of offeredOn(app, computerOf(app, here))) {
    if (app.isBot(a.id)) continue;
    for (const m of a.models ?? []) {
      const provider = providerOf(m);
      const via = ({ openrouter: 'OpenRouter', opencode: 'OpenCode', 'vercel-ai-gateway': 'Vercel AI Gateway', 'vercel-ai-pass': 'Vercel AI Pass' } as Record<string,string>)[provider] ?? provider;
      const detail = via && via !== a.name ? a.name + ' · ' + via : a.name;
      const base = modelName(m);
      const route = base + SEP + detail;
      const instance = (routes.get(route) ?? 0) + 1;
      routes.set(route, instance);
      const rank = modelRank(query, m, detail);
      if (rank < 0) continue;
      // With nothing typed: the thread's own agent's models only, as its menu lists them first.
      if (!query.trim() && a.id !== own) continue;
      found.push({ it: { key: `m:${a.id}${SEP}${m.id}`, label: base, detail: instance === 1 ? detail : detail + " · " + instance, kind: 'model' }, rank, own: a.id === own, i: i++ });
    }
  }
  found.sort((x, y) => x.rank - y.rank || Number(y.own) - Number(x.own) || x.i - y.i);
  return found.slice(0, query.trim() ? MODELS : FIRST).map((f) => f.it);
}

export function projectItems(app: App, here: string | undefined, query: string): PopItem[] {
  if (!app.has('mentions-typed')) return [];
  const home = here ? app.shells.get(here)?.projectId : app.newThread?.projectId;
  const where = computerOf(app, here);
  const found = app.projects
    .filter((p) => p.id !== home)
    .map((p) => ({ p, rank: projectRank(query, p.name) }))
    .filter((x) => x.rank >= 0)
    .sort((a, b) => a.rank - b.rank || Number(a.p.machineId !== where) - Number(b.p.machineId !== where) || a.p.order - b.p.order);
  return found.slice(0, query.trim() ? PROJECTS : FIRST).map(({ p }) => {
    const away = p.machineId !== where;
    return { key: 'p:' + p.id, label: p.name, detail: away ? WMN.onComputer(app.machine(p.machineId)?.name ?? WMN.another) : WMN.project, kind: 'project' as const };
  });
}

/** A name as a mention holds it: on one line, no "@". */
const safe = (t: string) => t.replace(/@/g, '').replace(/\s+/g, ' ').trim();

/** The models and projects named in each box (a thread's id, or "new"), by the name put in. */
const named = new Map<string, Map<string, Mention>>();

/** What goes in the box for a model or project chosen from the list: "@its name ". */
export function kindPut(box: string, it: PopItem): string {
  const label = safe(it.kind === 'model' && it.detail ? it.label + ' (' + it.detail + ')' : it.label);
  let m = named.get(box);
  if (!m) named.set(box, (m = new Map()));
  if (it.kind === 'model') {
    const [agentId, model] = it.key.slice(2).split(SEP);
    m.set(label, { kind: 'model', agentId, model, label });
  } else {
    m.set(label, { kind: 'project', projectId: it.key.slice(2), label });
  }
  return '@' + label + ' ';
}

/** The models and projects this box names whose "@name" is still in its words, in the order they stand. */
export function mentionsIn(box: string, text: string): Mention[] {
  const m = named.get(box);
  if (!m?.size) return [];
  return [...m]
    .map(([label, x]) => ({ at: text.indexOf('@' + label), x }))
    .filter((f) => f.at >= 0 && !text.startsWith('@[', f.at))
    .sort((a, b) => a.at - b.at)
    .map((f) => f.x);
}

/** After a send, the box names nothing more. */
export function clearKinds(box: string) {
  named.delete(box);
}

/** The one rule (TURNS.md): a message that begins with its model mentions is for those helpers alone. */
export function forHelpersOnly(text: string, mentions: readonly Mention[]): boolean {
  const ats = mentions.filter((m) => m.kind === 'model' && m.label).map((m) => text.indexOf('@' + m.label)).filter((i) => i >= 0);
  return ats.length > 0 && !text.slice(0, Math.min(...ats)).trim();
}

/** What a mention's chip says it does, in a few words. */
export function chipWords(app: App, here: string | undefined, m: Mention): string {
  if (m.kind === 'model') return WMN.asks(m.label ?? m.model ?? '');
  const p = app.project(m.projectId);
  const name = m.label ?? p?.name ?? '';
  if (m.reach === 'gone' || (!p && !m.reach)) return WMN.gone(name);
  const away = m.reach === 'away' || (!m.reach && p && p.machineId !== computerOf(app, here));
  if (away) return WMN.notHere(app.machine(p?.machineId)?.name ?? WMN.another);
  return WMN.reads(name);
}

/** A message's words in parts: words, and the models and projects it names (as `@name`). */
export type KindPart = { text: string; mention?: Mention };
export function kindParts(text: string, mentions: readonly Mention[] | undefined): KindPart[] {
  if (!mentions?.length) return [{ text }];
  const out: KindPart[] = [];
  let at = 0;
  const found = mentions
    .filter((m) => m.label)
    .map((m) => ({ m, i: text.indexOf('@' + m.label) }))
    .filter((f) => f.i >= 0)
    .sort((a, b) => a.i - b.i);
  for (const { m, i } of found) {
    if (i < at) continue;
    if (i > at) out.push({ text: text.slice(at, i) });
    out.push({ text: '@' + m.label, mention: m });
    at = i + 1 + m.label!.length;
  }
  if (at < text.length) out.push({ text: text.slice(at) });
  return out;
}
