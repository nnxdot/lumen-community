// PROTOCOL-2.md, the day's tallies (POLISH.md 20) in the MockEngine: counted on read, from this page's local
// midnight. Loaded when first asked for, so none of it is in the first script. Round 9: `doneIds`, the threads `done`
// counts (the Inbox's "Done today" lists them); an archived thread has left the list, and a failed one marked done is
// done, not failed.
import type * as P from '../../protocol/types';
import type { MockThread } from './world';

export function day(threads: Iterable<MockThread>, now: number): P.DayTally {
  const d = new Date(now);
  const start = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const done: [number, string][] = [];
  let failed = 0,
    working = 0;
  for (const t of threads) {
    const s = t.shell;
    if (s.archived) continue;
    const at = t.doneAt ?? s.updatedAt;
    if (s.done && at >= start) done.push([at, s.id]);
    if (!s.done && s.attention.kind === 'failure' && s.attention.at >= start) failed++;
    if (s.run === 'working') working++;
  }
  done.sort((a, b) => b[0] - a[0] || (a[1] < b[1] ? -1 : 1));
  return { start, done: done.length, failed, working, doneIds: done.map((x) => x[1]) };
}
