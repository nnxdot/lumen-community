// The detail of the one thread that is showing. Entries are reactive objects: text appended to one entry
// redraws that entry's last block, a step's output redraws that step, nothing else.
import type * as P from '../protocol/types';
import type { App } from './app.svelte';
import { applyEdit, assignFields, opened, page, reuse, type Changes } from './thread-edit';
import { same } from './same';
import { ThreadDraft } from './thread-draft.svelte';

const MAX_OUTPUT = 200;
// Local scrolls can fetch more history per trip than linked ones.
export const LOCAL_PAGE = 64;

export class ThreadView {
  entries = $state<P.Entry[]>([]);
  suggestion = $state.raw<{ entryId: string; text: string }>();
  pending = $state.raw<P.Pending[]>([]);
  queue = $state.raw<P.QueuedMessage[]>([]);
  readonly composer: ThreadDraft;
  get draft() {
    return this.composer.text;
  }
  /** Older entries exist that were not sent (paging). */
  more = $state(false);
  older = $state(false);
  pageSize = LOCAL_PAGE;
  olderFailed = $state(false);
  restores = $state.raw<P.Restore[]>([]);
  commands = $state.raw<P.SlashCommand[]>([]);
  loaded = $state(false);
  error = $state(false);
  closed = false;
  /** Asked of the engine (thread.open sent), so it is closed there when the person moves on. */
  opened = false;
  // Absolute positions let an older page prepend without renumbering every entry already here.
  // A native view does not maintain a second set of entry and step indexes.
  // Rebuild them once if an unversioned frame or a different view takes over.
  private revision = 0;
  private fallback() {
    if (!this.revision) return;
    this.revision = 0;
    this.stepIx.clear();
    this.reindex();
  }
  private base = 0;
  private index = new Map<string, number>();
  private position(id: string) {
    const pos = this.index.get(id);
    return pos === undefined ? undefined : pos - this.base;
  }
  private reindex() {
    this.base = 0;
    this.index = this.revision ? new Map() : new Map(this.entries.map((e, i) => [e.id, i]));
  }
  /** Round 23: each reply's steps by id, so a `step` event finds its step without a scan of a long reply's steps.
   *  Made again when the reply's steps aren't the ones it was made from (their length moved by anything but a push
   *  here, or the step at an index has another id). */
  private stepIx = new Map<string, { n: number; at: Map<string, number> }>();

  constructor(
    readonly app: App,
    readonly id: string,
  ) {
    this.composer = app.pendingDrafts?.get(id) ?? new ThreadDraft(app, id);
  }

  get shell() {
    return this.app.shells.get(this.id);
  }

  load(d: P.ThreadDetail, version = this.composer.version) {
    this.history++;
    this.older = false;
    this.suggestion = undefined;
    this.olderFailed = false;
    this.stepIx.clear();
    this.entries = d.entries;
    this.revision = opened(d)?.rev ?? 0;
    this.reindex();
    this.pending = d.pending;
    this.queue = d.queue;
    this.composer.restore(d.draft, version);
    this.more = !!d.more;
    this.restores = d.restores ?? [];
    this.commands = d.commands ?? [];
    this.error = false;
    this.loaded = true;
  }

  /** Round 29 (lane phone, Sam's 141): the thread as the engine has it now, over a view kept from her last visit
   *  (state/thread-keep.ts) that is drawn already. Where the newest entries it sent start inside what is kept, the
   *  older ones kept stay and each entry that came again is merged into the one drawn, field by field (as an `entry`
   *  event is), so only what changed while she was away is drawn again. Otherwise (more came than it sent) as a first
   *  open. */
  refresh(d: P.ThreadDetail, version = this.composer.version) {
    this.history++;
    this.older = this.olderFailed = false;
    const fresh = d.entries;
    const indices = reuse(this.entries, d, this.revision);
    if (!indices) this.fallback();
    const k = indices ? indices[0] : fresh.length ? this.position(fresh[0].id) : undefined;
    if (k === undefined) return this.load(d, version);
    const tail: P.Entry[] = [];
    let moved = this.entries.length !== k + fresh.length;
    for (let j = 0; j < fresh.length; j++) {
      const i = indices ? indices[j] : this.position(fresh[j].id);
      if (i === undefined || i < k) {
        tail.push(fresh[j]);
        moved = true;
        continue;
      }
      this.mergeInto(i, fresh[j]);
      tail.push(this.entries[i]);
      if (i !== k + j) moved = true;
    }
    const previous = this.revision;
    this.revision = opened(d)?.rev ?? 0;
    if (moved) {
      this.stepIx.clear();
      this.entries = [...this.entries.slice(0, k), ...tail];
      this.reindex();
    } else if (!previous && this.revision) {
      this.index.clear();
      this.stepIx.clear();
    }
    if (!same(this.pending, d.pending)) this.pending = d.pending;
    if (!same(this.queue, d.queue)) this.queue = d.queue;
    const restores = d.restores ?? [];
    if (!same(this.restores, restores)) this.restores = restores;
    const commands = d.commands ?? [];
    if (!same(this.commands, commands)) this.commands = commands;
    this.composer.restore(d.draft, version);
    this.error = false;
    this.loaded = true;
  }

