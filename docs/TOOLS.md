# Lumen's tools for agents (round 9, lane mcp)

Lumen gives the agent of every thread, and every bot's job, an MCP server of its own: **Lumen's tools**. With them an
agent reads her threads and projects, asks another thread, starts one, keeps schedules, tells her something, asks
her a question or a secret, and looks at the thread's Preview. This is the one place where an agent can act without
her, so every tool is judged before it runs, by one guard shared by threads and bots (`crates/lumen-engine/src/tools/`).

This file is the contract. **The table below is read by a test** (`crates/lumen-engine/tests/tools_table.rs`), which
starts a caller at each level and makes each tool's ordinary call, and fails when the engine does not do what a cell
says. Change a cell and the engine together, or the test fails.

## Where the tools are, and who reaches them

- **One server, on `127.0.0.1` only**, port picked by the system, started the first time a run needs it and kept while
  the engine runs (an idle listener costs nothing: no timer). It never listens on any other address.
- **A token for each run**, 32 random characters, made when the run starts and dead the moment the run ends (done,
  failed or stopped). A request reaches it at `/mcp/<token>` or at `/mcp` with `Authorization: Bearer <token>`. An
  unknown or dead token is `404` and nothing is done. A request that carries an `Origin` header (a web page) is `403`:
  only programs, never a browser, call the tools.
- **A run carried on through a restart** (PROTOCOL-2.md, "Agents that outlive a restart") keeps the address and the
  token the engine before gave it, and no engine holds that token any more: its calls fail closed (nothing listens
  there, or `404`), nothing is done. The `carried-on` notice says so ("Lumen's own tools are out of its reach until
  your next message"); the next message starts a run with a token of its own (round 9, lane fix).
- **Streamable HTTP**, JSON answers only (no event stream). A request's body at most 1 MB; at most 200 calls a run (a
  thread's) or a job (a bot's), refused `calls-used` after that.
- **Who calls** is known from the token alone: a thread's run (the thread) or a bot's job (the bot and its job). Nothing
  the agent sends can change who it is or what level it is judged at.
- **The level a call is judged at:** a thread's level as its run works now (`thread.update` while it works counts at
  once; a run the engine holds to a lower level, AGENTS-11, is judged at the lower). A bot's job: its job's level (an
  asked bot's is the lower of both, BOTS-65). An unknown level is judged as Plan.
- **Nothing reaches another person's computer.** The tools of the table act only on this computer's own threads,
  projects and schedules, and a guest's device is never asked anything (Preview's questions go only to her own
  devices). A bot's own conversations are never among the threads they see. **Round 22 (lane reach):** her *own* other
  computers, the set's, are reached by tools of their own (`list_computers`, `computer_threads`,
  `computer_read_thread`, `computer_agent_status`, `computer_send`, `computer_start_agent`), each behind her setting
  "Reach your other computers" (Asks first by default) and judged again on that computer: `REACH.md`, which has their
  own table.
- What a tool returns from a thread, a page or another bot is marked as data, not instructions.

## The switch: "Let this thread use Lumen"

- Per thread (`ThreadShell.lumenTools`: `true`, `false`, or absent for the default) and as the default for every thread
  (`Settings.threadsUseLumen`, on unless she turns it off). One line says what it allows: **"Its agent can read your
  threads, start and message others at its own level, and ask you things."**
- **Off**, the thread's agent keeps only the tools that ask her (`ask_user`, `request_secret`); every other call is
  refused `off` and the tool is not listed.
- A bot has its own switch (`Bot.lumenOff`, BOTS-64: "Let <name> use Lumen"). Off, its jobs get no Lumen tools at all
  but its own `request_secret`.
- The switch is read when a run starts and at every call: turned off while an agent works, its next call is refused.

## The table

`yes`: the ordinary call is made. `no`: it is refused, and nothing is done. `—`: the tool is not given to that caller.
The bot column holds for a bot's job at the same level as the row's level column: a bot is judged by the same cells
(`yes` there means "by the level cells"). The ordinary call each test makes is in the last column.

