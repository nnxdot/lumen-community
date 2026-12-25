<script lang="ts">
  // Round 26 (lane head, item 38; drawing r26-notes/8-bars-usage.html): the Preview's address as a field on the raised
  // ground with a line: a dot that is green while the page answers, amber while it loads and red when it does not;
  // then the host in the text colour, the port quieter and the path after it. Typed to change it, Enter goes there and
  // Esc lets it be, as before. The parts are drawn over the field while it is not being typed in; the field's own
  // text is what is typed (and what a screen reader reads).
  import type { PreviewCtl } from './preview.svelte';
  import { addressParts } from './history';
  import { WV } from '../words-preview';
  import { WH26 } from '../words-r26-head';

  let { ctl, phone = false, tight = false }: { ctl: PreviewCtl; phone?: boolean; tight?: boolean } = $props();
  let typing = $state<string | null>(null);
  const field = $derived(typing ?? ctl.short);
  const parts = $derived(typing === null ? addressParts(ctl.short) : null);
  const dot = $derived(ctl.dot);
  const dotWord = $derived(dot === 'ok' ? WH26.answers : dot === 'wait' ? WH26.loading : dot === 'bad' ? WH26.fails : '');
  // A new address from the agent or another device: what was being typed gives way.
  let last: string | undefined | null = null;
  $effect(() => {
    const u = ctl.url;
    if (u === last) return;
    last = u;
    typing = null;
  });
  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (typing === null) return;
    if (await ctl.setAddress(typing)) {
      typing = null;
      (document.activeElement as HTMLElement | null)?.blur();
    }
  }
</script>

<form class="pvform pv26f" class:tight class:parted={!!parts} onsubmit={submit}>
  {#if dot}<i class="pvdot {dot}" role="img" aria-label={dotWord} data-tip={dotWord}></i>{/if}
  <input
    class="pvurl"
    aria-label={WV.address}
    placeholder={WV.addressHint}
    spellcheck="false"
    autocomplete="off"
    autocapitalize={phone ? 'off' : undefined}
    inputmode={phone ? 'url' : undefined}
    enterkeyhint={phone ? 'go' : undefined}
    value={field}
    oninput={(e) => (typing = (e.currentTarget as HTMLInputElement).value)}
    onkeydown={(e) => e.key === 'Escape' && ((typing = null), (ctl.problem = null), (e.currentTarget as HTMLInputElement).blur())}
    onblur={() => typing !== null && typing === ctl.short && (typing = null)}
  />
  {#if parts}<span class="pvparts" aria-hidden="true"><span class="pva-h">{parts.host}</span>{#if parts.port}<span class="pva-p">{parts.port}</span>{/if}{#if parts.path}<span class="pva-r">{parts.path}</span>{/if}</span>{/if}
</form>
