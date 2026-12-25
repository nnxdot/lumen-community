<script lang="ts">
  // GitHub's device sign-in, run by the engine on the computer with Lumen's own GitHub app (PANELS-24, CONNECT-28;
  // round 15, lane github): a key that starts it, then GitHub's one-time code and its page, to type it there from this
  // device or any other; it moves on by itself when GitHub says yes. The token stays in that computer's keystore: no
  // device ever carries it. Signed in shows whose sign-in Lumen uses there: its own, or gh's own on that computer.
  import { visibleInterval } from '../../ui/visible-interval';
  import { onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { openLink } from '../../state/link';
  import type { GhStatus } from '../../protocol/types-github';
  import { WG } from './words-git';
  import { WS } from './words-signin';

  // out: the place already knows gh is signed out there (a list gh refused): the sign-in shows until GitHub says yes.
  let { machineId, where, touch = false, settings = false, out = false }: { machineId?: string; where: string; touch?: boolean; settings?: boolean; out?: boolean } = $props();
  const app = useApp();
  let st = $state.raw<GhStatus | null>(null);
  // Whether the card has had its first look (a sign-in already signed in then is not news).
  let st0 = false;
  let busy = $state(false);
  // Another computer of the set's gh: passed on there by its id. This computer's own: no id.
  const target = $derived(machineId && machineId !== app.machines.find((m) => m.self)?.id ? { machineId } : {});
  // Round 15 (item 3): a sign-in that ended while this device was away (a phone that left for GitHub's page, its
  // connection taken meanwhile) is read again: when the connection is back, when the app is in view again, and every
  // 10 s while a code waits. Signed in is said once, however it was heard.
  const LOOK_MS = 10_000;
  function take(next: GhStatus) {
    const was = st?.signIn;
    st = next;
    const now = next.signIn;
    // Said when it is seen to happen (not again each time the card opens on a sign-in that ended before).
    if (now?.state === 'signed-in' && st0 && (!was || was.id !== now.id || was.state !== 'signed-in')) app.say(WG.signedIn(where));
    st0 = true;
  }
  function look() {
    void app.engine.call('gh.status', target).then(take, () => {});
  }
  onMount(() => {
    look();
    const offEvents = app.engine.listen((f) => {
      if (f.event === 'github' && (!('machineId' in target) || f.data.machineId === target.machineId)) take(f.data.status);
    });
    const offStatus = app.engine.onStatus((x) => x === 'open' && look());
    const back = () => document.visibilityState === 'visible' && live && look();
    document.addEventListener('visibilitychange', back);
    window.addEventListener('focus', back);
    return () => {
      offEvents();
      offStatus();
      document.removeEventListener('visibilitychange', back);
      window.removeEventListener('focus', back);
    };
  });
  // While a code waits, and only then: a look now and then, in case a word from the computer was lost.
  $effect(() => {
    if (s?.state !== 'waiting') return;
    return visibleInterval(look, LOOK_MS);
  });
  const s = $derived(st?.signIn);
  /** How it ended, in words; gh's own words beside where they say more. */
  const end = $derived.by(() => {
    if (!s) return null;
    if (s.why === 'denied') return { text: WS.denied, gh: null };
    if (s.why === 'expired') return { text: WS.expired, gh: null };
    if (s.why === 'network') return { text: WS.network, gh: s.words ?? null };
    if (s.state === 'timed-out') return { text: WG.signInTimedOut, gh: null };
    if (s.state === 'failed') return { text: `${WG.signInFailed}: ${s.words ?? ''}`.trim(), gh: null };
    if (s.state === 'cancelled') return { text: WG.signInCancelled, gh: null };
    return null;
  });
  async function run(m: 'gh.signIn' | 'gh.signInCancel' | 'gh.signOut') {
    busy = true;
    try {
      st = await app.engine.call(m, target);
    } catch (e) {
      app.warn((e as Error)?.message || String(e));
    } finally {
      busy = false;
    }
  }
  const live = $derived(s && (s.state === 'starting' || s.state === 'waiting'));
  // Signed in: Lumen's own sign-in (it needs no gh), or gh's own (an older engine says no `via`: gh's).
  const signedIn = $derived(!!st && (st.via === 'lumen' || st.via === 'gh' || (!st.via && st.gh === 'ready')));
</script>

<div class="gsign" class:touch class:settings>
  {#if st && signedIn && !live && (!out || s?.state === 'signed-in')}
    <p class="gsok"><Icon name="circle-check" size={16} class="ok" />{st.login ? WG.signedInAs(st.login, where) : WG.signedIn(where)}</p>
    {#if st.via === 'lumen'}<p class="gsmall">{WS.viaLumen}</p>{:else if st.via === 'gh'}<p class="gsmall">{WS.viaGh(where)}</p>{/if}
    {#if st.gh === 'missing'}<p class="gsmall">{WS.noGh}</p>{/if}
    {#if settings}
      <div class="gskeys">
        {#if st.via === 'gh'}<button class="btn out k" aria-busy={busy} onclick={() => run('gh.signIn')}><Icon name="user" size={15} />{WS.useLumen}</button>{/if}
        <button class="lk red k" onclick={() => run('gh.signOut')} aria-busy={busy}>{st.via === 'gh' ? WS.signOutGh : WG.signOut}</button>
      </div>
      {#if st.via === 'lumen'}<p class="gsmall">{WS.revoke}</p>{/if}
    {/if}
  {:else if s?.state === 'waiting' && s.code}
    <b class="gsh">{WG.signInOn(where)}</b>
    <p class="gsw">{WG.signInGo}</p>
    <div class="gcode" aria-label={WG.signInCode}>
      <span class="mono num">{s.code}</span>
      <button class="ib k" aria-label={WG.copyCode} data-tip={WG.copyCode} onclick={() => s.code && app.copy(s.code)}><Icon name="copy" size={15} /></button>
    </div>
    <div class="gskeys">
      <button class="btn pri k" onclick={() => s.url && openLink(s.url)}><Icon name="external-link" size={15} />{WG.openPage}</button>
      <button class="btn out k" onclick={() => run('gh.signInCancel')}>{WG.cancel}</button>
    </div>
    <p class="gsmall"><span class="mono">github.com/login/device</span> · {WG.signInWaiting}</p>
  {:else if s?.state === 'starting'}
    <b class="gsh">{WG.signInOn(where)}</b>
    <p class="gsw">{WG.signInStarting}</p>
  {:else}
    <b class="gsh">{WG.ghSignedOut(where)}</b>
    <p class="gsw">{WG.signInWhy(where)}</p>
    {#if st?.gh === 'missing'}<p class="gsmall">{WS.noGh}</p>{/if}
    {#if end}<p class={s?.state === 'cancelled' ? 'gsw' : 'gsbad'} role="status">{end.text}</p>{#if end.gh}<p class="gsmall"><span>{WS.ghSaid}:</span> <span class="mono">{end.gh}</span></p>{/if}{/if}
    <button class="btn pri k" aria-busy={busy} onclick={() => run('gh.signIn')}><Icon name="user" size={15} />{s?.state === 'failed' || s?.state === 'timed-out' ? WG.again : WG.signIn}</button>
  {/if}
</div>
