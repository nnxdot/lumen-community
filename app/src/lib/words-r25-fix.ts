// Round 25, lane fix: the words of Settings → Appearance → Working threads (work-mark.svelte.ts), and of an update's
// progress (agents-there/progress.ts).
import type { WorkMark } from './work-mark.svelte';

const mb = (bytes: number) => `${Math.max(1, Math.round(bytes / 1e6))} MB`;

export const WR25F = {
  title: 'Working threads',
  help: 'How a working thread shows in the lists',
  names: { glow: 'Glow on its icon', line: 'Line under the row' } satisfies Record<WorkMark, string>,
  /** The phone's row, at its right (the whole name is on the key under it). */
  short: { glow: 'Glow', line: 'Line' } satisfies Record<WorkMark, string>,

  // ---- an update's progress ----
  builds: (from: number, to: number) => `build ${from} → build ${to}`,
  versionBuild: (version: string, build: number) => `${version} (build ${build})`,
  checking: 'Looking for the update…',
  downloading: (size?: number, percent?: number) => (percent !== undefined ? `Downloading · ${percent}%` : size ? `Downloading ${mb(size)}…` : 'Downloading…'),
  installing: 'Installing…',
  restarting: 'Restarting to install…',
  waiting: (turns?: number, computer?: string) =>
    `${turns ? (turns === 1 ? 'Restarts when 1 turn ends' : `Restarts when ${turns} turns end`) : 'Restarts when its turns end'}${computer ? ` on ${computer}` : ''}`,
  step: (title: string) => `${title}…`,
  failed: (why?: string) => (why ? `Failed: ${why}` : 'The update failed.'),
  done: (what: string) => (what ? `Updated · ${what}` : 'Updated'),
  dontWait: "Don't wait",
  progressLabel: (name: string) => `${name}: progress`,
};
