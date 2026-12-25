<script lang="ts">
  // Round 26, item 25 (PROJECTS.md, "Moving a project to another computer"): which of her other computers it goes to
  // (only those online can take it), what moves and what stays (project.movePlan), asked once, then the move as the
  // engine tells it (project.move, a job of kind move): packed, sent in pieces, unpacked and checked there, and only
  // then marked moved here. Its folder here is never deleted. Opened from a project's menu and from Settings, Projects.
  import { untrack } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import R9Sheet from '../screens/settings/R9Sheet.svelte';
  import type { Machine, ProjectJob, ProjectMovePlan } from '../protocol/types';
  import { WR26P } from '../words-r26-projects';
  import './projects-r26.css';

  let { id, onClose }: { id: string; onClose: () => void } = $props();
  const app = useApp();
  const project = $derived(app.project(id));
  const from = $derived(app.machine(project?.machineId));
  const fromName = $derived(from?.name || app.machineName || 'this computer');
  const others = $derived(app.machines.filter((m) => m.id !== project?.machineId));
  let to = $state(untrack(() => app.machines.find((m) => m.id !== app.project(id)?.machineId && m.online)?.id ?? ''));
  const target = $derived(others.find((m) => m.id === to));
  let plan = $state<ProjectMovePlan | null>(null);
  let planFailed = $state('');
  let job = $state<ProjectJob | null>(null);
  let busy = $state(false);
  let error = $state('');

  $effect(() => {
    const t = to;
    untrack(() => {
      plan = null;
      planFailed = '';
      if (!t) return;
      void app.engine.call('project.movePlan', { id, to: t }).then(
        (r) => to === t && (plan = r),
        (e) => to === t && (planFailed = e instanceof Error ? e.message : String(e)),
      );
    });
  });
  // The move's progress, as the computer the project is on tells it.
  $effect(() =>
    app.engine.listen((f) => {
      if (f.event === 'project.job' && job && f.data.job.id === job.id) job = f.data.job;
    }),
  );
  const fmt = (n: number) => (n < 1024 * 1024 ? `${Math.max(1, Math.ceil(n / 1024))} KB` : n < 1024 ** 3 ? `${Math.round(n / 1024 / 1024)} MB` : `${(n / 1024 ** 3).toFixed(1)} GB`);
  const icon = (m: Machine) => (m.os === 'linux' ? 'server' : m.self && !app.client ? 'monitor' : 'laptop');
  const why = $derived(!target ? WR26P.moveNone : !target.online ? WR26P.moveOffline(target.name) : planFailed || plan?.blocked?.[0] || (!plan ? WR26P.reading : ''));

  async function go() {
    if (busy || why || !target) return;
    busy = true;
    error = '';
    try {
      job = (await app.engine.call('project.move', { id, to: target.id })).job;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
    busy = false;
  }
  async function stop() {
    if (job) await app.engine.call('project.jobStop', { id: job.id, ...(from && !from.self ? { machineId: from.id } : {}) }).catch((x) => app.fail(x));
  }
  function again() {
    job = null;
    error = '';
    const t = to;
    to = '';
    queueMicrotask(() => (to = t));
  }
</script>

<R9Sheet title={WR26P.moveTitle(project?.name ?? '')} {onClose} wide cls="pjnew pjmove">
  {#if job}
    <div class="pjjob" data-state={job.state}>
      {#if job.state === 'working'}
        <p class="pjl wait" aria-live="polite"><Icon name="loader-circle" size={14} />{WR26P.moving(target?.name ?? job.path)}</p>
      {:else}
        <p class="pjend {job.state}" role="status">
          <Icon name={job.state === 'done' ? 'circle-check' : job.state === 'failed' ? 'circle-x' : 'circle-alert'} size={16} />
          <span>{job.state === 'done' ? WR26P.moved(project?.name ?? '', target?.name ?? '') : (job.words ?? '')}</span>
        </p>
      {/if}
      <div class="pjsrc"><code class="mono wrap">{job.source}</code><Icon name="arrow-right" size={13} /><code class="mono wrap">{job.path}</code></div>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (a box that scrolls is reached by the keyboard to scroll it) -->
      <pre class="pjout mono pjmvout" tabindex="0">{(job.output ?? []).join('\n') || ' '}</pre>
      <div class="row pjkeys">
        <span class="sp"></span>
        {#if job.state === 'working'}
          <button class="btn out k" onclick={stop}><Icon name="square" size={13} />{WR26P.stop}</button>
        {:else if job.state === 'done'}
          <button class="btn pri k" onclick={onClose}>{WR26P.done}</button>
        {:else}
          <button class="btn out k" onclick={onClose}>{WR26P.close}</button>
          <button class="btn pri k" onclick={again}>{WR26P.tryAgain}</button>
        {/if}
      </div>
    </div>
  {:else}
    <div class="pjfield">
      <span class="pjlab" id="pj-mv-to">{WR26P.moveTo}</span>
      {#if others.length}
        <div class="pjmachines" role="radiogroup" aria-labelledby="pj-mv-to">
          {#each others as m (m.id)}
            <button type="button" class="pjm k" class:on={m.id === to} role="radio" aria-checked={m.id === to} disabled={!m.online} data-tip={m.online ? undefined : WR26P.moveOffline(m.name)} onclick={() => (to = m.id)}>
              <Icon name={icon(m)} size={15} /><span class="ell bidi">{m.name}</span><span class="dot" class:off={!m.online} aria-hidden="true"></span>
            </button>
          {/each}
        </div>
      {/if}
      {#if !others.some((m) => m.online)}<p class="pjwarn"><Icon name="circle-alert" size={14} />{WR26P.moveNone}</p>{/if}
    </div>
    {#if target?.online}
      {#if planFailed}
        <p class="pjwarn" role="alert"><Icon name="circle-alert" size={14} />{planFailed}</p>
      {:else if !plan}
        <p class="pjl quiet">{WR26P.reading}</p>
      {:else}
        <div class="pjmvcols">
          <section class="pjmvbox" aria-labelledby="pj-mv-what">
            <h3 class="pjlab" id="pj-mv-what">{WR26P.whatMoves}</h3>
            <ul class="pjmvlist">
              <li><Icon name="folder" size={14} /><span>{WR26P.size(fmt(plan.size))}{plan.git ? '' : `, ${WR26P.filesPlain(plan.files)}`}</span></li>
              {#if plan.git}
                <li><Icon name="git-branch" size={14} /><span>{plan.git.branch ? WR26P.branch(plan.git.branch) : WR26P.detached}. {WR26P.allOfGit}, {WR26P.branches(plan.git.branches)}.</span></li>
                {#if plan.git.changed}<li><Icon name="files" size={14} /><span>{WR26P.changed(plan.git.changed)}</span></li>{/if}
                {#if plan.git.untracked}<li><Icon name="file-plus" size={14} /><span>{WR26P.untracked(plan.git.untracked)}</span></li>{/if}
                {#if plan.git.stashes}<li><Icon name="archive" size={14} /><span>{WR26P.stashes(plan.git.stashes)}</span></li>{/if}
                {#if plan.git.unpushed?.length}<li><Icon name="tag" size={14} /><span class="bidi">{WR26P.unpushed(plan.git.unpushed.join(', '))}</span></li>{/if}
              {/if}
              {#if plan.threads}<li><Icon name="messages-square" size={14} /><span>{WR26P.threads(plan.threads)}</span></li>{/if}
            </ul>
          </section>
          <section class="pjmvbox quiet" aria-labelledby="pj-mv-stays">
            <h3 class="pjlab" id="pj-mv-stays">{WR26P.whatStays}</h3>
            <ul class="pjmvlist">
              {#each plan.stays as s (s)}<li><Icon name="minus" size={14} /><span>{s}</span></li>{/each}
            </ul>
          </section>
        </div>
        {#each plan.blocked ?? [] as b (b)}<p class="pjwarn pjmvblock" role="alert"><Icon name="circle-alert" size={14} />{b}</p>{/each}
        {#if !plan.blocked?.length}<p class="pjnote">{WR26P.moveAsk(project?.name ?? '', target.name)}</p>{/if}
      {/if}
    {/if}
    {#if error}<p class="pjend failed" role="alert"><Icon name="circle-x" size={16} /><span>{error}</span></p>{/if}
    <div class="row pjkeys">
      <small class="pjhelp pjmvfrom">{WR26P.moveFrom(fromName)}</small>
      <span class="sp"></span>
      <button class="btn out k" type="button" onclick={onClose}>{WR26P.close}</button>
      <button class="btn pri k" type="button" aria-disabled={!!why || busy} aria-busy={busy} data-tip={why || undefined} onclick={go}><Icon name="send" size={15} />{target ? WR26P.moveKey(target.name) : WR26P.moveShort}</button>
    </div>
  {/if}
</R9Sheet>