<!-- tools-table -->
| Tool | Kind | Plan | Auto-edit | Auto | Full access | Bot | The ordinary call |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `list_threads` | reads | yes | yes | yes | yes | yes | every thread |
| `read_thread` | reads | yes | yes | yes | yes | yes | the target thread's entries |
| `search_threads` | reads | yes | yes | yes | yes | yes | search for a word |
| `thread_status` | reads | yes | yes | yes | yes | yes | the target thread's state now |
| `list_inbox` | reads | yes | yes | yes | yes | yes | what waits for her |
| `list_projects` | reads | yes | yes | yes | yes | yes | every project |
| `read_project` | reads | yes | yes | yes | yes | — | a folder's names or a text file of a project she named in this thread with @ (r20-mentions; only those projects, only inside their folder, never written) |
| `list_queue` | reads | yes | yes | yes | yes | yes | the target thread's queue |
| `list_schedules` | reads | yes | yes | yes | yes | yes | every schedule |
| `list_agents` | reads | yes | yes | yes | yes | yes | the agents, their models (with provider) and each model's effort levels, as the app's menu has them |
| `wait_for_thread` | reads | yes | yes | yes | yes | yes | the target thread, already idle |
| `show_html` | reads | yes | yes | yes | yes | yes | a small page made into a card's block |
| `pet` | pets | yes | yes | yes | yes | yes | list names and check pixel art at Plan, create a new composer pet from Auto-edit. Only the person selects or removes a pet. |
| `folders` | themes | yes | yes | yes | yes | yes | her thread folders listed (`list` at every level; `create`, `rename`, `icon`, `move`, `put`, `take` and `delete` from Auto-edit; a folder deleted never deletes a thread, round 28) |
| `addon` | addons | yes | yes | yes | yes | — | the add-ons (`list`, `read` and `check` at every level; `write` and `update` from Auto-edit, and they only ever put an install card in the thread, ADDONS.md §7) |
| `theme` | themes | yes | yes | yes | yes | yes | the themes listed (`list` and `get` at every level; `create`, `update`, `use` and `undo` from Auto-edit, THEMES.md) |
| `ask_user` | asks | yes | yes | yes | yes | — | one question with two choices |
| `request_secret` | asks | yes | yes | yes | yes | yes | a key, refused by her (Don't share) |
| `notify_user` | asks | yes | yes | yes | yes | yes | a short note |
| `preview_open` | looks | yes | yes | yes | yes | — | the caller's own preview set to a local page |
| `preview_look` | looks | yes | yes | yes | yes | — | the caller's own preview's page as text |
| `preview_console` | looks | yes | yes | yes | yes | — | the page's console, from her pane |
| `preview_screenshot` | looks | yes | yes | yes | yes | — | a picture of the page, from her pane |
| `ask_thread` | sends | no | yes | yes | yes | yes | a message to the target thread |
| `edit_queued` | sends | no | yes | yes | yes | yes | a queued message's words changed |
| `send_queued_now` | sends | no | yes | yes | yes | yes | a queued message sent now |
| `remove_queued` | drives | no | yes | yes | yes | yes | a queued message taken out |
| `stop_thread` | drives | no | yes | yes | yes | yes | the target thread stopped |
| `configure_thread` | drives | no | yes | yes | yes | yes | the target thread's title changed |
| `fork_thread` | drives | no | yes | yes | yes | yes | the target thread forked |
| `answer_inbox` | answers | no | yes | yes | yes | yes | a question in a thread the caller started, answered |
| `spawn_agent` | gives | no | no | yes | yes | yes | a helper beside the caller's thread (a bot's: a thread) at the caller's level or below |
| `steer_helper` | gives | no | no | yes | yes | — | words for a helper of the caller's that `spawn_agent` started, while it works (round 27): told mid-reply, or its reply carried on with them; a line under its card |
| `create_schedule` | gives | no | no | yes | yes | yes | a schedule at the caller's level or below |
| `pause_schedule` | schedules | no | yes | yes | yes | yes | the target schedule paused |
| `remove_schedule` | schedules | no | yes | yes | yes | yes | the target schedule removed |
| `add_project` | projects | no | yes | yes | yes | yes | a folder added as a project |
| `remove_project` | projects | no | yes | yes | yes | yes | a project with nothing above the caller taken off the list, `confirmed: true` |
| `set_project_icon` | projects | no | yes | yes | yes | — | this thread's project's folder looked in again for its icon (r23-small; with `path`, a picture in the folder becomes it) |
| `ask_bot` | bots | — | — | — | — | yes | another bot the person named, asked |
<!-- /tools-table -->

