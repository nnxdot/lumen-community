<script lang="ts">
  // Import from one app (IMPORT.md): a page in Settings on a computer, a sheet on a phone and a Fold (R9Sheet). Before
  // anything is written: the newest few threads, and where they go, folder by folder (the project it is now, a new one,
  // or No project for a folder that is gone and for threads with none), with what Done and carrying on mean. Then
  // Import, its progress with Stop, and its result. Closing it leaves an import running; its row in Settings shows it.
  import { onMount } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import R9Sheet from '../screens/settings/R9Sheet.svelte';
  import { age } from '../time';
  import type { ImportPlan, ImportSource } from '../protocol/types-import';
  import { WI } from './words-import';
  import { importState } from './state.svelte';

  let { source, onClose }: { source: ImportSource; onClose: () => void } = $props();
  const app = useApp();
  const st = importState(app);
  let plan = $state.raw<ImportPlan | null>(null);
  let planFailed = $state(false);
  /** The import this flow started, once it has. */
  let mine = $state<string | null>(null);
  const job = $derived(st.job && (st.job.id === mine || (st.job.app === source.app && (st.job.state === 'reading' || st.job.state === 'writing'))) ? st.job : null);
  const running = $derived(!!job && (job.state === 'reading' || job.state === 'writing'));
  const ended = $derived(!!job && !running);
  const fresh = $derived(Math.max(0, source.threads - source.imported));
  const base = (f: string) => f.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || f;

  onMount(() => {
    st.plan(source.app).then(
      (p) => (plan = p),
      () => (planFailed = true),
    );
  });
  async function go() {
    await st.start(source.app);
    if (st.job && st.job.app === source.app) mine = st.job.id;
  }
</script>

<R9Sheet title={WI.flowTitle(source.app)} {onClose} cls="impflow">
  <p class="impl">{WI.flowLead(source.threads, source.place)}</p>
  {#if source.peek.length}
    <h4 class="hd">{WI.newestHead}</h4>
    <ul class="card imppk">
      {#each source.peek as p, i (i)}
        <li class="impr">
          <span class="impt">
            <b class="ell bidi">{p.title || '…'}</b>
            <span class="impw"><span class="num">{WI.messages(p.messages)}</span>{#if p.folder}<span class="dot">·</span><span class="ell mono" title={p.folder}>{base(p.folder)}</span>{/if}</span>
          </span>
          <span class="impa num">{age(p.at, app.minute)}</span>
        </li>
      {/each}
    </ul>
  {/if}
  <h4 class="hd">{WI.whereHead}</h4>
  {#if plan}
    <ul class="card impwh">
      {#each plan.places as w (w.folder)}
        {@const p = w.projectId ? app.project(w.projectId) : undefined}
        <li class="impr" class:gone={w.gone}>
          <span class="impfi" aria-hidden="true">{#if p}<ProjectIcon project={p} size={18} />{:else}<Icon name={w.gone ? 'folder' : 'folder-plus'} size={16} />{/if}</span>
          <span class="impt">
            <span class="impn"><b class="ell bidi">{p?.name ?? w.name}</b>{#if w.gone || !p}<span class="impk">{w.gone ? WI.goneFolder : WI.newProject}</span>{/if}</span>
            <span class="impw"><span class="ell mono" title={w.folder}>{w.folder}</span></span>
          </span>
          <span class="impa num">{w.threads.toLocaleString('en-GB')}</span>
        </li>
      {/each}
      {#if plan.noProject}
        <li class="impr">
          <span class="impfi" aria-hidden="true"><Icon name="message-square" size={16} /></span>
          <span class="impt"><span class="impn"><b>{WI.noFolder}</b><span class="impk">{WI.noProject}</span></span></span>
          <span class="impa num">{plan.noProject.toLocaleString('en-GB')}</span>
        </li>
      {/if}
    </ul>
  {:else if planFailed}
    <p class="impq">{WI.planFailed}</p>
  {:else}
    <p class="impq" role="status"><Icon name="loader-circle" size={14} class="spin" />{WI.planning}</p>
  {/if}
  <p class="impl">{WI.howDone(source.app)} {WI.howContinue(source.app)}</p>
  {#if !fresh && !job}<p class="impl">{WI.allAlready}</p>{/if}

  <div class="impfoot" aria-live="polite">
    {#if running && job}
      <span class="impprog">
        <span class="impw num">{WI.importing(job.done, job.total)}</span>
        <span class="impbar" aria-hidden="true"><i style:transform="scaleX({job.total ? job.done / job.total : 0})"></i></span>
      </span>
      <button class="btn out k" onclick={() => st.stop()}>{WI.stop}</button>
    {:else if ended && job}
      <p class="impdone" class:bad={job.state !== 'done'} role="status"><Icon name={job.state === 'done' ? 'circle-check' : 'circle-alert'} size={15} />{job.state === 'done' ? WI.result(job) : job.state === 'stopped' ? WI.stopped : WI.failed(job.error)}</p>
      <button class="btn pri k" data-autofocus onclick={onClose}>{WI.close}</button>
    {:else}
      <button class="btn pri k" data-autofocus onclick={go}><Icon name="download" size={15} />{WI.start(fresh)}</button>
      <button class="lk k" onclick={onClose}>{WI.cancel}</button>
    {/if}
  </div>
</R9Sheet>
