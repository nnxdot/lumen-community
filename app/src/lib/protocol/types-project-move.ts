// Round 26, lane projects (docs/PROJECTS.md, "A thread becomes a project" and "Moving a project to another
// computer"). The engine's types are crates/lumen-proto/src/project_move.rs; these must match them exactly. Feature
// `project-move`.
import type { Id, Project, ProjectJob, Time } from './types';

/** A repository's state, as a move reads it on the computer the project is on. */
export interface MoveGit {
  branch?: string;
  head?: string;
  /** Files changed against HEAD, staged or not, deleted too. */
  changed: number;
  /** Files git doesn't track and doesn't ignore. */
  untracked: number;
  stashes: number;
  branches: number;
  /** Local branches with no upstream: on this computer only. */
  unpushed?: string[];
}
/** What a move would carry, what it wouldn't, and what stops it now. */
export interface ProjectMovePlan {
  size: number;
  files: number;
  git?: MoveGit;
  /** The project's threads, carried as history. */
  threads: number;
  /** What stays behind, each a sentence. */
  stays: string[];
  /** Why it can't move now, each a sentence; absent when it can. */
  blocked?: string[];
}
export interface MoveCheck {
  refs?: [string, string][];
  head?: string;
  branch?: string;
  stashes?: [string, string][];
  changed?: string[];
  files?: number;
}
/** `Project.moved`: it was moved to another computer of hers; its folder here is kept. */
export interface ProjectMoved {
  machineId: Id;
  machineName: string;
  projectId: Id;
  path: string;
  at: Time;
}
export interface ProjectMoveMethods {
  /** A thread with no project: its folder made a project named `name` (moved into the folder for new projects), and
   *  the thread filed in it. */
  'project.fromThread': { params: { threadId: Id; name: string }; reply: { project: Project } };
  /** What moving the project would carry (to `to`, or to any computer when absent). */
  'project.movePlan': { params: { id: Id; to?: Id }; reply: ProjectMovePlan };
  /** Moves the project to the computer `to`: a job of kind `move`, told by `project.job`. */
  'project.move': { params: { id: Id; to: Id }; reply: { job: ProjectJob } };
  /** Between two computers of hers only: a project sent in steps (never from an app). */
  'project.receive': {
    params: { moveId: Id; step: 'begin' | 'part' | 'end' | 'abort'; name?: string; size?: number; sha256?: string; check?: MoveCheck; offset?: number; data?: string };
    reply: { have: number; project?: Project };
  };
}
