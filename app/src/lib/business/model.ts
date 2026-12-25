// Type-only from protocol/types.ts. The checks load with the workspace.
import { arr, bool, check, int, lit, obj, oneOf, opt, str, type Check } from '../protocol/schema';

const activity = lit('viewing', 'typing', 'reviewing');
const role = lit('administrator', 'developer', 'reviewer', 'contractor', 'custom');
const category = lit('task', 'question', 'approval');
const format = lit('message', 'code', 'image', 'comment');
const resource = lit('agent', 'memory');
const runAction = oneOf<
  | { step: 'request'; profile: string; reviewer: string; tag: string }
  | { step: 'review'; id: string; approved: boolean }
  | { step: 'send'; id: string }
>(
  obj({ step: lit('request'), profile: str, reviewer: str, tag: str }),
  obj({ step: lit('review'), id: str, approved: bool }),
  obj({ step: lit('send'), id: str }),
);
const run = obj({
  id: str, thread: str, runner: str, reviewer: str, profile: str, name: str, instructions: str, prompt: str,
  tag: str, model: str, limit: int, binding: str, at: int, expires: int, revision: int, sent: int,
  state: lit('pending','approved','declined','sent','completed','partial','unknown','withheld'),
  input_rate: int, output_rate: int, input: int, output: int, micros: int, result: str,
});
export type AgentRun = Of<typeof run>;
const edit = oneOf(
  obj({ kind: lit('agent'), thread: str, action: runAction }),
  obj({ kind: lit('grant'), person: str, label: str, role, rights: int }),
  obj({ kind: lit('remove'), person: str }),
  obj({ kind: lit('settings'), guide: str, tools: str, days: int }),
  obj({ kind: lit('thread'), title: str, category, person: str }),
  obj({ kind: lit('assign'), thread: str, person: str }),
  obj({ kind: lit('resolve'), thread: str, approved: bool }),
  obj({ kind: lit('draft'), thread: str, text: str }),
  obj({ kind: lit('publish'), thread: str }),
  obj({ kind: lit('post'), thread: str, text: str, format, parent: str, mention: str }),
  obj({ kind: lit('resource'), category: resource, name: str, text: str }),
  obj({ kind: lit('approve', 'forget'), id: str }),
  obj({ kind: lit('estimate'), thread: str, tag: str, cents: int }),
  obj({ kind: lit('deleteThread'), thread: str }),
  obj({ kind: lit('deleteProject') }),
);

export type Role = 'administrator' | 'developer' | 'reviewer' | 'contractor' | 'custom';
export type Edit =
  | { kind: 'agent'; thread: string; action: Of<typeof runAction> }
  | { kind: 'grant'; person: string; label: string; role: Role; rights: number }
  | { kind: 'remove'; person: string }
  | { kind: 'settings'; guide: string; tools: string; days: number }
  | { kind: 'thread'; title: string; category: Category; person: string }
  | { kind: 'assign'; thread: string; person: string }
  | { kind: 'resolve'; thread: string; approved: boolean }
  | { kind: 'draft'; thread: string; text: string }
  | { kind: 'publish' | 'deleteThread'; thread: string }
  | { kind: 'post'; thread: string; text: string; format: Format; parent: string; mention: string }
  | { kind: 'resource'; category: 'agent' | 'memory'; name: string; text: string }
  | { kind: 'approve' | 'forget'; id: string }
  | { kind: 'estimate'; thread: string; tag: string; cents: number }
  | { kind: 'deleteProject' };
export type Operation = { type: 'merge'; number: number } | { type: 'deploy' };
const operation = oneOf<Operation>(obj({ type: lit('merge'), number: int }), obj({ type: lit('deploy') }));
const team = obj({
  name: str, guide: str, tools: arr(str), category, skipped: int,
  managed: opt(arr(lit('issue','run','merge','deploy'))),
  inbox: lit('Open', 'Mine', 'Mentions', 'approval', 'question', 'All'),
});
export type Team = Of<typeof team>;
export type ManagedTool = 'issue' | 'run' | 'merge' | 'deploy';
export function permitted(team: Team | undefined, tool: ManagedTool) {
  return team === undefined || !!team.managed?.includes(tool);
}
export type Identity =
  | { state: 'off' }
  | { state: 'required'; organization: string }
  | { state: 'pending'; organization: string; flow: string; code: string; ends: number; interval: number }
  | { state: 'ready'; organization: string; team: Team; ends: number };
const identity = oneOf<Identity>(
  obj({ state: lit('off') }),
  obj({ state: lit('required'), organization: str }),
  obj({ state: lit('pending'), organization: str, flow: str, code: str, ends: int, interval: int }),
  obj({ state: lit('ready'), organization: str, team, ends: int }),
);
export type IdentityCommand =
  | { op: 'identity'; action: 'status' | 'start' | 'signout' }
  | { op: 'identity'; action: 'poll'; flow: string };
