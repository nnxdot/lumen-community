import { describe, expect, it } from 'vitest';
import { displayTime, minuteAt, packages, type Snapshot } from '../src/lib/fleet/model';

describe('Machines', () => {
  it('round trips host-local windows and distinguishes midnight from idle', () => {
    for (const time of ['00:00', '01:03', '23:59']) expect(displayTime(minuteAt(time))).toBe(time);
    expect(displayTime(null)).toBe('When idle');
    for (const invalid of ['24:00', '03:60', '', '1:2']) expect(() => minuteAt(invalid)).toThrow();
  });
  it('omits queued, incompatible or in-progress updates and identifies the restart', () => {
    const s = {
      service: false,
      queue: { jobs: [], message: '' },
      update: { phase: 'idle', carrier: 'engine', build: 7, offer: { build: 8 } },
      agents: [{ name: 'fake', id: 'fake', available: true, latest: '2.0' }],
    } as unknown as Snapshot;
    expect(packages(s).map((x) => x.key)).toEqual(['lumen', 'fake']);
    expect(packages(s)[0].info).toContain('Manual restart');
    s.queue.jobs.push({ key: 'fake', version: '2.0', minute: null });
    s.update.phase = 'installing';
    expect(packages(s)).toEqual([]);
    s.update.phase = 'idle';
    s.update.error = 'Unavailable';
    expect(packages(s)).toEqual([]);
  });
});
