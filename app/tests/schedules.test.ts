// Schedules (docs/SCHEDULES.md): a time in words, and the app's list kept from the engine's events (on the mock).
import { describe, expect, it } from 'vitest';
import { App } from '../src/lib/state/app.svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { cronWords, daysWords, runWords, whenWords } from '../src/lib/words-schedules';
import { EVENTS, check } from '../src/lib/protocol/schema';
import { SCHEDULE_EVENTS } from '../src/lib/protocol/schema-schedules';

describe('a schedule in words', () => {
  it('says the days and the time', () => {
    expect(whenWords({ kind: 'daily', time: '09:00', days: [1, 2, 3, 4, 5] })).toBe('Every weekday at 09:00');
    expect(whenWords({ kind: 'daily', time: '18:30' })).toBe('Every day at 18:30');
    expect(daysWords([0, 6])).toBe('On weekends');
    expect(daysWords([3])).toBe('Every Wednesday');
    expect(daysWords([5, 1, 3])).toBe('On Mon, Wed and Fri');
    expect(whenWords({ kind: 'hours', every: 1, from: 0 })).toBe('Every hour');
    expect(whenWords({ kind: 'hours', every: 6, from: 0 })).toBe('Every 6 hours');
  });
  it('reads the plain shapes of a cron line, and leaves the rest to the next times', () => {
    expect(cronWords('0 9 * * 1-5')).toBe('Every weekday at 09:00');
    expect(cronWords('30 9 * * MON-FRI')).toBe('Every weekday at 09:30');
    expect(cronWords('0 9,17 * * *')).toBe('Every day at 09:00 and 17:00');
    expect(cronWords('*/15 * * * *')).toBe('Every 15 minutes');
    expect(cronWords('* * * * *')).toBe('Every minute');
    expect(cronWords('*/10 9-17 * * 1-5')).toBe('Every 10 minutes from 09:00 to 17:59, on weekdays');
    expect(cronWords('0 * * * *')).toBe('Every hour on the hour');
    expect(cronWords('5 */1 * * 1-5')).toBe('Every hour at 5 minutes past, on weekdays');
    expect(cronWords('0 */6 * * *')).toBe('Every 6 hours on the hour');
    expect(cronWords('30 9 1 * *')).toBe('On the 1st of every month at 09:30');
    expect(cronWords('0 8 15 1,7 *')).toBe('On the 15th of January and July at 08:00');
    expect(cronWords('0 0 * * 0,7')).toBe('Every Sunday at 00:00');
    expect(cronWords('1,2,3 4 5 6 1')).toBeNull();
    expect(cronWords('0 9 * *')).toBeNull();
    expect(cronWords('61 9 * * *')).toBeNull();
    expect(whenWords({ kind: 'cron', line: '1,2,3 4 5 6 1' })).toBe('At the times of "1,2,3 4 5 6 1"');
  });
  it('says how a run ended', () => {
    const r = { id: 'sr', scheduleId: 'sc', dueAt: 0, at: 0 };
    expect(runWords({ ...r, state: 'skipped', why: 'overlap', count: 3 })).toBe('Skipped: the last run was still working, 3 times');
    expect(runWords({ ...r, state: 'skipped', why: 'dayCap' })).toBe('Skipped: enough runs today');
    expect(runWords({ ...r, state: 'missed' })).toBe('Missed: the computer was asleep or off');
    expect(runWords({ ...r, state: 'failed', why: 'cantStart' })).toBe('Could not start');
  });
});

/** The mock's events go out after its reply: a turn of the loop. */
const tick = () => new Promise((r) => setTimeout(r, 5));

describe('schedules in the app', () => {
  it('lists them at connect, counts the ones that need a look, and keeps the list from the events', async () => {
    const e = new MockEngine(world('demo'), { still: true, speed: 0 });
    const app = new App(e);
    const frames: { event: string; data: unknown }[] = [];
    e.listen((f) => frames.push(f));
    await app.connect();
    expect(app.has('schedules')).toBe(true);
    // The mock makes its data set's schedules when the place opens.
    expect(app.schedules.list).toEqual([]);
    await app.schedules.opened();
    expect(app.schedules.list?.map((s) => s.name)).toEqual(['Nightly build', 'Dependency check', 'Tidy merged branches']);
    expect(app.schedules.looks).toBe(1);
    const made = await e.call('schedule.create', { name: 'Hourly', agentId: 'claude', access: 'fullAccess', text: 'hello', when: { kind: 'hours', every: 1, from: Date.now() + 60_000 } });
    await tick();
    expect(app.schedules.list?.at(-1)?.id).toBe(made.schedule.id);
    expect(made.schedule.nextAt).toBeGreaterThan(Date.now());
    await e.call('schedule.pause', { paused: true });
    await tick();
    expect(app.schedules.paused).toBe(true);
    await e.call('schedule.remove', { id: made.schedule.id });
    await tick();
    expect(app.schedules.list?.some((s) => s.id === made.schedule.id)).toBe(false);
    await expect(e.call('schedule.next', { when: { kind: 'cron', line: '0 9 * *' } })).rejects.toThrow(/five fields/);
    for (const f of frames.filter((x) => x.event.startsWith('schedule'))) expect(check({ ...EVENTS, ...SCHEDULE_EVENTS }[f.event as 'schedule']!, f.data, true), f.event).toEqual([]);
    app.dispose();
  });
});