const teamCommand = obj({
  op:lit('teams'), managed:bool, action:lit('inspect','pin','changes','patch','organization','agentMode','publish','discard','authorize','withdraw','setting','assign','suspend','pause','draft','list','create','read','add','remove','post','run','history','audit','policy','link','test','enroll','approve','revoke','lookup','comment','confirm','prComment','delete'),
  project:opt(str),base:opt(str),model:opt(str),effort:opt(str),
  room:opt(str), merge:opt(str), key:opt(str), text:opt(str), value:opt(str), mention:opt(str), parent:opt(int), before:opt(int),
});
const shared = obj({
  workspaceSupport:opt(bool),workspace:opt(obj({name:str,base:str,revision:int,patch:str,author:str})),
  localRun:opt(obj({id:str,revision:int,busy:bool})),
  choices:opt(obj({own:bool,company:bool,enroll:bool,links:bool,paused:bool,dedicated:bool,localAllowed:bool})),
  reviewKeys:opt(arr(str)),localReview:opt(obj({key:str,agent:str,text:str})),
  sources:opt(arr(obj({source:str,label:str,updated:int}))),
  id:str,title:str,role:str,more:bool,running:arr(str),
  people:arr(obj({id:str,label:str,role:str,online:int})),
  rules:obj({own:opt(bool),personal:bool,device:bool,share:bool,merge:bool,review:bool,comment:bool,jira:bool,bit:bool,issue:str,pr:str}),
  posts:arr(obj({seq:int,actor:str,text:str,mention:str,agent:str,parent:int,at:int})),
  devices:arr(obj({id:str,person:str,name:str,approved:bool,mine:bool})),
  events:arr(obj({seq:int,actor:str,action:str,target:str,outcome:str,at:int})),
});
export type Shared = Of<typeof shared>;
export type TeamCall = Of<typeof teamCommand>;
export type Command =
  | TeamCall
  | IdentityCommand
  | { op: 'proposeAction'; project: string; revision: number; reviewer: string; profile: string; sha: string; operation: Operation }
  | { op: 'dispatchAction'; project: string; revision: number; thread: string }
  | { op: 'list' }
  | { op: 'issue'; project: string; profile: string; number: number }
  | { op: 'create'; name: string; label: string }
  | { op: 'view'; project: string; thread?: string; before?: number; activity: 'viewing' | 'typing' | 'reviewing' }
  | { op: 'change'; project: string; revision: number; edit: Edit };

