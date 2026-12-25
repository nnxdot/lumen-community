// Round 26, lane projects: the runtime checks of a thread made a project and a project moved to another computer
// (docs/PROJECTS.md). Not in the first script: the tests merge them over schema.ts's METHODS.
import type * as P from './types';
import { arr, id, lit, num, obj, opt, str, type Check } from './schema';
import { Project } from './schema';
import { ProjectJob } from './schema-projects';

const pair = arr(str) as unknown as Check<[string, string]>;
export const MoveGit = obj({
  branch: opt(str),
  head: opt(str),
  changed: num,
  untracked: num,
  stashes: num,
  branches: num,
  unpushed: opt(arr(str)),
});
export const ProjectMovePlan = obj({ size: num, files: num, git: opt(MoveGit), threads: num, stays: arr(str), blocked: opt(arr(str)) });
export const MoveCheck = obj({ refs: opt(arr(pair)), head: opt(str), branch: opt(str), stashes: opt(arr(pair)), changed: opt(arr(str)), files: opt(num) });

export const PROJECT_MOVE_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'project.fromThread': { params: obj({ threadId: id, name: str }), reply: obj({ project: Project }) },
  'project.movePlan': { params: obj({ id, to: opt(id) }), reply: ProjectMovePlan },
  'project.move': { params: obj({ id, to: id }), reply: obj({ job: ProjectJob }) },
  'project.receive': {
    params: obj({
      moveId: id,
      step: lit('begin', 'part', 'end', 'abort'),
      name: opt(str),
      size: opt(num),
      sha256: opt(str),
      check: opt(MoveCheck),
      offset: opt(num),
      data: opt(str),
    }),
    reply: obj({ have: num, project: opt(Project) }),
  },
};

// Compile-time: each check describes its hand-written type.
type Of<C> = C extends { __t?: [infer X] } ? X : never;
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
const sameShapes: { plan: Same<Of<typeof ProjectMovePlan>, P.ProjectMovePlan>; check: Same<Of<typeof MoveCheck>, P.MoveCheck> } = { plan: true, check: true };
void sameShapes;
