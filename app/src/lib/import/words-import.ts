// IMPORT.md (r14-import): Settings → Import's words, the import's own and the imported mark's. A module of its own,
// loaded with the part; nothing of it is in the first script.
import type { ImportApp, ImportJob, ImportSkipWhy } from '../protocol/types-import';
import { n0, plural } from '../words';

export const APP_NAME: Record<ImportApp, string> = {
  lumen: 'old Lumen',
  t3code: 'T3 Code',
  claude: 'Claude Code',
  codex: 'Codex',
  opencode: 'OpenCode',
  pi: 'Pi',
};
/** At the start of a sentence or as a row's name. */
export const APP_TITLE: Record<ImportApp, string> = { ...APP_NAME, lumen: 'Old Lumen' };

const SKIP: Record<ImportSkipWhy, (n: number) => string> = {
  unreadable: (n) => `${n0(n)} couldn't be read`,
  empty: (n) => `${n0(n)} had nothing in ${n === 1 ? 'it' : 'them'}`,
  'carried-on': (n) => `${n0(n)} ${n === 1 ? 'was' : 'were'} carried on in Lumen since`,
  deleted: (n) => `${n0(n)} ${n === 1 ? 'was' : 'were'} deleted here`,
  side: (n) => `${n0(n)} ${n === 1 ? 'was a side chat' : 'were side chats'}`,
};

export const WI = {
  tab: 'Import',
  line: "Threads from old Lumen, T3 Code and your agents' own histories on this computer.",
  lineOn: (computer: string) => `Threads from old Lumen, T3 Code and the agents' own histories on ${computer}.`,
  looking: 'Looking on this computer…',
  lookingOn: (computer: string) => `Looking on ${computer}…`,
  older: "This computer's engine can't import threads. Update Lumen there first.",
  notRead: "Lumen couldn't look for other apps' threads. Try again in a moment.",
  tryAgain: 'Try again',
  none: 'Nothing to import here.',
  noneLine: 'Lumen looks for old Lumen, T3 Code, Claude Code, Codex, OpenCode and Pi, and found none of their histories.',
  found: 'Found on this computer',
  foundOn: (computer: string) => `Found on ${computer}`,
  threads: (n: number) => plural(n, 'thread', 'threads'),
  newest: (age: string) => `newest ${age}`,
  allIn: 'All in Lumen',
  someIn: (n: number) => `${n0(n)} in Lumen`,
  importKey: 'Import',
  lookAgain: 'Look for new',
  importing: (done: number, total: number) => (total ? `Importing ${n0(done)} of ${n0(total)}` : 'Reading…'),
  stop: 'Stop',
  problem: { unreadable: "Its files are there, but Lumen can't read them.", newer: 'It is a newer version than this Lumen reads.' } as Record<string, string>,
  readOnly: 'Lumen only reads them. Nothing in those apps is changed, and importing again adds only what is new.',
  // The flow
  flowTitle: (app: ImportApp) => `Import from ${APP_NAME[app]}`,
  flowLead: (n: number, place: string) => `${plural(n, 'thread', 'threads')} in ${place}.`,
  newestHead: 'Newest',
  whereHead: 'Where they go',
  planning: 'Looking at where each one ran…',
  planFailed: "Lumen couldn't read where they ran.",
  newProject: 'New project',
  goneFolder: 'Folder gone, no project',
  noFolder: 'No folder',
  noProject: 'No project',
  messages: (n: number) => plural(n, 'message', 'messages'),
  howDone: (app: ImportApp) => `Each comes in as Done, marked Imported from ${APP_NAME[app]}.`,
  howContinue: (app: ImportApp) =>
    app === 'lumen' || app === 't3code' ? "Writing in one carries on its agent's session where it can." : `Writing in one carries on its ${APP_NAME[app]} session where it can.`,
  start: (n: number) => (n > 0 ? `Import ${plural(n, 'thread', 'threads')}` : 'Look for new'),
  allAlready: 'Everything here is in Lumen already. Looking again adds only what is new.',
  cancel: 'Cancel',
  close: 'Done',
  stopped: 'Stopped. The threads that came in stay; importing again carries on.',
  failed: (e?: string) => `The import stopped: ${e ?? 'something went wrong'}.`,
  result: (j: ImportJob) => {
    const app = APP_NAME[j.app];
    const parts: string[] = [];
    if (j.added) parts.push(`${plural(j.added, 'thread', 'threads')} from ${app}`);
    if (j.updated) parts.push(`${n0(j.updated)} with something new`);
    if (!parts.length) parts.push(`Nothing new from ${app}`);
    const skipped = (j.skipped ?? []).reduce((a, s) => a + s.count, 0);
    let s = parts.join(', ');
    if (j.projects) s += `, in ${plural(j.projects, 'new project', 'new projects')}`;
    if (skipped) s += `. ${n0(skipped)} skipped: ${(j.skipped ?? []).map((x) => SKIP[x.why]?.(x.count) ?? n0(x.count)).join(', ')}`;
    return s + '.';
  },
  // The first open
  firstLine: (app: ImportApp, n: number, more: number) => `${APP_TITLE[app]} has ${plural(n, 'thread', 'threads')} on this computer${more ? `, and ${plural(more, 'other app has', 'other apps have')} more` : ''}.`,
  firstKey: 'Import them',
  // The imported mark, in a thread's More menu and its first entry
  from: (app: string) => `Imported from ${APP_NAME[app as ImportApp] ?? 'another app'}`,
  carriesOn: 'Your next message carries on its session',
  briefed: 'Your next message starts a new session told of it',
  ranIn: (folder: string) => `Ran in ${folder}`,
};
