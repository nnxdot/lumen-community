<script lang="ts">
  // Send later: three quick times and any other, said in words before it is set.
  import Ask from './Ask.svelte';
  import { quickTimes } from '../state/work.svelte';
  import { WW, when } from '../words-work';

  let { destination, onPick, onDone }: { destination?: string; onPick: (at: number) => unknown; onDone: () => void } = $props();
  const now = Date.now();
  const quick = quickTimes(now);
  let at = $state(quick[0].at);
  let other = $state('');
  const pad = (n: number) => String(n).padStart(2, '0');
  const local = (t: number) => {
    const d = new Date(t);
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
  };
  function onOther(event: Event) {
    at = new Date((event.currentTarget as HTMLInputElement).value).getTime();
  }
  const ahead = $derived(at > Date.now());
</script>

<Ask title={WW.sendLaterTitle} yes={WW.laterKey} disabled={!ahead} why={WW.pastTime} onYes={() => at > Date.now() ? onPick(at) : (at = NaN)} {onDone}>
  <div class="opts1" role="radiogroup" aria-label={WW.sendLaterTitle}>
    {#each quick as x (x.label)}
      <button type="button" class="opt k" class:on={at === x.at} role="radio" aria-checked={at === x.at} onclick={() => { other = ''; at = x.at; }}><span class="r"></span><span><b>{x.label}</b>{when(x.at, now)}</span></button>
    {/each}
  </div>
  <label class="lab" for="later-at">{WW.pickTime}</label>
  <input id="later-at" class="field" type="datetime-local" min={local(now)} bind:value={other} oninput={onOther} />
  <p class="hint wrap" role="status">{#if destination}<bdi>{destination}</bdi> · {/if}{ahead ? WW.sendsAt(at, now) : WW.pastTime}</p>
</Ask>
