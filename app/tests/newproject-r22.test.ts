// Round 22 (lane newproject, docs/reports/R22-NEWPROJECT.md): New project… from New thread's project menu. The
// project made is chosen for the thread being written with her words, files, agent and access kept; cancelled, New
// thread is as it was; the item is offered where the engine can make a project, also with no project yet.
import { describe, expect, it, vi } from 'vitest';
import { flushSync } from 'svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import { canMakeProject, madeForNew, newProjectFromNew } from '../src/lib/newthread/new-project';
import { pj } from '../src/lib/projects/open.svelte';
import { newThreadMachine } from '../src/lib/state/machine-agents.svelte';

// The sheet itself loads in a browser only (its stylesheet goes in the page); here only what opens it is checked.
vi.mock('../src/lib/state/lazy.svelte', () => ({ ProjectsSheets: { get: async () => undefined } }));

const until = async (f: () => boolean, ms = 3000) => {
  const t0 = Date.now();
  while (!f()) {
    if (Date.now() - t0 > ms) throw new Error('timed out');
    if (vi.isFakeTimers()) await vi.advanceTimersByTimeAsync(25);
    else await new Promise((r) => setTimeout(r, 2));
  }
};
async function app(data: Parameters<typeof world>[0] = 'demo', opts: Record<string, unknown> = {}) {
  const a = new App(new MockEngine(world(data), { still: true, speed: 0, ...opts }));
  await a.connect();
  flushSync();
  return a;
}
/** New thread with words, a file and a chosen agent and access, as she would leave it before New project…. */
function draft(a: App) {
  a.startNew();
  const agent = a.agents.find((x) => x.installed && !x.problem && !x.bot)!.id;
  a.newThread = { ...a.newThread!, agentId: agent, access: 'plan', text: 'Set up the landing page.', attachments: ['att-1'] };
  return { ...a.newThread! };
}

describe('New project… from New thread', () => {
  it('pins a default independently of the draft and safely falls back when unavailable', async () => {
    const a = await app();
    const first = a.projects[0].id;
    const pinned = a.projects[1].id;
    try {
      a.setDefaultProject(pinned);
      a.startNew();
      expect(a.newThread?.projectId).toBe(pinned);
      a.pickProject(first);
      expect(a.newThread?.projectId).toBe(first);
      a.startNew();
      expect(a.newThread?.projectId).toBe(pinned);
      a.setDefaultProject('missing');
      a.startNew();
      expect(a.newThread?.projectId).toBe(first);
    } finally {
      a.setDefaultProject('');
      a.dispose();
    }
  });
  it('is offered where the engine can make a project, also with no project yet', async () => {
    const a = await app('fresh');
    expect(a.projects.length).toBe(0);
    expect(canMakeProject(a)).toBe(true);
    a.dispose();
  });

  it('opens Add a project on New thread\'s computer, marked for New thread', async () => {
    const a = await app();
    draft(a);
    newProjectFromNew(a);
    expect(pj.open).toEqual({ kind: 'new', machineId: newThreadMachine(a), forNew: true });
    pj.open = null;
    a.dispose();
  });

  it('made: the new project is chosen, the words, files, agent and access kept, New thread still open', async () => {
    const a = await app();
    const before = draft(a);
    expect(a.newOpen).toBe(true);
    const r = await a.engine.call('project.make', { name: 'landing' });
    await until(() => !!a.project(r.project.id));
    madeForNew(a, r.project.id);
    const n = a.newThread!;
    expect(n.projectId).toBe(r.project.id);
    expect(n.text).toBe(before.text);
    expect(n.attachments).toEqual(before.attachments);
    expect(n.agentId).toBe(before.agentId);
    expect(n.access).toBe(before.access);
    expect(a.newOpen).toBe(true);
    a.dispose();
  });

  it('made from an app with no project yet: chosen, and the draft kept', async () => {
    const a = await app('fresh');
    const before = draft(a);
    expect(before.projectId).toBeUndefined();
    const r = await a.engine.call('project.make', { name: 'first' });
    await until(() => !!a.project(r.project.id));
    madeForNew(a, r.project.id);
    expect(a.newThread?.projectId).toBe(r.project.id);
    expect(a.newThread?.text).toBe(before.text);
    a.dispose();
  });

  it('a clone, once finished: chosen, git and all, the draft kept', async ({ onTestFinished }) => {
    const a = await app();
    const before = draft(a);
    vi.useFakeTimers();
    onTestFinished(() => { vi.useRealTimers(); });
    const r = await a.engine.call('project.clone', { source: 'https://github.com/sam/landing.git' });
    let projectId: string | undefined;
    const off = a.engine.listen((f) => {
      if (f.event === 'project.job' && f.data.job.id === r.job.id && f.data.job.state === 'done') projectId = f.data.job.projectId;
    });
    await until(() => !!projectId && !!a.project(projectId), 8000);
    off();
    madeForNew(a, projectId);
    expect(a.newThread?.projectId).toBe(projectId);
    expect(a.project(projectId)?.isGit).toBe(true);
    expect(a.newThread?.text).toBe(before.text);
    expect(a.newThread?.agentId).toBe(before.agentId);
    a.dispose();
  });

  it('on a phone, New thread\'s page shows again with the project chosen (round 25: a page, no longer a sheet)', async () => {
    const a = await app();
    a.setLayout('phone');
    const before = draft(a);
    expect(a.newOpen).toBe(true);
    const r = await a.engine.call('project.make', { name: 'phone-made' });
    await until(() => !!a.project(r.project.id));
    a.newOpen = false;
    madeForNew(a, r.project.id);
    expect(a.newOpen).toBe(true);
    expect(a.sheet).toBe(null);
    expect(a.newThread?.projectId).toBe(r.project.id);
    expect(a.newThread?.text).toBe(before.text);
    a.dispose();
  });

  it('cancelled: New thread is exactly as it was', async () => {
    const a = await app();
    const before = draft(a);
    newProjectFromNew(a);
    pj.open = null; // the sheet's Cancel, its scrim, Esc or Back
    madeForNew(a, undefined); // a failed clone or make hands nothing back
    expect(a.newThread).toEqual(before);
    expect(a.newOpen).toBe(true);
    a.dispose();
  });

  it('with no thread being written, a project made elsewhere changes nothing', async () => {
    const a = await app();
    expect(a.newThread).toBeNull();
    madeForNew(a, a.projects[0]?.id);
    expect(a.newThread).toBeNull();
    expect(a.newOpen).toBe(false);
    a.dispose();
  });
});
