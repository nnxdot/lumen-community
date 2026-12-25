// A project's own parts in the MockEngine (docs/PROJECTS.md): where new projects go, a clone whose "git" prints its
// progress as git does and can be stopped, a folder made, her scripts, the repository's suggestion, the Run key's
// terminal (by mock/term.ts), and the Always Allowed list. Loaded the first time one of these methods is called.
// Nothing here touches a disk or a network.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import { uid, type MockThread, type World } from './world';

interface Inside {
  w: World;
  threads: Map<string, MockThread>;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  opts: { client?: boolean };
}

const COLORS = ['#2f9e8f', '#c2410c', '#7c3aed', '#2563eb', '#b45309', '#be185d', '#4d7c0f', '#0e7490'];
const st = {
  home: undefined as string | undefined,
  homeSet: false,
  jobs: [] as P.ProjectJob[],
  timers: new Map<string, ReturnType<typeof setTimeout>>(),
  grants: new Map<string, P.ProjectGrant[]>(),
};

/** The checkers' worlds: `?home=unset` has where new projects go not chosen yet. */
const unset = () => {
  try {
    return new URLSearchParams(globalThis.location?.search ?? '').get('home') === 'unset';
  } catch {
    return false;
  }
};
function home(m: Inside) {
  if (!st.homeSet) {
    st.homeSet = true;
    if (unset()) return undefined;
    st.home = m.w.projects[0]?.path.replace(/[\\/][^\\/]+$/, '') || '/Users/dev/Developer';
  }
  return st.home;
}

function grants(m: Inside, id: string): P.ProjectGrant[] {
  if (!st.grants.has(id)) {
    const p = m.w.projects.find((x) => x.id === id);
    st.grants.set(
      id,
      p && p.id === m.w.projects[0]?.id
        ? [
            { tool: 'run', key: 'npm test' },
            { tool: 'run', key: 'npm run check -- --watch=false' },
            { tool: 'edit', key: `${p.path}/src/lib/state/app.svelte.ts` },
            { tool: 'fetch', key: 'https://registry.npmjs.org/svelte' },
          ]
        : [],
    );
  }
  return st.grants.get(id) ?? [];
}

