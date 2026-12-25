# Writing a good Lumen add-on

For agents (and people) writing add-ons with Lumen's `addon` tool. The contract is `docs/ADDONS.md`; this is how to
use it well. The `addon` tool answers this guide with `read` and id `guide`.

## 1. Your screens get Lumen's theme for free

Write plain HTML. Lumen puts its kit into every add-on frame before your own styles: headings, paragraphs, links,
buttons (Lumen's keys; `class="secondary"` for the quiet one), inputs, selects, textareas, checkboxes, tables, lists,
`code` and `pre`, `details`, `progress`, the focus ring and the scrollbars already look like Lumen in whatever theme is
on (Next light or dark, Phosphor, or one she made), and they change live when she switches. You get that only if you
leave them alone.

- For your own CSS use only tokens: `var(--color-tx)` text, `var(--color-m1)` and `var(--color-m2)` quieter text,
  `var(--color-g)` the ground, `var(--color-s1)` and `var(--color-s2)` raised grounds, `var(--color-rule)` lines,
  `var(--color-acc)` and `var(--color-acc-tx)` the accent, `var(--color-green)`, `var(--color-red)`,
  `var(--color-amber)` for states; fonts `var(--font-sans)`, `var(--font-mono)`, `var(--font-title)`; corners
  `var(--radius)` (or `calc(var(--radius) * 2)`, or 0); spacing `calc(var(--spacing) * n)`.
- Lay things out as you like (flex, grid, gaps, padding, borders of 1 px in `var(--color-rule)`): that is yours.
- Icons: `<lumen-icon name="refresh-cw"></lumen-icon>` or `lumen.icon("refresh-cw")`, with Lumen's icon names. They
  redraw in the theme's icon set (Phosphor's pixel icons under Phosphor). An SVG file of your own colours itself with
  `currentColor` only.
- **Refused by `check`**, each with the token to use: a literal colour (`#333`, `rgb()`, `white`; also as a `var()`
  fallback), a `font-family` that isn't `var(--font-…)`, a radius not made from `var(--radius)`, `!important` on
  those, `@import`, `@font-face`.
- Don't draw a frame of your own: the pane's or card's title, border, keys and resizing are Lumen's.

## 2. Pick the smallest part that does the job

| She wants | Part | Logic? |
| --- | --- | --- |
| a page beside the thread or a global view | `pane` | no (yes if it needs data from a service) |
| something drawn inside a reply | `card`: an agent writes ```` ```addon:<add-on>/<card> ```` and the block's text is the card's | no |
| a slash command | `command` with a `template`; with a `handler` only when the text must be computed | `handler` only |
| a saved prompt | `template` | no |
| a word on Inbox rows | `badge` | yes |
| a meter beside the agents' usage | `usage` | yes |
| something to happen when a turn finishes, a file changes, on a schedule | `hook` | yes |
| a tool every agent can call | `tools` | yes |
| a key on a notification | `notify-action` | yes |
| "Lumen" in the phone's share sheet | `share` | no |
| a new look | `look` (a `lumen-theme/1` file; its id is the add-on's id or starts with it and `-`) | no |

Name devices with `on`: a hook that runs commands is `["computer"]`; a share target is `["phone", "fold"]`.

## 3. Ask for little, and say why in the description

Every permission is shown to her in words on the install card, and an add-on someone else shared shows its screens only
until she grants more. So:

- `threads: "read"` to read, `"write"` only if it posts (a post shows as the add-on's, never hers or an agent's).
- `net` lists exact hosts (`api.vercel.com`), not `*` and never a scheme. Nothing is fetched until she grants a host.
- `secrets` are names she types values for on the add-on's page. Use them only as `{{secret:NAME}}` in a
  `lumen.fetch` header or body, in logic. You never see the value; neither do screens, phones or logs.
- `commands: true` runs a command in a project, and **it asks her exactly as an agent's command does**, at that
  project's level. An add-on can never allow, deny or answer a request, change an access level, add an allow rule or
  skip a question; don't try to work around a card, design for it ("Each run asks you first").
- `check` refuses a permission asked for and never used, and a use without the permission.

## 4. Logic: small, async, and quick to answer

`logic.js` runs only on the computer, in a sealed sandbox: 64 MiB, 2 s of CPU per call, no network but `lumen.fetch`,
no clock but `lumen.now()` (so `new Date(lumen.now())`, never `Date.now()` or `new Date()`), no `atob` (`lumen.fetch`
answers `{status, headers, body, base64}`: `body` is the text when it reads as UTF-8, else base64 with `base64: true`,
which you decode yourself; the examples carry a small `bodyText`), no timers. Logic keeps nothing between calls but
`lumen.storage`: every call starts fresh. Handlers are top-level
functions named by the parts; they get `(event, args)` and may be `async`.

- A screen's `lumen.call(handler, args)` answers within 2 s. For long work (a test run waiting for her Allow), start
  it, return `{started: true}` and report back with `lumen.say(partId, data)`, which the screen hears with
  `lumen.on("say", fn)`.
- Keep state in `lumen.storage` (1 MiB). Guard against running twice (a "running" mark with a time it goes stale).
- Throw an `Error` with words she can act on ("Set DEPLOY_TOKEN again on this add-on's page"): Lumen shows them.
- Idle stays at zero: no polling from screens. Read again on `visibilitychange`, `lumen.on("thread")` or a Refresh
  key; let `badge` and `usage` parts poll at their `every`.

## 5. Check before you write

Call `addon` with `action: "check"` and the whole manifest and files: it answers every problem at once with its
field. Fix them all, check again, then `write` (it puts the install card in the thread; nothing runs until she
allows it). `update` makes a new version; one that asks for a new permission or part kind waits for her again.

## 6. Three worked examples

All three ship with Lumen (Settings → Add-ons → Examples; their files are in `crates/lumen-engine/addons/examples/`).

### Checklist: a card, nothing asked

An agent writes a plan as ```` ```addon:checklist/list ```` with `- [ ] step` lines; the card draws it with
checkboxes she can tick, kept per reply by `lumen.storage`. It asks for no permission at all, so it works whole even
when someone shares it with her (screens only).

