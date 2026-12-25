<script module lang="ts">
  import type { EngineInfo, McpDiscovery } from '../protocol/types';

  // A new engine snapshot on reconnect starts a new cache. Keep only skill
  // summaries across visits, never file bodies or importable server settings.
  type Scan = { skills?: McpDiscovery['skills']; pending?: Promise<McpDiscovery> };
  const scans = new WeakMap<EngineInfo, Scan>();
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { useApp } from '../state/context';
  import type { McpCandidate, McpServer } from '../protocol/types';
  import SkillRows from './SkillRows.svelte';
  import { attachment, imports, matches, skillGroups } from './gateway';
  import { mcp } from './servers.svelte';
  import ServerAsk from './ServerAsk.svelte';
  import AgentIcon from '../ui/AgentIcon.svelte';
  import Icon from '../ui/Icon.svelte';

  const app = useApp();
  const session = app.guest ? null : app.info;
  const cache: Scan = (session && scans.get(session)) || {};
  if (session) scans.set(session, cache);
  let installed = $state.raw(cache.skills);
  let candidates = $state.raw<McpCandidate[]>();
  let busy = $state(true);
  let problem = $state('');
  let query = $state('');
  let selected = $state('');
  let body = $state('');
  let candidate = $state<McpCandidate>();
  let changing = $state(false);
  let threadId = $state('');
  let filter = $state('');
  const threads = $derived([...app.shells.values()].filter(t => app.machine(t.machineId)?.self !== false && !t.sideOf && !app.isBot(t.agentId)).sort((a,b) => b.updatedAt - a.updatedAt));
  const choices = $derived(threads.filter(t => matches(filter, t.title, app.agentName(t.agentId))));
  const thread = $derived(choices.find(t => t.id === threadId));
  const skills = $derived(skillGroups(installed ?? [], query));
  const servers = $derived(imports(candidates ?? []));
  const provider = (source: string) => source === 'Claude Code' ? 'claude' : source.toLowerCase();
  const excerpt = (text: string) => text.replace(/\\n|\s+/g, ' ').trim();
  onMount(() => {
    threadId = app.detail?.id ?? '';
    void scan();
  });
  async function scan() {
    busy = true;
    // Explicit refresh drops the old file body. A skill opened during the
    // scan stays open as long as it's still present in the fresh inventory.
    problem = selected = body = '';
    try {
      cache.pending ??= app.engine.call('mcp.discover', {}).finally(() => { cache.pending = undefined; });
      const result = await cache.pending;
      installed = cache.skills = result.skills;
      candidates = result.candidates;
      if (!installed.some(skill => skill.id === selected)) selected = body = '';
    }
    catch {
      candidates = undefined;
      problem = installed ? 'Could not refresh. Showing the previous skill list.' : 'Could not read installed skills or provider settings.';
    }
    finally { busy = false; }
  }
  async function show(id: string) {
    selected = selected === id ? '' : id;
    body = '';
    if (!selected) return;
    try {
      const result = await app.engine.call('mcp.discover', { skill: id });
      if (selected === id) body = result.body || 'Empty skill file.';
    } catch { if (selected === id) body = 'Could not read this skill. Refresh the list.'; }
  }
  async function attach(s: McpServer, attached: boolean) {
    if (!thread || changing) return;
    changing = true;
    try { await app.engine.call('mcp.attach', { id: s.id, threadId: thread.id, attached }); }
    catch (e) { app.fail(e); }
    finally { changing = false; }
  }
</script>

<div class="hdr tlh">
  <h4 class="hd">Installed skills{installed ? ` · ${skills.length}` : ''}</h4>
  <button class="btn out k" disabled={busy} aria-busy={busy} onclick={scan}><Icon name="refresh-cw" size={15} />Refresh</button>
