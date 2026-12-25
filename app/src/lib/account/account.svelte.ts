// The account (docs/ACCOUNT.md) as the app holds it: the engine's AccountState, read once and then kept by the
// `account` event. Loaded only by an engine that has `account`, after the first paint; it lives outside state/ so the
// first chunk (vite.config.ts, the group "app") does not take it in. A new request for a code says so once in a
// toast; nothing here runs while nothing changes.
import type { App } from '../state/app.svelte';
import type * as P from '../protocol/types';
import { WA } from '../words-account';

type AccountMethod = Exclude<Extract<P.Method, `account.${string}`>, 'account.business' | 'account.profile'>;

export class AccountStore {
  s = $state.raw<P.AccountState | null>(null);
  busy = $state(false);
  private seen = new Set<string>();
  private first = true;
  constructor(private app: App) {}

  async load(refresh = false) {
    try {
      this.take(await this.app.engine.call(refresh ? 'account.refresh' : 'account.get', {}));
    } catch {
      /* an engine without it, or gone: the part says it was not read */
    }
  }

  /** One of the account's methods; its reply is the state. */
  async call<M extends AccountMethod>(method: M, params: P.Params<M>, said?: string): Promise<boolean> {
    this.busy = true;
    try {
      this.take((await this.app.engine.call(method, params)) as P.AccountState);
      if (said) this.app.say(said);
      return true;
    } catch (e) {
      this.app.fail(e);
      return false;
    } finally {
      this.busy = false;
    }
  }

  take(s: P.AccountState) {
    const fresh = s.asks.filter((a) => !this.seen.has(a.id));
    for (const a of s.asks) this.seen.add(a.id);
    // A request that arrives while the app is open is said once; those there when it opened are on the page.
    if (fresh.length && !this.first) this.app.say(WA.askToast, undefined, true);
    this.first = false;
    this.s = s;
  }

  /** Requests still open now. */
  asks(now = Date.now()) {
    return (this.s?.asks ?? []).filter((a) => a.expiresAt > now);
  }
}

const stores = new WeakMap<App, AccountStore>();

/** The app's account store, made the first time. */
export function accountOf(app: App): AccountStore {
  let a = stores.get(app);
  if (!a) {
    a = new AccountStore(app);
    stores.set(app, a);
  }
  return a;
}

/** Reads the account and follows its event. Called once, when the engine says it has `account`. */
const watched = new WeakSet<App>();
export function watchAccount(app: App) {
  const a = accountOf(app);
  void a.load();
  if (watched.has(app)) return;
  watched.add(app);
  app.engine.listen((f) => {
    if (f.event === 'account') a.take(f.data.account);
  });
}
