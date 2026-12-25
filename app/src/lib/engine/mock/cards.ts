// Round 9, lane cards: the data sets `cards` and `cards-worst`, the demo with one thread for each card that waits on
// the person (a plan to approve, an edit with its change, several questions with one that takes any that apply, a
// secret) and one failure of each kind. The demo itself is left as it is, for the other checks.
import type * as P from '../../protocol/types';
import { demo } from './demo';
import { blankShell, type Act, type MockThread, type World } from './world';

const M = 60_000,
  H = 60 * M;

const d = (kind: P.DiffLine['kind'], old: number | '', nw: number | '', text: string): P.DiffLine => ({
  kind,
  ...(old !== '' ? { old } : {}),
  ...(nw !== '' ? { new: nw } : {}),
  text,
});

const PLAN = `## Make the relay's retries back off

1. Read \`Relay/lumen_relay.py\` and how it reconnects today.
2. Double the wait from 1 s with full jitter, and stop growing at 30 s.
3. Reset the wait after a connection that stays up for a minute.
4. Add six \`RetryTests\` for the cap, the jitter and the reset.

Nothing outside \`Relay/\` changes.`;

const PLAN_WORST = `## A plan with every kind of thing in it, from an agent that writes too much

1. Read \`Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/ui/thread/Messages.kt\` and \`Server/lumen-server.py\` from line 31,840 to 32,772, where the limits are read and the windows are named.
2. Rewrite the reader so that a window the agent no longer reports is kept until it resets, and a window with the same name and model is the same window, whatever order they come in.
   - Keep the five-hour window first.
   - Then the weekly windows, the plain one before the ones for a model.
   - Then the month.
3. A table of what changes:

| File | Lines | Why |
| --- | --- | --- |
| UsageMeter.kt | +42 −8 | Monthly windows |
| lumen-server.py | +31 −4 | The reader |

4. Run \`./gradlew :shared:desktopTest --tests '*UsageMeterTest*' --rerun\` and \`/tmp/lumen-venv3/bin/python Scripts/engine-tests.py test_limits\`.
5. ${'Check every platform by hand: Mac, Windows, Android phone, the open Fold, the closed Fold, iPhone and iPad. '.repeat(3)}
6. Write it up.
7. Wait for Sam.
8. Ship nothing.`;