</div>
<input class="field gw" type="search" aria-label="Search installed skills" placeholder="Search by skill, provider or path" bind:value={query} />
{#if problem}<p class="snote out" role="status">{problem}</p>{/if}
{#if !installed && busy}
  <SkillRows list label="Looking for installed skills…" />
{:else if installed}
  <div class="card gwlist">
    {#each skills as group (group[0].id)}
      {@const active = group.find(s => s.id === selected)}
      {@const skill = active ?? group[0]}
      <button class="entry k" aria-expanded={!!active} onclick={() => show(skill.id)}>
        <span class="provider"><AgentIcon agentId={provider(skill.source)} size={18} /></span>
        <span class="summary">
          <strong>{skill.name}</strong>
          <span class="source">{skill.source}{group.length > 1 ? ' · ' + group.length + ' locations' : ''}</span>
          {#if skill.description && !active}<span class="excerpt">{excerpt(skill.description)}</span>{/if}
        </span>
        <Icon name={active ? 'chevron-down' : 'chevron-right'} size={16} />
      </button>
      {#if active}
        <div class="gwbody">
          {#if group.length > 1}
            <select class="field gw" aria-label="Skill location" value={active.id} onchange={(e) => show(e.currentTarget.value)}>
              {#each group as copy, i}<option value={copy.id}>{i + 1} · {copy.path}</option>{/each}
            </select>
          {/if}
          <b class="mono">{skill.path}</b>
          {#if skill.description}<p>{excerpt(skill.description)}</p>{/if}
          <pre>{body || 'Reading…'}</pre>
        </div>
      {/if}
    {:else}
      <p class="snote out">{query ? 'No matching skills.' : 'No installed skills found on this computer.'}</p>
    {/each}
  </div>
{/if}

{#if mcp.servers.length}
  <h4 class="hd">Conversation access</h4>
  {#if threads.length}
    {#if threads.length > 10}<input class="field gw" type="search" placeholder="Find a conversation" aria-label="Find a conversation" bind:value={filter} />{/if}
    <select class="field gw" aria-label="Conversation" bind:value={threadId}>
      <option value="">{choices.length ? 'Choose a conversation' : 'No matching conversations'}</option>
      {#each choices as t (t.id)}<option value={t.id}>{t.title} · {app.agentName(t.agentId)}</option>{/each}
    </select>
    {#if thread}
      <div class="card">
        {#each mcp.servers as s (s.id)}
          {@const state = attachment(s, thread)}
          <button class="srow sw k" role="switch" aria-checked={state.attached} disabled={changing || !!state.reason} onclick={() => attach(s, !state.attached)}>
            <span class="sl">{s.name}<small>{state.reason || (s.gateway ? 'Gateway · Tools and apps' : 'Native · Agent configuration')}</small></span>
            <span class="bx" class:on={state.attached}>{#if state.attached}<Icon name="check" size={10} />{/if}</span>
          </button>
        {/each}
      </div>
      {#if !(thread.lumenTools ?? app.settings?.threadsUseLumen ?? true)}<p class="snote out">Turn on Lumen tools for this conversation to use the gateway.</p>{/if}
      {#if thread.access === 'plan'}<p class="snote out">Plan can list gateway tools. Calls need a higher access level.</p>{/if}
    {/if}
  {:else}<p class="snote out">Start a conversation to choose its servers.</p>{/if}
  <details class="access-help">
    <summary class="k">When do access changes take effect?</summary>
    <p class="snote out">Detaching a gateway server blocks new calls immediately. Native changes and new tools take effect on the next run. Providers may also load their own settings.</p>
  </details>
{/if}

{#if !candidates && busy}
  <h4 class="hd">Available to import</h4>
  <SkillRows label="Checking provider settings…" />
{:else if candidates}
  <h4 class="hd">Available to import · {servers.length}</h4>
  {#if servers.length}
    <div class="card gwlist">
      {#each servers as item}
        <div class="entry">
          <span class="provider"><AgentIcon agentId={provider(item.source)} size={18} /></span>
          <span class="summary">
            <strong>{item.server.name}</strong>
            <span class="source">{item.source} · {item.server.transport === 'http' ? 'HTTP' : 'Local program'} · Starts off</span>
            {#if item.omitted}<span class="attention">Needs configuration</span>{/if}
          </span>
          <button class="btn out k" disabled={busy} aria-label={'Review ' + item.server.name} onclick={() => (candidate = item)}>Review</button>
        </div>
      {/each}
    </div>
    <p class="snote out">Imports start off. Enter credentials separately. Only enable programs and addresses you trust.</p>
  {:else}<p class="snote out">No supported provider configurations found on this computer.</p>{/if}
{/if}
{#if candidate}
  <ServerAsk server={null} draft={candidate.server} keystore={mcp.keystore} onDone={() => (candidate = undefined)} />
{/if}

<style>
  .access-help summary { cursor:pointer; color:var(--color-acc-tx); padding-block:12px; font-size:13px; }
  .gw { min-height:42px; display: block; width: 100%; min-width: 0; margin-bottom: calc(var(--spacing) * 8); }
  .gwlist { max-height: clamp(260px,44vh,480px); overflow: auto; }
  @media (prefers-reduced-motion: no-preference) {
    :global(html:not([data-effects=off])) .gwlist { animation: skills-in 150ms ease-out; }
  }
  @keyframes skills-in { from { opacity: .55; } }
  .entry { box-sizing: border-box; width: 100%; display: grid; grid-template-columns: 32px minmax(0,1fr) auto; align-items: center; padding: 12px 14px; gap: 12px; text-align: left; color: var(--color-tx); }
  .entry + .entry, .gwbody + .entry { border-top: 1px solid var(--color-rule); }
  button.entry:hover, .entry[aria-expanded=true], .gwbody { background: var(--color-hov); }
  .provider { display: grid; place-items: center; background: var(--color-hov); border-radius: var(--radius-8); height: 32px; }
  .summary { min-width: 0; font-size: 14px; line-height: 1.4; overflow-wrap: anywhere; }
  .summary strong { font-weight: 600; }
  .source,.attention,.excerpt { display: block; font-size: 12px; color: var(--color-m1); }
  .excerpt { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; margin-top: 3px; font-size: 13px; }
  .attention { color: var(--color-amber); }
  .entry .btn { border: 1px solid var(--color-line); border-radius: var(--radius-pill); min-height: 34px; padding: 6px 12px; font-size: 13px; }
  @media (max-width: 480px) { .entry { gap: 8px; padding: 12px 10px; } .entry .btn { min-height: 42px; } }
  :global(.sett) button.srow { width: 100%; text-align: left; grid-template-columns: minmax(0, 1fr) auto; }
  .srow .sl { min-width: 0; color: var(--color-tx); }
  .srow small { display: block; color: var(--color-m1); font-size: 12.5px; }
  .gwbody { overflow-wrap: anywhere; white-space: normal; }
  .gwbody { padding: calc(var(--spacing) * 12); font-size: 13px; color: var(--color-m1); }
  pre { overflow-wrap: anywhere; white-space: pre-wrap; font-family: var(--font-mono); }
  @media (pointer: coarse) { .gw, .srow { min-height: 44px; } }
</style>
