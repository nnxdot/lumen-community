// HELPERS.md in the app: a turn's sub-agents (its top steps of kind agent, with their own steps under them), what the
// agent left running in the background, and an edit's change put into the composer as a quote. No clock of its own.
import type { DiffLine, Step } from '../../protocol/types';
import { WS } from '../../words-steps';

export interface SubAgent {
  step: Step;
  /** Its own steps, oldest first. */
  kids: Step[];
}

/** The turn's sub-agents, in the order they started. */
export function subAgents(steps: readonly Step[]): SubAgent[] {
  const out: SubAgent[] = [];
  const by = new Map<string, SubAgent>();
  for (const s of steps) {
    // r22-reach: an agent started on another computer is a card of its own (thread/ReachCards.svelte).
    if (s.kind === 'agent' && !s.parent && !s.remote) {
      const a = { step: s, kids: [] };
      out.push(a);
      by.set(s.id, a);
    }
  }
  if (!out.length) return out;
  for (const s of steps) if (s.parent && s.parent !== s.id) by.get(s.parent)?.kids.push(s);
  return out;
}

/** The steps without the sub-agents and theirs: those show in a block of their own. */
export function withoutAgents(steps: readonly Step[]): Step[] {
  let agents: Set<string> | null = null;
  let spawned = false;
  let reached = false;
  let told = false;
  for (let i = 0; i < steps.length; i++) {
    const s = steps[i];
    if (s.kind === 'agent' && !s.parent) (agents ??= new Set()).add(s.id);
    if (s.thread) spawned = true;
    if (s.remote) reached = true;
    if (s.told) told = true;
  }
  if (!agents && !told) return steps as Step[];
  const out: Step[] = [];
  for (let i = 0; i < steps.length; i++) {
    const s = steps[i];
    if (agents && (agents.has(s.id) || (s.parent && agents.has(s.parent)))) continue;
    if (spawned && isSpawnCall(s)) continue;
    if (reached && isReachStart(s)) continue;
    if (told && isSteerCall(s)) continue;
    out.push(s);
  }
  return out;
}

/** r27-steer (98): a call of Lumen's own `steer_helper`. */
export function isSteerCall(s: Step): boolean {
  return s.kind === 'tool' && !s.parent && /(^|__|[.:/ ])steer_helper$/.test(s.title ?? '') && /lumen/i.test(s.title ?? '');
}

/** r22-reach: a call of Lumen's own `computer_start_agent`. */
export function isReachStart(s: Step): boolean {
  return s.kind === 'tool' && !s.parent && /(^|__|[.:/ ])computer_start_agent$/.test(s.title ?? '') && /lumen/i.test(s.title ?? '');
}

/** r19-spawn: a call of Lumen's own `spawn_agent` (Claude Code's `mcp__lumen__spawn_agent`, or the tool and its server). */
export function isSpawnCall(s: Step): boolean {
  return s.kind === 'tool' && !s.parent && /(^|__|[.:/ ])spawn_agent$/.test(s.title ?? '') && /lumen/i.test(s.title ?? '');
}

export function tally(agents: readonly SubAgent[]) {
  const t = { running: 0, done: 0, failed: 0, stopped: 0 };
  for (const a of agents) {
    const st = a.step.state;
    if (st === 'running') t.running++;
    else if (st === 'ok') t.done++;
    else if (st === 'failed') t.failed++;
    else t.stopped++;
  }
  return t;
}

/** How long a sub-agent (or the block) has worked: to now while it runs. */
export function worked(s: Step, now: number): number {
  return s.state === 'running' ? Math.max(0, now - s.startedAt) : (s.ms ?? 0);
}

/** From the first one's start to the last one's end, or to now while one runs. */
export function blockTime(agents: readonly SubAgent[], now: number): number {
  if (!agents.length) return 0;
  const start = Math.min(...agents.map((a) => a.step.startedAt));
  const end = agents.some((a) => a.step.state === 'running') ? now : Math.max(...agents.map((a) => a.step.startedAt + (a.step.ms ?? 0)));
  return Math.max(0, end - start);
}

/** What the agent left running in the background, at work now: its commands and watches. */
export function leftRunning(steps: readonly Step[]): Step[] {
  return steps.filter((s) => !s.parent && s.background && s.kind === 'run' && s.state === 'running');
}

/** The first line of a text with something in it. */
export function firstLine(t: string | undefined): string {
  return (t ?? '').split('\n').map((l) => l.trim()).find(Boolean) ?? '';
}

const SIGN = { add: '+', del: '-', context: ' ', hunk: '' } as const;

/** Ask About This and Fix This: the change as a quote for the composer, its lines' place named, at most 40 lines. */
export function quoteOf(path: string, lines: readonly DiffLine[], fix: boolean): string {
  const body = lines.filter((l) => l.kind !== 'hunk').slice(0, 40);
  const nums = body.map((l) => l.new ?? l.old).filter((n): n is number => n !== undefined);
  const head = WS.quote(path, nums.length ? Math.min(...nums) : undefined, nums.length ? Math.max(...nums) : undefined);
  const code = body.map((l) => SIGN[l.kind] + l.text).join('\n');
  return `${head}\n\`\`\`diff\n${code}\n\`\`\`\n\n${fix ? WS.fixPrefix + ' ' : ''}`;
}

/** Puts words at the end of the open thread's message box and the caret after them; sends nothing. */
export function putInComposer(words: string): boolean {
  const ta = document.querySelector<HTMLTextAreaElement>('.cwrap .comp textarea, .pcomp .comp textarea');
  if (!ta) return false;
  const before = ta.value.trimEnd();
  ta.value = before ? `${before}\n\n${words}` : words;
  ta.dispatchEvent(new Event('input', { bubbles: true }));
  ta.focus();
  ta.setSelectionRange(ta.value.length, ta.value.length);
  return true;
}
