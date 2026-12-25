<script lang="ts">
  // A phone that is not paired (REMOTE.md; polish10-phone p6): the way to pair in three numbered steps, a small
  // picture of the card the computer shows, then Scan the code, Paste the link, or Try the demo. Pairing errors are
  // worded from the shell's ShellError. On an open Fold it sits on the left page.
  import { onMount } from 'svelte';
  import Mark from '../ui/Mark.svelte';
  import Icon from '../ui/Icon.svelte';
  import type { Shell, ShellError } from '../shell/types';
  import { W } from '../words';
  import { WP } from '../words-phone';
  import { WR } from '../words-reach';
  import CardPicture from './CardPicture.svelte';
  import { WJ } from '../words-join';

  let { shell, note, offered, onConnected }: { shell: Shell; note?: string; offered?: string; onConnected: (how: { machineName: string } | 'demo') => void } = $props();
  let busy = $state<'scan' | 'pair' | 'demo' | null>(null);
  // svelte-ignore state_referenced_locally
  let error = $state<string | null>(note === 'removed' ? WP.removedHere : null);
  // svelte-ignore state_referenced_locally
  let removed = $state(note === 'removed');
  let pasting = $state(false);
  let link = $state('');
  let field: HTMLInputElement | undefined = $state();
  const foldQ = matchMedia('(min-width: 680px)');
  let wide = $state(foldQ.matches);
  onMount(() => {
    const on = () => (wide = foldQ.matches);
    foldQ.addEventListener('change', on);
    document.body.dataset.layout = 'phone';
    return () => foldQ.removeEventListener('change', on);
  });
  const say = (e: unknown) => {
    removed = false;
    error = typeof e === 'string' && WP.pairError[e as ShellError] ? WP.pairError[e as ShellError] : WP.pairFailed;
  };
  async function pair(text: string) {
    busy = 'pair';
    error = null;
    try {
      const r = await shell.pair(text.trim());
      onConnected(r);
    } catch (e) {
      say(e);
    } finally {
      busy = null;
    }
  }
  async function scan() {
    busy = 'scan';
    error = null;
    try {
      const text = await shell.scan();
      busy = null;
      if (text) await pair(text);
    } catch (e) {
      busy = null;
      say(e);
    }
  }
  async function paste() {
    pasting = true;
    error = null;
    // The clipboard may be closed to the page; the field is there either way.
    try {
      const t = await navigator.clipboard?.readText?.();
      if (t && t.trim().startsWith('lumen-community://')) link = t.trim();
    } catch {
      /* typed or pasted by hand */
    }
    queueMicrotask(() => field?.focus());
  }
  // NOTIFY.md, "Links" (round 9): a pairing link opened from outside (the camera, a lumen-community:// link) fills the
  // field; nothing pairs until she presses Connect.
  $effect(() => {
    if (!offered) return;
    link = offered;
    pasting = true;
    error = null;
  });
  // JOIN.md: Join with your account, where the shell has the phone's own account (its page comes when first asked for).
  let withAccount = $state(false);
  let JoinAccount = $state.raw<typeof import('./JoinAccount.svelte').default | null>(null);
  let JoinPicture = $state.raw<typeof import('./JoinPicture.svelte').default | null>(null);
  async function openAccount() {
    JoinAccount ??= (await import('./JoinAccount.svelte')).default;
    JoinPicture ??= (await import('./JoinPicture.svelte')).default;
    withAccount = true;
  }
  function demo() {
    busy = 'demo';
    onConnected('demo');
  }
</script>

<div class="ph" class:half={wide} style:width={wide ? 'calc((100vw - 20px) / 2)' : null} style:position={wide ? 'fixed' : null}>
  {#if withAccount && JoinAccount}
  <JoinAccount {shell} onConnected={(r) => onConnected(r)} onBack={() => (withAccount = false)} />
  {:else}
  <div class="reach">
    <div class="mark">
      <Mark size={40} /><span class="wm">{W.app}</span>
    </div>
    <h1 class="tt">{WP.connectTitle}</h1>
    {#if !pasting}
      <p>{WR.connectLead}</p>
      <ol class="csteps">
        {#each WR.connectSteps as w, i (w)}<li><span class="n" aria-hidden="true">{i + 1}</span><span>{w}</span></li>{/each}
        <li><span class="n" aria-hidden="true">3</span><span>{WR.connectStep3[0]}<b>{WR.connectStep3[1]}</b>{WR.connectStep3[2]}<b>{WR.connectStep3[3]}</b>{WR.connectStep3[4]}</span></li>
      </ol>
    {:else}
      <p>{WP.connectText}</p>
    {/if}
    {#if error}
      <div class="err" class:note={removed} role="alert"><Icon name={removed ? 'circle-alert' : 'circle-x'} size={16} /><span>{error}</span></div>
    {/if}
    {#if pasting}
      <form onsubmit={(e) => { e.preventDefault(); if (link.trim()) void pair(link); }}>
        <label for="pairlink">{WP.linkLabel}</label>
        <input id="pairlink" class="field" bind:this={field} bind:value={link} placeholder={WP.linkPlaceholder} autocomplete="off" autocapitalize="off" spellcheck="false" inputmode="url" />
        <button type="submit" class="big yes k" aria-disabled={!link.trim() || !!busy}>{busy === 'pair' ? WP.connecting() : WP.connect}</button>
        <button type="button" class="big no k" onclick={() => { pasting = false; link = ''; }}>{W.cancel}</button>
      </form>
    {/if}
    {#if !pasting && !error && !wide}
      <span class="grow cg"></span>
      <CardPicture />
    {/if}
    <span class="grow"></span>
    {#if !pasting}
      <p class="guest-hint">Joining as a guest? Ask the owner to open Settings → Devices → Invite guest.</p>
      <button class="big yes k" aria-disabled={!!busy} onclick={scan}><Icon name="layout-grid" size={18} />{busy === 'pair' ? WP.connecting() : WP.scanCode}</button>
      <button class="big no k" aria-disabled={!!busy} onclick={paste}><Icon name="link" size={18} />{WP.pasteLink}</button>
    {/if}
    {#if !pasting && shell.account}<button class="big no k" aria-disabled={!!busy} onclick={openAccount}><Icon name="user" size={18} />{WJ.withAccount}</button>{/if}
    <button class="big no k" aria-disabled={!!busy} onclick={demo}><Icon name="play" size={18} />{WP.tryDemo}</button>
    <small>{WP.demoText}</small>
  </div>
  {/if}
</div>
{#if wide}
  <!-- An open Fold: the picture of the computer's card on the right page, so it is not left blank. -->
  <div class="ph cright" aria-hidden="true">{#if withAccount && JoinPicture}<JoinPicture />{:else}<CardPicture />{/if}</div>
{/if}

<style>
  .guest-hint { margin:6px 0 10px; color:var(--color-m1); font-size:13px; line-height:1.45; text-align:center; }
</style>
