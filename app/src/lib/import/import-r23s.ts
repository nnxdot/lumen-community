// Round 23 settings (index.html "import", polish 21): what each source says of its last import, and how many of its
// threads are new since: "never brought in", "all brought in" (Up to date), or "4 new since 2 Dec" with Import 4.
import type { ImportSource } from '../protocol/types-import';

export type ImportSummary = { state: 'never' | 'done' | 'new' | 'problem'; fresh: number; when: string };

/** A day as she says it: today, yesterday, or its date ("2 Dec"). */
export function dayWord(at: number, now: number): string {
  const d = new Date(at);
  const t = new Date(now);
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const gap = Math.round((day(t) - day(d)) / 86_400_000);
  if (gap <= 0) return 'today';
  if (gap === 1) return 'yesterday';
  return d.toLocaleDateString('en-GB', { day: 'numeric', month: 'short' });
}

export function importSummary(s: ImportSource, now: number): ImportSummary {
  const fresh = Math.max(0, s.threads - s.imported);
  const when = s.lastAt ? dayWord(s.lastAt, now) : '';
  if (s.problem) return { state: 'problem', fresh, when };
  if (!s.imported && !s.lastAt) return { state: 'never', fresh, when };
  if (!fresh) return { state: 'done', fresh, when };
  return { state: 'new', fresh, when };
}
