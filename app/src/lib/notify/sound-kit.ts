import type { AlertSettings, ThreadShell } from '../protocol/types';
import { inside } from './quiet-clock';

export const cues = [
  { id: 'attach', name: 'File attached', object: 'Notepad', when: 'When the first file in a batch is ready in the composer.' },
  { id: 'send', name: 'Message sent', object: 'Typewriter', when: 'When Lumen accepts your message, including a queued send.' },
  { id: 'ask', name: 'Needs you', object: 'Wood taps', when: 'When an agent asks a question or needs approval.' },
  { id: 'helper', name: 'Helper finished', object: 'Glass & ceramic', when: 'When a subagent finishes work in its side thread.' },
  { id: 'reply', name: 'Reply ready', object: 'Kalimba', when: 'When the agent finishes its reply or has changes to review.' },
  { id: 'failed', name: 'Turn failed', object: 'Tape deck', when: 'When a turn fails. Stopping it yourself stays silent.' },
] as const;
export type Cue = (typeof cues)[number]['id'];
export interface SoundPrefs { enabled: boolean; volume: number; muted: Cue[] }

export function readSounds(raw: string | null): SoundPrefs {
  let p: Partial<SoundPrefs> | null = null;
  try { p = JSON.parse(raw ?? 'null'); } catch { /* Keep the silent default. */ }
  return {
    enabled: p?.enabled === true,
    volume: typeof p?.volume === 'number' && Number.isFinite(p.volume) ? Math.max(0, Math.min(100, p.volume)) : 45,
    muted: cues.map(c => c.id).filter(id => Array.isArray(p?.muted) && p.muted.includes(id)),
  };
}

export function inQuietHours(s: AlertSettings | undefined, now: Date) {
  return s?.paused || !!(s?.quiet && inside(s.quiet.from, s.quiet.to, now.getHours() * 60 + now.getMinutes()));
}

// Only compare adjacent live states. Snapshots, renames, reads and manual stops are silent.
export function transition(before: ThreadShell | undefined, next: ThreadShell, now: number): Cue | undefined {
  if (!before || next.archived || next.done || next.sideOf?.kind === 'name' || (next.snoozedUntil ?? 0) > now) return;
  const { kind, pendingId } = next.attention;
  if (kind === 'request' || kind === 'question') {
    if (before.attention.kind !== kind || before.attention.pendingId !== pendingId) return 'ask';
  }
  if (before.run !== 'working' && before.run !== 'waiting') return;
  if (next.run === 'failed' || kind === 'failure') return 'failed';
  if (next.run === 'idle' && (kind === 'finished' || kind === 'review')) {
    return next.sideOf?.kind === 'helper' ? 'helper' : 'reply';
  }
}
