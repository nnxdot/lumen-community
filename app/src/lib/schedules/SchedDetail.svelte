<script lang="ts">
  // One schedule: when it runs and what it runs, its keys (Run now, Change, Remove, its switch), why it needs a look,
  // and its last runs, each opening its thread.
  import { useApp } from '../state/context';
  import type * as P from '../protocol/types';
  import Icon from '../ui/Icon.svelte';
  import AgentIcon from '../ui/AgentIcon.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import AccessChip from '../ui/AccessChip.svelte';
  import Ask from '../screens/Ask.svelte';
  import { W } from '../words';
  import { RUN_TONE, WS, dayTime, runWords, whenWords } from '../words-schedules';
  import { openRun, pause, remove, runNow, seen } from './act';
  import SchedBy from '../bots/channels/SchedBy.svelte';

  let { id }: { id: string } = $props();
  const app = useApp();
  const sc = app.schedules;
  const s = $derived(sc.get(id));
  const p = $derived(app.project(s?.projectId));
  const working = $derived(s?.last?.state === 'working');
  let runs = $state.raw<P.ScheduleRun[]>([]);
  let removing = $state(false);
  // Its runs, asked again when its last run changes (an event says so; nothing is polled).
  const key = $derived(s ? `${s.id}:${s.last?.id}:${s.last?.state}:${s.last?.count ?? 1}:${s.last?.threadId ?? ''}` : '');
  $effect(() => {
    if (!key || !s) return;
    const sid = s.id;
    void app.engine.call('schedule.runs', { id: sid, limit: 20 }).then(
      (r) => {
        if (s?.id === sid) runs = r.runs;
      },
      () => {},
    );
  });
  $effect(() => {
    // Looked at: its look goes.
    if (s?.look) seen(app, s);
  });
</script>

{#if s}
  <div class="schd">
    {#if sc.paused}<p class="schbanner"><Icon name="circle-pause" size={15} />{WS.pausedAll}</p>{/if}
    <div class="schdh">
      <div class="schdt">
        <h2 class="bidi">{s.name}</h2>
        <p>{whenWords(s.when)}{#if s.on && s.nextAt}<span class="sep">·</span>{WS.next(dayTime(s.nextAt, app.minute))}{/if}</p>
      </div>
      <button class="schsw k" role="switch" aria-checked={s.on} aria-label={WS.switchOn(s.name)} onclick={() => pause(app, s.id, s.on)}><span class="bx"></span></button>
    </div>
    {#if !s.on && s.offWhy}<p class="schwhy" class:bad={s.offWhy === 'failures'}>{WS.offWhy[s.offWhy]}</p>{/if}
    <div class="schkeys">
      <button class="btn pri k" aria-disabled={working} data-tip={working ? runWords(s.last!) : undefined} onclick={() => !working && runNow(app, s)}><Icon name="play" size={15} />{WS.runNow}</button>
      <button class="btn out k" onclick={() => (sc.edit = { id: s.id })}><Icon name="pencil" size={15} />{WS.edit}</button>
      <button class="btn out k" onclick={() => (removing = true)}><Icon name="x" size={15} />{WS.remove}</button>
    </div>
    <dl class="schkv">
      <dt>{W.project}</dt>
      <dd>{#if p}<ProjectIcon project={p} size={16} /><span class="ell bidi">{p.name}</span>{:else}{W.noProject}{/if}{#if s.worktree}<span class="sep">·</span><Icon name="git-branch" size={13} />{WS.worktreeWord}{/if}</dd>
      <dt>{W.agent}</dt>
      <dd><AgentIcon agentId={s.agentId} size={15} />{app.agentName(s.agentId)}{#if s.model}<span class="sep">·</span>{app.modelName(s.agentId, s.model)}{/if}</dd>
      <dt>{W.accessLevel}</dt>
      <dd><AccessChip access={s.access} plain /></dd>
      <dt>{WS.thread}</dt>
      <dd>{#if s.botId}<SchedBy {s} each />{:else}{s.thread === 'keep' ? WS.threadKeep : WS.threadNew}{/if}</dd>
      <dt>{WS.prompt}</dt>
      <dd class="schtext bidi">{s.text}</dd>
    </dl>
    <h4 class="hd">{WS.runs}</h4>
    <div class="schruns" role="list">
      {#each runs as r (r.id)}
        {@const t = r.threadId && app.shells.get(r.threadId)}
        <div class="schrun" role="listitem">
          <span class="rdot t-{RUN_TONE[r.state]}" aria-hidden="true"></span>
          <span class="rw">{runWords(r)}{#if r.why === 'now'}<span class="rn">{WS.runNow}</span>{/if}</span>
          <span class="rt">{dayTime(r.at, app.minute)}</span>
          {#if r.detail}<span class="rd bidi">{r.detail}</span>{/if}
          {#if t}<button class="btn out sm k" onclick={() => openRun(app, r.threadId!)}><Icon name="arrow-up-right" size={14} />{WS.openThread}</button>{/if}
        </div>
      {:else}
        <p class="schnone">{WS.noRuns}</p>
      {/each}
    </div>
  </div>
  {#if removing}
    <Ask title={WS.removeTitle(s.name)} text={WS.removeText} yes={WS.remove} danger onYes={() => { removing = false; return remove(app, s); }} onDone={() => (removing = false)} />
  {/if}
{/if}
