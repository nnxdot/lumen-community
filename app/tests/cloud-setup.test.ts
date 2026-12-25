// A cloud server's setting up on its card (docs/CLOUD.md, "Seeing it set itself up"): the chip's word, the tip, when
// Try again and Delete the server are offered, and what Copy gives. The checks the engine's replies go through take the
// new fields.
import { describe, expect, it } from 'vitest';
import type { CloudServer, CloudStep } from '../src/lib/protocol/types';
import { asText, chipWord, offersRetry, settingUp, tipOf, wrong } from '../src/lib/cloud/setup-view';
import { CLOUD_METHODS, CLOUD_EVENTS } from '../src/lib/protocol/schema-cloud';
import ev from '../../fixtures/protocol/event.cloud.setup.json';

/** The errors a strict check finds (an unknown word is an error, as in the tests), none for a value it takes. */
const errs = (chk: (v: unknown, p: string, c: { errors: string[]; strict: boolean }) => void, v: unknown) => {
  const c = { errors: [] as string[], strict: true };
  chk(v, '$', c);
  return c.errors;
};

const T = 1_795_000_000_000;
const steps = (upTo: number, state: CloudStep['state'] = 'working'): CloudStep[] =>
  (['downloaded', 'checked', 'installed', 'started', 'joined', 'ready'] as const).map((id, i) => ({
    id,
    state: i < upTo ? 'done' : i === upTo ? state : 'waiting',
    limitSecs: 120,
    ...(i <= upTo ? { startedAt: T + i * 30_000 } : {}),
    ...(i < upTo ? { endedAt: T + (i + 1) * 30_000 } : {}),
  }));
const srv = (o: Partial<CloudServer>): CloudServer => ({
  id: 'c_1',
  provider: 'digitalocean',
  name: 'lumen-d7vpyt',
  size: { id: 's-2vcpu-4gb', cpus: 2, memoryGb: 4, diskGb: 80, monthly: { amount: 24, currency: 'USD' } },
  place: { id: 'blr1', name: 'Bangalore 1' },
  askedAt: T,
  stage: 'setting-up',
  ...o,
});

describe('a server setting itself up', () => {
  it('says the step on its way, how long it has taken and its last line', () => {
    const x = srv({ setup: { steps: steps(2), log: ['a', "Lumen's engine is at /home/lumen"] } });
    expect(chipWord(x)).toBe('Installing…');
    expect(tipOf(x, T + 60_000 + 80_000)).toBe('Installing… · 1 min 20 s · "Lumen\'s engine is at /home/lumen"');
    expect(settingUp(x) && !wrong(x) && !offersRetry(x)).toBe(true);
  });
  it('offers Try again and Delete once a step is late or failed, never for one that joined', () => {
    const late = srv({ setup: { steps: steps(4, 'late') }, problem: 'It has been trying to join your devices for 10 minutes.' });
    expect(chipWord(late)).toBe('Joining is late');
    expect(offersRetry(late)).toBe(true);
    const failed = srv({ stage: 'failed', setup: { steps: steps(1, 'failed') } });
    expect(chipWord(failed)).toBe('Failed the check');
    expect(offersRetry(failed)).toBe(true);
    const joined = srv({ stage: 'joined', member: 's_1', setup: { steps: steps(5, 'late') } });
    expect(offersRetry(joined)).toBe(false);
    expect(offersRetry({ ...late, busy: 'delete' })).toBe(false);
  });
  it('a first step late with nothing ever heard says so, not "Downloading" (R18-CLOUD)', () => {
    const silent = srv({ setup: { steps: steps(0, 'late') } });
    expect(chipWord(silent)).toBe('Never heard from');
    expect(tipOf(silent, T + 9 * 60_000)).toMatch(/^Never heard from · /);
    expect(offersRetry(silent)).toBe(true);
    const heard = srv({ setup: { steps: steps(0, 'late'), heardAt: T + 60_000 } });
    expect(chipWord(heard)).toBe('Downloading is late');
  });
  it('a server made before has no steps: the stage alone', () => {
    const x = srv({});
    expect(chipWord(x)).toBeUndefined();
    expect(tipOf(x, T)).toBeUndefined();
    expect(offersRetry(srv({ stage: 'failed' }))).toBe(true);
  });
  it('Copy gives every step, the problem and the log', () => {
    const x = srv({ setup: { steps: steps(4, 'late'), log: ['line one', 'line two'], script: 1, engineBuild: 1 }, problem: 'Late.' });
    const t = asText(x, T + 600_000);
    expect(t).toContain('Downloaded: Done (30 s)');
    expect(t).toContain('Joined your devices: Late');
    expect(t).toContain('set-up script 1 · engine build 1');
    expect(t.endsWith('line one\nline two')).toBe(true);
  });
  it("the engine's event with steps, and cloud.retry, pass the checks", () => {
    expect(errs(CLOUD_EVENTS.cloud as never, ev.data)).toEqual([]);
    expect(errs(CLOUD_METHODS['cloud.retry']!.params as never, { id: 'c_1' })).toEqual([]);
    const bad = JSON.parse(JSON.stringify(ev.data));
    bad.cloud.servers[0].setup.steps[0].state = 'sleeping';
    expect(errs(CLOUD_EVENTS.cloud as never, bad).length).toBeGreaterThan(0);
  });
});
