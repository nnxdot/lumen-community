<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { useApp } from '../state/context';
  import { dayTime, whenWords } from '../words-schedules';
  import Icon from '../ui/Icon.svelte';
  import { pause } from '../schedules/act';
  import { bots } from './bots.svelte';
  import BotFace from './BotFace.svelte';
  import BotCrew from './BotCrew.svelte';
  import BotRoutines from './BotRoutines.svelte';
  import { leaveBots, openFromBots, newBot } from './open';
  import { laterOptions, decisions, describe, handoff, jobGate, scopeOf, type Item } from './overview';
  import type { Bot, Schedule } from '../protocol/types';
  const app = useApp();
  const b = bots(app);
  const sc = app.schedules;
  const phone = $derived(app.layout === 'phone');
  const lumi = $derived(b.list.find(x => x.lumi));
  const schedules = $derived((sc.list ?? []).filter(s => s.botId && b.find(s.botId)).sort((a,c) => (a.nextAt ?? Infinity) - (c.nextAt ?? Infinity)));
  const next = $derived(schedules.filter(s => s.on && s.nextAt && !sc.paused && b.find(s.botId)?.on && !b.paused).slice(0,3));
  const rows = $derived(b.list.flatMap(x => b.activity.get(x.id) ?? []).sort((a,c) => c.at - a.at));
  const loaded = $derived(b.list.every(x => b.activity.has(x.id)));
  const items = $derived(decisions(b.list, rows, app.shells, app.minute));
  const storeKey = 'lumen.botLater.' + (app.machines.find(m => m.self)?.id ?? 'local');
  function readLater(): Record<string,number> {
    try {
      const saved = JSON.parse(localStorage.getItem(storeKey) || '{}');
      return Object.fromEntries(Object.entries(saved).filter(([,v]) => typeof v === 'number' && v > Date.now())) as Record<string,number>;
    } catch { return {}; }
  }
  let later = $state.raw(readLater());
  const waiting = $derived(items.filter(i => !(later[i.key] > app.minute)));
  const hidden = $derived(items.filter(i => later[i.key] > app.minute));
  function defer(key: string, until: number) {
    const value = { ...readLater(), [key]: until };
    if (!until) delete value[key];
    later = value;
    try { localStorage.setItem(storeKey, JSON.stringify(value)); }
    catch { app.warn('This change only lasts while this view is open.'); }
  }
  let postponing = $state('');
  let limit = $state(30);
  let preparing = $state('');
  let instruction = $state('');
  let include = $state(false);
  let filter = $state('');
  let panel = $state<HTMLElement>();
  $effect(() => {
    b.section;
    if (panel) panel.scrollTop = 0;
    preparing = postponing = '';
    limit = 30;
    filter = '';
  });
  const events = $derived(filter ? rows.filter(r => r.botId === filter) : rows);
  const ids = $derived(b.list.map(x => x.id).join('\n'));
  let loading = $state(false);
  let retry = $state(0);
  let previous = -1;
  $effect(() => {
    void ids;
    void retry;
    const fresh = previous !== b.refresh;
    previous = b.refresh;
    const queue = untrack(() => b.list.filter(x => fresh || !b.activity.has(x.id)));
    let active = true;
    loading = !!queue.length;
    async function worker() {
      while (active && queue.length) {
        const bot = queue.shift();
        if (bot) await b.loadActivity(bot.id);
      }
    }
    void Promise.all([worker(),worker(),worker()]).then(() => { if (active) loading = false; });
    return () => { active = false; };
  });
  onMount(() => {
    if (app.has('bot-schedules') && sc.list === null) void sc.load();
  });
  function settings(x: Bot, focus: string) {
    b.focus = focus;
    b.open(x.id,'settings');
  }
  function prepare(i: Item) {
    preparing = i.key;
    include = false;
    instruction = 'Investigate the issue in “' + i.title + '”. Explain the cause and suggest a way to verify a fix.';
  }
  function draft(i: Item) {
    const s = i.thread;
    if (!s || !instruction.trim()) return;
    leaveBots(app);
    app.openNew({ agentId: s.agentId, machineId: s.machineId, projectId: s.projectId, access: 'plan', text: handoff(instruction,include ? i.evidence : undefined) });
  }
</script>

