// Round 26 (item 11): what a request's receipt line says, as a plain function (tests/thread-r26.test.ts).
import type { ReqRec } from './records.svelte';
import { WR26 } from '../../words-r26-thread';
import { pathParts } from '../steps/path';

/** What was allowed, in the code face, cut in its middle where the line is short (its whole is reached by a press). */
export interface Cut {
  /** Kept at its start (a path's root and first folder). */
  head: string;
  /** Gives way first: from its start for a path (the folders nearest the end stay), from its end for a command. */
  mid: string;
  /** Kept at its end (the file or folder's name, a command's last words). */
  tail: string;
  /** A path: its middle gives way from its start. */
  path: boolean;
  whole: string;
}

export interface Receipt {
  icon: string;
  /** The decision, bold, before what: "Allowed in IDA", "Denied", "Allowed once" while it waits. */
  words: string;
  /** What was allowed, or what an Always covers ("npm test", a folder, a site, a tool), in the code face. */
  obj: Cut | null;
  /** After what: where an Always reaches ("commands in IDA."). */
  after: string;
  /** Muted, the first to give way: who carries on. */
  carries: string;
  /** How far it reaches, a small tag: "Once", "Always", "Always, this thread". */
  tag: string;
  /** Under the line: where a waiting answer goes. */
  sub: string;
  /** It still waits and was never tried: Cancel takes it back. */
  cancel: boolean;
  label: string;
}

/** The first sentence of the answer's own words, without its full stop ("Sent back to keep planning"). */
const first = (t: string) => (t.split(/(?<=\.)\s/)[0] ?? t).replace(/\.$/, '');

/** A command's last words kept whole (about 18 characters, from a space), the rest giving way from its end. */
const TAIL = 18;

/** `s` cut for one line: a path keeps its root, its first folder and its name; anything else its start and its end. */
export function cutOf(s: string, path: boolean): Cut | null {
  const t = s.trim();
  if (!t) return null;
  const pp = path ? pathParts(t) : null;
  if (pp) return { head: pp.head, mid: pp.mid, tail: pp.base, path: true, whole: t };
  const one = t.split('\n')[0] ?? t;
  if (one !== t) return { head: '', mid: one, tail: '', path: false, whole: t };
  if (t.length <= 12) return { head: '', mid: '', tail: t, path: false, whole: t };
  // Its last words kept, as many as fit in TAIL ("python3" … " -m unittest"); a last word longer than that, its end.
  let at = t.length;
  for (let sp = t.lastIndexOf(' '); sp > 0 && t.length - sp <= TAIL; sp = t.lastIndexOf(' ', sp - 1)) at = sp;
  if (at === t.length) at = t.length - TAIL;
  return { head: '', mid: t.slice(0, at), tail: t.slice(at), path: false, whole: t };
}

const isPathTool = (tool: string) => tool === 'edit' || tool === 'write' || tool === 'read';

export function receiptOf(r: ReqRec, o: { project?: string; agent?: string; what?: string; waits?: { state: string; maybe: boolean; computer: string; why?: string } }): Receipt {
  const scope = r.undone ? 'once' : r.scope;
  const what = o.what ?? '';
  const whatCut = what && r.pd.tool !== 'plan' ? cutOf(what, isPathTool(r.pd.tool) || (!r.pd.command && !!r.pd.path)) : null;
  const none = { obj: null, after: '', carries: '' };
  if (o.waits) {
    const w = o.waits;
    const words = r.no ? WR26.deniedWaits : scope === 'thread' ? WR26.allowedThread : scope === 'project' ? WR26.allowedProject(o.project) : WR26.allowedOnce;
    const sub = w.state === 'sending' ? WR26.sending(w.computer) : w.state === 'refused' || w.state === 'old' ? (w.why ? `${WR26.notSent} ${w.why}` : WR26.notSent) : WR26.goesTo(w.computer);
    return { icon: 'clock', words, obj: whatCut, after: '', carries: '', tag: '', sub, cancel: w.state === 'waiting' && !w.maybe, label: `${words} ${what}. ${sub}` };
  }
  if (r.pd.tool === 'plan') {
    const words = first(r.text);
    return { icon: 'list-checks', words, ...none, tag: '', sub: '', cancel: false, label: words };
  }
  if (r.no) return { icon: 'ban', words: WR26.denied, obj: whatCut, after: '', carries: '', tag: '', sub: '', cancel: false, label: `${WR26.denied} ${what}` };
  // An Always (this thread, or the project): what it covers and where (RequestPending.always, lane helpers), "Allowed
  // npm test commands in IDA. Antigravity carries on."
  if ((scope === 'thread' || scope === 'project') && !r.pd.reach) {
    const where = scope === 'thread' ? WR26.inThread : WR26.inProject(o.project);
    const a = r.pd.always?.trim();
    const t = r.pd.tool;
    const c = !a
      ? { words: WR26.allowedVerb, obj: whatCut, after: WR26.exactOnly(where) }
      : t === 'run'
        ? { words: WR26.allowedVerb, obj: cutOf(a, false), after: WR26.commandsIn(where) }
        : isPathTool(t)
          ? { words: WR26.allowedFilesIn, obj: cutOf(a, true), after: WR26.coveredIn(where) }
          : { words: WR26.allowedVerb, obj: cutOf(a, false), after: WR26.coveredIn(where) };
    const carries = o.agent ? WR26.carriesOn(o.agent) : '';
    const tag = WR26.tag(scope, o.project, true);
    return { icon: 'shield-check', ...c, carries, tag, sub: '', cancel: false, label: [c.words, c.obj?.whole ?? '', c.after, carries, tag].filter(Boolean).join(' ') };
  }
  const words = WR26.allowedIn(r.pd.reach ? undefined : o.project);
  const tag = WR26.tag(scope, o.project);
  return { icon: 'shield-check', words, obj: whatCut, after: '', carries: '', tag, sub: '', cancel: false, label: `${words} ${what}, ${tag}` };
}
