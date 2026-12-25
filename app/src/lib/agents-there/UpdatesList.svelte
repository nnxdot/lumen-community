<script lang="ts">
  // R22 (drawings r22-agents foot-*-open): what can be updated on every computer of the set, grouped by computer, this
  // computer first: "12 updates on 8 computers · 1 failed" with Update all, then each update's name and from → to
  // with Update, Restart (Lumen for Mac or Windows: it restarts once its turns end) or Try again (a failure in its
  // own words, Show opens the agent's job). Only what Lumen can update is here (her rule); the rest is in Agents.
  import { visibleInterval } from '../ui/visible-interval';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import AgentPic from '../ui/AgentPic.svelte';
  import { agentFix } from '../state/agent-jobs.svelte';
  import type { Machine } from '../protocol/types';
  import { n0 } from '../words';
  import { WAV } from './words-agentsview';
  import { allUpdates, applyAll, applyUpdate, jobOn, load, machineAgents, onId, selfId, there } from './store.svelte';
  import { confirmed, type UpdItem } from './rules';
  import UpdBar from '../ui/UpdBar.svelte';
  import { barred, jobProgress, lumenProgress, versionsLine, type UpdProgress } from './progress';
  import { dontWait, ups } from '../state/updates.svelte';
  import { WU } from '../words-updates';
  import { WR25F } from '../words-r25-fix';
  import { untrack } from 'svelte';
  import NotNow from './NotNow.svelte';
  import UpdateArt from './UpdateArt.svelte';

  let { sheet = false, notice = '', onClose }: { sheet?: boolean; notice?: string; onClose: () => void } = $props();
  const app = useApp();
  const u = $derived(allUpdates(app));
  const restartHere = $derived(u.groups[0]?.machine.self && u.groups[0].items.some((i) => i.kind === 'app'));
  const icon = (m: Machine) => (m.self ? 'monitor' : m.os === 'linux' ? 'server' : 'laptop');
  let busy = $state<Record<string, boolean>>({});
  async function one(i: UpdItem) {
    if (all || busy[i.key]) return;
    busy[i.key] = true;
    await applyUpdate(app, i);
    busy[i.key] = false;
  }
  const all = $derived(there(app).applying);
  const every = () => applyAll(app, u.groups);
  const show = (i: UpdItem) => {
    if (!i.agentId) return;
    onClose();
    app.openSettings('agents');
    agentFix.open = { agentId: i.agentId, kind: 'update', ...(onId(app, i.machineId) ? { machineId: i.machineId } : {}) };
  };
  // Round 25 (lane fix, item 3): where each update stands once started. Lumen here from its own state (and its shell
  // waiting for turns to end), Lumen on another computer from what it last said, an agent from its update job.
  const self = $derived(selfId(app));
  function progressOf(i: UpdItem): UpdProgress | null {
    if (i.kind === 'agent') return i.agentId ? jobProgress(jobOn(app, i.machineId, i.agentId)) : null;
    const here = i.machineId === self;
    const u = here ? ups(app).s : there(app).by[i.machineId]?.update;
    const m = app.machines.find((x) => x.id === i.machineId);
    return lumenProgress(u, here ? { waiting: ups(app).waiting, turns: app.working || undefined } : { computer: m?.name });
  }
  // Another computer's update is read again every 2 s while it is under way and the list is open (no event comes from
  // there for it); an agent's job there comes by its own events.
  $effect(() => {
    const busyThere = u.groups.flatMap((g) => g.items).filter((i) => i.kind !== 'agent' && i.machineId !== self && (i.working || progressOf(i)));
    if (!busyThere.length) return;
    const ids = [...new Set(busyThere.map((i) => i.machineId))];
    return visibleInterval(() => untrack(() => ids.forEach((id) => void load(app, id))), 2000);
  });
  // A disconnected machine or a failed read can remove a row. Only show success for a verified version.
  type Done = UpdItem & { line: string };
  let done = $state<Done[]>([]);
  let under = new Map<string, Done>();
  $effect(() => {
    const now = new Map<string, Done>();
    for (const g of u.groups) for (const i of g.items) {
      const previous = under.get(i.key);
      if (i.working || progressOf(i)?.stage === 'waiting') {
        // An agent's new version can arrive before the last job event.
        const to = i.to ?? previous?.to;
        now.set(i.key, { ...i, to, line: versionsLine({ version: to, build: i.toBuild }) });
      } else if (previous && i.kind === 'agent' && i.agentId && jobOn(app, i.machineId, i.agentId)?.state === 'done') {
        // On a peer the last event can arrive before the refreshed agent list.
        now.set(i.key, previous);
      }
    }
    const by = machineAgents(app);
    const listed = new Set(u.groups.flatMap((g) => g.items.map((i) => i.key)));
    const gone = [...under.values()].filter((d) => !listed.has(d.key) && confirmed(d, by[d.machineId]));
    under = now;
    if (!gone.length) return;
    untrack(() => (done = [...done.filter((d) => !gone.some((x) => x.key === d.key)), ...gone]));
    // Not cleared when the list changes again meanwhile (that would keep it for good); gone with the list.
    setTimeout(() => (done = done.filter((d) => !gone.some((x) => x.key === d.key))), 6000);
  });

  // Round 27 (Sam's 59): the build of Lumen on this computer that Skip names.
  const skipBuild = $derived(u.groups[0]?.machine.self ? u.groups[0].items.find((i) => i.kind !== 'agent')?.toBuild : undefined);
  const settled = $derived(u.total > 0 && !u.groups.some((g) => g.items.some((i) => i.working || (progressOf(i) && progressOf(i)!.stage !== 'failed'))));

  const sub = (i: UpdItem) => {
    const v = i.kind === 'agent' ? (i.from && i.to ? `${i.from} → ${i.to}` : (i.to ?? i.from ?? '')) : versionsLine({ version: i.from, build: i.fromBuild }, i.to || i.toBuild ? { version: i.to, build: i.toBuild } : undefined);
    const what = i.kind === 'app' ? WAV.lumenRestarts : i.kind === 'engine' ? WAV.betweenTurns : i.accounts ? WAV.accounts(i.accounts) : '';
    return [v, what].filter(Boolean).join(' · ');
  };
