<script lang="ts">
  // A cloud server's setting up, step by step (docs/CLOUD.md, "Seeing it set itself up"), opened from its card's
  // status: every step with how long it took and its limit, the server's own set-up log (codes, keys and tokens taken
  // out before it was sent), Copy, and, when a step is late or failed, Try again and Delete the server. A page in
  // Settings on a computer, a dialog on a phone and a Fold (SetPage). It follows the card's server as reports come.
  import { visibleInterval } from '../ui/visible-interval';
  import SetPage from '../screens/settings/SetPage.svelte';
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  import type { CloudServer } from '../protocol/types';
  import { WC } from './words-cloud';
  import { cloud } from './cloud.svelte';
  import { asText, current, offersRetry, took } from './setup-view';

  let { id, onClose, onRetry, onDelete }: { id: string; onClose: () => void; onRetry: (x: CloudServer) => void; onDelete: (x: CloudServer) => void } = $props();
  const app = useApp();
  const x = $derived(cloud.s?.servers.find((s) => s.id === id));
  const setup = $derived(x?.setup);
  // A working step's time moves: looked at again every 30 s while this is open and a step works, and never otherwise.
  let now = $state(Date.now());
  $effect(() => {
    if (!x || !current(x) || current(x)?.state === 'failed') return;
    now = Date.now();
    return visibleInterval(() => (now = Date.now()), 30_000);
  });
  const hm = (t: number) => new Date(t).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });
  const icon = (s: string) => (s === 'done' ? 'circle-check' : s === 'failed' ? 'circle-x' : s === 'late' ? 'calendar-clock' : s === 'working' ? 'loader-circle' : '');

  async function copy() {
    if (!x) return;
    try {
      await navigator.clipboard.writeText(asText(x, Date.now()));
      app.say(WC.copied);
    } catch {
      app.say(WC.copyFailed);
    }
  }
  // The server is gone from the list (deleted, tried again): the sheet closes.
  $effect(() => {
    if (cloud.s && !x) onClose();
  });
</script>

{#if x}
  <SetPage title={WC.stepsTitle(x.name)} cls="cld clsteps" dlg="dialog ask wide" fill {onClose}>
    <div class="clsb">
      <p class="snote cllead">{WC.stepsLead}</p>
      {#if !setup}
        <p class="snote out">{WC.oldServer}</p>
      {:else}
        <p class="snote out clheard">{setup.heardAt ? WC.heard(hm(setup.heardAt)) : WC.neverHeard}</p>
        {#if WC.versions(setup.script, setup.engineBuild)}<p class="snote out clver mono">{WC.versions(setup.script, setup.engineBuild)}</p>{/if}
        <!-- The server's problem, unless a late or failed step already says it in its own words below. -->
        {#if x.problem && !setup.steps.some((t) => (t.state === 'late' || t.state === 'failed') && t.why)}<p class="clline clbad clprob" role="alert">{x.problem}</p>{/if}
        <ol class="clsl" aria-label={WC.stepsTitle(x.name)}>
          {#each setup.steps as s (s.id)}
            <li class="clstep {s.state}" data-step={s.id} data-state={s.state}>
              <span class="clsi" aria-hidden="true">{#if icon(s.state)}<Icon name={icon(s.state)} size={15} />{:else}<span class="clring"></span>{/if}</span>
              <span class="clsn">
                <b>{WC.step[s.id]}</b>
                <span class="clsline">{WC.stepLine[s.id]}</span>
                {#if s.why}<span class="clsline clbad" role={s.state === 'late' || s.state === 'failed' ? 'alert' : undefined}>{s.why}</span>{/if}
              </span>
              <span class="clst2"><span class="vh">{WC.stepState[s.state]}. </span>{[s.startedAt ? took(s, now) : '', s.state === 'working' || s.state === 'waiting' ? WC.limitWord(s.limitSecs) : ''].filter(Boolean).join(' · ')}</span>
            </li>
          {/each}
        </ol>
        <h4 class="hd cllh">{WC.logHead}</h4>
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <pre class="cllog mono" role="log" aria-label={WC.logHead} tabindex="0">{(setup.log ?? []).length ? (setup.log ?? []).join('\n') : WC.logNone}</pre>
        <p class="snote out">{WC.logNote}</p>
      {/if}
    </div>
    <div class="clfoot">
      <div class="row clsk">
        <button type="button" class="btn out k clcopy" onclick={copy}><Icon name="copy" size={14} />{WC.copyLog}</button>
        <span class="sp"></span>
        {#if offersRetry(x)}
          <button type="button" class="btn out k red cldelsrv" onclick={() => onDelete(x)}>{WC.deleteServer}</button>
          <button type="button" class="btn pri k clretry" onclick={() => onRetry(x)}>{WC.tryAgain}</button>
        {:else}
          <button type="button" class="btn out k" onclick={onClose}>{WC.close}</button>
        {/if}
      </div>
    </div>
  </SetPage>
{/if}
