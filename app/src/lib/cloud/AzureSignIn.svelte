<script lang="ts">
  // r17: Azure in New Cloud Server. No token to paste: Sign In With Microsoft asks the engine for Microsoft's page
  // (`cloud.signIn`), opens it in the system browser, and the engine waits at this computer's loopback for the answer.
  // Then the subscription to make servers in, when there is more than one; a personal account signs in to its
  // directory by its Tenant ID. A phone steering a computer can't sign in itself (the browser comes back to the
  // computer's loopback), so it says where to do it.
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  import { shell } from '../shell';
  import { EngineError, type CloudState } from '../protocol/types';
  import { WC } from './words-cloud';
  import { WR29S } from '../words-r29-small';
  import { cloud } from './cloud.svelte';

  const app = useApp();
  const p = $derived(cloud.s?.providers.find((x) => x.provider === 'azure'));
  let address = $state('');
  let busy = $state(false);
  let error = $state('');
  let tenant = $state('');
  // Round 29 (130): a personal account is turned away by Microsoft's own page unless it signs in to its directory, so
  // the way there is offered before signing in, not only after an attempt came back as personal.
  let byTenant = $state(false);
  const personal = $derived(byTenant || (!!p?.account && !p?.token && !p?.subscriptions?.length && !!p?.problem));
  const TENANT = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$|^[a-z0-9-]+(\.[a-z0-9-]+)*\.[a-z]{2,}$/i;

  async function signIn(t?: string) {
    if (t !== undefined && !TENANT.test(t.trim())) {
      error = WC.azureTenantBad;
      return;
    }
    busy = true;
    error = '';
    try {
      const r = await app.engine.call('cloud.signIn', { provider: 'azure', ...(t ? { tenant: t.trim() } : {}) });
      address = r.address;
      void shell.openUrl(r.address).catch(() => {});
    } catch (e) {
      error = e instanceof EngineError ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  async function choose(id: string) {
    error = '';
    try {
      cloud.s = (await app.engine.call('cloud.subscription', { provider: 'azure', id })) as CloudState;
    } catch (e) {
      error = e instanceof EngineError ? e.message : String(e);
    }
  }
</script>

{#if app.client}
  <p class="hint" id="cl-az-h">{WC.azureOnComputer(app.machineName || 'your computer')}</p>
{:else if p?.signingIn}
  <p class="hint clwait" role="status"><Icon name="loader-circle" size={14} />{WC.azureWaiting}</p>
  {#if address}
    <button type="button" class="lk k clpage claz-again" onclick={() => void shell.openUrl(address).catch(() => {})}><Icon name="external-link" size={13} />{WC.azureOpenAgain}</button>
  {/if}
{:else if p?.subscriptions?.length}
  <span class="lab" id="cl-sub">{WC.azureSubscription}</span>
  <p class="hint">{WC.azureSubscriptionLead}{#if p.account}{' '}<b class="claz-who">{p.account}</b>{/if}</p>
  <div class="clsizes" role="radiogroup" aria-labelledby="cl-sub">
    {#each p.subscriptions as x (x.id)}
      <button type="button" class="opt k clsub" role="radio" aria-checked="false" aria-disabled={!!x.why} onclick={() => !x.why && void choose(x.id)}>
        <span class="r"></span>
        <span class="clot"><b class="ell">{x.name}</b><span class="claz-why">{x.why ?? x.id}</span></span>
      </button>
    {/each}
  </div>
{:else if personal}
  <label class="lab" for="cl-tenant">{WC.azureTenant}</label>
  <div class="cltok">
    <input id="cl-tenant" class="field mono" bind:value={tenant} autocomplete="off" spellcheck="false" aria-invalid={!!error} aria-describedby="cl-tenant-h" onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); void signIn(tenant); } }} />
    <button type="button" class="btn out k" aria-busy={busy} onclick={() => void signIn(tenant)}>{WC.azureTenantSignIn}</button>
  </div>
  <p class="hint" id="cl-tenant-h">{WR29S.azurePersonalLead} {WC.azureTenantHelp}</p>
  {#if byTenant}<button type="button" class="lk k clpage claz-work" onclick={() => ((byTenant = false), (error = ''))}><Icon name="chevron-left" size={13} />{WR29S.azureWorkAccount}</button>{/if}
{:else}
  <button type="button" class="btn out k claz-in" aria-busy={busy} aria-describedby="cl-az-h" onclick={() => void signIn()}><Icon name="external-link" size={14} />{busy ? WC.azureSigningIn : WC.azureSignIn}</button>
  <p class="hint" id="cl-az-h">{WC.azureHelp}</p>
  <button type="button" class="lk k clpage claz-personal" onclick={() => ((byTenant = true), (error = ''))}>{WR29S.azurePersonal}<Icon name="chevron-right" size={13} /></button>
{/if}
{#if error || (p?.problem && !p.signingIn)}
  <p class="hint bad" role="alert">{error || p?.problem}</p>
{/if}
