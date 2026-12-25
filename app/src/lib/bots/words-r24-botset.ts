// Round 24, lane botset (drawing r24/drawings/bot-settings.html): the words of a bot's Settings on one short page.
// One row per setting with its control on the same line; a group's note sits in its heading. Plain words, the
// app's own voice (UI-RULES.md section 12). The rest are still in words-bots.ts, words-r13.ts and words-botsui.ts.
import type { Access, WatchScope } from '../protocol/types';

const n0 = (n: number) => new Intl.NumberFormat().format(n);
const plural = (n: number, one: string, many: string) => `${n0(n)} ${n === 1 ? one : many}`;
const LEVEL: Record<Access, string> = { plan: 'Plan', acceptEdits: 'Auto-edit', auto: 'Auto', fullAccess: 'Full access' };

export const WB24 = {
  // the identity strip
  nameField: 'Its name',
  status: (o: { on: boolean; paused: boolean; scope: WatchScope; n: number; agent: string }) => {
    if (!o.on) return `Off · runs nothing and watches nothing · runs on ${o.agent}`;
    const head = o.paused ? 'On, all bots paused' : 'On';
    const w =
      o.scope === 'all'
        ? 'watching every thread'
        : o.scope === 'projects'
          ? `watching ${plural(o.n, 'project', 'projects')}`
          : o.scope === 'threads'
            ? `watching ${plural(o.n, 'thread', 'threads')}`
            : 'watching nothing';
    return `${head} · ${w} · runs on ${o.agent}`;
  },
  onSwitch: (name: string) => `${name} is on`,
  colours: 'Its colour',

  // the groups
  runsOn: 'Runs on',
  agent: 'Agent',
  model: 'Model',
  effort: 'Effort',
  agentsModel: "The agent's model",
  ownEffort: 'Its own effort',
  watching: 'Watching',
  watchingNote: 'Alerts only',
  watches: 'Watches',
  scope: { none: 'Nothing', all: 'Every thread', projects: 'Projects…', threads: 'Threads…' } as Record<WatchScope, string>,
  pickProjects: 'The projects it watches',
  pickThreads: 'The threads it watches',
  tellWhen: 'Tell me when one',
  nearLimit: 'An agent nears its limit',
  pctUsed: '% used',
  level: 'What it may do by itself',
  levelNote: (a: Access) =>
    ({
      plan: 'Plan: it reads your threads and tells you. It changes nothing.',
      acceptEdits: 'Auto-edit: it also sends threads messages, answers their questions and denies their requests.',
      auto: 'Auto: it also starts threads, at Auto or below.',
      fullAccess: '',
    })[a],
  holdHint: 'Press and hold Full access to choose it.',
  holdTip: 'Press and hold to choose Full access',
  fullWarn: 'Full access: it may allow any command a thread asks to run, without you.',
  levelName: (a: Access) => LEVEL[a],
  guard: 'Spending guard',
  guardNote: 'Pauses at either limit',
  perHour: 'Runs an hour',
  perDay: 'Runs a day',
  used: (n: number) => `${n0(n)} used`,
  talk: 'How it talks',
  whoItIs: 'Who it is',
  briefEmpty: 'Nothing yet. Its agent gets only Lumen’s own words.',
  edit: 'Edit',
  done: 'Done',
  quick: 'Answer at once',
  quickNote: 'Quick questions on its lightest model, no tools',
  pickModel: 'Pick the model for each job',
  pickModelNote: 'Chat on the lightest, research on the most capable',
  sayWorking: "Say when it's working",
  sayWorkingNote: 'After 10 s with nothing said',
  stuckAfter: "Say it's stuck after",
  stuckNote: (m: number) => `Lumen stops it at ${n0(m * 3)} min`,
  stuckBad: 'Between 1 and 60 minutes.',
  min: 'min',
  outside: 'Outside Lumen',
  outsideNote: 'answers only you',
  schedules: 'Schedules',
  webhooks: 'Webhooks',
  none: 'None yet',
  nSchedules: (n: number, on: number) => (on === n ? plural(n, 'schedule', 'schedules') : `${plural(n, 'schedule', 'schedules')}, ${n0(on)} on`),
  nHooks: (n: number) => plural(n, 'webhook', 'webhooks'),
  hooksWhere: 'only this computer can call one',
  newKey: 'New',
  repos: 'Works on code in',
  reposNote: (prefix: string) => `its own copy, ${prefix}… branches, never main`,
  reposLevel: 'It edits at Auto-edit or more, and gives work back at Auto or more.',
  remove: (name: string) => `Remove ${name}…`,
};
