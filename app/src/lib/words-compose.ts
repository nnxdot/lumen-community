// The words of New thread as a pop-up (POLISH.md 62) and the composer (63). Loaded with them, not in the first script.
import type { Access } from './protocol/types';

/** What each access level does in this engine (crates/lumen-engine/src/agents: Claude Code's permission mode, Codex's
 *  sandbox and approval policy, an ACP agent's mode, the demo agent's table). One line each, under the level's name. */
export const ACCESS_LINE: Record<Access, string> = {
  plan: 'Reads and plans. Asks before it edits a file or runs a command.',
  acceptEdits: 'Edits files in the project. Asks before any command.',
  auto: 'Edits and runs commands. Asks only for the risky ones.',
  fullAccess: 'Edits and runs anything, anywhere on this computer, without asking.',
};

export const WC = {
  // New thread
  title: 'New thread',
  close: 'Close',
  start: 'Start thread',
  startsIt: 'starts it',
  opensWith: (k: string) => `${k} opens it from anywhere`,
  closes: 'closes',
  keeps: 'What you typed is kept for next time.',
  choices: "The new thread's choices",
  files: 'Files',
  filesTip: 'Name a file in the project with @',
  prompts: 'Saved prompts',
  attach: 'Attach',
  project: (name: string) => `Project: ${name}`,
  agentKey: (name: string) => `Agent: ${name}`,
  modelKey: (what: string) => `Model: ${what}`,
  accessKey: (what: string) => `Access: ${what}`,
  whereKey: (what: string) => `Where it works: ${what}`,
  machine: (name: string) => `Runs on ${name}`,
  onKey: (name: string) => `On: ${name}`,
  onWhy: 'With no project it can start on any computer of yours; a project\'s thread runs on its project\'s computer.',
  inFolder: "In the project's folder",
  inWorktree: 'A worktree of its own',
  inFolderLine: 'Works on the branch the project is on now.',
  // the model's menu
  models: (agent: string) => `${agent}'s models`,
  olderModels: 'Older models',
  olderN: (n: number) => `${n} older models`,
  back: 'Back to the current models',
  findModel: 'Find a model',
  noneFound: 'No model by that name',
  effort: 'Effort',
  isDefault: 'default',
  agentDefault: 'Its own default',
  agents: 'Agents',
  agentWorking: (agent: string) => `${agent} is working. The agent can change once it stops.`,
  cannotUse: 'Cannot be used now',
  // the access menu
  hold: 'hold',
  holding: 'keep holding',
  holdTip: 'Hold to choose. What it does at this level cannot be undone.',
  // the composer
  send: 'send',
  newLine: 'new line',
  commands: 'commands',
  filesHint: 'files',
  keysHere: 'Keys in the composer',
  steerNow: 'It reads it after this step',
  queueEnd: 'It is queued until this reply ends',
};

/** A model's name split into its family and its version ("Opus 5.5" → Opus, 5.5; "GPT-5.6 Sol" → "GPT- Sol", 5.6).
 *  A name with no version is a family of its own. */
function family(name: string): { key: string; v: number[] } {
  const m = /(^|[\s\-_])v?(\d+(?:\.\d+)*)(?=$|[\s\-_·(])/.exec(name);
  if (!m) return { key: name.toLowerCase(), v: [] };
  const at = m.index + m[1].length;
  const key = (name.slice(0, at) + '|' + name.slice(at + m[0].length - m[1].length)).toLowerCase().trim();
  return { key, v: m[2].split('.').map(Number) };
}
const newer = (a: number[], b: number[]) => {
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    const d = (a[i] ?? 0) - (b[i] ?? 0);
    if (d) return d > 0;
  }
  return false;
};
/** The agent's current models (the newest of each family, in the engine's order) and the older ones after them. The
 *  engine says nothing of which is current, so it is read from the names. */
export function groupModels<M extends { id: string; name: string }>(models: readonly M[]): { current: M[]; older: M[] } {
  const best = new Map<string, number[]>();
  for (const m of models) {
    const f = family(m.name);
    const b = best.get(f.key);
    if (!b || newer(f.v, b)) best.set(f.key, f.v);
  }
  const current: M[] = [],
    older: M[] = [];
  for (const m of models) {
    const f = family(m.name);
    const b = best.get(f.key)!;
    (newer(b, f.v) ? older : current).push(m);
  }
  return { current, older };
}
export const effortName = (e: string) => e[0].toUpperCase() + e.slice(1);