```json
{ "format": "lumen-addon/1", "id": "checklist", "name": "Checklist", "version": "1.0.0",
  "description": "Turns an agent's ```addon:checklist/list block into a checklist you can tick, kept on every device.",
  "author": "Lumen", "licence": "MIT", "credits": [], "icon": "icon:list-checks",
  "parts": [
    { "kind": "card", "id": "list", "on": ["all"], "title": "Checklist", "entry": "list.html", "height": 160 },
    { "kind": "template", "id": "as-checklist", "title": "Plan as a checklist",
      "text": "Before you start, write the plan as a checklist I can tick: a fenced block that opens with ```addon:checklist/list, one step per line, each starting with \"- [ ] \"." },
    { "kind": "share", "id": "from-share", "on": ["phone", "fold"], "title": "Checklist", "thread": "pick",
      "prompt": "Make a checklist of the steps in this, as a fenced block that opens with ```addon:checklist/list …:\n\n{{shared}}" }
  ],
  "permissions": {} }
```

`list.html` is plain HTML: an `h1`, a `progress`, `input type="checkbox"` in `label`s. Its only CSS is layout and two
tokens:

```css
li.on label span { color: var(--color-m2); text-decoration: line-through; }
li.note { color: var(--color-m1); }
```

It reads `lumen.block.text`, keys its ticks by `lumen.block.entryId` and a hash of the text (so an edited block starts
fresh), and calls `lumen.resize()` after drawing.

### Standup: a command whose text is computed

`/standup` (or `/standup 3` for three days) puts a standup in the composer from the threads that moved. It only reads
threads, and it never sends: she decides.

```json
"logic": "logic.js",
"parts": [ { "kind": "command", "id": "standup", "name": "standup", "handler": "standup",
             "description": "Draft today's standup from the threads that moved (add a number of days to look further back)" } ],
"permissions": { "threads": "read" }
```

```js
async function standup(event, args) {
  const n = Math.max(1, Math.min(14, parseInt(String(args?.args ?? args ?? ""), 10) || 1));
  const threads = (await lumen.threads.list({ limit: 200 })) || [];
  // … sort into Done, Doing and Stuck by run state and attention …
  return [`Standup for ${new Date(lumen.now()).toISOString().slice(0, 10)}`, "", "Done", …].join("\n");
}
```

The day comes from `lumen.now()`, never `Date.now()`.

### OpenRouter credits: a meter through the proxy with a secret

```json
"logic": "logic.js",
"parts": [ { "kind": "usage", "id": "credits", "label": "OpenRouter", "handler": "credits", "every": 600 } ],
"permissions": { "net": ["openrouter.ai"], "secrets": ["OPENROUTER_API_KEY"] }
```

```js
async function credits() {
  const r = await lumen.fetch("https://openrouter.ai/api/v1/credits", {
    headers: { Authorization: "Bearer {{secret:OPENROUTER_API_KEY}}" },
  });
  if (r.status === 401 || r.status === 403) throw new Error("OpenRouter refused the key: set OPENROUTER_API_KEY again on this add-on's page.");
  if (r.status !== 200) throw new Error("OpenRouter answered " + r.status + ".");
  const d = JSON.parse(bodyText(r)).data;               // the text, or base64 that bodyText decodes (UTF-8)
  return { used: d.total_usage, limit: d.total_credits, unit: "USD" };
}
```

One host, one secret, one part. Ten minutes between reads is plenty for a credit balance.

## 7. The other examples

- **Today**: a global `pane` of today's threads (needs you, working, finished); `threads: "read"`, no logic.
- **Run tests**: a `hook` on `turn.finished` (computer only) that runs the command she set for the project and posts
  the result, a `pane` to set the command, and a `badge` with the last result; `threads: "write"`, `commands`,
  `notify`. Each run asks her first.
- **Deploy status**: a `pane` of the latest Vercel or Netlify deploys, through logic and `lumen.fetch` with
  `DEPLOY_TOKEN`; asks for `api.vercel.com` and `api.netlify.com`, and fetches nothing until she grants one.
- **Paper**: a `look`: a theme carried by an add-on. It goes into Settings → Appearance as any theme does; a new version
  of the add-on with a changed theme updates it; removing the add-on keeps the theme as hers or removes it, as she
  chooses.