  /** Round 29: at most `n` entries, the newest; the older ones come again by paging (`more`). */
  trim(n: number) {
    if (this.entries.length <= n) return;
    this.entries = this.entries.slice(this.entries.length - n);
    this.reindex();
    this.stepIx.clear();
    this.more = true;
  }

  private readonly patchEntry = (i: number, e: P.Entry, changes: Changes | null) => {
    const old = this.entries[i];
    if (!changes || old.type !== e.type) {
      this.entries[i] = e;
      return;
    }
    assignFields(old, e, changes.fields);
    if (e.type === 'user' && old.type === 'user' && old.unread && !e.unread) delete old.unread;
    if (e.type === 'agent' && old.type === 'agent') {
      if (!changes.steps) old.steps = e.steps;
      else for (const k of changes.steps) {
        if (old.steps[k]) ThreadView.mergeStep(old.steps[k], e.steps[k], true);
        else old.steps.push(e.steps[k]);
      }
    }
  };

  /** An entry that came again, over the one at `i`: replaced field by field so the blocks of a long reply that did
   *  not change stay as they are. */
  private mergeInto(i: number, e: P.Entry) {
    const cur = this.entries[i] as unknown as Record<string, unknown>;
    if (cur.type !== e.type) {
      this.stepIx.delete(e.id);
      this.entries[i] = e;
      return;
    }
    for (const [k, v] of Object.entries(e)) {
      if (k === 'text' && cur.text === v) continue;
      if (k === 'steps' && e.type === 'agent') this.mergeSteps(cur as unknown as P.AgentEntry, v as P.Step[]);
      else if (!same(cur[k], v)) cur[k] = v;
    }
    // r17-steer: a message the agent has now read comes without `unread`.
    if (e.type === 'user' && cur.unread && !e.unread) delete cur.unread;
  }

  // A reset starts a new history even if its first entry happens to have the same id.
  private history = 0;
  // Read backwards from the snapshot boundary, never over the live end. Keep the
  // old prefix on screen while reading so a reader's anchor is not unmounted.
  async rebuildEarlier(d: P.ThreadDetail, want: number, current: () => boolean) {
    const boundary = d.entries[0]?.id;
    if (!boundary || !d.more || want <= d.entries.length) return;
    const generation = ++this.history;
    this.older = true;
    this.olderFailed = false;
    let cursor = boundary, more = true;
    let left = want - d.entries.length;
    const pages: P.Entry[][] = [];
    try {
      while (more && left > 0) {
        const r = await this.app.engine.call('thread.entries', { id: this.id, compact: true, before: cursor, limit: Math.min(this.pageSize, left) });
        if (!current() || generation !== this.history) return;
        more = r.more;
        if (!r.entries.length || r.entries[0].id === cursor) {
          this.olderFailed = more;
          break;
        }
        pages.push(r.entries);
        left -= r.entries.length;
        cursor = r.entries[0].id;
      }
      const start = this.entries.findIndex(e => e.id === boundary);
      if (start < 0) return;
      // Native edits may have advanced during the reads. Re-index this joined
      // view by id once and resume native edits on the next matching open.
      this.revision = 0;
      this.entries = [...pages.reverse().flat(), ...this.entries.slice(start)];
      this.stepIx.clear();
      this.reindex();
      this.more = more;
    } catch (e) {
      if (current() && generation === this.history) {
        this.olderFailed = true;
        this.app.fail(e);
      }
    } finally {
      if (generation === this.history) this.older = false;
    }
  }

