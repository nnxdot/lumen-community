<script lang="ts">
  // Round 19 (addons-phone): Lumen's one target in Android's share sheet opens this: what was shared, the add-ons'
  // share parts ("Lumen: <title>", ADDONS.md §3.1 `share`; phone and Fold only, active, on here, none for a guest),
  // and a plain "Send to a thread". A pick fills a message box; nothing is sent until she presses Send.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { W } from '../words';
  import { leave, scrimIn, sheet as sheetAction } from '../phone/gesture';
  import { here, manifestPart } from './source.svelte';
  import { shareParts, type Offered } from './parts';
  import { closeShare, shared, toNewThread, toThread } from './share.svelte';
  import { WA } from './words';

  let { fold = false }: { fold?: boolean } = $props();
  const app = useApp();
  let scrim: HTMLButtonElement | undefined = $state();
  const parts = $derived(shareParts(here.list, fold ? 'fold' : 'phone', { guest: !!app.guest }));
  /** Picking a thread: for a part whose thread is "pick" (its prompt), or for Send to a thread (null). */
  let picking = $state<{ prompt: string | null } | null>(null);
  const threads = $derived(picking ? app.listOrder().filter((id) => app.shells.has(id)).slice(0, 40) : []);

  async function choose(o: Offered) {
    const mp = await manifestPart(app, o.addon, o.part.id);
    const prompt = mp?.prompt ?? '{{shared}}';
    if (mp?.thread === 'new') toNewThread(app, prompt);
    else picking = { prompt };
  }
  const close = () => closeShare();
  const preview = $derived(shared.text.length > 280 ? `${shared.text.slice(0, 280)}…` : shared.text);
</script>

{#if shared.open}
  <button class="pscrim" bind:this={scrim} aria-label={W.cancel} tabindex="-1" onclick={close} in:scrimIn out:leave={{ kind: 'scrim' }}></button>
  <div class="sheet adshare" role="dialog" aria-modal="true" aria-label={WA.shareTitle} use:sheetAction={{ onClose: close, scrim: () => scrim }} out:leave={{ kind: 'sheet' }}>
    <span class="grab" aria-hidden="true"></span>
    {#if !picking}
      <h5>{WA.shareTitle}</h5>
      <div class="sb">
        <div class="adshared" aria-label={WA.shared}><span class="adlab">{WA.shared}</span><p class="bidi">{preview}</p>{#each shared.files as file}<p class="ell bidi">{file.name}</p>{/each}</div>
        <button class="mrow k" data-share="thread" onclick={() => (picking = { prompt: null })}><Icon name="message-square" size={15} /><span class="adrow"><b>{WA.sendToThread}</b><span>{WA.sendToThreadSub}</span></span></button>
        <button class="mrow k" data-share="new" onclick={() => toNewThread(app, null)}><Icon name="square-pen" size={15} /><span class="adrow"><b>{WA.newThread}</b></span></button>
        {#each parts as o (o.addon.id + '/' + o.part.id)}
          <button class="mrow k" data-share={`${o.addon.id}/${o.part.id}`} onclick={() => void choose(o)}><Icon name="layers" size={15} /><span class="adrow"><b>{o.part.title || o.addon.name}</b><span>{WA.fromAddon(o.addon.name)}</span></span></button>
        {/each}
        <p class="mrowd adnote">{WA.nothingSent}</p>
      </div>
    {:else}
      <h5>{WA.pickThread}</h5>
      <div class="sb">
        {#each threads as id (id)}
          {@const s = app.shells.get(id)}
          <button class="mrow k" data-pick={id} onclick={() => toThread(app, id, picking?.prompt ?? null)}><Icon name="message-square" size={15} /><span class="ell bidi" class:unt={!s?.title}>{s?.title || W.untitled}</span></button>
        {:else}
          <p class="mrowd">{WA.noThreads}</p>
        {/each}
        <button class="mrow k" onclick={() => (picking = null)}><Icon name="chevron-left" size={15} />{WA.back}</button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .adshared {
    margin: 0 0 8px;
    padding: 10px 12px;
    border: 1px solid var(--color-rule);
    border-radius: calc(8px * var(--radius-scale, 1));
    background: var(--color-s1);
  }
  .adshared p {
    margin: 2px 0 0;
    font-size: 14px;
    line-height: 20px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    max-height: 120px;
    overflow: hidden;
    color: var(--color-tx);
  }
  .adlab {
    font-size: 12px;
    color: var(--color-m1);
  }
  .adrow {
    display: flex;
    flex-direction: column;
    min-width: 0;
    text-align: left;
  }
  .adrow b {
    font-weight: 600;
  }
  .adrow span {
    font-size: 12px;
    line-height: 16px;
    color: var(--color-m1);
  }
  .adnote {
    margin-top: 8px;
  }
</style>
