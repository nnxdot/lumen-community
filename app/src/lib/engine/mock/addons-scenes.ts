// Round 19's join: the add-ons each lane's checker draws, as scenes of the one mock (`addons.ts`), all in lane
// addons-core's shapes (`../../addons/types.ts`). `?addons=demo` is lane screens' (panes, a card, commands, a badge and
// a meter, an imported pane, a phone-only pane, one switched off); `?addons=phone` lane phone's (share parts and
// panes); lane manage's scenes are in `addons.ts`. Made-up data only: nothing here reaches the network.
import type { AddonInfo } from '../../addons/types';

export interface Stand {
  info: AddonInfo;
  /** Its files by path, base64, `addon.json` among them. */
  files: Record<string, string>;
}

const b64 = (s: string) => btoa(String.fromCharCode(...new TextEncoder().encode(s)));

const TODAY_HTML = `<!doctype html>
<html><head><title>Today</title><link rel="stylesheet" href="today.css"></head>
<body>
<h1><lumen-icon name="calendar-clock"></lumen-icon> Today</h1>
<p class="muted">The threads you touched today, newest first.</p>
<ul id="list"><li>Reading…</li></ul>
<p><button class="primary" id="again">Read again</button> <button id="second">Second key</button> <button disabled>Off</button></p>
<p><input id="filter" placeholder="Filter by title"></p>
<p><select><option>Every project</option><option>Lumen</option></select></p>
<p><textarea placeholder="A note for today"></textarea></p>
<p><label><input type="checkbox" checked> Only mine</label> <label><input type="radio" name="r" checked> Today</label> <label><input type="radio" name="r"> This week</label></p>
<p><progress value="40" max="100"></progress></p>
<table><thead><tr><th>Thread</th><th>Agent</th></tr></thead><tbody id="rows"></tbody></table>
<pre><code>lumen.threads.list({ limit: 8 })</code></pre>
<details><summary>What this pane can see</summary><p>Threads, read only. Nothing else.</p></details>
<hr>
<p><a href="#top">A link</a> and <code>inline code</code> and <kbd>Ctrl</kbd></p>
<script src="today.js"></script>
</body></html>`;
const TODAY_CSS = `.stamp { color: var(--muted); font-family: var(--font-mono); font-size: 12px; }
#list li { margin: 2px 0; }`;
const TODAY_JS = `window.__loadedAt = performance.now();
window.__themes = [];
lumen.on('theme', function (t) { window.__themes.push(t.mode + ':' + t.name); });
function draw() {
  lumen.threads.list({ limit: 8 }).then(function (ts) {
    var ul = document.getElementById('list'), rows = document.getElementById('rows');
    ul.textContent = ''; rows.textContent = '';
    ts.forEach(function (t) {
      var li = document.createElement('li'); li.textContent = t.title || 'Untitled'; ul.appendChild(li);
      var tr = document.createElement('tr'); var a = document.createElement('td'); a.textContent = t.title || 'Untitled';
      var b = document.createElement('td'); b.textContent = t.agentName; tr.appendChild(a); tr.appendChild(b); rows.appendChild(tr);
    });
    window.__listed = ts.length;
  }, function (e) { document.getElementById('list').textContent = e.message; window.__listed = -1; });
}
document.getElementById('again').addEventListener('click', function () { window.__clicks = (window.__clicks || 0) + 1; draw(); });
draw();`;

const CHECK_HTML = `<!doctype html><html><head><style>
ul { list-style: none; padding: 0; margin: 0; }
li { display: flex; align-items: center; gap: var(--space-s); padding: var(--space-s) 0; border-bottom: var(--rule-width) solid var(--rule); }
li.done span { color: var(--muted); text-decoration: line-through; }
body { padding: var(--space) var(--space-l); }
</style></head><body><ul id="ul"></ul><p class="muted" id="sum"></p>
<script>
var items = (lumen.block && lumen.block.text || '').split('\\n').map(function (l) { var m = /^\\s*[-*]\\s*\\[( |x)\\]\\s*(.*)$/i.exec(l); return m ? { done: m[1].toLowerCase() === 'x', text: m[2] } : null; }).filter(Boolean);
function sum() { document.getElementById('sum').textContent = items.filter(function (i) { return i.done; }).length + ' of ' + items.length + ' done'; }
items.forEach(function (it) {
  var li = document.createElement('li'); if (it.done) li.className = 'done';
  var c = document.createElement('input'); c.type = 'checkbox'; c.checked = it.done;
  c.addEventListener('change', function () { it.done = c.checked; li.className = c.checked ? 'done' : ''; sum(); lumen.storage.set('list', items).catch(function () {}); });
  var s = document.createElement('span'); s.textContent = it.text; li.appendChild(c); li.appendChild(s); document.getElementById('ul').appendChild(li);
});
sum();
window.__block = lumen.block;
</script></body></html>`;

