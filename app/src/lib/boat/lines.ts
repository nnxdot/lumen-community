// Round 26, lane boat: a sandbox's lines of words, the same on the card, the pop-up and the phone's sheet.
import type { BoatSandbox } from '../protocol/types-boat';
import { age } from '../time';
import { WB, day, stateWord, upFor, usd } from '../words-r26-boat';

/** How long it has run, where Lumen knows when it started. */
export const ranFor = (s: BoatSandbox, now: number) => (s.running && s.since ? upFor(now - s.since) : '');
const cost = (s: BoatSandbox) => (s.dollars !== undefined ? usd(s.dollars) : '');
/** When it stops by itself, while it runs. */
const stops = (s: BoatSandbox, now: number) => (s.running && s.stopsAt && s.stopsAt > now ? WB.stopsIn(upFor(s.stopsAt - now)) : '');

/** The card's: "4 vCPU · 8 GB · running 12m · $0.01 so far". */
export function cardLine(s: BoatSandbox, now: number): string {
  const ran = ranFor(s, now);
  const c = cost(s);
  return [...WB.size(s.vcpu, s.memoryGb, s.size), s.running ? (ran ? `running ${ran}` : stateWord(s.state, true).toLowerCase()) : stoppedLine(s, now), c ? WB.soFar(c) : '']
    .filter(Boolean)
    .join(' · ');
}

/** A running one's in the list: what uses it, how long, its cost, when it stops by itself. */
export function runLine(s: BoatSandbox, who: string | undefined, now: number): string {
  return [who ?? WB.noThread, runMeta(s, now)].join(' · ');
}
/** A running one's line under the thread that uses it: how long, its cost, when it stops by itself. */
export function runMeta(s: BoatSandbox, now: number): string {
  return [ranFor(s, now) || stateWord(s.state, true), cost(s), stops(s, now)].filter(Boolean).join(' · ');
}

/** A stopped one's: "Stopped 2h ago · its disk is kept until 20 Dec". */
export function stoppedLine(s: BoatSandbox, now: number): string {
  if (s.state !== 'archived' && s.state !== 'stopped') return stateWord(s.state, false);
  const when = !s.stoppedAt ? WB.stopped : now - s.stoppedAt > 59 * 86_400_000 ? WB.stoppedOn(day(s.stoppedAt)) : WB.stoppedAgo(age(s.stoppedAt, now));
  return [when, s.keptUntil ? WB.keptUntil(day(s.keptUntil)) : ''].filter(Boolean).join(' · ');
}
