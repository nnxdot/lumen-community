// Round 24, lane pets: which of its six moods a pet shows. Only what the thread already says (its run, what it waits
// on, whether it is marked done) and whether she is typing; nothing new is read and nothing is sent.
//
//   ask    the thread needs her: a request or a question waits (an add-on's card too)     hops, amber "!"
//   work   the agent works, or waits on its own helpers                                    bobs, "···"
//   fail   the last turn failed and she hasn't looked yet (see `failSeen`)                  grey, droops, "x"
//   watch  she is typing in the box                                                         leans in
//   sleep  nothing is happening                                                             breathes, "z z"
//   done   only for a moment, right after work ends well (`cheers`)                         jumps, sparkles
//
// A request outranks work (the agent waits on her), work outranks a failure seen before it (a new turn began), and
// typing shows over sleep and over a failure she is already answering.
import type { AttentionKind, RunState } from '../protocol/types';
import type { Mood } from './sprites';

export interface ThreadNow {
  run: RunState;
  attention: AttentionKind;
  done: boolean;
}

/** How long the cheer lasts before it dozes off again: two of its 1.6 s jumps. */
export const CHEER_MS = 3200;
/** How long she has to have the failed thread in front of her before it counts as seen. */
export const FAIL_SEEN_MS = 8000;

const NEEDS: readonly AttentionKind[] = ['request', 'question', 'addon'];

export function needsHer(t: ThreadNow): boolean {
  return NEEDS.includes(t.attention);
}
export function failed(t: ThreadNow): boolean {
  return !t.done && (t.attention === 'failure' || t.run === 'failed');
}

/** The mood with no cheer in it. `t` absent: New thread's box, or a thread not loaded yet. */
export function baseMood(t: ThreadNow | undefined, o: { typing: boolean; failSeen: boolean }): Mood {
  if (t && needsHer(t)) return 'ask';
  if (t && (t.run === 'working' || t.run === 'waiting')) return 'work';
  if (o.typing) return 'watch';
  if (t && failed(t) && !o.failSeen) return 'fail';
  return 'sleep';
}

/** Whether a change of thread state is the end of work that went well: it cheers. */
export function cheers(before: ThreadNow | undefined, now: ThreadNow | undefined): boolean {
  if (!before || !now) return false;
  const wasWorking = before.run === 'working' || before.run === 'waiting';
  const stopped = now.run === 'idle';
  return wasWorking && stopped && !needsHer(now) && !failed(now) && now.attention !== 'stopped';
}

/** What the box shows: the cheer while it lasts, then the base mood. */
export function moodNow(base: Mood, cheerUntil: number, now: number): Mood {
  if (cheerUntil > now && (base === 'sleep' || base === 'watch')) return 'done';
  return base;
}
