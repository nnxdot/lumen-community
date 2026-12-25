// What the Schedules screens ask of the engine, each with what the person is told.
import type { App } from '../state/app.svelte';
import type * as P from '../protocol/types';
import { WS } from '../words-schedules';

export async function pause(app: App, id: string | undefined, paused: boolean) {
  try {
    await app.engine.call('schedule.pause', { ...(id ? { id } : {}), paused });
  } catch (e) {
    app.fail(e);
  }
}

export async function runNow(app: App, s: P.Schedule) {
  try {
    await app.engine.call('schedule.runNow', { id: s.id });
    app.say(WS.startedNow(s.name));
  } catch (e) {
    app.fail(e);
  }
}

export async function remove(app: App, s: P.Schedule) {
  try {
    await app.engine.call('schedule.remove', { id: s.id });
    if (app.schedules.sel === s.id) app.schedules.sel = null;
    app.say(WS.removed(s.name));
  } catch (e) {
    app.fail(e);
  }
}

/** Makes or changes a schedule; the engine's words when it refuses. */
export async function save(app: App, id: string | undefined, p: P.ScheduleParams): Promise<string | null> {
  try {
    if (id) {
      const { by: _by, ...rest } = p;
      void _by;
      await app.engine.call('schedule.update', { id, ...rest, projectId: p.projectId ?? '', model: p.model ?? '', effort: p.effort ?? '' });
    } else {
      const r = await app.engine.call('schedule.create', p);
      app.schedules.sel = r.schedule.id;
      app.say(WS.made(r.schedule.name));
    }
    return null;
  } catch (e) {
    return e instanceof Error ? e.message : String(e);
  }
}

/** A run's thread: on a phone its page over Schedules; elsewhere the Threads list with it open. */
export function openRun(app: App, threadId: string) {
  if (!app.shells.has(threadId)) return;
  if (app.phone) return app.pushPage(threadId, 'thread');
  app.setInboxScope('All');
  app.select(threadId, 'thread');
}

/** Tells the engine the person has looked at a schedule that needed a look. */
export function seen(app: App, s: P.Schedule | undefined) {
  if (s?.look) void app.engine.call('schedule.update', { id: s.id, seen: true }).catch(() => {});
}
