<script lang="ts">
  // The Lumen Relay row in Settings → Devices (docs/JOIN.md): Lumen's relay comes with signing in to the account,
  // with nothing to type; a switch turns it off; New Relay Address gives this computer a new address there. Her own
  // relay, when she sets one, comes first (the row under this one). An engine before JOIN.md has no lumenRelay, and
  // then this row is not shown.
  import SetAsk from '../screens/settings/SetAsk.svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { W } from '../words';
  import { WJ } from '../words-join';
  import '../account/join.css';

  const app = useApp();
  const r = $derived(app.remote);
  const lr = $derived(r?.lumenRelay);
  const inUse = $derived(!!r?.relay?.lumen);
  const line = $derived(
    !lr ? '' : lr.ready === 'not-built' ? WJ.lumenNotBuilt : lr.ready === 'not-included' ? WJ.lumenNotIncluded : lr.ready === 'signed-out' ? WJ.lumenSignedOut : !lr.on ? WJ.lumenOff : inUse ? WJ.lumenOn : WJ.lumenOwnFirst,
  );
  // How the connection to it stands, in the words the relay row uses, while it is the one in use.
  const reach = $derived(inUse && r?.relay ? (WJ.reach[r.relay.reach] ?? '') : '');
  let busy = $state(false);
  let asking = $state(false);
  async function call<T>(p: () => Promise<T>) {
    busy = true;
    try {
      return await p();
    } catch (e) {
      app.fail(e);
      return null;
    } finally {
      busy = false;
    }
  }
  async function flip() {
    if (!lr) return;
    const s = await call(() => app.engine.call('remote.lumenRelay', { on: !lr.on }));
    if (s) app.remote = s;
  }
  async function newAddress() {
    asking = false;
    const s = await call(() => app.engine.call('remote.relay.new', {}));
    if (s) {
      app.remote = s;
      app.say(WJ.newDone);
    }
  }
</script>

{#if lr?.ready === 'yes'}
  <!-- The row is the switch, as the network row is. -->
  <button class="fl sw k dvrow jlumen" role="switch" aria-checked={lr.on} data-lumen-relay="yes" disabled={busy} onclick={flip}>
    <Icon name="s-cloud" size={18} class={inUse && r?.relay?.reach === 'online' ? 'on' : 'dim'} />
    <span class="bx" class:on={lr.on}>{#if lr.on}<Icon name="check" size={10} />{/if}</span>
    <span class="swt"><b>{WJ.lumen}</b><span>{line}</span>{#if reach}<span role="status">{reach}</span>{/if}</span>
  </button>
  {#if r?.relay}
    <div class="fl dvrow jnew">
      <span class="swt"><span>{WJ.newWhy}</span></span>
      <span class="dvk"><button class="btn out sm k" disabled={busy} onclick={() => (asking = true)}>{WJ.newAddress}</button></span>
    </div>
  {/if}
{:else if lr}
  <div class="fl dvrow jlumen" data-lumen-relay={lr.ready}>
    <Icon name="s-cloud" size={18} class="dim" />
    <span class="swt"><b>{WJ.lumen}</b><span>{line}</span></span>
    {#if lr.ready === 'signed-out'}<span class="dvk"><button class="btn out sm k" onclick={() => app.openSettings('account')}>{WJ.signInKey}</button></span>{/if}
  </div>
{/if}

<SetAsk bind:open={asking} title={WJ.newAsk} text={WJ.newText} yes={WJ.newYes} kind="pri" onYes={newAddress} />
