// A server's setting up as the card shows it (docs/CLOUD.md, "Seeing it set itself up"): the step on its way, the
// chip's word, the tip's line, and whether Try again and Delete the server are offered. Pure, for the card, the sheet
// and their tests.
import type { CloudServer, CloudStep } from '../protocol/types';
import { WC } from './words-cloud';

/** The step on its way now (working, late or failed); none once every step is done or for a server made before. */
export function current(x: CloudServer): CloudStep | undefined {
  return x.setup?.steps.find((s) => s.state !== 'done');
}

/** The server is still on its way (its steps are shown). */
export function settingUp(x: CloudServer): boolean {
  if (x.stage === 'asked' || x.stage === 'making' || x.stage === 'setting-up') return true;
  return x.stage === 'joined' && !!current(x);
}

/** The chip's word: the step on its way, or the stage's. */
export function chipWord(x: CloudServer): string | undefined {
  if (x.stage !== 'setting-up' && x.stage !== 'joined' && x.stage !== 'failed') return undefined;
  const c = current(x);
  if (!c || c.state === 'waiting') return undefined;
  if (c.state === 'failed') return WC.failWord[c.id];
  if (c.state === 'late') return lateWord(x, c);
  return WC.doing[c.id];
}

/** A late step's word; the first, when nothing was ever heard, says that instead of "Downloading". */
function lateWord(x: CloudServer, c: CloudStep): string {
  return c.id === 'downloaded' && !x.setup?.heardAt ? WC.silentWord : WC.lateWord[c.id];
}

/** How long a step has taken (or took), in words. */
export function took(s: CloudStep, now: number): string {
  if (!s.startedAt) return '';
  return WC.dur((s.endedAt ?? now) - s.startedAt);
}

/** The tip on the chip: the step, how long it has taken, and the last line of its log. */
export function tipOf(x: CloudServer, now: number): string | undefined {
  const c = current(x);
  if (!c || !x.setup || c.state === 'waiting') return undefined;
  const word = c.state === 'late' ? lateWord(x, c) : c.state === 'failed' ? WC.failWord[c.id] : WC.doing[c.id];
  return WC.tipOf(word, took(c, now), x.setup.log?.at(-1));
}

/** The hover card's parts: the step's word, how long it has taken, the last line of the log. */
export function tipParts(x: CloudServer, now: number): { word: string; took: string; last?: string } | undefined {
  const c = current(x);
  if (!c || !x.setup || c.state === 'waiting') return undefined;
  const word = c.state === 'late' ? lateWord(x, c) : c.state === 'failed' ? WC.failWord[c.id] : WC.doing[c.id];
  return { word, took: took(c, now), last: x.setup.log?.at(-1) };
}

/** Something is wrong: a step is late or failed, or the whole server failed. */
export function wrong(x: CloudServer): boolean {
  const c = current(x);
  return x.stage === 'failed' || c?.state === 'late' || c?.state === 'failed';
}

/** Try again and Delete the server are offered: something is wrong and it never joined. */
export function offersRetry(x: CloudServer): boolean {
  return wrong(x) && !x.member && x.stage !== 'joined' && x.stage !== 'gone' && x.busy !== 'delete';
}

/** The steps and the log as plain text, for Copy. */
export function asText(x: CloudServer, now: number): string {
  const lines = [x.name, ...(x.setup?.steps ?? []).map((s) => `${WC.step[s.id]}: ${WC.stepState[s.state]}${s.startedAt ? ` (${took(s, now)})` : ''}${s.why ? ` — ${s.why}` : ''}`)];
  if (x.problem) lines.push('', x.problem);
  const v = WC.versions(x.setup?.script, x.setup?.engineBuild);
  if (v) lines.push(v);
  lines.push('', ...(x.setup?.log ?? []));
  return lines.join('\n');
}