const FOLDER_BAD = /[\\/:*?"<>|]/;
function folderName(n: string) {
  const v = n.trim();
  if (!v || v === '.' || v === '..' || FOLDER_BAD.test(v) || v.endsWith('.')) throw new EngineError('bad-request', 'A folder’s name is one part, with no slash and none of : * ? " < > |');
  return v;
}
function readSource(s: string, here: boolean) {
  const v = s.trim();
  if (/^(https|ssh):\/\/[A-Za-z0-9][\w.@:/~+%-]*$/.test(v) || /^git@[A-Za-z0-9.-]+:[\w.~/+-]+$/.test(v)) return v;
  if (/^[A-Za-z0-9-]+\/[\w.-]+$/.test(v)) return `https://github.com/${v.replace(/\.git$/, '')}.git`;
  if ((v.startsWith('/') || v.startsWith('file://')) && here) return v;
  if (v.startsWith('/') || v.startsWith('file://')) throw new EngineError('bad-request', 'Only the computer’s own app can clone from a folder on it.');
  throw new EngineError('bad-request', 'That isn’t a repository’s address: https://, ssh://, git@ or owner/name.');
}

function addProject(m: Inside, path: string, isGit: boolean, machineId: string) {
  if (m.w.projects.some((x) => x.path === path)) throw new EngineError('conflict', 'the folder is already a project');
  const project: P.Project = {
    id: uid('p'),
    name: path.split(/[\\/]/).pop() || path,
    path,
    machineId,
    color: COLORS[m.w.projects.length % COLORS.length],
    order: Math.max(0, ...m.w.projects.map((x) => x.order)) + 1,
    isGit,
    ...(isGit ? { branch: 'main' } : {}),
    working: 0,
  };
  m.w.projects.push(project);
  m.emit('project', { project });
  return project;
}

/** A server nobody is at (the demo's Linux computers) has no app to choose it: its suggested folder stands. */
function homeOn(m: Inside, machineId: string | undefined) {
  const os = m.w.machines.find((x) => x.id === machineId)?.os;
  return machineId && os === 'linux' ? '/home/dev/Projects' : home(m);
}
function parentOf(m: Inside, parent: unknown, machineId: string | undefined) {
  if (typeof parent === 'string' && parent.trim()) {
    if (m.opts.client || machineId) throw new EngineError('unauthorized', 'A new project from another device goes where new projects go on that computer.');
    return parent.trim().replace(/[\\/]+$/, '');
  }
  const h = homeOn(m, machineId);
  if (!h) {
    const name = m.w.machines.find((x) => x.id === (machineId ?? m.w.machineId))?.name ?? 'this computer';
    throw new EngineError('unavailable', `Choose where new projects go on ${name} first, in its own Lumen: Settings, Projects.`);
  }
  return h;
}

/** Git's own words as it clones, a line a step; a progress line replaces itself. */
function cloneRun(m: Inside, job: P.ProjectJob, fails: boolean) {
  const lines = [`Cloning into '${job.path}'...`];
  const steps: (() => void)[] = [];
  if (fails) {
    steps.push(() => lines.push(`remote: Repository not found.`, `fatal: repository '${job.source}/' not found`));
  } else {
    steps.push(() => lines.push('remote: Enumerating objects: 4182, done.'));
    steps.push(() => lines.push('remote: Counting objects: 100% (912/912), done.'));
    for (const pc of [8, 23, 47, 71, 94]) steps.push(() => (lines[lines.length - 1].startsWith('Receiving') ? (lines[lines.length - 1] = `Receiving objects:  ${pc}% (${Math.round(41.82 * pc)}/4182), ${(pc * 0.31).toFixed(2)} MiB | 6.20 MiB/s`) : lines.push(`Receiving objects:  ${pc}% (${Math.round(41.82 * pc)}/4182)`)));
    steps.push(() => (lines[lines.length - 1] = 'Receiving objects: 100% (4182/4182), 31.40 MiB | 6.20 MiB/s, done.'));
    steps.push(() => lines.push('Resolving deltas: 100% (2210/2210), done.'));
  }
  let i = 0;
  const step = () => {
    const j = st.jobs.find((x) => x.id === job.id);
    if (!j || j.state !== 'working') return;
    if (i < steps.length) {
      steps[i++]();
      Object.assign(j, { output: [...lines] });
      m.emit('project.job', { job: { ...j } });
      st.timers.set(j.id, setTimeout(step, 420));
      return;
    }
    st.timers.delete(j.id);
    if (fails) Object.assign(j, { state: 'failed', endedAt: Date.now(), words: "Git couldn't clone it (it ended with code 128)." });
    else {
      const p = addProject(m, j.path, true, j.machineId);
      Object.assign(j, { state: 'done', endedAt: Date.now(), projectId: p.id });
    }
    m.emit('project.job', { job: { ...j } });
  };
  st.timers.set(job.id, setTimeout(step, 300));
}

export function handle(m: Inside, method: P.Method, p: Record<string, unknown>): unknown {
  const machineId = typeof p.machineId === 'string' && p.machineId !== m.w.machineId ? p.machineId : undefined;
  const there = machineId ? m.w.machines.find((x) => x.id === machineId) : undefined;
  if (there && !there.online) throw new EngineError('unavailable', `${there.name} can’t be reached now.`);
  switch (method) {
    case 'project.home':
      return { ...(homeOn(m, machineId) ? { folder: homeOn(m, machineId) } : {}), suggested: '/Users/dev/Developer' };
    case 'project.homeSet': {
      if (m.opts.client || machineId) throw new EngineError('unauthorized', 'Where new projects go is chosen at the computer itself, in its own Lumen.');
      const f = String(p.folder ?? '').trim();
      if (!f.startsWith('/') && !/^[A-Za-z]:\\/.test(f)) throw new EngineError('bad-request', 'the folder must be a whole path');
      st.home = f.replace(/[\\/]+$/, '');
      st.homeSet = true;
      return { folder: st.home, suggested: '/Users/dev/Developer' };
    }
    case 'project.make': {
      const name = folderName(String(p.name ?? ''));
      const path = `${parentOf(m, p.parent, machineId)}/${name}`;
      if (m.w.projects.some((x) => x.path === path) || /^(lumen|src)$/i.test(name)) throw new EngineError('conflict', `there is already a ${name} there`);
      return { project: addProject(m, path, false, machineId ?? m.w.machineId) };
    }
    case 'project.clone': {
      const source = readSource(String(p.source ?? ''), !m.opts.client && !machineId);
      const typed = String(p.source).trim();
      const last = (typed.replace(/[\\/]+$/, '').split(/[\\/:]/).pop() ?? 'project').replace(/\.git$/, '');
      const name = folderName(typeof p.name === 'string' && p.name.trim() ? p.name : last);
      const path = `${parentOf(m, p.parent, machineId)}/${name}`;
      if (m.w.projects.some((x) => x.path === path)) throw new EngineError('conflict', `there is already a ${name} there`);
      if (st.jobs.filter((j) => j.state === 'working').length >= 3) throw new EngineError('conflict', 'at most 3 clones run at once');
      const job: P.ProjectJob = { id: uid('pj'), kind: 'clone', machineId: machineId ?? m.w.machineId, source: typed, path, state: 'working', startedAt: Date.now() };
      st.jobs.push(job);
      m.emit('project.job', { job: { ...job } });
      cloneRun(m, job, /nope|missing/.test(source));
      return { job: { ...job } };
    }
    case 'project.jobs':
      return { jobs: st.jobs.map((j) => ({ ...j })) };
    case 'project.jobStop': {
      const j = st.jobs.find((x) => x.id === p.id);
      if (!j) throw new EngineError('not-found', 'no such job');
      if (j.state === 'working') {
        clearTimeout(st.timers.get(j.id));
        Object.assign(j, { state: 'stopped', endedAt: Date.now(), words: 'You stopped it.' });
        m.emit('project.job', { job: { ...j } });
      }
      return {};
    }
    case 'project.scripts': {
      const pr = m.w.projects.find((x) => x.id === p.id);
      if (!pr) throw new EngineError('not-found', 'no such project');
      const list = (p.scripts as P.ProjectScript[]) ?? [];
      const names = new Set<string>();
      for (const s of list) {
        if (!s.name.trim() || s.name.length > 40) throw new EngineError('bad-request', 'a script’s name is one line of at most 40 characters');
        if (!s.command.trim()) throw new EngineError('bad-request', 'a script’s command is 1 to 4000 characters');
        if (names.has(s.name.trim().toLowerCase())) throw new EngineError('bad-request', `two scripts are called ${s.name.trim()}`);
        names.add(s.name.trim().toLowerCase());
      }
      if (list.filter((s) => s.setup).length > 1) throw new EngineError('bad-request', 'a project has one setup script');
      const scripts = list.map((s) => ({ name: s.name.trim(), command: s.command.trim(), ...(s.setup ? { setup: true } : {}) }));
      if (scripts.length) pr.scripts = scripts;
      else delete pr.scripts;
      m.emit('project', { project: pr });
      return { project: pr };
    }
    case 'project.suggested': {
      const pr = m.w.projects.find((x) => x.id === p.id);
      if (!pr) throw new EngineError('not-found', 'no such project');
      return pr.id === m.w.projects[0]?.id ? { scripts: [{ name: 'Setup', command: 'pnpm install --frozen-lockfile', setup: true }, { name: 'Run', command: 'pnpm dev --port $PORT' }] } : { scripts: [] };
    }
    case 'project.grants': {
      if (!m.w.projects.some((x) => x.id === p.id)) throw new EngineError('not-found', 'no such project');
      return { grants: [...grants(m, String(p.id))].sort((a, b) => a.tool.localeCompare(b.tool) || a.key.localeCompare(b.key)) };
    }
    case 'project.grantRemove': {
      const list = grants(m, String(p.id));
      const i = list.findIndex((g) => g.tool === p.tool && g.key === p.key);
      if (i < 0) throw new EngineError('not-found', 'no such answer');
      list.splice(i, 1);
      return {};
    }
  }
  throw new EngineError('bad-request', method);
}