const PROBE_HTML = `<!doctype html><html><body><h2>Shared pane</h2><p id="t">Asking…</p><script>
lumen.thread.current().then(function () { document.getElementById('t').textContent = 'Read a thread'; window.__probe = 'read'; }, function (e) { document.getElementById('t').textContent = e.message; window.__probe = 'refused:' + e.message; });
</script></body></html>`;

const PHONE_HTML = `<!doctype html><html><body><h2>On a phone only</h2><p>This pane names the phone.</p></body></html>`;

function bundle(files: Record<string, string>, manifest: unknown) {
  const out: Record<string, string> = { 'addon.json': b64(JSON.stringify(manifest)) };
  for (const [k, v] of Object.entries(files)) out[k] = b64(v);
  return out;
}

const base = (id: string, name: string, over: Partial<AddonInfo>): AddonInfo => ({
  installedAt: 0,
  updatedAt: 0,
  id,
  name,
  version: '1.0.0',
  description: '',
  author: 'Sam',
  licence: 'MIT',
  credits: [],
  origin: 'mine',
  hash: `h-${id}-1`,
  parts: [],
  asked: {},
  granted: {},
  enabled: true,
  devices: {},
  ...over,
});

function screensScene(): Stand[] {
  const today = base('today', 'Today', {
    icon: 'icon:calendar-clock',
    description: 'A pane of the threads you touched today.',
    parts: [{ kind: 'pane', id: 'today', on: ['all'], title: 'Today', active: true, entry: 'today.html', scope: 'global', icon: 'icon:calendar-clock' }],
    asked: { threads: 'read' },
    granted: { threads: 'read' },
  });
  const checklist = base('checklist', 'Checklist', {
    icon: 'icon:list-checks',
    parts: [{ kind: 'card', id: 'list', on: ['all'], title: 'Checklist', active: true, entry: 'list.html', height: 120 }],
  });
  const standup = base('standup', 'Standup', {

    origin: 'agent',
    parts: [
      { kind: 'command', id: 'standup', on: ['all'], name: 'standup', active: true, description: "Write today's standup", template: "Write today's standup for {{project.name}} from this thread ({{thread.title}}), {{date}}. Also: {{args}}" },
      { kind: 'command', id: 'summary', on: ['all'], name: 'summary', active: true, description: 'Sum up this thread', handler: 'summary' },
      { kind: 'template', id: 'notes', on: ['all'], title: 'Daily notes', active: true, text: 'Notes for {{date}}: what changed, what is next, what is stuck.' },
    ],
  } as Partial<AddonInfo>);
  const deploy = base('deploy', 'Deploy status', {
    icon: 'icon:globe',
    parts: [
      { kind: 'badge', id: 'state', on: ['all'], active: true, handler: 'state' },
      { kind: 'usage', id: 'credit', on: ['all'], label: 'OpenRouter credit', active: true, handler: 'credit' },
    ],
    asked: { net: ['openrouter.ai'], secrets: ['OPENROUTER_KEY'] },
    granted: { net: ['openrouter.ai'], secrets: ['OPENROUTER_KEY'] },
  });
  const shared = base('shared', 'Shared pane', {
    origin: 'imported',
    author: 'Someone else',
    parts: [{ kind: 'pane', id: 'probe', on: ['computer'], title: 'Shared pane', active: true, entry: 'probe.html', scope: 'thread' }],
    asked: { threads: 'read' },
    granted: {},
  });
  const phone = base('pocket', 'Pocket', {
    parts: [{ kind: 'pane', id: 'pocket', on: ['phone'], title: 'Pocket', active: true, entry: 'pocket.html', scope: 'global' }],
  });
  const off = base('sleepy', 'Sleepy', { enabled: false, parts: [{ kind: 'pane', id: 'z', on: ['all'], title: 'Sleepy', active: true, entry: 'z.html', scope: 'global' }] });
  const mk = (info: AddonInfo, files: Record<string, string>): Stand => ({ info, files: bundle(files, { format: 'lumen-addon/1', id: info.id, name: info.name, version: info.version, parts: info.parts }) });
  return [
    mk(today, { 'today.html': TODAY_HTML, 'today.css': TODAY_CSS, 'today.js': TODAY_JS }),
    mk(checklist, { 'list.html': CHECK_HTML }),
    mk(standup, {}),
    mk(deploy, {}),
    mk(shared, { 'probe.html': PROBE_HTML }),
    mk(phone, { 'pocket.html': PHONE_HTML }),
    mk(off, { 'z.html': '<p>z</p>' }),
  ];
}