  /** The page of entries before the oldest one shown, put in front; the list keeps its place. */
  async loadOlder() {
    const generation = this.history;
    const first = this.entries[0];
    if (!this.more || this.older || this.closed || !first) return;
    this.olderFailed = false;
    this.older = true;
    try {
      const r = await this.app.engine.call('thread.entries', { id: this.id, compact: true, before: first.id, limit: this.pageSize });
      if (generation !== this.history || this.closed || this.entries[0]?.id !== first.id) return;
      const patch = page(r, this.revision);
      if (!patch) this.fallback();
      const fresh = patch ? patch.take.map(i => r.entries[i]) : r.entries.filter((e) => !this.index.has(e.id));
      if (fresh.length) {
        this.entries = [...fresh, ...this.entries];
        if (!patch) {
          this.base -= fresh.length;
          fresh.forEach((e, i) => this.index.set(e.id, this.base + i));
        }
      }
      if (patch) this.revision = patch.rev;
      this.more = patch?.more ?? r.more;
      this.olderFailed = !fresh.length && r.more;
    } catch (e) {
      if (generation !== this.history || this.closed || this.entries[0]?.id !== first.id) return;
      this.olderFailed = true;
      this.app.fail(e);
    } finally {
      if (generation === this.history) this.older = false;
    }
  }

  private at(id: string): P.Entry | undefined {
    const i = this.position(id);
    return i === undefined ? undefined : this.entries[i];
  }

  /** Where the step with this id is in the reply's steps, or -1. */
  private stepAt(e: P.AgentEntry, id: string): number {
    const steps = e.steps;
    let c = this.stepIx.get(e.id);
    if (c && c.n === steps.length) {
      const k = c.at.get(id);
      if (k === undefined) return -1;
      if (steps[k]?.id === id) return k;
    }
    c = { n: steps.length, at: new Map() };
    for (let k = 0; k < steps.length; k++) if (!c.at.has(steps[k].id)) c.at.set(steps[k].id, k);
    this.stepIx.set(e.id, c);
    return c.at.get(id) ?? -1;
  }
  private pushStep(e: P.AgentEntry, step: P.Step) {
    const c = this.stepIx.get(e.id);
    if (c && c.n === e.steps.length) {
      if (!c.at.has(step.id)) c.at.set(step.id, c.n);
      c.n++;
    }
    e.steps.push(step);
  }
  /** A step's fields that changed, one by one, so what did not change is not drawn again. `whole`: the step as it
   *  stands now (from a whole reply), so a field it no longer has goes, as the step replaced did before; a `step`
   *  event's fields are set over the step as before. */
  private static mergeStep(cur: P.Step, v: P.Step, whole = false) {
    const c = cur as unknown as Record<string, unknown>;
    for (const [kk, x] of Object.entries(v)) if (!same(c[kk], x)) c[kk] = x;
    if (whole) for (const kk of Object.keys(c)) if (!(kk in v)) delete c[kk];
  }
  /** A whole reply's steps come again (a split, the end): where the ones shown are the first of the new ones, step by
   *  step by id, each changed field set and the new ones added; otherwise the list is replaced as before. */
  private mergeSteps(cur: P.AgentEntry, steps: P.Step[]) {
    const have = cur.steps;
    if (!Array.isArray(have) || have.length > steps.length) {
      this.stepIx.delete(cur.id);
      cur.steps = steps;
      return;
    }
    for (let k = 0; k < have.length; k++)
      if (have[k].id !== steps[k].id) {
        this.stepIx.delete(cur.id);
        cur.steps = steps;
        return;
      }
    for (let k = 0; k < have.length; k++) ThreadView.mergeStep(have[k], steps[k], true);
    for (let k = have.length; k < steps.length; k++) this.pushStep(cur, steps[k]);
  }

  // A successful send is followed by a user entry or a queue update. Track
  // both paths, including edits applied by the native fast path.
  sentEvents = 0;
  // The view can be kept across transport changes. Signal only a completed
  // refresh, after the replacement tail is installed and the reader is live.
  refreshed = $state(0);

  // Only an in-place layout change hands off a reading position. Opening
  // another conversation creates its own view, without an old scroll target.
  captureLayoutPlace?: () => void;
  layoutPlace?: { key: string; top: number; start: boolean };

