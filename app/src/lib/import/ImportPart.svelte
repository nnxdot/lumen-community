<script lang="ts">
  // Settings → Import (IMPORT.md, r14-import): every other app's history the engine found on its computer, each a row
  // with its threads, how many are in Lumen and Import…, which opens the flow (ImportFlow: the newest few, where they
  // go, then Import with its progress and its result). An import that runs shows on its row with Stop; the last one's
  // result stays under the list. A phone and a Fold list the computer's, and import there. Loaded with the part.
  import './import.css';
  import { tick } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { age } from '../time';
  import type { ImportApp, ImportJob } from '../protocol/types-import';
  import { APP_TITLE, WI } from './words-import';
  import AppMark from './AppMark.svelte';
  import ImportFlow from './ImportFlow.svelte';
  import { importState } from './state.svelte';
  import { importSummary } from './import-r23s';
  import { WRS } from '../screens/settings/words-r23s-rest';
  import './import-r23s.css';

  const app = useApp();
  const st = importState(app);
  const has = $derived(app.has('import'));
  const far = $derived(app.client ? (app.machines.find((m) => m.self)?.name ?? app.machineName ?? '') : '');
  let open = $state<ImportApp | null>(null);
  let listEl: HTMLDivElement | undefined = $state();
  /** The flow closed: the keyboard back on its row's key, where the page it was on has let it go. */
  function closed(a: ImportApp) {
    open = null;
    // Once the page has gone and Settings' pane is no longer held inert under it.
    void tick().then(() =>
      requestAnimationFrame(() => {
        const e = document.activeElement;
        if (listEl?.isConnected && !e?.closest('.spage, [role=dialog]:not(.sdlg)')) listEl.querySelector<HTMLElement>(`.impr[data-app="${a}"] .impgo`)?.focus({ preventScroll: true });
      }),
    );
  }

  $effect(() => {
    if (has) void st.look();
  });
  const running = (j: ImportJob | null | undefined, a: ImportApp) => !!j && j.app === a && (j.state === 'reading' || j.state === 'writing');
  // Round 23 settings: what Import all brings in (each source with something new, never one with a problem), and
  // whether an import runs now (a second waits for it).
  const todo = $derived(st.sources.filter((s) => !s.problem && importSummary(s, app.minute).state !== 'done').map((s) => s.app));
  const busy = $derived(!!st.job && (st.job.state === 'reading' || st.job.state === 'writing'));
  function stop(e: Event) {
    e.stopPropagation();
    void st.stop();
  }
</script>

<div class="imp">
  {#if !has}
    <div class="emptybox">{WI.older}</div>
  {:else if !st.read}
    <p class="impq" role="status"><Icon name="loader-circle" size={14} class="spin" />{far ? WI.lookingOn(far) : WI.looking}</p>
  {:else if st.failed}
    <div class="emptybox">{WI.notRead} <button class="lk k" onclick={() => st.look()}>{WI.tryAgain}</button></div>
  {:else if !st.sources.length}
    <div class="emptybox impnone"><b>{WI.none}</b><span>{WI.noneLine}</span></div>
  {:else}
    <!-- Round 23 settings (index.html "import", polish 21): Import all on top where more than one has something new;
         each source says when it was last brought in and how many are new since, Import <n> brings those in at once. -->
    <div class="hdr imph">
      <h4 class="hd">{far ? WI.foundOn(far) : WI.found}</h4>
      {#if st.sources.length > 1 && todo.length > 1}<button class="btn pri k impall" disabled={busy} onclick={() => st.all(todo)}>{WRS.importAll}</button>{/if}
    </div>
    <div class="card implist" bind:this={listEl}>
      {#each st.sources as s (s.app)}
        {@const run = running(st.job, s.app)}
        {@const sum = importSummary(s, app.minute)}
        {@const waiting = st.queue.includes(s.app)}
        <div class="impr" data-app={s.app}>
          <AppMark app={s.app} size={18} />
          <span class="impt">
            <b class="ell">{APP_TITLE[s.app]}</b>
            {#if s.problem}
              <span class="impw">{WI.problem[s.problem] ?? WI.problem.unreadable}</span>
            {:else if run && st.job}
              <span class="impw num">{WI.importing(st.job.done, st.job.total)}</span>
              <span class="impbar" aria-hidden="true"><i style:transform="scaleX({st.job.total ? st.job.done / st.job.total : 0})"></i></span>
            {:else if waiting}
              <span class="impw">{WRS.queued}</span>
            {:else}
              <span class="impw"><span class="num">{WI.threads(s.threads)}</span>{#if s.newest}<span class="dot">·</span>{WI.newest(age(s.newest, app.minute))}{/if}<span class="dot">·</span><span class="num">{sum.state === 'never' ? WRS.never : sum.state === 'done' ? (sum.when ? WRS.brought(sum.when) : WRS.allIn) : sum.when ? WRS.newSince(sum.fresh, sum.when) : WI.someIn(s.imported)}</span></span>
            {/if}
          </span>
          {#if run}
            <button class="btn out sm k" onclick={stop}>{WI.stop}</button>
          {:else if waiting}
            <!-- waits its turn -->
          {:else if s.problem}
            <!-- said in its line -->
          {:else if sum.state === 'done'}
            <button class="chip impok k impgo" aria-label="{WRS.upToDate}. {WI.lookAgain}: {APP_TITLE[s.app]}…" data-tip={WI.lookAgain} onclick={() => (open = s.app)}><Icon name="check" size={12} />{WRS.upToDate}</button>
          {:else if sum.state === 'new'}
            <button class="btn out sm k impgo num" aria-label="{WRS.importNew(sum.fresh)}: {APP_TITLE[s.app]}" disabled={busy} onclick={() => st.start(s.app)}>{WRS.importNew(sum.fresh)}</button>
          {:else}
            <button class="btn out sm k impgo" aria-label="{WI.importKey} {APP_TITLE[s.app]}…" onclick={() => (open = s.app)}>{WRS.importKey}</button>
          {/if}
        </div>
      {/each}
    </div>
    {#if st.job && (st.job.state === 'done' || st.job.state === 'stopped' || st.job.state === 'failed') && st.said}
      <p class="snote impres" role="status"><Icon name={st.job.state === 'done' ? 'circle-check' : 'circle-alert'} size={14} />{st.job.state === 'done' ? WI.result(st.job) : st.job.state === 'stopped' ? WI.stopped : WI.failed(st.job.error)}</p>
    {/if}
    <p class="snote impnote">{WRS.readOnly}</p>
  {/if}
</div>

{#if open}
  {@const s = st.sources.find((x) => x.app === open)}
  {#if s}<ImportFlow source={s} onClose={() => closed(s.app)} />{/if}
{/if}