export { screensScene };

const PH_TODAY = `<!doctype html><html><body>
<h1>Today</h1>
<p>Three threads moved today. The newest first.</p>
<ul><li>Fix the flaky upload test</li><li>Write the release notes</li><li>Look at the Fold's crease</li></ul>
<p><button class="primary" id="go">Write the standup</button> <button id="later">Later</button></p>
<label>Note <input id="note" placeholder="Anything to add"></label>
<p id="said"></p>
<script>
  document.getElementById('go').onclick = () => { document.getElementById('said').textContent = 'Asked the computer.'; };
</script>
</body></html>`;

const PH_DEPLOY = `<!doctype html><html><body>
<h1>Deploy</h1><p>Last deploy: <b>ready</b>, 4 minutes ago.</p><pre>build 812 · main · 2m 11s</pre>
<p><button class="primary">Open the log</button></p></body></html>`;

const man = (parts: unknown[]) => b64(JSON.stringify({ format: 'lumen-addon/1', parts }));

const PHONE_LIST: Partial<AddonInfo>[] = [
  {
    id: 'today', name: 'Today', version: '1.0.0', author: 'Lumen', icon: 'icon:calendar', origin: 'mine', hash: 'h-today', enabled: true, devices: {},
    granted: { threads: 'read' },
    parts: [
      { kind: 'pane', id: 'today', on: ['all'], title: 'Today', active: true },
      { kind: 'share', id: 'clip', on: ['phone', 'fold'], title: 'Summarise this', active: true },
    ],
  },
  {
    id: 'deploy', name: 'Deploy status', version: '1.2.0', author: 'Sam', origin: 'agent', hash: 'h-deploy', enabled: true, devices: {},
    granted: {},
    parts: [
      { kind: 'pane', id: 'status', on: ['phone', 'fold', 'computer'], title: 'Deploy', active: true },
      { kind: 'share', id: 'bug', on: ['phone'], title: 'Report a bug', active: true },
      { kind: 'share', id: 'computer-only', on: ['computer'], title: 'Never on a phone', active: true },
    ],
  },
  {
    id: 'shared-one', name: 'Someone’s add-on', origin: 'imported', hash: 'h-shared', enabled: true, granted: {},
    parts: [{ kind: 'notify-action', id: 'go', title: 'Go', active: false, why: 'screens only until you grant more' }, { kind: 'share', id: 'off', title: 'Turned off part', active: false }],
  },
  { id: 'disabled', name: 'Off', origin: 'mine', hash: 'h-off', enabled: false, parts: [{ kind: 'share', id: 's', title: 'Disabled add-on', active: true }] },
];

const PHONE_FILES: Record<string, Record<string, string>> = {
  today: {
    'addon.json': man([
      { kind: 'pane', id: 'today', title: 'Today', entry: 'today.html', scope: 'global' },
      { kind: 'share', id: 'clip', title: 'Summarise this', prompt: 'Summarise this for me in five lines:\n\n{{shared}}', thread: 'new' },
    ]),
    'today.html': b64(PH_TODAY),
  },
  deploy: {
    'addon.json': man([
      { kind: 'pane', id: 'status', title: 'Deploy', entry: 'deploy.html', scope: 'thread' },
      { kind: 'share', id: 'bug', title: 'Report a bug', prompt: 'A bug report from my phone ({{date}}):\n\n{{shared}}', thread: 'pick' },
    ]),
    'deploy.html': b64(PH_DEPLOY),
  },
};

function manifestOf(id: string): { id: string }[] {
  const m = PHONE_FILES[id]?.['addon.json'];
  if (!m) return [];
  try {
    return (JSON.parse(new TextDecoder().decode(Uint8Array.from(atob(m), (c) => c.charCodeAt(0)))) as { parts?: { id: string }[] }).parts ?? [];
  } catch {
    return [];
  }
}

export function phoneScene(): Stand[] {
  return PHONE_LIST.map((a) => ({
    // Every field of each part, as the engine's list carries them (ADDONS.md §11): the manifest's beside the list's.
    info: { version: '1.0.0', asked: {}, granted: {}, devices: {}, installedAt: 0, updatedAt: 0, ...a, parts: (a.parts ?? []).map((p) => ({ on: ['all'], ...manifestOf(a.id as string).find((q) => q.id === p.id), ...p })) } as AddonInfo,
    files: PHONE_FILES[a.id as string] ?? {},
  }));
}
