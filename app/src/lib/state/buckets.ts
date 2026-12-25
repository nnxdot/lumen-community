// The inbox's lists, kept in order as shells change, so an event moves one id instead of rebuilding a list.
import type { AttentionKind, ThreadShell } from '../protocol/types';

export type Bucket = 'need' | 'changed' | 'done' | 'none' | 'hidden';

/** Where a thread shows, from PROTOCOL.md's table. Snoozed threads hide until the engine wakes them (it clears
 *  the field and sends a shell); the UI never compares the time with the clock. Round 13 (Sam's 2): a stopped turn
 *  goes where a finished one goes, Changed, so it is there to read and to mark done (and then in Done today). */
export function bucketOf(s: ThreadShell): Bucket {
  // Round 9: an archived thread has left the Inbox (the Threads list's Archived group holds it).
  if (s.archived) return 'hidden';
  if (s.done) return 'done';
  if (s.snoozedUntil) return 'hidden';
  const k = s.attention.kind;
  if (k === 'request' || k === 'question') return 'need';
  if (k === 'failure' || k === 'review' || k === 'working' || k === 'finished' || k === 'stopped') return 'changed';
  return 'none';
}

/** A thread's state for the Threads list's chips (POLISH.md 39): an agent writing, waiting for the person, ready for
 *  review, failed. The rule is stateOf in screens/StateChips.svelte, loaded with the chips. */
export type ThreadState = 'working' | 'waiting' | 'ready' | 'failed';

const RANK: Partial<Record<AttentionKind, number>> = { failure: 0, review: 0, working: 1, finished: 2, stopped: 2 };

/** A sort key, larger first. */
export function keyOf(b: Bucket, s: ThreadShell): number {
  if (b === 'need') return s.attention.at;
  if (b === 'changed') return (2 - (RANK[s.attention.kind] ?? 2)) * 1e15 + s.attention.at;
  return s.updatedAt;
}

export interface Slot {
  bucket: Bucket;
  key: number;
}

/** An ordered list of ids by a key, largest first, with binary insertion. */
export class Ordered {
  ids: string[] = [];
  keys: number[] = [];
  private find(key: number, id: string) {
    let lo = 0,
      hi = this.keys.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (this.keys[mid] > key || (this.keys[mid] === key && this.ids[mid] < id)) lo = mid + 1;
      else hi = mid;
    }
    return lo;
  }
  insert(id: string, key: number) {
    const i = this.find(key, id);
    this.ids.splice(i, 0, id);
    this.keys.splice(i, 0, key);
  }
  remove(id: string, key: number) {
    let i = this.find(key, id);
    if (this.ids[i] !== id) i = this.ids.indexOf(id);
    if (i >= 0) {
      this.ids.splice(i, 1);
      this.keys.splice(i, 1);
    }
  }
  clear() {
    this.ids = [];
    this.keys = [];
  }
}