export const businessParams = obj({ since: int, command: oneOf<Command>(teamCommand,
  obj({ op: lit('identity'), action: lit('status', 'start', 'signout') }),
  obj({ op: lit('identity'), action: lit('poll'), flow: str }),
  obj({ op: lit('list') }),
  obj({ op: lit('proposeAction'), project: str, revision: int, reviewer: str, profile: str, sha: str, operation }),
  obj({ op: lit('dispatchAction'), project: str, revision: int, thread: str }),
  obj({ op: lit('issue'), project: str, profile: str, number: int }),
  obj({ op: lit('create'), name: str, label: str }),
  obj({ op: lit('view'), project: str, thread: opt(str), before: opt(int), activity }),
  obj({ op: lit('change'), project: str, revision: int, edit }),
) });
const thread = obj({
  action: opt(obj({ repo: str, profile: str, sha: str, environment: str, operation, expires: int,
    outcome: lit('pending','unknown','merged','requested','rejected') })),
  id: str, title: str, category, actor: str, person: str, status: lit('open', 'done', 'approved', 'declined'),
  decided: str, at: int, draft: str, editor: str, draft_at: int,
  posts: arr(obj({ id: str, actor: str, text: str, format: lit('message', 'comment', 'image', 'code', 'prompt', 'review'), parent: str, mention: str, at: int })),
  estimates: arr(obj({ actor: str, tag: str, cents: int, at: int })),
});
const view = obj({
  managedMembers: opt(arr(str)),
  id: str, revision: int,
  people: arr(obj({ id: str, label: str, role: str, rights: int })),
  presence: arr(obj({ id: str, thread: str, activity })),
  audit: arr(obj({ seq: int, actor: str, action: str, target: str, at: int })),
  data: obj({
    name: str, days: int, guide: str, tools: str, threads: arr(thread), runs: opt(arr(run)),
    resources: arr(obj({ id: str, category: resource, name: str, text: str, actor: str, approved: str })),
  }),
});
const organization = obj({
  agentMode:opt(lit('personal','company','hybrid')),
  devicesList:arr(obj({id:str,person:str,name:str,room:str,approved:bool})),
  name:str,revision:int,seats:int,used:int,paused:bool,admin:bool,
  guests:bool,connectors:bool,devices:bool,retention:int,personal_cap:int,department_cap:int,
  people:arr(obj({id:str,label:str,department:str,admin:bool,enabled:bool,provisioned:bool,cost:int})),
  events:arr(obj({seq:int,actor:str,action:str,target:str,outcome:str,room:str,at:int})),
});
export type Organization = Of<typeof organization>;
export const businessReply = obj({
  dedicated:opt(bool),organization:opt(organization),challenge:opt(str),seatRequired:opt(bool),
  rooms:opt(arr(obj({id:str,title:str,mentions:int,updated:int}))), team:opt(shared),
  identity: opt(identity),
  me: str, issue: opt(str), created: opt(str), view: opt(view),
  projects: opt(arr(obj({ id: str, name: str, open: int, reviews: opt(int), running: opt(int), cents: int, updated: int, agents: int, mentions: int }))),
});
type Of<C> = C extends Check<infer T> ? T : never;
export type Category = Of<typeof category>;
export type Format = Of<typeof format>;
export type Snapshot = Of<typeof businessReply>;
export type View = Of<typeof view>;
export type Thread = Of<typeof thread>;
export const COMMENT = 1, WRITE = 2, REVIEW = 4, MANAGE = 8, OWNER = 16;
export const money = (cents: number) => '$' + (cents / 100).toFixed(2);
export function valid(s: Snapshot, cmd: Command, me: string) {
  if (cmd.op === 'identity') {
    const i = s.identity;
    return !check(businessReply, s, true).length && !!s.me && (!me || me === s.me) && !!i &&
      (i.state !== 'pending' || (i.interval >= 5 && i.interval <= 900 && /^[A-Za-z0-9-]{4,32}$/.test(i.code) &&
        !!i.flow && (cmd.action !== 'poll' || i.flow === cmd.flow)));
  }
  return !check(businessReply, s).length && !!s.me && (!me || me === s.me) &&
    (cmd.op === 'view' ? s.view?.id === cmd.project && s.view.people.some(m => m.id === s.me)
      : cmd.op === 'issue' ? !!s.issue : cmd.op === 'list' ? !!s.projects : (cmd.op === 'create' || cmd.op === 'proposeAction') ? !!s.created : true);
}
export function display(v: View, id: string) {
  if (!id) return 'Unassigned';
  return (v.people.find(m => m.id === id)?.label ?? 'Former member') + ' · ' + id.slice(0, 6);
}
export function runQueue(runs: AgentRun[], revision: number, now: number) {
  const queue = new Map<string, { person: string; label: string; review: boolean }>();
  for (const r of runs) {
    const status = runStatus(r, revision, now);
    if (status === 'pending') queue.set(r.thread, {person:r.reviewer, label:'Review agent run', review:true});
    if (status === 'approved') queue.set(r.thread, {person:r.runner, label:'Ready to send', review:false});
    if (status === 'sent') queue.set(r.thread, {person:r.runner, label:'Agent working', review:false});
  }
  return queue;
}
export function inbox(threads: Thread[], me: string, filter: string, queue = runQueue([],0,0), now = Date.now()) {
  return threads.filter(t => {
    if (filter === 'All') return true;
    if (filter === 'Mentions') return t.posts.some(p => p.mention === me);
    if (t.status !== 'open' || (t.action && now >= t.action.expires)) return false;
    const step = queue.get(t.id);
    if (filter === 'Mine') return t.person === me || step?.person === me;
    return filter === 'Open' || t.category === filter || (filter === 'approval' && step?.review);
  });
}

export function runStatus(run: AgentRun, revision: number, now: number) {
  if (run.state === 'sent' && now >= run.sent + 30000) return 'unknown';
  if (run.state !== 'pending' && run.state !== 'approved') return run.state;
  if (run.revision !== revision) return 'project changed';
  return now >= run.expires ? 'expired' : run.state;
}
export const usageCost = (micros: number) => '$' + (micros / 1_000_000).toFixed(6);

export type ProjectTab = 'Inbox' | 'People' | 'Library' | 'Activity' | 'Settings';
export function memberRole(person: View['people'][number]) {
  return person.rights & OWNER ? 'Owner' : person.role.charAt(0).toUpperCase() + person.role.slice(1);
}
export function initial(label: string) {
  return Array.from(label.trim())[0]?.toUpperCase() ?? '?';
}

// A refresh must never turn an add into a role change or re-add a removed member.
// The relay still verifies permissions and the project revision on every grant.
export function accessIssue(view: View, me: string, id: string, role: Role, original?: View['people'][number]) {
  const rights = view.people.find(m => m.id === me)?.rights ?? 0;
  const existing = view.people.find(m => m.id === id);
  if (!(rights & MANAGE)) return 'You need permission to manage project access.';
  if (id === me) return 'This is your own Business ID.';
  if (original) {
    if (original.id !== id || !existing || original.role !== existing.role || original.label !== existing.label
      || original.rights !== existing.rights || view.managedMembers?.includes(id)
      || (existing.rights & OWNER) || ((existing.rights & MANAGE) && !(rights & OWNER))) {
      return 'Access changed. Close this panel and check People again.';
    }
  } else if (existing) return 'Already a member. Edit their role in People.';
  else if (view.people.length >= 24) return 'This project has reached the 24-member limit.';
  else if (id && !/^[a-z2-7]{26}$/.test(id)) return 'Paste the full 26-character Business ID.';
  if (role === 'administrator' && !(rights & OWNER)) return 'Only the owner can grant administrator access.';
  return '';
}
