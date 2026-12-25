# A thread that reaches her other computers (round 22, lane reach)

Her report: Claude Code on her PC said Lumen told it only about that PC. Until this round an agent's Lumen tools never
left their computer (`TOOLS.md`, "Where the tools are"). Now a thread's agent, or a bot's job, can list the set's
computers, read their threads, send to one, and start an agent there, and hear how that agent goes. Her decisions
(2026-12-03): the request is R1; threads reaching another computer **ask first** by default; an agent started there shows
**only as a card** in the thread that started it, not in that computer's list; bots are **Read only** by default; a
**cloud computer** of hers (Bring Your Own Cloud) reaches all her computers by default, with the same setting to scale it
down; and an agent started on another computer **may run at Full access** (the request names the level, and Asks first
still applies to starting it).

## The tools

They are given beside the others (`crates/lumen-engine/src/tools/mod.rs`, `REACH_TOOLS`), and answered by
`crates/lumen-engine/src/reach/`. A computer is named by its name, its machine id or its member id, as `list_computers`
gives them; naming this computer is refused `bad` (its own tools are for it).

`yes`: the kind's level allows the call (then her setting, what she allowed, and the other computer still judge it).
`no`: refused `level`, nothing asked, nothing done. The bot column follows the bot's own setting (below).

<!-- reach-table -->
| Tool | Kind | Plan | Auto-edit | Auto | Full access | What it does |
| --- | --- | --- | --- | --- | --- | --- |
| `list_computers` | reads | yes | yes | yes | yes | her other computers: name, machine id, online and how (same network or relay), system, projects and agents as this computer last heard them, and whether this caller may reach each. Never asks |
| `computer_threads` | reads | yes | yes | yes | yes | the threads there with their state (as `list_threads`) |
| `computer_read_thread` | reads | yes | yes | yes | yes | a thread's newest entries there (as `read_thread`), marked as data; also an agent this thread started there |
| `computer_agent_status` | reads | yes | yes | yes | yes | how an agent this thread started there stands (starting, working, asks, finished with its last words, failed, stopped), or a thread there; with `seconds` (600 at most) it waits for the end or a request, asking every 2 s |
| `computer_send` | sends | no | yes | yes | yes | a message to a thread there (queued while it works), only a thread at the caller's level or below (else `above`, judged there) |
| `computer_start_agent` | gives | no | no | yes | yes | starts an agent there (`agentId`, `model`, `project` by name, folder or id, `access`, `title`, `text`): at the caller's level or below, Auto at most unless the caller has Full access, as `spawn_agent` |
<!-- /reach-table -->

## Who may reach

- **A thread** (this computer's Settings → Tools, "Reach your other computers", `Settings.threadsReach`):
  - `off`: every reach tool but `list_computers` is refused `off`.
  - `ask` (the default; absent means ask): each reach is a **request** in the thread (below), unless she allowed it for
    this thread or for that computer.
  - `allowed`: no request. A cloud computer's engine starts with `allowed` when its setting is absent (its set-up's
    `cloud-setup.json` is in the data folder: `reach::is_cloud`); she can scale it down like any other.
  - **Which computers** (`Settings.reachComputers`, machine ids; absent or `[]` in `settings.set`: every computer). A
    computer not on it is refused `off` without asking.
  - **Allowed "Always"** (`Settings.reachAlways`, machine ids): what she allowed from a request's arrow. `settings.set`
    with `reachAlways` keeps only the ids given (taking one out stops it).
- **A bot** (`BotTalk.reachOthers`, "Let <name> reach your other computers"): `off`, `read` (the default: the reads
  only; sending and starting are refused `level`), `full` (read, send and start, at the job's level, no request: a bot
  has no thread to ask in). Its job's level holds as for every tool.

## The request (R1)

A `RequestPending` with `tool: "reach"` and `reach: ReachAsk`:

```ts
interface ReachAsk {
  action: 'read' | 'send' | 'start';
  machineId: Id; computer: string; online: boolean; via?: 'direct' | 'relay'; os?: Os;
  agentId?: string; agentName?: string; model?: string;   // start
  project?: string;                                       // start: the project's folder there; absent: its own folder
  level?: Access;                                         // start: the level it will run at
  words?: string;                                         // start, send: what it will be told
  threadTitle?: string;                                   // send, read: the thread there
}
```

