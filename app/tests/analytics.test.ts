import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { DeviceAnalytics } from '../src/lib/analytics/device.svelte';
import { codeSite } from '../src/lib/analytics/site.js';
import { context, type Row } from '../src/lib/analytics/report';
import { recordCrash } from '../src/lib/screens/settings/health-crash';
import type { App } from '../src/lib/state/app.svelte';
import type { Agent } from '../src/lib/protocol/types';
import { invoke } from '../src/lib/shell/invoke';

vi.mock('../src/lib/shell/invoke', () => ({ invoke: vi.fn() }));

const thread = { agentId: 'codex~private', access: 'plan' as const, model: 'gpt-6', title: 'private' };
let since = 0;
let build = 31;
let reports: Row[] = [];
let analytics: DeviceAnalytics;
let store: Map<string, string>;

function device(client = false, crashes: unknown[] = []) {
  const app = {
    sel: 'private', shells: new Map([['private', thread]]), agent: () => undefined,
    has: () => true, client, guest: false, engine: { call: vi.fn(async () => ({ crashes })) },
  };
  analytics = new DeviceAnalytics(app as unknown as App);
  return app;
}
beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(10000);
  store = new Map();
  vi.stubGlobal('localStorage', { getItem: (k: string) => store.get(k), setItem: (k: string, v: string) => store.set(k, v), removeItem: (k: string) => store.delete(k) });
  vi.stubGlobal('document', new EventTarget());
  vi.stubGlobal('window', new EventTarget());
  since = 0;
  build = 31;
  reports = [];
  vi.mocked(invoke).mockReset().mockImplementation(async (cmd, args) => {
    if (cmd === 'analytics_consent') {
      if (args) since = args.enabled ? Date.now() : 0;
      return { since, build, panic: null };
    }
    if (cmd === 'analytics_send') reports.push(...args!.rows as Row[]);
  });
  device();
});
afterEach(() => {
  analytics.dispose();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it('does no work by default, skips older crashes, and discards pending actions on revocation', async () => {
  const app = device();
  await analytics.load();
  analytics.start();
  expect(analytics.enabled).toBe(false);
  expect(analytics.action(thread)).toBeUndefined();
  expect(store.size).toBe(0);
  expect(app.engine.call).not.toHaveBeenCalled();
  recordCrash('private');
  await vi.advanceTimersByTimeAsync(20000);
  await analytics.toggle();
  analytics.start();
  const pending = analytics.action(thread);
  pending?.('sent');
  await analytics.toggle();
  await vi.advanceTimersByTimeAsync(200000);
  expect(reports).toEqual([]);
  expect(store.has('lumen.analytics.v1')).toBe(false);
  await analytics.toggle();
  analytics.start();
  pending?.('sent');
  await vi.advanceTimersByTimeAsync(10000);
  expect(reports.map(r => r.kind)).toEqual(['session']);
});

it('sends only counts and selected categories, with no message, trace or instance name', async () => {
  await analytics.toggle();
  analytics.start();
  analytics.action(thread)?.('sent');
  analytics.action(thread)?.('sent');
  vi.advanceTimersByTime(1);
  recordCrash('private message', 'chunk.js:2', ['private']);
  expect(reports.find(r => r.kind === 'ui')).toEqual({
    kind: 'ui', count: 1, build: 31, model: 'gpt-6', provider: 'openai', agent: 'codex', access: 'plan', site: codeSite('chunk.js:2'),
  });
  expect(reports.find(r => r.kind === 'sent')?.count).toBe(2);
  expect(JSON.stringify(reports)).not.toMatch(/private|chunk|message/);
  expect(store.get('lumen.analytics.v1')).not.toContain('private');
  expect(codeSite('https://private/a.js:1')).toBe(0);
});

it('attributes a recovered engine panic to the prior build and selection once', async () => {
  await analytics.toggle();
  analytics.start();
  analytics.dispose();
  const crashes = [{ id: 'private', at: 11000, words: 'private', place: 'src/run.rs:42' }];
  build = 32;
  for (let i = 0; i < 2; i++) {
    vi.advanceTimersByTime(2000);
    const app = device(false, crashes);
    app.sel = '';
    await analytics.load();
    analytics.start();
    await vi.advanceTimersByTimeAsync(10000);
    analytics.dispose();
  }
  expect(reports.filter(r => r.kind === 'engine')).toEqual([expect.objectContaining({ build: 31, model: 'gpt-6', access: 'plan', site: codeSite('run.rs:42') })]);
});

it('keeps guests and paired computers out of a phone report', async () => {
  const app = device(true);
  await analytics.toggle();
  app.guest = true;
  analytics.start();
  expect(store.size).toBe(0);
  app.guest = false;
  vi.advanceTimersByTime(200);
  vi.stubGlobal('LumenAndroid', { crashNotes: () => JSON.stringify([{ id: 'android-anr-private', at: 10100, words: 'private' }]) });
  analytics.start();
  await vi.advanceTimersByTimeAsync(10000);
  expect(app.engine.call).not.toHaveBeenCalled();
  expect(reports.map(r => r.kind)).toEqual(['session', 'anr']);
});

it('maps only public categories and respects the provider metadata', () => {
  const source = { models: [{ id: 'anthropic/claude-sonnet-4-5-20250929', provider: 'OpenRouter' }] } as Agent;
  expect(context({ ...thread, agentId: 'opencode', model: source.models[0].id }, source)).toMatchObject({ provider: 'openrouter', model: 'claude-sonnet-4-5' });
  expect(context({ ...thread, agentId: 'acp:private', model: 'private/secret' })).toEqual({ provider: 'other', agent: 'other', model: 'other', access: 'plan' });
});

it('groups shell panics by the numeric site and rejects stale notes on a new opt-in', async () => {
  vi.mocked(invoke).mockResolvedValueOnce({ since: 5000, build: 31, panic: { at: 9000, site: 3979759717 } });
  await analytics.load();
  analytics.start();
  await vi.advanceTimersByTimeAsync(3000);
  expect(reports.filter(r => r.kind === 'shell')).toEqual([expect.objectContaining({ site: codeSite('run.rs:42') })]);
  await analytics.toggle();
  vi.mocked(invoke).mockResolvedValueOnce({ since: 13000, build: 31, panic: { at: 9000, site: 3979759717 } });
  await analytics.toggle();
  analytics.start();
  await vi.advanceTimersByTimeAsync(3000);
  expect(reports.filter(r => r.kind === 'shell')).toHaveLength(1);
});

it('fails closed if saving the choice fails', async () => {
  await analytics.load();
  vi.mocked(invoke).mockRejectedValueOnce(new Error('unavailable'));
  await analytics.toggle();
  analytics.start();
  expect(analytics.enabled).toBe(false);
  expect(analytics.error).toBeTruthy();
  expect(analytics.action(thread)).toBeUndefined();
  await vi.advanceTimersByTimeAsync(120000);
  expect(reports).toEqual([]);
});

it('reports public OpenCode models across providers and keeps private names and Daybreak state out', () => {
  for (const model of ['deepseek-v4.1-flash','glm-5.3-flash','kimi-k3','qwen4-max','mimo-v2.6-pro','minimax-m4']) {
    expect(context({ ...thread, agentId:'opencode', model:'opencode-go/' + model })).toMatchObject({ provider:'opencode-go', model });
  }
  expect(context({ ...thread, agentId:'opencode', model:'opencode/tidepool-alpha-free' }).model).toBe('tidepool-alpha-free');
  expect(context({ ...thread, agentId:'opencode', model:'opencode-go/private-name' }).model).toBe('other');
  expect(context({ ...thread, model:'daybreakBlue:gpt-6-luna' })).toEqual(context({ ...thread, model:'gpt-6-luna' }));
});
