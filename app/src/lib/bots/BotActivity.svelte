<script lang="ts">
  // Bots, a bot, Activity (round 13, computer-bot-activity.png): a log by day of what it told the person, the jobs it
  // ran and what it saw, newest first. A job folds its calls under it (open by itself where a call was refused, which
  // says why); the quiet "saw" lines next to each other fold into one; a change to its settings is a line too. Chips
  // at the top show one kind. New rows come in as the engine sends them. An engine before round 13 sends calls alone:
  // each is a line of its own, as before.
  import type { Bot, BotActivity } from '../protocol/types';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import { W, meterTone } from '../words';
  import { WUV } from '../words-usage-view';
  import { bots } from './bots.svelte';
  import { WBT } from './words-bots';
  import { WB13 } from './words-r13';

  let { bot }: { bot: Bot } = $props();
  const app = useApp();
  const b = bots(app);
  $effect(() => {
    if (!b.activity.has(bot.id)) void b.loadActivity(bot.id);
  });
  const list = $derived(b.activity.get(bot.id));
  type Chip = 'all' | 'told' | 'ran' | 'saw' | 'refused';
  let chip = $state<Chip>('all');
  let open = $state<Record<string, boolean>>({});

  type Item =
    | { k: 'told' | 'set' | 'call'; at: number; a: BotActivity }
    | { k: 'job'; at: number; a: BotActivity; calls: BotActivity[] }
    | { k: 'saw'; at: number; rows: BotActivity[] };
  const what = (a: BotActivity) => a.what ?? 'call';
  // The log's lines, newest first: a job's calls under it, the saw lines next to each other (on one day) as one.
  const items = $derived.by(() => {
    const rows = list ?? [];
    const jobs = new Map<string, Item & { k: 'job' }>();
    for (const a of rows) if (what(a) === 'job' && a.jobId) jobs.set(a.jobId, { k: 'job', at: a.at, a, calls: [] });
    const out: Item[] = [];
    for (const a of rows) {
      const k = what(a);
      if (k === 'job') {
        out.push(a.jobId && jobs.get(a.jobId) ? jobs.get(a.jobId)! : { k: 'job', at: a.at, a, calls: [] });
      } else if (k === 'call' && a.jobId && jobs.has(a.jobId)) {
        jobs.get(a.jobId)!.calls.unshift(a);
      } else if (k === 'saw') {
        const last = out.at(-1);
        if (last?.k === 'saw' && dayOf(last.at) === dayOf(a.at)) last.rows.push(a);
        else out.push({ k: 'saw', at: a.at, rows: [a] });
      } else if (k === 'told' || k === 'set' || k === 'call') out.push({ k, at: a.at, a });
    }
    return out;
  });
  const refusedIn = (it: Item) => (it.k === 'job' ? it.calls.some((c) => c.outcome === 'refused') : it.k === 'call' && it.a.outcome === 'refused');
  const counts = $derived({
    told: items.filter((x) => x.k === 'told').length,
    ran: items.filter((x) => x.k === 'job').length,
    saw: items.reduce((n, x) => n + (x.k === 'saw' ? x.rows.length : 0), 0),
    refused: (list ?? []).filter((a) => what(a) === 'call' && a.outcome === 'refused').length,
  });
  const shown = $derived(
    items.filter((x) => (chip === 'all' ? true : chip === 'told' ? x.k === 'told' : chip === 'ran' ? x.k === 'job' : chip === 'saw' ? x.k === 'saw' : refusedIn(x))),
  );
  function dayOf(t: number) {
    return new Date(t).setHours(0, 0, 0, 0);
  }
  const days = $derived.by(() => {
    const out: { day: number; items: Item[] }[] = [];
    for (const it of shown) {
      const d = dayOf(it.at);
      if (out.at(-1)?.day !== d) out.push({ day: d, items: [] });
      out.at(-1)!.items.push(it);
    }
    return out;
  });
  const today = $derived(dayOf(app.now));
  const dayName = (d: number) => (d === today ? WB13.today : d === dayOf(today - 1) ? WB13.yesterday : WB13.dayName(d));
  const money = (usd: number) => (usd <= 0 ? '' : usd < 0.01 ? '<$0.01' : `$${usd.toFixed(2)}`);
  function totals(items: Item[]) {
    const told = items.filter((x) => x.k === 'told').length;
    const runs = items.filter((x) => x.k === 'job');
    const usd = runs.reduce((n, x) => n + (x.a.usd ?? 0), 0);
    return WB13.dayTotals(told, runs.length, money(usd));
  }
  const clock = (t: number) => new Date(t).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' }).replace(/\s?[AP]M$/i, '');
  const shell = (id?: string) => (id ? app.shells.get(id) : undefined);
  const projectOf = (id?: string) => {
    const s = shell(id);
    return s?.projectId ? app.projects.find((p) => p.id === s.projectId) : undefined;
  };
  function openThread(id: string) {
    if (app.phone) app.pushPage(id, 'thread');
    else app.select(id, 'thread');
  }
  const isOpen = (it: Item & { k: 'job' }) => open[it.a.id] ?? refusedIn(it);
  // A told line's mark: the bell in the change's colour; a limit, the hourglass in amber.
  const toldMark = (a: BotActivity) => (a.note?.kind === 'limit' ? ['am', 'hourglass'] : a.note?.kind === 'failed' ? ['rd', 'bell'] : a.note?.kind === 'finished' ? ['gr', 'bell'] : ['am', 'bell']);
  const limitLeft = (a: BotActivity) => Math.max(0, 100 - (a.note?.pct ?? 0));
  const resets = (a: BotActivity) => {
    const w = app.usage.find((u) => u.agentId === a.note?.agentId)?.windows.find((x) => x.name === a.note?.window && !x.model);
    return w ? WUV.resets(w.resetsAt, app.now) : null;
  };
  function setWords(a: BotActivity): [string, string] {
    const c = a.set!;
    const scope = (v: string) => {
      const [s, ids] = v.split(':');
      const names = (ids ?? '').split(',').filter(Boolean);
      const base = WBT.scope[s as keyof typeof WBT.scope] ?? s;
      if (s === 'projects' && names.length) return `${base}: ${names.map((x) => app.projects.find((p) => p.id === x)?.name ?? x).join(', ')}`;
      return base;
    };
    switch (c.field) {
      case 'on':
        return [WB13.setOn(c.to === 'true'), ''];
      case 'agent':
        return [WB13.setAgent(app.agentName(c.to)), WB13.from(app.agentName(c.from))];
      case 'model':
        return [WB13.setModel(c.to ? (app.modelName(bot.agentId, c.to) ?? c.to) : WBT.agentsOwn), c.from ? WB13.from(app.modelName(bot.agentId, c.from) ?? c.from) : ''];
      case 'access':
        return [WB13.setAccess(WBT.levelName(c.to as never)), WB13.from(WBT.levelName(c.from as never))];
      case 'watch':
        return [WB13.setWatch(scope(c.to)), WB13.from(scope(c.from))];
      default: {
        const [h, d] = c.to.split('/').map(Number);
        return [WB13.setCaps(h, d), WB13.from(c.from.replace('/', ' and '))];
      }
    }
  }
  function sawWords(rows: BotActivity[]): [string, string] {
    const threads = new Set(rows.map((r) => r.threadId).filter(Boolean));
    const kinds = [...new Set(rows.map((r) => r.note?.kind ?? ''))].filter(Boolean);
    const offs = kinds.filter((k) => (k === 'needs' ? !bot.watch.needs : k === 'failed' ? !bot.watch.fails : !bot.watch.finishes)).map((k) => WB13.sawKinds[k]);
    const span = WB13.sawFrom(clock(rows.at(-1)!.at), clock(rows[0].at));
    if (rows.length === 1) return [WB13.sawOne(shell(rows[0].threadId)?.title || rows[0].note?.title || W.untitled), [span, offs.length ? WB13.sawWhy(offs) : ''].filter(Boolean).join(' · ')];
    return [WB13.sawGroup(rows.length, threads.size), [span, offs.length ? WB13.sawWhy(offs) : ''].filter(Boolean).join(' · ')];
  }
  const CHIPS: [Chip, string, string][] = [
    ['all', WB13.all, ''],
    ['told', WB13.toldYou, 'am'],
    ['ran', WB13.ran, 'ac'],
    ['saw', WB13.saw, 'gy'],
    ['refused', WB13.refused, 'rd'],
  ];