`scopes`: `once`, `thread` ("For this thread": its agent may reach that computer, read, send and start, until the thread
ends), `computer` ("Always for <computer>": every thread, added to `reachAlways`) and, for send and start, `read` ("Allow,
but read only": this call is not made, refused `denied`, and the thread may read that computer's threads from then on).
`pending.answer` with `decision: "deny"` refuses the call `denied`, with her words when she gave any. A thread's
allowances are kept as grants (`scope "thread"`, tool `reach`, key `<machine id> full|read`) and go with the thread. Its
row's detail says what and where ("start Codex on mac-mini"). A computer that is offline is refused `unreachable` before
anything is asked.

## Between the computers

One link method, computer to computer only (a device's call is refused `unauthorized`):

| Method | Params | Reply |
| --- | --- | --- |
| `reach.call` | `{op: 'threads' \| 'read' \| 'status' \| 'send' \| 'start' \| 'stop', from: ReachFrom, args}` | `ReachCallReply {text, remote?: StepRemote, refused?}` |
| `reach.moved` (told, not answered) | `{threadId, entryId?, remote: StepRemote}` | `{}` |

`ReachFrom {machineId, computer, threadId, entryId?, title, level, bot?}`. The computer answering takes `from.machineId`
only when it is the computer at the other end of the link. It judges there, by its own engine: `send` to one of her
threads at `from.level` or below (`above`), `start` at `most_given(from.level)` or below (`level`), the agent installed
there and the project one of its own (`not-found`), `read`/`status`/`send` only her own threads or an agent this thread
started (never a bot's conversation or another side thread), `stop` only an agent this thread started. A message begins
"From the thread “<title>” on <computer>, the person's other computer:" (or "From <bot>, the person's bot on …").

**An agent started there** is a side thread of kind `reached` (`SideOf {threadId, kind: 'reached', entryId,
machineId}`): its own run, at its own level, held by that engine's guard (its requests are made there as any thread's),
in that computer's folder for the project or `threads/<id>`; never in a list there (a side thread). Each time its shell
goes out with a different state, last words or request, that computer tells `reach.moved`; its end carries its last
words. The general call (`reach/wire.rs` `call_computer`) is `set::link::call`, the set's signed link, so it is end to
end whatever carries it (the same network, Tailscale, the relay).

## The card (C)

A `Step` of kind `agent` with `remote: StepRemote` in the reply whose agent started it (id `reach-<thread id there>`):

```ts
interface StepRemote {
  machineId: Id; computer: string; threadId: Id; agentId: string; model?: string; level: Access;
  state: 'starting' | 'working' | 'asks' | 'finished' | 'failed' | 'stopped' | 'offline';
  at: Time; since: Time; last?: string;
  pending?: { id: Id; tool: RequestTool; what: string };
}
```

The step's own `state`, `answer` and `why` follow it (finished: `ok` with its last words as `answer`). A reply that ends
leaves the card running (it follows its own run, like a helper's). The asking computer indexes the thread's id and a
waiting request's id to that computer, so `thread.open` (Open) and `pending.answer` from the card are passed on there.
While that computer is offline the app says so on the card from the set's `machines`; when its link starts again the
cards still going are asked how they stand. Feature `reach-computers`.

## What this leaves

1. **Nothing was run against a real agent, a real second computer or a device**: two engines on 127.0.0.1 with the fake
   agent (`crates/lumen-engine/tests/reach_r22.rs`).
2. **A request inside the started agent** is held there. Its card says it asks and can answer it (passed on). That
   computer's own Inbox does not list it: the thread is in no list there (her word: only a card).
3. **A thread's "For this thread" grant is that thread's**; a thread's helper reaches with its own grants.
4. **A bot's start does not count against its runs an hour** (the drawing's line): not built.
5. **Cards are kept current while the asking engine runs**; after a restart of the asking computer a card is brought up
   to date by the next `reach.moved` or `computer_agent_status`.
6. **An agent started there may run at Full access** when the caller has Full access (her word), and then may do there
   what Full access does. The request names the level.
