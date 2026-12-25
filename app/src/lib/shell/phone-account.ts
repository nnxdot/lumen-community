// JOIN.md: the browser stand-in's phone account, for the checkers. Signing in shows a code and is signed in a moment
// later (as if typed at GitHub); Ask to join waits, shows six digits as if her other device answered, then asks for
// four as if it approved; 4172 joins (with "Mac mini"), anything else fails, once. With `still`, nothing moves by
// itself: the checker moves it with step().
import type { PhoneAccount, PhoneAccountShell } from './types';

export class StandInAccount implements PhoneAccountShell {
  s: PhoneAccount;
  private fs = new Set<(a: PhoneAccount) => void>();
  constructor(built: boolean, private still: boolean, private joined: () => void) {
    this.s = { built, computers: 0 };
  }
  private set(next: PhoneAccount) {
    this.s = next;
    for (const f of this.fs) f(next);
    return next;
  }
  private later(fn: () => void, ms: number) {
    if (!this.still) setTimeout(fn, ms);
  }
  /** The checker's hand: the next thing that would happen by itself. */
  step() {
    const s = this.s;
    if (s.signingIn) return this.set({ built: s.built, computers: 2, signedIn: { login: 'sam', provider: 'github', since: Date.now() } });
    if (s.join?.state === 'asking') return this.set({ ...s, join: { ...s.join, state: 'digits', digits: '482913' } });
    if (s.join?.state === 'digits') return this.set({ ...s, join: { ...s.join, state: 'confirm', approver: 'Sam’s Fold', digits: undefined } });
    return s;
  }
  async get() {
    return this.s;
  }
  async signin() {
    if (!this.s.built) throw 'not-built';
    const s = this.set({ ...this.s, problem: undefined, signingIn: { userCode: 'WDJB-MJHT', verifyAt: 'https://github.com/login/device', expiresAt: Date.now() + 900_000 } });
    this.later(() => this.s.signingIn && this.step(), 900);
    return s;
  }
  async cancel() {
    return this.set({ ...this.s, signingIn: undefined, join: undefined });
  }
  async signout() {
    return this.set({ built: this.s.built, computers: 0 });
  }
  async join() {
    const s = this.set({ ...this.s, join: { state: 'asking', expiresAt: Date.now() + 600_000 } });
    this.later(() => this.s.join?.state === 'asking' && this.step(), 1200);
    this.later(() => this.s.join?.state === 'digits' && this.step(), 2600);
    return s;
  }
  async confirm(digits: string) {
    await new Promise((r) => setTimeout(r, 200));
    if (digits.replace(/\D/g, '') !== '4172') {
      this.set({ ...this.s, join: { state: 'failed', why: 'digits' } });
      throw 'digits';
    }
    this.set({ built: this.s.built, computers: 0, join: { state: 'joined', machineName: 'Mac mini' } });
    this.joined();
    return { machineName: 'Mac mini' };
  }
  async joinCancel() {
    return this.set({ ...this.s, join: undefined });
  }
  onChange(f: (a: PhoneAccount) => void) {
    this.fs.add(f);
    return () => void this.fs.delete(f);
  }
}