/** The cards' threads, added to the demo. `worst` gives each its worst case. */
export function cards(now: number, worst = false): World {
  const w = demo(now);
  const at = (ago: number) => now - ago;
  const machineId = w.machineId;
  const add = (t: Omit<MockThread, 'allowed' | 'queue' | 'files'> & Partial<MockThread>) =>
    w.threads.push({ allowed: new Set(), queue: [], files: [], ...t });
  const working = (agentId: string, id: string, text: string, steps: P.Step[] = []): P.AgentEntry => ({
    type: 'agent',
    id,
    at: at(4 * M),
    agentId,
    state: 'working',
    text,
    steps,
  });
  const after: Act[] = [{ t: 'say', text: '\n\nDone, as you said.' }];

  // A plan to approve (THREAD-05).
  {
    const id = 't-plan';
    const pd: P.RequestPending = { type: 'request', id: 'pp-plan', threadId: id, at: at(3 * M), tool: 'plan', plan: worst ? PLAN_WORST : PLAN, scopes: ['once'] };
    add({
      shell: blankShell(
        id,
        {
          agentId: 'claude',
          model: 'opus-5-5',
          machineId,
          projectId: 'p-relay',
          title: worst ? 'Plan how the usage windows are read, kept and named on every platform before anything changes' : 'Plan the relay backoff',
          access: 'plan',
          run: 'waiting',
          unread: true,
          attention: { kind: 'request', at: at(3 * M), pendingId: pd.id, detail: (worst ? PLAN_WORST : PLAN).split('\n')[0].replace(/^#+\s*/, ''), tool: 'plan' },
          updatedAt: at(3 * M),
        },
        at(9 * M),
      ),
      entries: [
        { type: 'user', id: 'u-plan', at: at(9 * M), text: 'Plan how the relay should back off when the server is down. Do not change anything yet.' },
        working('claude', 'a-plan', 'I read how the relay reconnects. Here is what I would do.', [
          { id: 's-pl1', kind: 'read', state: 'ok', startedAt: at(8 * M), ms: 600, path: 'Relay/lumen_relay.py' },
          { id: 's-pl2', kind: 'search', state: 'ok', startedAt: at(7 * M), ms: 300, title: 'reconnect', detail: '4 matches in 2 files' },
        ]),
      ],
      pending: [pd],
      resume: [{ t: 'say', text: '\n\nBuilding it now.' }, { t: 'edit', path: 'Relay/lumen_relay.py', add: 31, del: 9, ms: 900 }, ...after],
    });
  }

  // An edit with its change (THREAD-07).
  {
    const id = 't-edit';
    const many = Array.from({ length: 60 }, (_, i) => d('add', '', 40 + i, `    retry_${i} = backoff(attempt=${i}, base=1.0, cap=30.0, jitter=random.random)  # a long line that runs well past the card's right edge`));
    const diff: P.DiffLine[] = [
      d('hunk', '', '', '@@ -212,7 +212,9 @@ class Relay:'),
      d('context', 212, 212, '    def reconnect(self):'),
      d('context', 213, 213, '        while not self.closed:'),
      d('del', 214, '', '            time.sleep(1)'),
      d('add', '', 214, '            wait = min(30.0, self.base * 2 ** self.attempt)'),
      d('add', '', 215, '            time.sleep(random.uniform(0, wait))'),
      d('add', '', 216, '            self.attempt += 1'),
      d('context', 215, 217, '            if self.connect():'),
      d('context', 216, 218, '                return'),
      ...(worst ? many : []),
    ];
    const pd: P.RequestPending = {
      type: 'request',
      id: 'pp-edit',
      threadId: id,
      at: at(2 * M),
      tool: 'edit',
      path: worst ? 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/relay/reconnect/ReconnectWithFullJitterAndACap.kt' : 'Relay/lumen_relay.py',
      reason: 'The wait doubles from one second with full jitter and stops growing at 30 seconds.',
      scopes: ['once', 'thread', 'project'],
      diff,
      ...(worst ? { diffMore: 1240 } : {}),
    };
    add({
      shell: blankShell(
        id,
        {
          agentId: 'claude',
          model: 'opus-5-5',
          machineId,
          projectId: 'p-relay',
          title: 'Back off with jitter',
          access: 'plan',
          run: 'waiting',
          unread: true,
          attention: { kind: 'request', at: at(2 * M), pendingId: pd.id, detail: pd.path, tool: 'edit' },
          updatedAt: at(2 * M),
        },
        at(6 * M),
      ),
      entries: [
        { type: 'user', id: 'u-edit', at: at(6 * M), text: 'Make the relay back off when the server is down.' },
        working('claude', 'a-edit', '', [{ id: 's-e1', kind: 'read', state: 'ok', startedAt: at(5 * M), ms: 400, path: 'Relay/lumen_relay.py' }]),
      ],
      pending: [pd],
      resume: [{ t: 'edit', path: 'Relay/lumen_relay.py', add: 3, del: 1, ms: 400 }, ...after],
    });
  }

  // Several questions at once, one of them any that apply (THREAD-06).
  {
    const id = 't-qs';
    const long = 'Run every check that the release checklist lists for a platform you did not touch, even the slow ones';
    const pd: P.QuestionPending = {
      type: 'question',
      id: 'pq-qs',
      threadId: id,
      at: at(5 * M),
      text: worst ? 'Which checks should I run before I hand it back? Pick as many as you like; each one adds time, and some of them need the other computer to be awake.' : 'Which checks should I run before I hand it back?',
      header: worst ? 'Checks before handing it back' : 'Checks',
      multi: true,
      allowText: true,
      choices: [
        { id: 'c1', title: 'Unit tests', detail: 'About two minutes' },
        { id: 'c2', title: 'Lint' },
        { id: 'c3', title: 'Type check', detail: 'svelte-check and cargo check' },
        ...(worst ? [{ id: 'c4', title: long, detail: long }, { id: 'c5', title: 'Nothing' }] : []),
      ],
      more: [
        {
          text: 'Where should the build go?',
          header: 'Build',
          allowText: true,
          choices: [
            { id: 'b1', title: 'dist', detail: 'What the site serves' },
            { id: 'b2', title: 'build' },
          ],
        },
        ...(worst
          ? [
              { text: 'Should I push when it is green?', header: 'Push', allowText: false, choices: [{ id: 'y', title: 'Yes' }, { id: 'n', title: 'No' }] },
              { text: 'Anything I should leave alone?', header: 'Leave alone', allowText: true, choices: [] },
            ]
          : []),
      ],
    };
    add({
      shell: blankShell(
        id,
        {
          agentId: 'claude',
          model: 'opus-5-5',
          machineId,
          projectId: 'p-lumen',
          title: 'Release the composer change',
          run: 'waiting',
          unread: true,
          attention: { kind: 'question', at: at(5 * M), pendingId: pd.id, detail: pd.text },
          updatedAt: at(5 * M),
        },
        at(11 * M),
      ),
      entries: [
        { type: 'user', id: 'u-qs', at: at(11 * M), text: 'Get the composer change ready to hand back.' },
        working('claude', 'a-qs', 'The change is in. Two things before I check it.'),
      ],
      pending: [pd],
      resume: after,
    });
  }

  // An agent asks for a secret (THREAD-52).
  {
    const id = 't-secret';
    const pd: P.SecretPending = worst
      ? { type: 'secret', id: 'ps-secret', threadId: id, at: at(1 * M), name: 'STRIPE_RESTRICTED_SECRET_KEY_FOR_THE_CHECKOUT_TESTS_IN_TEST_MODE', purpose: 'To run the checkout tests against Stripe in test mode, from this computer and from the nightly build box, without the key ever reaching the repository or the logs.', delivery: 'env-file', file: 'Compose/androidApp/src/debug/.env.local', ignored: false }
      : { type: 'secret', id: 'ps-secret', threadId: id, at: at(1 * M), name: 'STRIPE_SECRET_KEY', purpose: "To run the checkout tests against Stripe's test mode.", delivery: 'agent' };
    add({
      shell: blankShell(
        id,
        {
          agentId: 'codex',
          model: 'gpt-5-6-sol',
          machineId,
          projectId: 'p-lumen',
          title: 'Checkout tests',
          run: 'waiting',
          unread: true,
          attention: { kind: 'question', at: at(1 * M), pendingId: pd.id, detail: pd.purpose ?? pd.name },
          updatedAt: at(1 * M),
        },
        at(4 * M),
      ),
      entries: [
        { type: 'user', id: 'u-secret', at: at(4 * M), text: 'Run the checkout tests against Stripe.' },
        working('codex', 'a-secret', 'I need a key to call the payments API.', [{ id: 's-sc1', kind: 'tool', state: 'running', startedAt: at(1 * M), title: 'mcp__lumen__request_secret', detail: pd.name }]),
      ],
      pending: [pd],
      resume: [{ t: 'say', text: '\n\nI have it. The checkout tests pass.' }],
    });
  }

  // One failure of each kind (THREAD-08).
  const fail = (id: string, agentId: string, title: string, kind: P.FailureKind | undefined, message: string, ago: number, extra: Partial<P.AgentEntry> = {}) =>
    add({
      shell: blankShell(
        id,
        {
          agentId,
          machineId,
          projectId: 'p-lumen',
          title,
          access: 'auto',
          run: 'failed',
          unread: true,
          attention: { kind: 'failure', at: at(ago), detail: message, exitCode: 1 },
          updatedAt: at(ago),
        },
        at(ago + 2 * M),
      ),
      entries: [
        { type: 'user', id: `u-${id}`, at: at(ago + 2 * M), text: 'Carry on with the list.' },
        { type: 'agent', id: `a-${id}`, at: at(ago + 2 * M), agentId, state: 'failed', text: '', steps: [], workedMs: 1200, failure: { message, exitCode: 1 }, ...(kind ? { failureKind: kind } : {}), ...extra },
      ],
      pending: [],
      resume: after,
    });
  fail('t-f-signin', 'cursor', 'Tidy the settings page', 'signed-out', worst ? 'Authentication failed: your session for cursor-agent on this computer expired at 02:14 and could not be refreshed with the stored token.' : 'Authentication failed. Run cursor-agent login.', 7 * M);
  fail('t-f-limit', 'claude', 'Split the big test file', 'limit', 'Claude AI usage limit reached', 8 * M, { resetsAt: now + 2 * H + 10 * M });
  fail('t-f-offline', 'codex', 'Read the relay logs', 'offline', 'API Error: Connection error. getaddrinfo ENOTFOUND api.openai.com', 9 * M);
  fail('t-f-missing', 'antigravity', 'Try Antigravity on the docs', 'not-installed', 'Antigravity is not installed', 10 * M);
  return w;
}
