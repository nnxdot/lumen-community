// Round 16, lane projicon (docs/reports/R16-PROJICON.md). A project's colour, picture, mark or look in the folder is a
// call to the engine (project.update, project.iconSet). Sam chose a colour and a picture and nothing happened: her engine
// had stopped answering, and the popover had closed at the click and the call waited for ever, so nothing said so. Now
// every such call is asked through here: while it waits a moment the card says so; with no answer within NO_ANSWER_MS,
// or a refusal, or no connection, the card beside the mark and the popover say what did not go through and why, with
// Try again (the same call again) where trying again can help. The colour shown chosen is only ever the engine's own
// (the project's), so one that didn't take never looks chosen. A late yes clears the note: the engine did it after all.
// Timers run only while a call waits; nothing runs when nothing happens.
import { SvelteMap } from 'svelte/reactivity';
import { EngineError } from '../../protocol/types';
import type { App } from '../../state/app.svelte';
import { WPA } from './words-project-ask';

export type AskKind = 'colour' | 'picture' | 'mark' | 'look';
export type AskMethod = 'project.update' | 'project.iconSet';
export interface Ask {
  kind: AskKind;
  method: AskMethod;
  params: Record<string, unknown>;
}
export interface AskState extends Ask {
  /** sending: asked; slow: no answer for SLOW_MS; failed: refused, no connection, or no answer for NO_ANSWER_MS. */
  state: 'sending' | 'slow' | 'failed';
  /** What is said on the card and in the popover. */
  text?: string;
  /** Trying the same call again can help (no answer, no connection), unlike a refusal. */
  again?: boolean;
  /** The engine's own refusal of a picture, for the toast (as before). */
  refused?: string;
  n: number;
}
export const SLOW_MS = 1500;
export const NO_ANSWER_MS = 10_000;

export interface AskDeps {
  call(method: AskMethod, params: Record<string, unknown>): Promise<unknown>;
  /** Who answers, in words: "Lumen's engine" on a computer, the computer's name on a phone. */
  who(): string;
  /** A timer; the tests pass their own clock. */
  later?(fn: () => void, ms: number): () => void;
}

const HEAD: Record<AskKind, string> = { colour: WPA.colour, picture: WPA.picture, mark: WPA.mark, look: WPA.look };

/** The engine's words as a sentence: a capital first and a full stop last. */
const sentence = (t: string) => {
  const s = t.trim();
  return s[0].toUpperCase() + s.slice(1) + (/[.!?…]$/.test(s) ? '' : '.');
};

/** Why a call failed, in words, and whether trying again can help. */
export function why(e: unknown, who: string): { text: string; again: boolean; refused?: string } {
  if (e instanceof EngineError && e.message?.trim()) {
    if (e.code === 'bad-request') return { text: sentence(e.message), again: false, refused: e.message };
    if (e.code === 'internal' && /^(not connected|disconnected|closed)$/.test(e.message)) return { text: WPA.notConnected(who), again: true };
    if (e.code === 'unavailable') return { text: sentence(e.message), again: true };
    if (e.code === 'unauthorized') return { text: sentence(e.message), again: false };
  }
  if (e instanceof EngineError && e.code === 'not-found') return { text: WPA.gone, again: false };
  return { text: WPA.failed, again: true };
}

export class ProjectAsks {
  /** Each project's call that waits or failed, by the project's id. */
  readonly now = new SvelteMap<string, AskState>();
  private n = 0;
  constructor(private readonly d: AskDeps) {}

  private later(fn: () => void, ms: number) {
    if (this.d.later) return this.d.later(fn, ms);
    const t = setTimeout(fn, ms);
    return () => clearTimeout(t);
  }

  /** Asks the engine; resolves true on its yes, false on a refusal, no connection or no answer in time. */
  ask(id: string, a: Ask): Promise<boolean> {
    const n = ++this.n;
    this.now.set(id, { ...a, state: 'sending', n });
    const mine = () => this.now.get(id)?.n === n;
    const who = this.d.who();
    return new Promise<boolean>((resolve) => {
      let settled = false;
      const stops: (() => void)[] = [];
      const end = (ok: boolean) => {
        for (const s of stops) s();
        if (!settled) resolve(ok);
        settled = true;
      };
      stops.push(this.later(() => {
        const s = this.now.get(id);
        if (mine() && s?.state === 'sending') this.now.set(id, { ...s, state: 'slow', text: WPA.waiting(who) });
      }, SLOW_MS));
      stops.push(this.later(() => {
        if (mine()) this.now.set(id, { ...a, n, state: 'failed', text: `${HEAD[a.kind]} ${WPA.noAnswer(who, Math.round(NO_ANSWER_MS / 1000))}`, again: true });
        // The timers are done; a late answer is still heard below.
        if (!settled) resolve(false);
        settled = true;
      }, NO_ANSWER_MS));
      let call: Promise<unknown>;
      try {
        call = this.d.call(a.method, a.params);
      } catch (e) {
        call = Promise.reject(e);
      }
      call.then(
        () => {
          // A yes, also a late one: the engine did it, and its project event shows it.
          if (mine()) this.now.delete(id);
          end(true);
        },
        (e) => {
          const w = why(e, who);
          if (mine()) this.now.set(id, { ...a, n, state: 'failed', text: `${HEAD[a.kind]} ${w.text}`, again: w.again, ...(w.refused ? { refused: w.refused } : {}) });
          end(false);
        },
      );
    });
  }

  /** The same call again. */
  again(id: string) {
    const s = this.now.get(id);
    if (!s || s.state !== 'failed') return Promise.resolve(false);
    return this.ask(id, { kind: s.kind, method: s.method, params: s.params });
  }

  dismiss(id: string) {
    this.now.delete(id);
  }
}

const each = new WeakMap<object, ProjectAsks>();
/** One ProjectAsks per app (its engine), so the card and the popover read the same notes. */
export function projectAsks(app: App) {
  let a = each.get(app);
  if (!a) {
    a = new ProjectAsks({
      call: (m, p) => app.engine.call(m, p as never),
      who: () => (app.client && app.machineName ? app.machineName : WPA.engine),
    });
    each.set(app, a);
  }
  return a;
}
