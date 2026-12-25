// Round 28, lane health (docs/reports/R28-HEALTH.md). Sam's 120: another computer of the set that can't be reached
// is not a crash of this app (offline/far-error.ts, health-crash.ts, health-start.svelte.ts); the stand-in refuses as
// the engine does for it (engine/mock/far-off.ts). Sam's 121's ordering of Health's reads is in checks/r28health.mjs.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { EngineError } from '../src/lib/protocol/types';
import { farWords, isFarRefusal } from '../src/lib/offline/far-error';
import { farTarget, farWords as mockWords } from '../src/lib/engine/mock/far-off';
import { demo } from '../src/lib/engine/mock/demo';

// Her record, as build 18 kept it (Settings → Health, "This app", twice).
const HERS =
  "AknMacBook-Air-6 can't be reached now (10.2.0.2:47611: it refused this computer: the hello did not check out; the relay: the computer is not connected to the relay; no answer in time; no answer in time). Nothing was sent to it; try again when it is back.";

class Store {
  m = new Map<string, string>();
  getItem(k: string) {
    return this.m.has(k) ? this.m.get(k)! : null;
  }
  setItem(k: string, v: string) {
    this.m.set(k, String(v));
  }
  removeItem(k: string) {
    this.m.delete(k);
  }
}

describe("a far computer's refusal (120)", () => {
  it('is the engine saying it cannot be reached, in each of its words, and nothing else', () => {
    expect(isFarRefusal(new EngineError('unavailable', HERS))).toBe(true);
    expect(isFarRefusal(new EngineError('unavailable', 'That computer did not answer in time; it may have been done there.'))).toBe(true);
    expect(isFarRefusal(new EngineError('unavailable', 'The link to that computer dropped before it answered; it may have been done there.'))).toBe(true);
    expect(isFarRefusal(new EngineError('unavailable', mockWords('workpc')))).toBe(true);
    // Another refusal, another code, a plain error with the same words: still faults.
    expect(isFarRefusal(new EngineError('unavailable', 'gh is not signed in'))).toBe(false);
    expect(isFarRefusal(new EngineError('internal', HERS))).toBe(false);
    expect(isFarRefusal(new Error(HERS))).toBe(false);
    expect(isFarRefusal(undefined)).toBe(false);
  });
  it('words kept by an older build are known as one', () => {
    expect(farWords(HERS)).toBe(true);
    expect(farWords("Cannot read properties of undefined (reading 'id')")).toBe(false);
    expect(farWords(undefined)).toBe(false);
  });
});

describe('crash records (120, 121)', () => {
  beforeEach(() => {
    vi.stubGlobal('localStorage', new Store());
    vi.resetModules();
  });
  afterEach(() => vi.unstubAllGlobals());

  it("never keeps a far computer's refusal, and leaves out the ones an older build kept", async () => {
    const c = await import('../src/lib/screens/settings/health-crash');
    localStorage.setItem('lumen.crashes', JSON.stringify([{ id: 'ui-a', at: 2, words: HERS, version: '0.1.0' }, { id: 'ui-b', at: 1, words: 'x is not a function', version: '0.1.0' }]));
    expect(c.appCrashes().map((x) => x.id)).toEqual(['ui-b']);
    c.recordCrash(HERS, 'Y1LvjgLb.js:4');
    expect(c.appCrashes().map((x) => x.id)).toEqual(['ui-b']);
  });
  it('tells Health when a record is kept, so it shows while Health is open', async () => {
    const c = await import('../src/lib/screens/settings/health-crash');
    let n = 0;
    const off = c.onCrash(() => n++);
    c.recordCrash('a live fault', 'a.js:1');
    expect(n).toBe(1);
    expect(c.appCrashes()[0].words).toBe('a live fault');
    c.recordCrash(HERS);
    expect(n).toBe(1);
    off();
    c.recordCrash('another fault');
    expect(n).toBe(1);
  });
});

describe("Health's watch on errors no screen caught (120)", () => {
  type L = (e: unknown) => void;
  const listeners: Record<string, L[]> = {};
  beforeEach(() => {
    for (const k of Object.keys(listeners)) delete listeners[k];
    vi.stubGlobal('localStorage', new Store());
    vi.stubGlobal('window', { addEventListener: (t: string, f: L) => (listeners[t] ??= []).push(f) });
    vi.resetModules();
  });
  afterEach(() => vi.unstubAllGlobals());

  it("takes a far computer's refusal as no fault, and keeps every other", async () => {
    const { startHealth } = await import('../src/lib/screens/settings/health-start.svelte');
    const { appCrashes } = await import('../src/lib/screens/settings/health-crash');
    // The class the modules just loaded use (the modules were loaded afresh).
    const { EngineError } = await import('../src/lib/protocol/types');
    const app = { has: () => false, info: null, engine: { listen: () => () => {}, call: async () => ({}) }, say() {}, openSettings() {}, toast: null } as never;
    startHealth(app);
    const reject = (reason: unknown) => {
      const e = { reason, prevented: false, preventDefault() {
        this.prevented = true;
      } };
      for (const f of listeners.unhandledrejection ?? []) f(e);
      return e.prevented;
    };
    expect(reject(new EngineError('unavailable', HERS))).toBe(true);
    expect(appCrashes()).toHaveLength(0);
    expect(reject(new EngineError('unavailable', 'gh is not signed in'))).toBe(false);
    expect(reject(new Error('x is not a function'))).toBe(false);
    expect(appCrashes().map((c) => c.words)).toEqual(['x is not a function', 'gh is not signed in']);
  });
});

describe('the stand-in for an offline computer (?far=off)', () => {
  const w = demo(Date.now());
  const threads = new Map([
    ['t-tray', { shell: { machineId: 'm-workpc' } }],
    ['t-here', { shell: { machineId: 'm-macmini' } }],
  ]);
  const m = { w, threads } as never;
  it('refuses what the engine would pass on to it, as the engine finds it', () => {
    expect(farTarget(m, 'thread.open', { id: 't-tray' })?.name).toBe('workpc');
    expect(farTarget(m, 'side.list', { threadId: 't-tray' })?.name).toBe('workpc');
    expect(farTarget(m, 'set.folders', { machineId: 'm-workpc' })?.name).toBe('workpc');
    expect(farTarget(m, 'agent.jobs', { machineId: 'm-workpc' })?.name).toBe('workpc');
  });
  it("leaves this computer's, an online one's, and what never goes there", () => {
    expect(farTarget(m, 'thread.open', { id: 't-here' })).toBeUndefined();
    expect(farTarget(m, 'agent.jobs', { machineId: 'm-buildbox' })).toBeUndefined();
    expect(farTarget(m, 'thread.close', { id: 't-tray' })).toBeUndefined();
    expect(farTarget(m, 'set.machine', { machineId: 'm-workpc' })).toBeUndefined();
    expect(farTarget(m, 'set.get', { machineId: 'm-workpc' })).toBeUndefined();
    expect(farTarget(m, 'search.threads', { threadId: 't-tray' })).toBeUndefined();
  });
});