{#snippet decision(i: Item)}
  <article class="bo-panel">
    <div class="bo-row">
      <BotFace bot={i.bot} size="big" px={38}/>
      <div class="bo-fill">
        <p>{i.bot.name} · {dayTime(i.at,app.minute)}{i.count > 1 ? ' · ' + i.count + ' alerts' : ''}</p>
        <h3>{i.title}</h3>
      </div>
    </div>
    <details>
      <summary>Why am I seeing this?</summary>
      <p>{i.reason}{i.thread ? ' · ' + app.agentName(i.thread.agentId) : ''}</p>
      {#if i.evidence}<blockquote>{i.evidence}</blockquote>{/if}
      <button class="lk k" onclick={() => settings(i.bot,i.thread ? 'watch' : 'guard')}>{i.thread ? 'Review watch settings' : 'Review limits'}</button>
    </details>
    <div class="bo-actions">
      {#if i.thread}
        <button class="btn pri k" onclick={() => openFromBots(app,i.thread!.id)}>Open thread</button>
        <button class="btn out k" onclick={() => prepare(i)}>Prepare task</button>
      {:else}
        <button class="btn pri k" onclick={() => b.open(i.bot.id,'chat')}>Review in chat</button>
      {/if}
      <button class="lk k" aria-expanded={postponing === i.key} onclick={() => postponing = postponing === i.key ? '' : i.key}>Later</button>
    </div>
    {#if postponing === i.key}
      <p>Hide on this device until</p>
      <div class="bo-actions">
        {#each laterOptions(app.minute) as opt (opt.label)}
          <button class="btn out k" onclick={() => { defer(i.key, opt.until); postponing = ''; }}>{opt.label}</button>
        {/each}
      </div>
    {/if}
    {#if preparing === i.key && i.thread}
      <label>Task instructions<textarea class="field area" rows="4" bind:value={instruction}></textarea></label>
      {#if i.evidence}<label class="bo-row"><input type="checkbox" bind:checked={include}/> Include quoted evidence</label>{/if}
      <p>Plan · {app.agentName(i.thread.agentId)} · {app.project(i.thread.projectId)?.name ?? 'No project'}</p>
      {#if include}<blockquote>{i.evidence}</blockquote>{/if}
      <div class="bo-actions">
        <button class="btn pri k" disabled={!instruction.trim()} onclick={() => draft(i)}>Open draft</button>
        <button class="lk k" onclick={() => preparing = ''}>Cancel</button>
      </div>
    {/if}
  </article>
{/snippet}

{#snippet timeline(short: boolean)}
  <div class="bo-panel bo-lines">
    {#each (short ? rows.slice(0,3) : events.slice(0,limit)) as a, index (a.botId + '/' + a.id)}
      {@const x = b.find(a.botId)}
      {#if x}
        {#if !short && (!index || new Date(events[index-1].at).toDateString() !== new Date(a.at).toDateString())}
          <h3>{new Date(a.at).toLocaleDateString(undefined,{ weekday:'long',month:'short',day:'numeric' })}</h3>
        {/if}
        <button class="k bo-row" onclick={() => b.open(x.id,'activity')}>
          <BotFace bot={x} size="row"/>
          <span class="bo-fill"><strong>{describe(a)}</strong><small>{x.name} · {dayTime(a.at,app.minute)}</small></span>
          <Icon name="chevron-right" size={15}/>
        </button>
      {/if}
    {:else}<p>{loading ? 'Loading activity…' : 'No recent activity.'}</p>{/each}
    {#if !short && events.length > limit}<button class="lk k" onclick={() => limit += 30}>Show more</button>{/if}
  </div>
{/snippet}

{#snippet schedule(s: Schedule, controls: boolean)}
  {@const x = b.find(s.botId)}
  {#if x}
    <div class="bo-row">
      <BotFace bot={x} size="row"/>
      <div class="bo-fill"><strong>{s.name}</strong>
        <small>{x.name} · {whenWords(s.when)}{s.on && s.nextAt ? ' · ' + dayTime(s.nextAt,app.minute) : ''}</small>
        {#if !s.on || sc.paused || jobGate(x,b.paused)}<small>{!s.on ? 'Paused' : sc.paused ? 'Schedules paused' : jobGate(x,b.paused)}</small>{/if}
        {#if controls}<details><summary>Instructions</summary><p>{s.text}</p></details>{/if}
      </div>
      {#if controls}<button class="btn out sm k" aria-label={(s.on ? 'Pause ' : 'Resume ') + s.name} onclick={() => pause(app,s.id,s.on)}>{s.on ? 'Pause' : 'Resume'}</button>{/if}
    </div>
  {/if}
{/snippet}

<div class:bo-scroll={!phone} bind:this={panel}>
  <div class="bo">
    {#if phone && b.paused}<p role="status">All bots are paused.</p>{/if}
    {#if !loaded && !loading}<p role="status">Some activity is unavailable. <button class="lk k" onclick={() => retry++}>Try again</button></p>{/if}
    {#if b.section === 'Today'}
      <div class="bo-crew"><BotCrew list={b.list} /></div>
      <div class="bo-title"><h2>Needs you</h2>
        {#if lumi}<button class="lk k" onclick={() => lumi && b.open(lumi.id,'chat')}>{lumi.on ? 'Ask' : 'Meet'} {lumi.name} →</button>{/if}
      </div>
      {#each waiting as i (i.key)}{@render decision(i)}
      {:else}<p>{!loaded ? 'Checking activity…' : 'No open decisions.'}</p>{/each}
      {#if hidden.length}<button class="lk k" onclick={() => b.overview('Activity')}>Saved for later · {hidden.length}</button>{/if}
      <div class="bo-title"><h2>Coming up</h2><button class="lk k" onclick={() => b.overview('Routines')}>All routines →</button></div>
      <div class="bo-panel bo-lines">
        {#each next as s (s.id)}{@render schedule(s,false)}
        {:else}<p>{sc.paused ? 'Schedules paused.' : 'No upcoming runs.'}</p>{/each}
      </div>
      <div class="bo-title"><h2>Recent activity</h2><button class="lk k" onclick={() => b.overview('Activity')}>See all →</button></div>
      {@render timeline(true)}
      {#if !phone && b.list.length}<button class="lk k" onclick={() => b.overview('My bots')}>Manage bots →</button>{/if}
    {:else if b.section === 'Routines'}
      <BotRoutines/>
      {#each ['Scheduled','Event driven'] as title,j (title)}
        <h2>{title}</h2>
        <div class="bo-panel bo-lines">
          {#each schedules.filter(s => ['hook','ci'].includes(s.when.kind) === !!j) as s (s.id)}
            {@render schedule(s,true)}
          {:else}<p>{j ? 'No webhook schedules.' : 'No timed schedules.'}</p>{/each}
        </div>
      {/each}
      <h2>Watches</h2>
      <div class="bo-panel bo-lines">
        {#each b.list as x (x.id)}
          <button class="k bo-row" onclick={() => settings(x,'watch')}>
            <BotFace bot={x} size="row"/>
            <span class="bo-fill"><strong>{x.name}</strong><small>{scopeOf(x)} · {x.on ? b.paused ? 'Paused' : 'On' : 'Off'}{x.watch.limitPct ? ' · Usage at ' + x.watch.limitPct + '%' : ''}</small></span>
            <Icon name="chevron-right" size={15}/>
          </button>
        {/each}
      </div>
    {:else if b.section === 'Activity'}
      <div class="bo-counts">
        {#each [[b.list.reduce((n,x) => n + x.runsHour,0),'Runs this hour'],[waiting.length,'Decisions'],[items.reduce((n,i) => n+i.count-1,0),'Repeats grouped']] as c (c[1])}
          <div><b>{c[0]}</b><small>{c[1]}</small></div>
        {/each}
      </div>
      {#if hidden.length}
        <h2>Saved for later</h2>
        {#each hidden as i (i.key)}
          <div class="bo-panel bo-row"><div class="bo-fill"><strong>{i.title}</strong><small>Until {dayTime(later[i.key],app.minute)}</small></div><button class="btn out k" onclick={() => defer(i.key,0)}>Restore</button></div>
        {/each}
      {/if}
      <h2>Recent activity</h2>
      <div class="bo-actions">
        {#each [undefined,...b.list] as x (x?.id ?? '')}
          <button class="btn out sm k" aria-pressed={filter === (x?.id ?? '')} onclick={() => { filter = x?.id ?? ''; limit = 30; }}>{x?.name ?? 'All bots'}</button>
        {/each}
      </div>
      {@render timeline(false)}
    {:else}
      <div class="bo-title"><h2>My bots</h2><button class="btn pri k" onclick={() => newBot(app)}>New bot</button></div>
      {#each b.list as x (x.id)}
        <div class="bo-panel">
          <button class="bo-row k" onclick={() => b.open(x.id,'chat')}>
            <BotFace bot={x} size="big" px={40}/>
            <span class="bo-fill"><strong>{x.name}</strong><small>{app.agentName(x.agentId)} · {scopeOf(x)} · {jobGate(x,b.paused) || 'On'}</small></span>
            <Icon name="chevron-right" size={16}/>
          </button>
          <div class="bo-actions">
            <button class="lk k" onclick={() => settings(x,'guard')}>{x.runsHour}/{x.caps.hour} this hour · {x.runsDay}/{x.caps.day} today</button>
            <button class="lk k" onclick={() => b.open(x.id,'memory')}>Memory</button>
            <button class="lk k" onclick={() => b.open(x.id,'settings')}>Settings</button>
          </div>
        </div>
      {/each}
    {/if}
  </div>
</div>
