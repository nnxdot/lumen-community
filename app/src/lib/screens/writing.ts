// What a working thread's agent is doing now, for the "is writing" pill (POLISH.md 71): read from the open thread's
// entries (the last working reply's running step, else its words as they come), else from the shell's attention (the
// command the engine names). No clock of its own: the time since the turn began is the app's one clock (app.now).
import { visibleWait } from './steps/helper-wait';
import { sidesOf } from './side/side.svelte';
import { WSP } from '../words-speed';
import type { App } from '../state/app.svelte';
import type { StepKind } from '../protocol/types';
import { duration } from '../time';
import { stepWords } from '../words';
import { WSO } from '../words-steps-open';

export interface Doing {
  /** What kind of thing it does now, for the pill's words; undefined: it writes its reply. */
  kind?: StepKind | 'command';
  /** The step's verb ("Running"), or empty while it writes. */
  verb: string;
  /** What it works on: a command, a path, a search; or the reply's last words. */
  obj: string;
  mono: boolean;
  /** r18-speed: nothing from the agent yet (no words, no step): the pill says it is starting. */
  starting?: boolean;
}

export function doingNow(app: App, id: string): Doing {
  const s = app.shells.get(id);
  if (s?.compacting && s.run === 'working') return { verb: WSP.compacting, obj: '', mono: false };
  // HELPERS.md: quiet so long it may be stuck, or only waiting on its own helpers, as the engine says.
  if (s?.quietSince) return { verb: '', obj: WSO.quiet(Math.max(1, Math.round((app.now - s.quietSince) / 60_000))), mono: false };
  const d = app.detail?.id === id ? app.detail : null;
  const wait = s?.waitingOn && visibleWait(s.waitingOn, d?.lastAgent?.steps ?? [], sidesOf(app).byOwner.get(id) ?? []);
  if (wait) return { verb: '', obj: wait.agents ? 'Waiting for helper results' : WSO.waiting(wait), mono: false };
  if (d) {
    for (let i = d.entries.length - 1; i >= 0; i--) {
      const e = d.entries[i];
      if (e.type !== 'agent') continue;
      if (e.state !== 'working') break;
      for (let k = e.steps.length - 1; k >= 0; k--) {
        const st = e.steps[k];
        // The panel lists each helper's activity separately from the parent's.
        if (st.state !== 'running' || st.parent || st.kind === 'agent') continue;
        const w = stepWords(st);
        return { kind: st.kind, verb: w.verb, obj: st.kind === 'run' ? (st.command ?? '') : (w.obj ?? ''), mono: w.mono };
      }
      const t = e.text.trim();
      if (!t && !e.steps.length) return { verb: '', obj: '', mono: false, starting: true };
      return { verb: '', obj: t.length > 160 ? '…' + t.slice(-160).replace(/^\S*\s/, '') : t, mono: false };
    }
  }
  const cmd = s?.attention.kind === 'working' ? s.attention.detail : undefined;
  return cmd ? { kind: 'command', verb: stepWords({ id: '', kind: 'run', state: 'running', startedAt: 0, command: cmd }).verb, obj: cmd, mono: true } : { verb: '', obj: '', mono: false };
}

/** The time since the turn began, as a list row says it ("44s", "4m 05s"). */
export function sinceBegan(app: App, id: string): string {
  const s = app.shells.get(id);
  const at = s?.attention.kind === 'working' ? s.attention.startedAt : undefined;
  return at ? duration(app.now - at).replace(/\.\ds$/, 's') : '';
}