</script>

<div class="upd-pop" data-updates={u.total}>
  <div class="upd-head">
    <div>
      {#if !sheet}<b>{u.total ? WAV.head(u.total) : 'Updates'}</b>{/if}
      <span>{u.total ? WAV.rowUpdatesSub(u.machines) : 'No pending updates'}</span>
      {#if u.failed}<span class="avc-f">{' · '}{WAV.failed(u.failed)}</span>{/if}
    </div>
    <UpdateArt />
  </div>
  {#if notice}
    <div class="upd-foot" role="status">
      <span class="ell">{notice}</span><span class="sp"></span>
      <button class="lk k" onclick={() => (onClose(), app.openSettings('about'))}>{WU.whatChanged}</button>
    </div>
  {/if}
  {#if u.total > 1 && sheet}<button class="btn pri k upd-all" disabled={all} onclick={every}>{WAV.updateAll}</button>{/if}
  <div class="upd-scroll" role="list">
    {#each u.groups as g (g.machine.id)}
      <div class="upd-gh" role="presentation"><Icon name={icon(g.machine)} size={14} /><b class="ell bidi">{g.machine.name}</b>{#if g.machine.self}<span>{WAV.thisComputer}</span>{/if}<span class="upd-gn num">{n0(g.items.length)}</span></div>
      {#each g.items as i (i.key)}
        {@const pg = progressOf(i)}
        <div class="upd-r" class:failed={!!i.failed || pg?.stage === 'failed'} role="listitem" data-update={i.key}>
          <span class="upd-mk" class:agent={!!i.agentId} aria-hidden="true">{#if i.agentId}<AgentPic agentId={i.agentId} size={18} face="conv" />{:else}<Icon name={i.kind === 'engine' ? 'server' : 'monitor'} size={16} />{/if}</span>
          <span class="upd-w">
            <b class="ell">{i.name}</b>
            {#if pg && pg.stage !== 'failed'}
              <span class="upd-sub upd-pg upd-2" data-stage={pg.stage}>{pg.words}</span>
              {#if barred(pg.stage)}<UpdBar percent={pg.percent} label={WR25F.progressLabel(i.name)} />{/if}
            {:else if i.failed || pg?.stage === 'failed'}
              <span class="upd-sub bad upd-2" data-stage="failed">{i.failed ? WAV.failedWith(i.failed) : pg?.words}{#if i.agentId}{' · '}<button class="lk k" onclick={() => show(i)}>{WAV.show}</button>{/if}</span>
            {:else}
              <span class="upd-sub num">{sub(i)}</span>
            {/if}
          </span>
          {#if pg?.stage === 'waiting' && i.kind === 'app' && i.machineId === self && !app.client}
            <button class="btn out sm k" onclick={() => dontWait(app)}>{WR25F.dontWait}</button>
          {:else if pg && pg.stage !== 'failed'}
            <span class="upd-pct num" aria-hidden="true">{pg.percent !== undefined ? `${pg.percent}%` : ''}</span>
          {:else if i.working}
            <span class="upd-sub"><Icon name="loader-circle" size={14} /> {WAV.updating}</span>
          {:else}
            <button class="btn out sm k" disabled={all || busy[i.key]} onclick={() => one(i)}>{i.failed || pg?.stage === 'failed' ? WAV.tryAgain : i.kind === 'app' ? WAV.restart : WAV.update}</button>
          {/if}
        </div>
      {/each}
    {/each}
    {#each done as d (d.key)}
      <div class="upd-r upd-done" role="listitem" data-update={d.key} data-stage="done">
        <span class="upd-mk" aria-hidden="true">{#if d.agentId}<AgentPic agentId={d.agentId} size={18} face="conv" />{:else}<Icon name={d.kind === 'engine' ? 'server' : 'monitor'} size={16} />{/if}</span>
        <span class="upd-w"><b class="ell">{d.name}</b><span class="upd-sub ok ell">{WR25F.done(d.line)}</span></span>
        <Icon name="check" size={16} class="upd-ok" />
      </div>
    {/each}
  </div>
  {#if u.groups.some((g) => g.items.some((i) => i.kind === 'app'))}
    <div class="upd-foot"><span class="upd-restart">{restartHere ? WAV.restartsWhenDone(u.groups[0].machine.name) : WAV.othersWhenDone}</span><span class="sp"></span><button class="lk k" onclick={() => (onClose(), app.openSettings('about'))}>{WAV.settingsKey}</button></div>
  {/if}
  <!-- Round 27 (Sam's 59; drawing 3-foot-updates): Update all, and Not now, which puts every update listed off. -->
  {#if u.total && (settled || (u.total > 1 && !sheet))}
    <div class="upd-acts">
      {#if u.total > 1 && !sheet}<button class="btn pri sm k" disabled={all} onclick={every}>{WAV.updateAll}</button>{/if}
      <span class="sp"></span>
      {#if settled}<NotNow build={skipBuild} onDone={onClose} />{/if}
    </div>
  {/if}
</div>