</script>

{#snippet tref(id: string | undefined, title: string | undefined)}
  {@const s = shell(id)}
  {#if id && s}
    <button class="k btref" aria-label={WB13.opens(s.title || W.untitled)} onclick={() => openThread(id)}><ProjectIcon project={projectOf(id)} size={15} /><b class="bidi">{s.title || W.untitled}</b></button>
  {:else}
    <b class="btref plain bidi">{title?.trim() || W.untitled}</b>
  {/if}
{/snippet}

{#snippet call(c: BotActivity, nested: boolean)}
  <span class="bcall" class:nested>
    <Icon name={c.outcome === 'ok' ? 'circle-check' : 'ban'} size={13} class={c.outcome === 'ok' ? 'ok' : 'bad'} />
    <span class="mono">{c.tool}</span>
    <span class="bcw">
      {#if c.outcome === 'refused'}<span class="why">{WB13.refusedWhy(c.refused ? WBT.why[c.refused] : WBT.outcome.refused.toLowerCase())}</span>{:else if c.outcome === 'failed'}<span class="why">{WBT.outcome.failed}</span>{:else}{WBT.tools[c.tool] ?? c.tool}{/if}
      {#if c.threadId && shell(c.threadId)} · {@render tref(c.threadId, undefined)}{/if}
    </span>
  </span>
{/snippet}

<div class="db botact blog">
  {#if list && !list.length}
    <div class="emptybox">{WB13.empty(bot.name)}</div>
  {:else if list}
    <div class="bchips" role="radiogroup" aria-label={WB13.filter}>
      {#each CHIPS as [id, label, tone] (id)}
        {@const n = id === 'all' ? 0 : counts[id]}
        <button class="k bchip2" class:on={chip === id} role="radio" aria-checked={chip === id} onclick={() => (chip = id)}>{label}{#if n}<span class="n t-{tone} num">{n}</span>{/if}</button>
      {/each}
    </div>
    {#if !days.length}<p class="snote">{WB13.emptyKind}</p>{/if}
    {#each days as d (d.day)}
      <section class="bday2" aria-label={`${dayName(d.day)}, ${WB13.date(d.day)}`}>
        <h3 class="bdh"><b>{dayName(d.day)}</b><span>{WB13.date(d.day)}</span><span class="rt num">{totals(d.items)}</span></h3>
        <ol class="bevs">
          {#each d.items as it (it.k === 'saw' ? 'saw' + it.rows[0].id : it.a.id)}
            {#if it.k === 'told'}
              {@const m = toldMark(it.a)}
              <li class="bev">
                <time class="tm num">{clock(it.at)}</time><span class="bmk t-{m[0]}"><Icon name={m[1]} size={14} /></span>
                <div class="bbd">
                  {#if it.a.note?.kind === 'limit'}
                    <div class="l1">{WB13.toldLimit(app.agentName(it.a.note.agentId ?? ''), it.a.note.pct ?? 0, it.a.note.window)}</div>
                    <div class="l2"><span class="bmini t-{meterTone(limitLeft(it.a))}"><i aria-hidden="true"><b style:transform="scaleX({limitLeft(it.a) / 100})"></b></i>{[WB13.leftOf(limitLeft(it.a)), resets(it.a)].filter(Boolean).join(' · ')}</span></div>
                  {:else}
                    <div class="l1">{WB13.toldYou} {@render tref(it.a.note?.threadId ?? it.a.threadId, it.a.note?.title)} {WB13.told(it.a.note?.kind ?? 'needs')}</div>
                    <div class="l2">{[it.a.note?.agentId ? app.agentName(it.a.note.agentId) : '', it.a.note?.text, WB13.toldHow].filter(Boolean).join(' · ')}</div>
                  {/if}
                </div>
              </li>
            {:else if it.k === 'job'}
              {@const a = it.a}
              {@const hasCalls = it.calls.length > 0}
              <li class="bev">
                <time class="tm num">{clock(it.at)}</time><span class="bmk t-{a.outcome === 'failed' ? 'rd' : 'ac'}"><Icon name={a.kind === 'mention' ? 'message-square' : 'play'} size={14} /></span>
                <div class="bbd">
                  <div class="l1">{WB13.job(a.kind)} {#if a.kind === 'mention'}{@render tref(a.threadId, undefined)}{:else if a.said}<span class="bq bidi">“{a.said}”</span>{/if}</div>
                  <div class="l2">{[WB13.calls(a.calls ?? it.calls.length), a.ms !== undefined ? WB13.secs(a.ms) : '', a.agentId ? app.agentName(a.agentId) : '', a.outcome === 'failed' ? WB13.failedJob : a.stopped ? WB13.stoppedJob : a.kind === 'mention' ? WB13.answerIn : ''].filter(Boolean).join(' · ')}</div>
                  {#if hasCalls && isOpen(it)}
                    <div class="bcalls">{#each it.calls as c (c.id)}{@render call(c, true)}{/each}</div>
                  {/if}
                </div>
                <span class="rv num">
                  {money(a.usd ?? 0)}
                  {#if hasCalls}<button class="ib k bfold" class:open={isOpen(it)} aria-expanded={isOpen(it)} aria-label={isOpen(it) ? WB13.hideCalls : WB13.showCalls(it.calls.length)} onclick={() => (open = { ...open, [a.id]: !isOpen(it) })}><Icon name="chevron-down" size={14} /></button>{/if}
                </span>
              </li>
            {:else if it.k === 'call'}
              <li class="bev">
                <time class="tm num">{clock(it.at)}</time><span class="bmk t-{it.a.outcome === 'ok' ? 'gy' : 'rd'}"><Icon name={it.a.outcome === 'ok' ? 'circle-check' : 'ban'} size={14} /></span>
                <div class="bbd">
                  <div class="l1">{WBT.tools[it.a.tool] ?? it.a.tool}{#if it.a.threadId && shell(it.a.threadId)}: {@render tref(it.a.threadId, undefined)}{/if}</div>
                  <div class="l2">{#if it.a.outcome !== 'ok'}<span class="why">{it.a.outcome === 'refused' ? WB13.refusedWhy(it.a.refused ? WBT.why[it.a.refused] : WBT.outcome.refused.toLowerCase()) : WBT.outcome.failed}</span> · {/if}<span class="mono">{it.a.tool}</span> · {WBT.kind[it.a.kind] ?? ''}</div>
                </div>
              </li>
            {:else if it.k === 'set'}
              {@const w = setWords(it.a)}
              <li class="bev quiet">
                <time class="tm num">{clock(it.at)}</time><span class="bmk t-gy"><Icon name="sliders-horizontal" size={14} /></span>
                <div class="bbd"><div class="l1">{w[0]}</div>{#if w[1]}<div class="l2">{w[1]}</div>{/if}</div>
              </li>
            {:else if it.k === 'saw'}
              {@const w = sawWords(it.rows)}
              {@const key = 'saw' + it.rows[0].id}
              <li class="bev quiet">
                <time class="tm num">{clock(it.rows.at(-1)!.at)}</time><span class="bmk t-gy"><Icon name="eye" size={14} /></span>
                <div class="bbd">
                  <div class="l1">{w[0]}</div>
                  <div class="l2">{w[1]}</div>
                  {#if open[key] && it.rows.length > 1}
                    <div class="bcalls">{#each it.rows as r (r.id)}<span class="bcall nested"><span class="num tmn">{clock(r.at)}</span><span class="bcw">{@render tref(r.threadId, r.note?.title)} {WB13.told(r.note?.kind ?? 'finished')}</span></span>{/each}</div>
                  {/if}
                </div>
                <span class="rv">{#if it.rows.length > 1}<button class="ib k bfold" class:open={open[key]} aria-expanded={!!open[key]} aria-label={WB13.showSaw} onclick={() => (open = { ...open, [key]: !open[key] })}><Icon name="chevron-down" size={14} /></button>{/if}</span>
              </li>
            {/if}
          {/each}
        </ol>
      </section>
    {/each}
    {#if b.more.get(bot.id)}<button class="btn out sm k bolder" onclick={() => b.loadActivity(bot.id, true)}>{WB13.older}</button>{/if}
  {/if}
</div>
