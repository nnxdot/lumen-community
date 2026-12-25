// A project's own parts (docs/PROJECTS.md): the runtime checks of their methods, event and objects. Not in the first
// script: the tests merge them over schema.ts's METHODS, EVENTS and OBJECTS.
import type * as P from './types';
import { arr, id, int, lit, num, obj, opt, str, bool, type Check } from './schema';
import { Project, Terminal } from './schema';

const time = num;
const empty = obj({});
const machine = { machineId: opt(id) };
export const ProjectScript = obj({ name: str, command: str, setup: opt(bool) });
export const ProjectsHome = obj({ folder: opt(str), suggested: str });
export const ProjectJob = obj({
  id,
  kind: lit('clone', 'move'),
  machineId: id,
  source: str,
  path: str,
  state: lit('working', 'done', 'failed', 'stopped'),
  startedAt: time,
  endedAt: opt(time),
  output: opt(arr(str)),
  projectId: opt(id),
  words: opt(str),
});
const tool = lit('run', 'edit', 'write', 'read', 'fetch', 'other', 'plan');
export const ProjectGrant = obj({ tool, key: str });
const job = obj({ job: ProjectJob });
const project = obj({ project: Project });

export const PROJECTS_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'project.home': { params: obj({ ...machine }), reply: ProjectsHome },
  'project.homeSet': { params: obj({ folder: str, ...machine }), reply: ProjectsHome },
  'project.clone': { params: obj({ source: str, name: opt(str), parent: opt(str), ...machine }), reply: job },
  'project.make': { params: obj({ name: str, parent: opt(str), ...machine }), reply: project },
  'project.jobs': { params: obj({ ...machine }), reply: obj({ jobs: arr(ProjectJob) }) },
  'project.jobStop': { params: obj({ id, ...machine }), reply: empty },
  'project.scripts': { params: obj({ id, scripts: arr(ProjectScript) }), reply: project },
  'project.suggested': { params: obj({ id }), reply: obj({ scripts: arr(ProjectScript) }) },
  'project.run': { params: obj({ threadId: id, name: str, cols: int, rows: int }), reply: obj({ terminal: Terminal }) },
  'project.grants': { params: obj({ id }), reply: obj({ grants: arr(ProjectGrant) }) },
  'project.grantRemove': { params: obj({ id, tool, key: str }), reply: empty },
};
export const PROJECTS_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = { 'project.job': job };
export const PROJECTS_OBJECTS = { ProjectScript, ProjectsHome, ProjectJob, ProjectGrant } as const;
