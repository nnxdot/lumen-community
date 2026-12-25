<script lang="ts">
  // Round 19, lane addons-manage (ADDONS.md §4 `addon.write`, §8): the install card, the last thing in a thread when an
  // agent made or updated an add-on. Drawn as a request is (ReqBlock): a one-line label with its mark, one block on the
  // sidebar's ground with the amber waiting edge, then one row of keys. The block says what it is and, in plain words,
  // each permission with a tick she may take away; Allow grants what is ticked (`addon.allow`) and nothing else; Not
  // now puts the card away and adds nothing. Nothing on it answers any other request or changes an access level
  // (§1.4): it calls `addon.allow` and, for Not now, this card's own pending.
  import { untrack } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Beam from '../ui/Beam.svelte';
  import { addonsOf, allTicks, grantCount, ticked } from './store.svelte';
  import type { AddonPending } from './standin';
  import { WAD } from './words';
  import InstallBody from './InstallBody.svelte';
  import './addons.css';

  let { id, pd, phone = false }: { id: string; pd: AddonPending; phone?: boolean } = $props();
  const app = useApp();
  const st = addonsOf(app);
  const s = $derived(app.shells.get(id));
  const who = $derived(s?.agentId ? app.agentName(s.agentId) : WAD.cardAgent);
  const a = $derived(pd.addon);
  const label = $derived(pd.from ? WAD.cardUpdate(who, a.name, a.version) : WAD.cardLabel(who, a.name));
  // Everything it asks for starts ticked: Allow is hers to press, and she can take any of it away first.
  let keep = $state(untrack(() => allTicks(pd.addon.asked)));
  let busy = $state(false);
  let done = $state<'allowed' | 'no' | null>(null);
  async function allow() {
    if (busy) return;
    busy = true;
    try {
      await st.allow(a.id, a.version, ticked(a.asked, keep));
      done = 'allowed';
      app.say(WAD.allowed(a.name));
    } catch (e) {
      app.fail(e);
    } finally {
      busy = false;
    }
  }
  async function notNow() {
    if (busy) return;
    busy = true;
    try {
      await st.notNow(pd.id);
      done = 'no';
    } catch (e) {
      app.fail(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if done}
  <div class="r10ask r10rec adm-card-done" data-addon-card={pd.id}>
    <div class="r10lab"><Icon name={done === 'allowed' ? 'circle-check' : 'ban'} size={15} class={done === 'allowed' ? 'r10grn' : ''} /><span class="bidi">{done === 'allowed' ? WAD.answeredAllow(a.name) : WAD.answeredNo(a.name)}</span></div>
  </div>
{:else}
  <div class="r10ask adm-card" class:adm-card-ph={phone} role="group" aria-label={label} data-addon-card={pd.id}>
    <div class="r10lab"><Icon name="layers" size={15} /><span class="bidi">{label}</span></div>
    <Beam active tone="waiting">
      <div class="r10blk adm-blk">
        <InstallBody addon={a} mode="tick" bind:keep />
        <p class="adm-pick">{WAD.pickLine}</p>
      </div>
    </Beam>
    <div class="r10keys adm-ckeys">
      <button class="r10key pri k adm-allow" aria-disabled={busy} onclick={allow}>{WAD.allowWith(grantCount(ticked(a.asked, keep)))}</button>
      <button class="r10key k adm-notnow" aria-disabled={busy} onclick={notNow}>{WAD.notNow}</button>
      <span class="adm-nothing">{WAD.nothingRuns}</span>
    </div>
  </div>
{/if}
