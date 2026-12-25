// Round 25, lane fix, item 3 (Sam: "when theres an update for anything theres no progress bar or anything"): where an
// update stands once it has started, for every update the app shows (Lumen itself on each computer, a lone engine, an
// agent's own updater), in one shape the rows and Settings draw: a stage, its words, and a share done where it is known.
// Pure, so it is tested alone (tests/update-progress-r25.test.ts).
//
// What is known today: the engine's update phase (checking, downloading, ready, installing, failed) and its error;
// this computer's shell waiting for turns to end before it restarts; another computer asked to restart (restartAsked);
// an agent's update job, its steps and their states. No bytes or share of a download is reported by the shell or the
// engine yet (docs/reports/R25-FIX.md says what they would add), so a download is a bar that moves without a share; the
// bar takes `percent` the moment one is given (`UpdateState.progress`, not in the protocol yet, read if present).
import { WU } from '../words-updates';
import type * as P from '../protocol/types';
import { WR25F } from '../words-r25-fix';

export type UpdStage = 'checking' | 'downloading' | 'ready' | 'installing' | 'waiting' | 'restarting' | 'failed' | 'done';
export interface UpdProgress {
  stage: UpdStage;
  words: string;
  /** 0 to 100 where the share done is known; none draws a bar that moves without one. */
  percent?: number;
}

/** A stage that draws a bar. */
export const barred = (s: UpdStage) => s === 'checking' || s === 'downloading' || s === 'installing' || s === 'restarting';

/** "build 14 → build 15" where both builds have one version (every Lumen Next build is 0.1.0), else the versions. */
export function versionsLine(from: { version?: string; build?: number }, to?: { version?: string; build?: number }): string {
  if (!to) return from.version && from.build ? WR25F.versionBuild(from.version, from.build) : (from.version ?? '');
  if (from.version && to.version && from.version === to.version && from.build && to.build) return WR25F.builds(from.build, to.build);
  if (from.version && to.version) return `${from.version} → ${to.version}`;
  return to.version ?? from.version ?? '';
}

/** A share done, where the state carries one (bytes received of a total). */
function share(u: P.UpdateState): number | undefined {
  const p = u.progress;
  if (!p || typeof p.done !== 'number' || !p.total || p.total <= 0) return undefined;
  return Math.max(0, Math.min(100, Math.round((p.done / p.total) * 100)));
}

/**
 * Lumen on a computer. `waiting`: this computer's shell waits for its turns to end before it restarts (or another
 * computer was asked to, `restartAsked`). `turns`: how many turns work there now, where known. Nothing once there is
 * nothing under way (an offer not yet taken is the row's own Update or Restart key).
 */
export function lumenProgress(u: P.UpdateState | null | undefined, o: { waiting?: boolean; turns?: number; computer?: string } = {}): UpdProgress | null {
  if (!u || !u.setUp) return null;
  const app = u.carrier === 'app';
  switch (u.phase) {
    case 'checking':
      return { stage: 'checking', words: WR25F.checking };
    case 'downloading': {
      const percent = share(u);
      return { stage: 'downloading', words: WR25F.downloading(u.offer?.size, percent), ...(percent !== undefined ? { percent } : {}) };
    }
    case 'installing':
      return app ? { stage: 'restarting', words: WR25F.restarting } : { stage: 'installing', words: WR25F.installing };
    case 'failed':
      return { stage: 'failed', words: WR25F.failed(u.error) };
  }
  if (u.phase === 'idle' && u.offer && u.restartAsked && app) return { stage: 'waiting', words: WU.awaiting };
  if (u.phase === 'ready' && u.offer && (!app || o.waiting || u.restartAsked)) return { stage: 'waiting', words: WR25F.waiting(o.turns, o.computer) };
  return null;
}

/** An agent's update job: its step at work in its own words, then done or failed with the reason. */
export function jobProgress(job: P.AgentJob | undefined): UpdProgress | null {
  if (!job || job.kind !== 'update') return null;
  if (job.state === 'failed') return { stage: 'failed', words: WR25F.failed(job.words) };
  if (job.state !== 'working') return null;
  const steps = job.steps ?? [];
  const at = steps.find((s) => s.state === 'working') ?? steps.find((s) => s.state !== 'done' && s.state !== 'skipped');
  const done = steps.filter((s) => s.state === 'done' || s.state === 'skipped').length;
  // A share only where there are several steps to count; one step is a bar that moves.
  const percent = steps.length > 1 ? Math.round((done / steps.length) * 100) : undefined;
  return { stage: 'installing', words: at?.title ? WR25F.step(at.title) : WR25F.installing, ...(percent !== undefined ? { percent } : {}) };
}