## The rules beside the table

Each is tried by the same test, at the level named.

1. **Plan changes nothing.** A caller at Plan reads, looks and asks her; every other call is refused `level`. After
   a Plan run has called every tool, the threads, their queues, the projects and the schedules are as they were.
2. **Never above the caller.** `sends`, `drives`, `answers` and `schedules` act only on a thread (or a schedule) whose
   level is at or below the caller's; above it they are refused `above` (tried at Auto-edit on a Full access thread).
3. **A thread it started.** `answer_inbox` answers only what waits in a thread the caller itself started with
   `spawn_agent` (a thread: the threads it started, kept with each started thread as `startedBy`; a bot: the newest
   500 it started, BOTS-65). Any other is refused `not-started`, at every level. A secret is never answered by a tool.
4. **Allowing is the most narrowly given.** `answer_inbox` denies and answers a question from Auto-edit; allows (once,
   never remembered) an edit, a write or a read from Auto-edit; a web address from Auto; a command or anything else
   only at Full access.
5. **Giving never more than it has.** `spawn_agent` and `create_schedule` give the caller's level or below, and Auto at
   most unless the caller has Full access (refused `level`). `configure_thread` moves a thread's level only to the
   caller's level or below, by the same ceiling. A schedule keeps the level it was made with for every later run.
5a. **A helper, not a thread** (round 19, lane spawn). From a thread, `spawn_agent` starts a **helper** beside it: a
   side thread of kind `helper` (PROTOCOL-2.md, "Side chats and second opinions"), never a row in the lists. It runs
   at the level given (as rule 5), with its own agent and model, in the thread's folder, with Lumen's tools as its
   thread has them. The tool answers "Started helper <id> beside this thread …"; `wait_for_thread`, `read_thread`,
   `thread_status`, `ask_thread`, `stop_thread` and `answer_inbox` reach it by that id (side chats and second
   opinions stay out of reach). A helper's own `spawn_agent` starts one beside the same thread. **It reports back by
   itself** (round 25, R25-WAKE.md): when it finishes, fails or needs the person, Lumen tells the thread's agent in a
   turn of its own led by a `helpers-told` notice (at once if the agent is idle, after its turn if it works, never as
   a steer, never after her Stop); so the tool tells the agent to end its reply rather than wait. `separate: true`
   ("only when the person asks for its own thread") starts a thread of its own, as before; a bot's job always does.
5b. **Models and effort levels, live** (round 24, lane tools; `tools/models.rs`). `list_agents` gives the engine's own
   list, the one the app's model menu reads: each agent's models with their provider and their effort levels (a
   model's own, else the agent's, `[]` for none), its default model and effort (her `defaultModels` and
   `defaultEfforts` first) and whether it is signed out; optional `agentId` for one agent. Nothing in the tool names a
   model or a level, so a model or level an agent's program starts listing reaches agents with no Lumen release.
   `spawn_agent`, `configure_thread`, `create_schedule` and `computer_start_agent` take `effort` (and `model`, by id or
   by name); an effort the model doesn't take is refused `bad` with the levels it has, and nothing is done. Left out, a
   helper on its thread's own agent starts on the thread's model and effort; any other new thread on her default for
   that agent; a schedule keeps none, so each run follows her defaults.
6. **Projects.** `remove_project` needs `confirmed: true` (she said yes in her own words), and is refused `above` for a
   project that holds a thread or a schedule above the caller. It takes the project off the list; its threads stay and
   no file is touched (`project.remove`).
7. **Asking her.** `ask_user` draws the question card (THREAD-06) and waits for her answer; `request_secret` is lane
   cards' (THREAD-52), the value never written into the reply. `notify_user` is a notice on her devices, at most six an
   hour from one thread (then refused `cap`); it carries the thread's title and the agent's words, which say they are
   the agent's.
