import type { App } from '../../state/app.svelte';
import type { GitPlace, PrListState } from '../../protocol/types-github';
import type { Methods } from '../../protocol/types';
import { ghGet, GH_PAGE } from './gh-cache';

type Method = 'gh.prs' | 'gh.issues';

/** Retain cursor history, not all the rows. Only a successful navigation moves the page. */
export class GhPages<K extends Method> {
  reply = $state.raw<Methods[K]['reply'] | null>(null);
  busy = $state(false);
  private history = $state.raw<string[]>([]);
  private version = 0;
  private read?: (after?: string) => Promise<void>;

  constructor(private method: K) {}

  get page() {
    return this.history.length + 1;
  }

  reset() {
    this.version++;
    this.read = undefined;
    this.reply = null;
    this.history = [];
    this.busy = false;
  }

  start(app: App, place: GitPlace, state: PrListState, fail: (e: unknown) => void, fresh = false) {
    this.reset();
    this.read = async (after) => {
      const version = ++this.version;
      this.busy = true;
      const show = (reply: Methods[K]['reply']) => {
        if (version === this.version) this.reply = reply;
      };
      try {
        const params = { ...place, state, limit: GH_PAGE, ...(after ? { after } : {}) };
        show(await ghGet(app, this.method, params, fresh && !after, show));
      } catch (e) {
        if (version !== this.version) return;
        if (this.reply) app.fail(e);
        else fail(e);
        throw e;
      } finally {
        if (version === this.version) this.busy = false;
      }
    };
    return this.read().catch(() => {});
  }

  async move(forward: boolean) {
    const read = this.read;
    const next = this.reply?.next;
    if (!read || this.busy || (forward ? !next : !this.history.length)) return false;
    const history = forward ? [...this.history, next!] : this.history.slice(0, -1);
    try {
      await read(history.at(-1));
      if (read !== this.read) return false;
      this.history = history;
      return true;
    } catch {
      return false;
    }
  }
}
