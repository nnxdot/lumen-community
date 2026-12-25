// Round 26, lane projects (docs/PROJECTS.md): a thread with no project made a project, and a project moved to another
// computer, in the MockEngine. Loaded the first time one of these methods is called. Nothing here touches a disk or a
// network: the move's pieces are counted on a timer, as the engine's job would tell them.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import { uid, type MockThread, type World } from './world';

interface Inside {
  w: World;
  threads: Map<string, MockThread>;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  opts: { client?: boolean };
}

/** The mock's move jobs carry this prefix, so `project.jobStop` for one comes here. */
export const MOVE_JOB = 'pjmv';

const COLORS = ['#2f9e8f', '#c2410c', '#7c3aed', '#2563eb', '#b45309', '#be185d', '#4d7c0f', '#0e7490'];
const FOLDER_BAD = /[\\/:*?"<>|]/;
const timers = new Map<string, ReturnType<typeof setTimeout>>();
const jobs = new Map<string, P.ProjectJob>();

const MB = 1024 * 1024;
const words = (n: number) => (n < MB ? `${Math.max(1, Math.ceil(n / 1024))} KB` : n < 1024 * MB ? `${Math.round(n / MB)} MB` : `${(n / 1024 / MB).toFixed(1)} GB`);

function homeOf(m: Inside, machineId: string) {
  const os = m.w.machines.find((x) => x.id === machineId)?.os;
  if (os === 'linux') return '/home/dev/Projects';
  if (os === 'windows') return 'C:\\Users\\dev\\Developer';
  return m.w.projects.find((x) => x.machineId === machineId)?.path.replace(/[\\/][^\\/]+$/, '') || '/Users/dev/Developer';
}
const nameOf = (m: Inside, id: string) => m.w.machines.find((x) => x.id === id)?.name ?? 'that computer';
const working = (t: MockThread) => t.shell.run === 'working' || t.shell.run === 'waiting';

function plan(m: Inside, pr: P.Project, to?: string): P.ProjectMovePlan {
  const here = nameOf(m, pr.machineId);
  const mine = m.w.threads.filter((t) => t.shell.projectId === pr.id && !t.shell.sideOf);
  const blocked: string[] = [];
  if (pr.moved) blocked.push(`It was moved to ${pr.moved.machineName} already.`);
  if (mine.some(working)) blocked.push('A thread of it is working. Move it once it has finished.');
  const there = to ? m.w.machines.find((x) => x.id === to) : undefined;
  if (to && !there) blocked.push('That computer is not one of yours.');
  else if (there && !there.online) blocked.push(`${there.name} can’t be reached now. Nothing was sent to it; try again when it is back.`);
  const big = /lumen|huge/i.test(pr.name);
  const size = big ? 46 * MB + 318 * 1024 : 3 * MB + 120 * 1024;
  const git: P.MoveGit | undefined = pr.isGit
    ? { branch: pr.branch ?? 'main', head: '9f3c2a1b7d4e5f60718293a4b5c6d7e8f9012345', changed: big ? 3 : 1, untracked: big ? 2 : 0, stashes: big ? 1 : 0, branches: big ? 4 : 1, ...(big ? { unpushed: ['feature/tide', 'spike/offline-sheet'] } : {}) }
    : undefined;
  const stays = [
    ...(git ? [`Files git ignores, like node_modules and .env, stay on ${here}.`, ...(git.changed ? ['Anything staged arrives as a changed file, not staged.'] : []), 'Git’s hooks and its settings other than remotes and upstreams stay.'] : []),
    `Your agents’ own sessions stay on ${here}. Its threads go on there as new sessions, told what was said.`,
    `Its icon and its Always Allowed answers stay on ${here}. Its scripts move.`,
    `The folder on ${here} is kept as it is. Nothing here is deleted.`,
  ];
  return { size, files: git ? git.changed + git.untracked : 14, ...(git ? { git } : {}), threads: mine.length, stays, ...(blocked.length ? { blocked } : {}) };
}

function emitJob(m: Inside, j: P.ProjectJob) {
  m.emit('project.job', { job: { ...j, output: [...(j.output ?? [])] } });
}

function run(m: Inside, j: P.ProjectJob, pr: P.Project, to: string, size: number) {
  const there = nameOf(m, to);
  const fails = /broken/i.test(pr.name);
  let sent = 0;
  const step = () => {
    if (j.state !== 'working') return;
    const out = j.output ?? [];
    if (sent < size) {
      sent = Math.min(size, sent + Math.max(256 * 1024, Math.round(size / 6)));
      const line = `Sending to ${there}: ${words(sent)} of ${words(size)}.`;
      if (out.at(-1)?.startsWith('Sending to')) out[out.length - 1] = line;
      else out.push(line);
      j.output = out;
      emitJob(m, j);
      timers.set(j.id, setTimeout(step, 450));
      return;
    }
    if (!out.at(-1)?.includes('is unpacking')) {
      out.push(`${there} is unpacking and checking it.`);
      emitJob(m, j);
      timers.set(j.id, setTimeout(step, 700));
      return;
    }
    timers.delete(j.id);
    if (fails) {
      Object.assign(j, { state: 'failed', endedAt: Date.now(), words: `${pr.name}'s checked out commit is not the same on ${there}. The project here is as it was.` });
      return emitJob(m, j);
    }
    const path = `${homeOf(m, to).replace(/[\\/]+$/, '')}${m.w.machines.find((x) => x.id === to)?.os === 'windows' ? '\\' : '/'}${pr.path.split(/[\\/]/).pop()}`;
    const made: P.Project = { ...pr, id: uid('p'), machineId: to, path, order: Math.max(0, ...m.w.projects.map((x) => x.order)) + 1 };
    delete made.moved;
    m.w.projects.push(made);
    m.emit('project', { project: made });
    for (const t of m.w.threads.filter((x) => x.shell.projectId === pr.id && !x.shell.sideOf)) {
      const copy: MockThread = { ...t, shell: { ...t.shell, id: uid('t'), projectId: made.id, machineId: to, run: 'idle', unread: false, done: true }, entries: [...t.entries], pending: [], queue: [], files: [], allowed: new Set() };
      m.w.threads.push(copy);
      m.threads.set(copy.shell.id, copy);
      m.emit('shell', { thread: copy.shell });
    }
    pr.moved = { machineId: to, machineName: there, projectId: made.id, path, at: Date.now() };
    m.emit('project', { project: pr });
    out[out.length - 1] = `${there} checked it: every branch, the same commit, the same changed files.`;
    Object.assign(j, { state: 'done', endedAt: Date.now(), path, projectId: made.id, output: out });
    emitJob(m, j);
  };
  timers.set(j.id, setTimeout(step, 500));
}

export function handle(m: Inside, method: P.Method, p: Record<string, unknown>): unknown {
  switch (method) {
    case 'project.fromThread': {
      const t = m.threads.get(String(p.threadId));
      if (!t) throw new EngineError('not-found', 'no such thread');
      if (t.shell.projectId) throw new EngineError('conflict', 'The thread is in a project already.');
      if (working(t)) throw new EngineError('conflict', 'Its agent is working. Make it a project once it has finished.');
      const name = String(p.name ?? '').trim();
      if (!name || name === '.' || name === '..' || FOLDER_BAD.test(name) || name.endsWith('.')) throw new EngineError('bad-request', 'A folder’s name is one part, with no slash and none of : * ? " < > |');
      const machineId = t.shell.machineId;
      const sep = m.w.machines.find((x) => x.id === machineId)?.os === 'windows' ? '\\' : '/';
      const path = `${homeOf(m, machineId).replace(/[\\/]+$/, '')}${sep}${name}`;
      if (m.w.projects.some((x) => x.path === path) || /^(lumen|src)$/i.test(name)) throw new EngineError('conflict', `There is already a ${name} there.`);
      const project: P.Project = { id: uid('p'), name, path, machineId, color: COLORS[m.w.projects.length % COLORS.length], order: Math.max(0, ...m.w.projects.map((x) => x.order)) + 1, isGit: false, working: 0 };
      m.w.projects.push(project);
      m.emit('project', { project });
      t.shell = { ...t.shell, projectId: project.id };
      m.emit('shell', { thread: t.shell });
      return { project };
    }
    case 'project.movePlan': {
      const pr = m.w.projects.find((x) => x.id === p.id);
      if (!pr) throw new EngineError('not-found', 'no such project');
      return plan(m, pr, typeof p.to === 'string' ? p.to : undefined);
    }
    case 'project.move': {
      const pr = m.w.projects.find((x) => x.id === p.id);
      if (!pr) throw new EngineError('not-found', 'no such project');
      const to = String(p.to ?? '');
      const pl = plan(m, pr, to);
      if (pl.blocked?.length) throw new EngineError('conflict', pl.blocked[0]);
      const j: P.ProjectJob = { id: uid(MOVE_JOB), kind: 'move', machineId: pr.machineId, source: pr.path, path: nameOf(m, to), state: 'working', startedAt: Date.now(), output: [`Packed ${pr.name}: ${words(pl.size)}.`] };
      jobs.set(j.id, j);
      emitJob(m, j);
      run(m, j, pr, to, pl.size);
      return { job: { ...j } };
    }
    case 'project.jobStop': {
      const j = jobs.get(String(p.id));
      if (!j) throw new EngineError('not-found', 'no such job');
      if (j.state === 'working') {
        clearTimeout(timers.get(j.id));
        Object.assign(j, { state: 'stopped', endedAt: Date.now(), words: 'You stopped it. Nothing changed on either computer.' });
        emitJob(m, j);
      }
      return {};
    }
    case 'project.receive':
      throw new EngineError('unauthorized', 'Only another computer of hers sends a project here.');
  }
  throw new EngineError('bad-request', method);
}