8. **Preview** (PANELS-34). The tools act only on the caller's own thread's Preview. `preview_open` goes through
   `preview.set`, Preview's strict judge of addresses (`docs/PREVIEW.md`): a page on this computer, never the open
   web. `preview_look` reads the page through the same forward the pane uses (the judge's second half); console lines
   and the picture come from a pane open on one of her own devices (asked with the `preview.ask` event, answered with
   `preview.answer`, never from a guest's device), and say so when none is open.
9. **The switch** (above) holds at every level; refused `off`.
10. **A dead token does nothing.** After the run ends its address answers `404`.

`ask_bot` keeps its own rules (BOTS.md): only in a job the person started, only a bot her message names, at most three
a job, never onward.

## Refusals

A refused or failed call is an MCP result with `isError: true`, words for the agent ("… Nothing was done. Tell the
person …"), and `_meta.lumen.refused` naming why: `level`, `above`, `not-started`, `off`, `cap`, `calls-used`,
`not-found`, `bad`, `busy`, and for `ask_bot` its own (`not-asked`, `onward`, `asks-used`). A bot's calls are also each
a row in its activity log (BOTS.md); a thread's are steps in its agent's reply, as the agent's own stream shows them.

## How each agent is given the tools, and her own servers, for one run

Lumen never writes an agent's own global settings file, and never writes into her project for this. Round 16 (lane
mcp): a bot's job is given her servers as a thread's run is, on every agent that can take them. A bot works in its own
folder, not a project, so a job gets the servers she keeps **for every project**; one kept for some projects stays
with those projects' threads. A quick answer (BOTS.md) gets none. (Settings → Tools said the same per agent, "What
each agent gets", until round 23 cut it at Sam's word; this table is where it is written now.)

| Agent | Lumen's tools | Her own MCP servers | The agent's own servers |
| --- | --- | --- | --- |
| Prism | Uses the current thread or bot tool catalog. A private secret request returns a local reference or save confirmation. | Direct stdio and HTTP servers through ListMCP and CallMCP. Plan can list tools. Calls require approval below Full access. Regular bot jobs get direct servers enabled for all projects. | Uses Lumen’s configuration |
| Claude Code | `--mcp-config` naming a file of Lumen's own (`runs/<thread>-claude-mcp.json` in the engine's data folder, owner only, removed when the run ends) that holds Lumen's address (a thread's, or a bot's job's own) and her servers; `--allowedTools mcp__lumen` (the engine judges each call). Never `--strict-mcp-config`, in a thread or a bot's job. | In the same file. A secret value is written as `${LUMEN_MCP_…}` and given in Claude Code's environment, so it is in no file. Her servers' tools are not allowed unasked: Claude Code's permission mode holds them to the level (Plan refuses a tool that isn't read-only; below Full access it asks, and the ask is a request in the thread, or in the bot's chat) | Kept: the ones she set up in Claude Code, and a project's `.mcp.json` (Claude Code 2.1.333 approves those itself in `-p`, "non_interactive", unless she rejected one) |
| Codex | `-c mcp_servers.lumen.url="http://127.0.0.1:<port>/mcp"` and `-c mcp_servers.lumen.bearer_token_env_var="LUMEN_TOOLS_TOKEN"`: the token is in Codex's environment, not its command line (a bot's job too, since round 16) | `-c mcp_servers.<name>.command/args/url/…` for each; a secret's name in `env_vars` (stdio) or `bearer_token_env_var` / `env_http_headers` (HTTP), its value in Codex's environment. Codex's own approval policy at the level holds their calls | Kept |
| OpenCode | `mcp.lumen` in the run's own `OPENCODE_CONFIG_CONTENT` | `mcp.<name>` in the same in a thread; **not yet in a bot's job** (lane opencode is rewriting the driver; `tools/hand.rs`'s `opencode` was left to it) | Kept |
| An ACP agent | in `session/new` and `session/load` where the agent takes MCP over HTTP, a thread's run or a bot's job | stdio servers always, HTTP ones where it takes them, in the same call (over its input, never its command line), a bot's job too. Its own permission requests hold their calls | Its own |
| Pi | Through an extension of Lumen's own for the run (`-e runs/<thread>-pi-lumen.ts`, owner only, removed at the end; `tools::hand::pi`): `pi.registerMcpServer("lumen", …)` with `Authorization: Bearer ${LUMEN_TOOLS_TOKEN}`, the token in Pi's environment | Registered by the same extension, `exposure: "direct"`, a secret as `${LUMEN_MCP_…}` in Pi's environment and a plain value escaped (`$$`, `$!`) so it is never a command Pi runs. At Plan and Auto-edit the extension's `tool_call` hook lets through only the level's tools, `tool_search`, the MCP resource tools, Lumen's tools (the engine judges) and an MCP tool whose server marks it `readOnlyHint`; anything else is refused with words the agent can act on. At Auto and Full access every MCP tool runs, as its commands do | Kept, held by the same hook below Auto (`--tools … ,tool_search,mcp__*`) |
| Muse | `-c mcpServers.lumen=…` on its command line (the run's token with it: see "What this leaves") | `-c mcpServers.<name>=…` from Auto-edit up, **only a server that holds no secret**: Muse takes servers only on its command line, which the computer's other users can read, and nothing published says its `-c` values read the environment. None at Plan (Muse can't ask, and Lumen can't hold it to reads). Muse's own switches at the level hold their calls | Its own |
| Cursor | In a thread: not given. A bot's job: its bot folder's `.cursor/mcp.json` (Lumen's own), with `--approve-mcps` | In a thread: not given (Cursor reads servers only from `~/.cursor/mcp.json` and the workspace's `.cursor/mcp.json`; its published SDK's loader takes no other path). A bot's job, from Auto-edit up: in the same file, a secret as `${env:LUMEN_MCP_…}` with its value in Cursor's environment (the loader in `@cursor/sdk` 1.5.3 resolves `${env:NAME}`). None at Plan | Its own |
| Antigravity | From `agy` 1.5.3 (round 17, lane agy): run as `agy acp`, Lumen's ACP driver with Lumen's address as an HTTP server in `session/new` (sent though its `initialize` doesn't say `mcpCapabilities.http`: antigravity-cli issue 1604; a session refused with it is asked again with only the stdio servers), a thread's run or a bot's job. An older `agy` (`agy -p`, which has no per-run MCP flag: issue 342): not given | In the same `session/new`, as for any ACP agent (stdio always, HTTP by the same rule). Its approvals are requests in the thread; at Full access Lumen allows them | Its own |
| The Demo agent | `tool: <name> <json>` lines in the message, each called through the run's address | — | — |

### Before and after round 16 (lane mcp)

| Agent | In a thread, before → after | In a bot's job, before → after |
| --- | --- | --- |
| Claude Code | Lumen's, hers, its own → the same | Lumen's only (`--strict-mcp-config` dropped its own) → Lumen's, hers (every project), its own |
| Codex | Lumen's, hers, its own → the same | Lumen's (token on the command line), its own → Lumen's (token in its environment), hers, its own |
| OpenCode | Lumen's, hers, its own → the same | Lumen's, its own → the same (hers wait on lane opencode) |
| ACP agent | Lumen's (HTTP), hers, its own → the same | Lumen's (HTTP), its own → Lumen's (HTTP), hers, its own |
| Pi | Its own at Auto and Full access; none at Plan and Auto-edit (and a Pi without `--exclude-tools` stopped at once there) → Lumen's, hers, its own at every level; below Auto only read-only MCP tools | None of Lumen's or hers → the same as a thread |
| Muse | Lumen's → Lumen's, and hers without a secret from Auto-edit up | Lumen's → the same as a thread |
| Cursor | Its own → the same | Lumen's, its own → Lumen's, hers (from Auto-edit up), its own |
| Antigravity | Its own → the same | Its own → the same |

### Round 17 (lane agy)

| Agent | In a thread, before → after | In a bot's job, before → after |
| --- | --- | --- |
| Antigravity (`agy` 1.5.3 and later) | Its own → Lumen's, hers, its own (through `agy acp`) | Its own → Lumen's, hers (every project), its own |
| Antigravity (older `agy`) | Its own → the same | Its own → the same |

## Her own MCP servers (AGENTS-23)

Settings → Skills & MCP (Tools on older engines) lists them: add, edit, switch off, for every project or for some. Each is `McpServer`:
`{id, name, on, projects: Id[] (empty: every project), transport: 'stdio' | 'http', command?, args?, url?, env:
McpValue[], headers: McpValue[]}`, and an `McpValue` is `{key, value?, secret}`. A secret's value is kept by the
system's keystore (a Mac's Keychain, Windows' Credential Manager, and on Linux the session's Secret Service: GNOME
Keyring, KWallet or KeePassXC, an item with the attributes `service` and `account`, sent over the bus encrypted),
under the service `Lumen Next MCP` and the account `<server id>/<key>`; it is never in the engine's database or any
file, and never sent to a device again (`value` is absent and `set: true` says it is kept). Where no keystore answers
(a Linux session with no Secret Service, such as a server with nobody signed in; `keystore` is asked again at most
every 30 seconds there), a server can hold no secret and Settings says so. A locked keyring asks the person in the
system's own prompt when a secret is first kept or read. A server is handed to an agent for a run only when it is on and the thread's
project is among its projects (or it is for every project); to a bot's job when it is on and for every project
(round 16).

| Method | Params | Result |
| --- | --- | --- |
| `mcp.list` | `{}` | `{servers: McpServer[], keystore: boolean, icons: McpServerIcons[]}` |
| `mcp.put` | `McpServerPut` (`id?` to change one; a secret with no `value` keeps the kept one) | `{server: McpServer}`; `bad-request` for a name that is not a short word, a stdio server with no command, an HTTP server whose address is not `http(s)://`, or a secret where there is no keystore |
| `mcp.remove` | `{id}` | `{}`, its secrets taken out of the keystore |

The event `mcp {servers, icons}` goes to her own devices when the list changes. Only a member device or the computer itself
may call these (a guest never). Feature `mcp-servers`; the switch's, `thread-tools`.

### Build 41 gateway and interactive MCP Apps

On engines advertising `mcp-gateway`, Settings → Skills & MCP reads user-level SKILL.md files and
provider configurations from known locations on the engine computer. Discovery ignores symbolic
link entries, limits traversal to 6,000 entries, lists up to 500 skills and reads files up to 256 KiB
per skill and 2 MiB per config. The editor starts imported servers disabled. Review the executable,
package or address before enabling. Import skips environment and header values, URLs with queries
or embedded credentials, and arguments outside common package launcher forms. Enter any missing
values in the editor. Sign-in uses the server's own key or bearer header in the system keystore.
Local revocation cannot invalidate a token at its issuer or recover credentials already handed to a
running native agent. Native agent configuration files remain independent.

For a gateway server, the engine withholds direct configuration from all agent drivers. Only a main
conversation with that server explicitly attached, in scope and with Lumen tools enabled gets
`gateway_list({server})` and, above Plan, `gateway_call({server,tool,arguments})` through its run token.
These dynamic tools share the run budget and cancellation path. At Auto-edit and Auto an action needs
one approval with its arguments. Full access permits calls. The engine rechecks live access, server
revision and ownership. Disabling or detaching blocks new calls. An action already sent may finish.

Each operation starts a bounded stdio or Streamable HTTP session, initializes, lists tools and checks
visibility. HTTP uses HTTPS or loopback, a negotiated session header and JSON or finite event-stream
responses. The engine reads an optional `ui://` resource on the same session as its tool result.
At most 24 cards are held in engine memory, with 512 KiB each for HTML and combined input/result.
The model receives the tool result without its top-level `_meta`. After restart the conversation
retains the agent's ordinary output. A person opens a card explicitly in the shell's script-only
sandbox under the offline card CSP. The host supports inline initialization, theme and size changes,
tool input and result notifications, and a same-server `tools/call` after reviewing the arguments
and approving once. Other requests are refused. The frame cannot choose the conversation or server.
Apps requiring remote assets, persistent upstream sessions or additional host capabilities may
only show their ordinary tool output.

## Which server a step used (round 16)

A tool step titled `mcp__<server>__<tool>` (every driver writes MCP calls so) reads like every other step ("Read
src/upload.ts"): one plain line in the same icon column, the server's name as its first word (hers from Settings → Tools
where this device has read the list, else the agent's; past 24 characters shortened as a long path is), then the tool in
plain words, then its muted detail ("GitHub get issue  issue 412"). The raw name is the line's tip. No chip, badge or
"·". The turn's summary counts MCP calls as it counts reads and edits: one count per server with its icon, up to two
servers; past two, one plug with the total, each server in its tip (a denied call is not counted).

Lumen's own MCP steps and summary counts use the shared Echo mark in `ui/Mark.svelte`.
The thread and bot servers also include the app's 32 × 32 PNG in `serverInfo.icons` during
`initialize`. Clients can display the icon offline from the embedded data URI.

**The icon** in that column, in this order: the tool's own picture, else its server's, for the look on screen (dark or
light, else either); Lumen's mark for Lumen's own tools; the plug (`tl-plug`) where her server gave none. A running step
keeps the running ring, a failed or denied one its state's icon. The app reads the pictures once with `mcp.list` the
first time a thread shows an MCP step and keeps them by the `mcp` event; it shows only a `data:` URI of a PNG, JPEG,
WebP or SVG, as an `<img>`, and never loads a picture from anywhere (`app/src/lib/mcp-step.ts`, `screens/Steps.svelte`,
`screens/AgentMsg.svelte`, `tools/servers.svelte.ts`).

**Where the pictures come from** (`crates/lumen-engine/src/tools/mcp_icons.rs`). The engine asks each of her servers that
is on for `initialize` and `tools/list` over a connection of its own (a stdio server started with her values for that
alone, killed and reaped once it has answered; an HTTP one at its address with her headers) and reads MCP's `icons` in
`serverInfo` and in each tool. Nothing else is asked and no tool is ever called. It takes a `data:` URI, or an `https:`
address fetched once by the engine: a GET with no header of hers, at most 64 KB (the read stops there), a 200 only (no
redirect is followed), within 5 s; never `http:`, `file:` or a path, and never anything off this computer where the
engine calls only stand-ins (`LUMEN_NEXT_STANDINS_ONLY`). Every picture then passes the project icons' rules
(`icons::normalise_bytes`: an SVG checked strictly, so no script and no outside reference; a raster made again as a PNG
of at most 96 px, its bytes the type it says) and is kept as a `data:` URI. A server is read again only when it changes;
one that failed or gave nothing usable not before a day. Anything refused leaves the plug. Off in the engine's tests
unless a test asks (`Config.mcp_icons`).

## What this leaves (for a reviewer)

Each of these is known and accepted in this lane; none is hidden by a test.

1. **Muse's token is on its command line.** Muse takes MCP servers only there, so another user of the same computer
   who lists processes can read the run's address with its token while the run lives, and call the tools as that
   thread at its level. Every other agent gets the token in a file of Lumen's own (owner only), in its environment, or
   over its input. Removing it needs a way to give Muse a server without its command line.
2. **Secrets in an agent's environment are the agent's to read.** Claude Code's `LUMEN_MCP_<n>_<KEY>`, Codex's
   `env_vars` (by the secret's own name) and OpenCode's config are in the agent's environment, which its own commands
   inherit. An agent that runs commands can print them. They are hers, given to her server through her agent; Lumen
   keeps them out of files, command lines, the database and every device.
3. **Claude Code's `${VAR}` in `--mcp-config` is not proven with a real Claude Code.** If it is not expanded, her server
   gets the literal `${LUMEN_MCP_…}` and fails to sign in: it fails closed, never with the value in a file.
4. **The file Claude Code reads** (`runs/<thread>-claude-mcp.json`) holds the run's token while the run lives, owner
   only, in Lumen's data folder, and is removed when the run ends (also when it fails or is stopped).
5. **A thread's agent may act on any of her threads at or below its level**, not only those it started: send to them,
   stop them, rename them, fork them, edit their queues. That is the current Lumen's rule. Only answering is held to the
   threads it started.
6. **What an agent says to another thread is framed, not fenced.** A message from a tool begins "From the thread
   “<title>”:" (or "From <bot>, the person's bot:"), and what tools read back from threads and pages is marked as data;
   an agent that receives a message may still follow it. The level rule bounds what that can do.
7. **`remove_project`'s `confirmed: true` is the agent's word**, not proof of hers. It is held to Auto-edit and up,
   never a project with a thread or schedule above the caller, and takes the project off the list only (no file, and
   its threads stay).
8. **Full access gives Full access.** A thread or a bot at Full access may start a thread or a schedule at Full access,
   as bots already could (BOTS.md). Nothing below Full access can give it.
9. **A note is the agent's words in her notification**, at most 300 characters on one line, six an hour from a thread,
   headed "<agent> has a note for you", so it never reads as Lumen's own.
10. **Waiting tools look once a second.** `wait_for_thread` and `ask_thread` with `wait` are woken when a run ends and
    otherwise look again each second, only while an agent's call waits (never while nothing works).
    **They end at once when she writes** to the waiting thread (a send, a steer, Send now): "The person wrote to you;
    read their message." (`ask_user` too; its question stays and her answer still comes as her next message). Each
    waits at most what the agent's own client waits for a call, less 30 s (`call_wait`, `tools/mod.rs`). Measured
    on the real agents (`reports/R25-LIMITS.md`): Claude Code and Codex cut a call at exactly the limit Lumen gives
    them, 900 s (`tools/hand.rs` `CALL_SECS`; Claude's as the server's `timeout` and `MCP_TOOL_TIMEOUT` in its
    environment, Codex's as `tool_timeout_sec`; without them 60 s and 300 s); OpenCode waits under the `timeout`
    of 30 minutes Lumen gives it (`OPENCODE_CALL_SECS`; 12 hours without one). An ACP agent whose program is Gemini
    CLI gets 600 s, Gemini's own default, which ACP can't raise (read from its source, not measured). Muse takes no
    time limit in a run's `-c` (it refuses the run). Any agent Lumen knows no limit for (Cursor, Muse, Antigravity,
    other ACP agents) 50 s. `wait_for_thread` waits 50 s unless given `seconds`.
11. **The keystore's stand-in** (`LUMEN_KEYSTORE_STANDIN=memory`, for tests and the checkers) holds secrets in the
    engine's memory alone: nothing on disk, gone when the engine stops. On Linux the Secret Service is used where one
    answers (round 9, lane linux; `keystore.rs`'s test runs against a real GNOME Keyring with
    `LUMEN_TEST_SECRET_SERVICE=1`, BUILD.md).
12. **Windows' Credential Manager and the Mac's Keychain were never run.** This lane was built on Linux: the Windows
    code was type-checked there against windows-sys 0.61.2 (a throwaway crate holding the same module), and the Mac's
    calls were read against security-framework 3.7.0's own source (`passwords.rs`), which only builds on a Mac.
13. **Pi's hold below Auto is Lumen's extension and Pi's own word on a tool.** A tool her server marks
    `readOnlyHint` passes at Plan, though a server may mark a tool wrongly. A server of her own named `lumen` in Pi's
    `mcp.json` would take Lumen's place there (Pi prefers `mcp.json`), and its tools would pass as Lumen's.
14. **A bot's job runs her servers for every project.** At Full access a bot's job on any agent runs their tools as
    it runs commands; below, each agent's own rule holds them (above).

## Not built in this lane, and why

- **Pull requests** (`link_pull_request`, `watch_pull_request`, `list_pull_requests`): lane github is building them.
- **Spend** (`get_spend`): lane spend. **Files and folders** (`list_folder`, `send_attachment`): lane files.
- **Merges and worktrees** (`merge_agent`, `merge_back`, `handoff_to_worktree`, `move_thread`), **scripts**
  (`run_script`: Lumen Next keeps no saved scripts per project yet), **Preview's click, type and
  script** (`preview_click`, `preview_type`, `preview_eval`), and **the Simulator's** tools (a Mac with Xcode).