  onEvent(f: P.EventFrame) {
    if ('threadId' in f.data && f.data.threadId !== this.id) return;
    if (!this.loaded) {
      if (this.app.detail === this && (f.event === 'entry.text' || f.event === 'step' || f.event === 'step.output')) {
        this.app.missingReply(this, f.data.entryId);
      }
      return;
    }
    if (f.event === 'queue' || (f.event === 'entry' && f.data.entry.type === 'user')) this.sentEvents++;
    if (this.revision) {
      const next = applyEdit(this, f, this.revision, this.patchEntry);
      if (next) {
        this.revision = next;
        return;
      }
      // Non-thread frames such as terminal output share the connection.
      if (['entry','entry.text','step','step.output','plan','pending','pending.gone','queue','commands','prompt.suggestion'].includes(f.event)) this.fallback();
    }
    // A delta without its parent cannot be applied. The refreshed snapshot
    // already contains those bytes, so never append them a second time.
    if ((f.event === 'entry.text' || f.event === 'step' || f.event === 'step.output' || f.event === 'plan')
        && this.position(f.data.entryId) === undefined && this.app.detail === this) {
      this.app.missingReply(this, f.data.entryId);
      return;
    }
    switch (f.event) {
      case 'prompt.suggestion': {
        const last = this.entries.at(-1);
        if (f.data.threadId === this.id && last?.type === 'agent' && last.id === f.data.entryId
          && (last.state === 'working' || last.state === 'done')) {
          this.suggestion = { entryId: last.id, text: f.data.text };
        }
        break;
      }
      case 'entry': {
        const e = f.data.entry;
        const i = this.position(e.id);
        if (i === undefined) {
          this.suggestion = undefined;
          this.index.set(e.id, this.base + this.entries.length);
          this.entries.push(e);
        } else this.mergeInto(i, e);
        break;
      }
      case 'entry.text': {
        const e = this.at(f.data.entryId);
        if (e && e.type === 'agent') e.text += f.data.append;
        break;
      }
      case 'step': {
        const e = this.at(f.data.entryId);
        if (!e || e.type !== 'agent') break;
        const k = this.stepAt(e, f.data.step.id);
        if (k < 0) this.pushStep(e, f.data.step);
        else ThreadView.mergeStep(e.steps[k], f.data.step);
        break;
      }
      case 'step.output': {
        const e = this.at(f.data.entryId);
        if (!e || e.type !== 'agent') break;
        const k = this.stepAt(e, f.data.stepId);
        const s = k < 0 ? undefined : e.steps[k];
        if (!s) break;
        // Read the reactive array back. The assignment itself returns the raw array.
        s.output ??= [];
        const out = s.output;
        const lines = f.data.lines;
        // Only the last window survives. Avoid shifting a full reactive array on every line.
        const extra = out.length + lines.length - MAX_OUTPUT;
        if (extra <= 0) out.push(...lines);
        else if (lines.length >= MAX_OUTPUT) s.output = lines.slice(-MAX_OUTPUT);
        else s.output = out.slice(extra).concat(lines);
        break;
      }
      case 'plan': {
        const e = this.at(f.data.entryId);
        if (e && e.type === 'agent') {
          e.plan = f.data.plan;
          // Round 24 (lane reply): where it began among the reply's words, once.
          if (f.data.planAt !== undefined && e.planAt === undefined) e.planAt = f.data.planAt;
        }
        break;
      }
      case 'pending':
        this.pending = [...this.pending.filter((p) => p.id !== f.data.pending.id), f.data.pending];
        break;
      case 'pending.gone':
        this.pending = this.pending.filter((p) => p.id !== f.data.id);
        break;
      case 'queue':
        this.queue = f.data.queue;
        break;
      case 'commands':
        this.commands = f.data.commands;
        break;
      case 'entries.reset':
        void this.app.showSelected(true, this.entries.length);
        break;
    }
  }

  /** The agent entry the person last saw: the one a request, question or failure belongs to. */
  get lastAgent(): P.AgentEntry | undefined {
    for (let i = this.entries.length - 1; i >= 0; i--) {
      const e = this.entries[i];
      if (e.type === 'agent') return e;
    }
    return undefined;
  }
}
