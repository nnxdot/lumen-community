<script lang="ts">
  // A new phone joining her devices by one approval (docs/JOIN.md), from the Connect page: it signs in to her account
  // by itself (no computer yet), asks to join, shows six digits for her to type on a phone or computer she already
  // uses, and takes the four digits that device then shows. Only then is it joined; the app opens its computer's
  // Inbox. The page holds no key, token or anything sealed: the shell does (`Shell.account`).
  import { onMount } from 'svelte';
  import Mark from '../ui/Mark.svelte';
  import Icon from '../ui/Icon.svelte';
  import type { PhoneAccount, Shell } from '../shell/types';
  import { W } from '../words';
  import { WJ } from '../words-join';
  import '../account/join.css';

  let { shell, onConnected, onBack }: { shell: Shell; onConnected: (how: { machineName: string }) => void; onBack: () => void } = $props();
  // svelte-ignore state_referenced_locally
  const acc = shell.account!;
  let s = $state<PhoneAccount | null>(null);
  let busy = $state(false);
  let four = $state('');
  let field: HTMLInputElement | undefined = $state();
  onMount(() => {
    void acc.get().then((x) => (s = x));
    return acc.onChange((x) => (s = x));
  });
  const join = $derived(s?.join);
  // The four-digit field takes the focus when it comes.
  $effect(() => {
    if (join?.state === 'confirm') queueMicrotask(() => field?.focus());
  });
  async function run(p: () => Promise<PhoneAccount>) {
    busy = true;
    try {
      s = await p();
    } catch {
      s = await acc.get();
    } finally {
      busy = false;
    }
  }
  async function confirm(e: SubmitEvent) {
    e.preventDefault();
    const d = four.replace(/\D/g, '');
    if (d.length !== 4 || busy) return;
    busy = true;
    try {
      const r = await acc.confirm(d);
      onConnected(r);
    } catch {
      s = await acc.get();
      four = '';
    } finally {
      busy = false;
    }
  }
  async function copy(code: string) {
    try {
      await navigator.clipboard?.writeText(code);
    } catch {
      /* no clipboard */
    }
  }
  const spaced = (d: string) => (d.length === 6 ? `${d.slice(0, 3)} ${d.slice(3)}` : d);
  async function back() {
    if (join && join.state !== 'failed') await acc.joinCancel();
    onBack();
  }
</script>

<div class="reach jphone" data-join-phone={join?.state ?? (s?.signedIn ? 'signed-in' : s?.signingIn ? 'signing-in' : 'signed-out')}>
  <div class="mark"><Mark size={40} /><span class="wm">{W.app}</span></div>
  <h1 class="tt">{WJ.joinTitle}</h1>
  {#if !s}
    <p class="jnote">{WJ.waitingGitHub}</p>
  {:else if !s.built}
    <p class="jnote">{WJ.notBuilt}</p>
    <span class="grow"></span>
    <button class="big no k" onclick={onBack}><Icon name="arrow-left" size={18} />{WJ.back}</button>
  {:else if s.signingIn}
    <p class="jnote">{WJ.codeHead}</p>
    <div class="jbig" data-code>{s.signingIn.userCode}</div>
    <p class="jnote">{WJ.codeHelp}</p>
    <div class="jwait" role="status"><span class="dot wait"></span>{WJ.waitingGitHub}</div>
    <span class="grow"></span>
    <button class="big yes k" onclick={() => { void copy(s!.signingIn!.userCode); void shell.openLink(s!.signingIn!.verifyAt); }}><Icon name="external-link" size={18} />{WJ.openGitHub}</button>
    <button class="big no k" onclick={() => copy(s!.signingIn!.userCode)}><Icon name="copy" size={18} />{WJ.copy}</button>
    <button class="big no k" onclick={() => run(() => acc.cancel())}>{WJ.cancel}</button>
  {:else if !s.signedIn}
    <p class="jnote">{WJ.joinLead}</p>
    <ol class="csteps">{#each WJ.steps as w, i (w)}<li><span class="n" aria-hidden="true">{i + 1}</span><span>{w}</span></li>{/each}</ol>
    {#if s.problem}<div class="err" role="alert"><Icon name="circle-alert" size={16} /><span>{WJ.problems[s.problem] ?? WJ.problems.unreachable}</span></div>{/if}
    <span class="grow"></span>
    <button class="big yes k" aria-disabled={busy} onclick={() => run(() => acc.signin())}><Icon name="user" size={18} />{WJ.signIn}</button>
    <button class="big no k" onclick={onBack}><Icon name="arrow-left" size={18} />{WJ.back}</button>
  {:else if !join || join.state === 'joined'}
    <p class="jwho"><Icon name="user" size={16} />{WJ.signedIn(s.signedIn.login)}</p>
    <p class="jnote">{WJ.computers(s.computers)}</p>
    <span class="grow"></span>
    <button class="big yes k" aria-disabled={busy} onclick={() => run(() => acc.join())}><Icon name="shield-check" size={18} />{WJ.ask}</button>
    <button class="big no k" onclick={() => run(() => acc.signout())}>{WJ.signOut}</button>
  {:else if join.state === 'asking'}
    <p class="jnote">{WJ.asking}</p>
    <div class="jwait" role="status"><span class="dot wait"></span>{WJ.waitingApprove}</div>
    <span class="grow"></span>
    <button class="big no k" onclick={back}>{WJ.cancel}</button>
  {:else if join.state === 'digits'}
    <p class="jnote">{WJ.showSix}</p>
    <div class="jbig" data-six aria-live="polite">{spaced(join.digits ?? '')}</div>
    <div class="jwait" role="status"><span class="dot wait"></span>{WJ.waitingApprove}</div>
    <span class="grow"></span>
    <button class="big no k" onclick={back}>{WJ.cancel}</button>
  {:else if join.state === 'confirm'}
    <p class="jwho"><Icon name="shield-check" size={16} /><span class="bidi">{WJ.approvedBy(join.approver ?? '')}</span></p>
    <form class="jfour" onsubmit={confirm}>
      <label for="join-four">{WJ.typeFour}</label>
      <input id="join-four" class="field jfield" bind:this={field} bind:value={four} inputmode="numeric" autocomplete="one-time-code" maxlength="5" placeholder="0000" aria-label={WJ.fourLabel} />
      <small class="jnote">{WJ.oneTryFour}</small>
      <span class="grow"></span>
      <button type="submit" class="big yes k" aria-disabled={busy || four.replace(/\D/g, '').length !== 4}>{busy ? WJ.joining : WJ.join}</button>
      <button type="button" class="big no k" onclick={back}>{WJ.cancel}</button>
    </form>
  {:else}
    <div class="err" role="alert"><Icon name="circle-x" size={16} /><span>{WJ.failed[join.why ?? 'ended'] ?? WJ.failed.ended}</span></div>
    <span class="grow"></span>
    <button class="big yes k" onclick={() => run(() => acc.join())}>{WJ.again}</button>
    <button class="big no k" onclick={back}><Icon name="arrow-left" size={18} />{WJ.back}</button>
  {/if}
</div>
