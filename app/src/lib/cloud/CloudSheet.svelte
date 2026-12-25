<script lang="ts">
  // New Cloud Server (docs/CLOUD.md): the provider, its token once (a hidden field; kept by this computer's keystore,
  // never shown again), one of three sizes from what the provider offers now, a place, and Set It Up. The body scrolls
  // and the foot (what it costs, Cancel, Set It Up) stays in view whatever the provider's lists hold: the current
  // Lumen's first real use failed because a real list of sizes pushed its key off a short window. More than four
  // places fold to the chosen one with "Other places…".
  import '../screens/work.css';
  // r12-settings: a page in Settings (SetPage.svelte), its foot kept in view at the page's foot; the dialog it was on a
  // phone and a Fold.
  import SetPage from '../screens/settings/SetPage.svelte';
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  import { shell } from '../shell';
  import { EngineError, type CloudOffers, type CloudProvider, type CloudSize } from '../protocol/types';
  import { W } from '../words';
  import { money, PROVIDER, PROVIDERS, TOKEN_PAGE, WC } from './words-cloud';
  import AzureSignIn from './AzureSignIn.svelte';
  import CloudMark from './CloudMark.svelte';
  import { cloud } from './cloud.svelte';
  import { WR26S } from '../words-r26-settings';
  import { goodName, here, nearest, suggestName } from './near';
  import './cloud-r26.css';

  let { start, onDone, onDevices }: { start?: CloudProvider; onDone: () => void; onDevices: () => void } = $props();
  const app = useApp();
  const PLACES_SHOWN = 4;

  let open = $state(true);
  // A token the provider no longer takes counts as none: the field asks for a new one, which replaces it.
  const kept = (p: CloudProvider) => {
    const x = cloud.s?.providers.find((y) => y.provider === p);
    return !!x?.token && !x.problem;
  };
  // svelte-ignore state_referenced_locally
  let provider = $state<CloudProvider>(start ?? (kept('digitalocean') && !kept('hetzner') ? 'digitalocean' : 'hetzner'));
  let token = $state('');
  let tokenBusy = $state(false);
  let tokenError = $state('');
  let offers = $state.raw<CloudOffers | null>(null);
  let offersError = $state('');
  let size = $state<string | null>(null);
  let place = $state<string | null>(null);
  let allPlaces = $state(false);
  let busy = $state(false);
  let error = $state<{ lead: string; text: string } | null>(null);

  const has = $derived(kept(provider));
  const azChoosing = $derived(!!cloud.s?.providers.find((y) => y.provider === 'azure')?.subscriptions?.length);
  const relay = $derived(!!cloud.s?.relay);
  const chosen = $derived<CloudSize | undefined>(offers?.sizes.find((z) => z.id === size));
  // Azure's sizes are asked for per place (each lists only that place): every place is offered, and choosing one asks again.
  const placesFor = $derived(offers ? (provider === 'azure' ? offers.places : offers.places.filter((x) => !chosen || (chosen.places ?? []).includes(x.id))) : []);
  // Round 26 (Sam's 41): the place nearest this computer is marked and chosen first.
  const at = here();
  const near = $derived(nearest(placesFor, at));
  // Folded: the first four, the nearest first and the chosen one among them.
  const shownPlaces = $derived.by(() => {
    const n = placesFor.find((x) => x.id === near);
    const ordered = n ? [n, ...placesFor.filter((x) => x !== n)] : placesFor;
    if (allPlaces || ordered.length <= PLACES_SHOWN + 1) return ordered;
    const first = ordered.slice(0, PLACES_SHOWN);
    const c = ordered.find((x) => x.id === place);
    return c && !first.includes(c) ? [...first.slice(0, PLACES_SHOWN - 1), c] : first;
  });
  const placeName = $derived(placesFor.find((x) => x.id === place)?.name ?? offers?.places.find((x) => x.id === place)?.name ?? '');
  // Its name: Lumen's suggestion for the place ("lumen-ams-1") until she types her own; left empty, the engine names it.
  let name = $state('');
  let named = $state(false);
  const suggested = $derived(place ? suggestName(place, cloud.s?.servers.map((x) => x.name) ?? []) : '');
  const typed = $derived((named ? name : suggested).trim());
  const nameBad = $derived(!!typed && !goodName(typed));
  const ready = $derived(has && relay && !!chosen && !!place && !busy && !nameBad);
  const why = $derived(!relay ? WC.noRelay : !has ? (provider === 'azure' ? WC.azureNeedsSignIn : WC.tokenFor(PROVIDER[provider])) : !chosen || !place ? WC.costNone : undefined);

  // The offers, each time the provider changes and a token is kept for it.
  $effect(() => {
    const p = provider;
    if (!kept(p)) return;
    offers = null;
    offersError = '';
    void app.engine
      .call('cloud.offers', { provider: p })
      .then((o) => {
        if (provider !== p) return;
        offers = o;
        const pick = o.sizes.find((z) => z.suggested) ?? o.sizes[0];
        size = pick?.id ?? null;
        place = pick?.places?.[0] ?? null;
        allPlaces = false;
        // The nearest place first (Azure asks for that place's own sizes again).
        const closest = nearest(o.places.filter((x) => p === 'azure' || (pick?.places ?? []).includes(x.id)), at);
        if (closest && closest !== place) pickPlace(closest);
      })
      .catch((e) => {
        if (provider === p) offersError = e instanceof EngineError ? e.message : String(e);
      });
  });
  // A size that is not sold in the chosen place moves the place to its first.
  $effect(() => {
    if (provider !== 'azure' && chosen && place && !(chosen.places ?? []).includes(place)) place = chosen.places?.[0] ?? null;
  });
  // Azure: a place chosen asks for that place's sizes, keeping the same shape where it can.
  let placeAsk = 0;
  function pickPlace(id: string) {
    place = id;
    if (provider !== 'azure' || !offers || (chosen?.places ?? []).includes(id)) return;
    const shape = chosen ? [chosen.cpus, chosen.memoryGb] : null;
    const n = ++placeAsk;
    void app.engine
      .call('cloud.offers', { provider: 'azure', place: id })
      .then((o) => {
        if (n !== placeAsk || provider !== 'azure') return;
        offers = o;
        size = (o.sizes.find((z) => shape && z.cpus === shape[0] && z.memoryGb === shape[1]) ?? o.sizes.find((z) => z.suggested) ?? o.sizes[0])?.id ?? null;
      })
      .catch((e) => {
        if (n === placeAsk) offersError = e instanceof EngineError ? e.message : String(e);
      });
  }

  async function giveToken() {
    const t = token.trim();
    if (!/^\S{16,200}$/.test(t)) {
      tokenError = WC.tokenBad;
      return;
    }
    tokenBusy = true;
    tokenError = '';
    try {
      cloud.s = await app.engine.call('cloud.token', { provider, token: t });
      token = '';
      app.say(WC.tokenTaken(PROVIDER[provider]));
    } catch (e) {
      tokenError = e instanceof EngineError ? e.message : String(e);
    } finally {
      tokenBusy = false;
    }
  }

  async function setUp() {
    if (!ready || !size || !place) return;
    busy = true;
    error = null;
    try {
      const r = await app.engine.call('cloud.create', { provider, size, place, ...(typed ? { name: typed } : {}) });
      app.say(WC.made(r.server.name));
      close();
    } catch (e) {
      error = { lead: WC.notMade, text: e instanceof EngineError ? e.message : String(e) };
    } finally {
      busy = false;
    }
  }

  function close() {
    open = false;
    onDone();
  }
</script>

{#if open}
  <!-- Round 26 (Sam's 41, drawing 11-cloud.html, approved): the choices at the left (Provider as three cards, one that
       isn't ready made ready in place; Size as three cards with the price the largest thing on each and Suggested on
       one; Place as a grid with the nearest marked and Other places; Name), and at the right a summary that stays in
       view: provider, size, place, the price a month, who bills it, Create server and the three facts. Narrow (a phone,
       the Fold, a short window): the summary is a bar at the foot with the price and the key. -->
  <SetPage title={WC.sheetTitle} cls="cld cld26" dlg="dialog ask wide cld cld26" fill onClose={() => { open = false; onDone(); }}>
      <form class="cldf cl26f" onsubmit={(e) => { e.preventDefault(); void setUp(); }}>
        <div class="cldb">
          <span class="lab" id="cl-prov">{WC.provider}</span>
          <div class="cl26g3" role="radiogroup" aria-labelledby="cl-prov">
            {#each PROVIDERS as p (p)}
              {@const on = provider === p}
              <button type="button" class="cl26oc k clprov" class:on role="radio" aria-checked={on} onclick={() => (provider = p)}>
                {#if on}<span class="cl26ck" aria-hidden="true"><Icon name="circle-check" size={16} /></span>{/if}
                <span class="cl26a"><CloudMark provider={p} size={28} cls="cl26mt" /><b class="ell">{PROVIDER[p]}</b></span>
                {#if kept(p)}<span class="cl26b">{p === 'azure' ? WC.signedIn : WR26S.ready}</span>{:else}<span class="cl26lk">{p === 'azure' ? WR26S.signIn : WR26S.addTokenIn}</span>{/if}
              </button>
            {/each}
          </div>

          {#if !has && provider === 'azure'}
            <div class="cl26fix"><AzureSignIn /></div>
          {:else if !has}
            <div class="cl26fix">
              <label class="lab" for="cl-token">{WC.tokenFor(PROVIDER[provider])}</label>
              <div class="cltok">
                <input id="cl-token" class="field mono" type="password" bind:value={token} autocomplete="off" spellcheck="false" aria-invalid={!!tokenError} aria-describedby="cl-token-h" onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); void giveToken(); } }} />
                <button type="button" class="btn out k" aria-busy={tokenBusy} onclick={giveToken}>{tokenBusy ? WC.tokenChecking : WC.tokenCheck}</button>
              </div>
              <p class="hint" id="cl-token-h" class:bad={!!tokenError} role={tokenError ? 'alert' : undefined}>{tokenError || WC.tokenHelp[provider]}</p>
              <p class="hint">{WC.tokenKeptHelp(PROVIDER[provider])}</p>
              <button type="button" class="lk k clpage" onclick={() => void shell.openUrl(TOKEN_PAGE[provider])}><Icon name="external-link" size={13} />{WC.tokenPage(PROVIDER[provider])}</button>
            </div>
          {:else if offersError}
            <p class="hint bad" role="alert">{offersError}</p>
          {:else if !offers}
            <p class="hint clwait" role="status"><Icon name="loader-circle" size={14} />{WC.readingOffers(PROVIDER[provider])}</p>
          {:else if !offers.sizes.length}
            <p class="hint">{WC.noOffers(PROVIDER[provider])}</p>
          {:else}
            <span class="lab" id="cl-size">{WC.size}</span>
            <div class="cl26g3" role="radiogroup" aria-labelledby="cl-size">
              {#each offers.sizes as z (z.id)}
                {@const on = size === z.id}
                <button type="button" class="cl26oc k clsize" class:on role="radio" aria-checked={on} onclick={() => (size = z.id)}>
                  {#if on}<span class="cl26ck" aria-hidden="true"><Icon name="circle-check" size={16} /></span>{/if}
                  <b class="cl26a">{WC.sizeLine(z.cpus, z.memoryGb)}</b>
                  <span class="cl26b">{WC.disk(z.diskGb)}{#if z.suggested}<span class="cl26tag clsug">{WC.suggested}</span>{/if}</span>
                  <span class="cl26pr num">{#if z.monthly}{money(z.monthly)} <span>{WR26S.perMonth}</span>{:else}<span>{WR26S.noPrice}</span>{/if}</span>
                </button>
              {/each}
            </div>
            {#if provider === 'azure'}<p class="hint claz-price">{WC.azurePrices}</p>{/if}

            <span class="lab" id="cl-place">{WC.place}</span>
            <div class="cl26g4" role="radiogroup" aria-labelledby="cl-place">
              {#each shownPlaces as x (x.id)}
                {@const on = place === x.id}
                <button type="button" class="cl26pc0 k clplace" class:on role="radio" aria-checked={on} data-tip={x.name.length > 16 ? x.name : undefined} onclick={() => pickPlace(x.id)}>
                  <span class="ell">{x.name}</span>{#if x.id === near}<small>{WR26S.nearest}</small>{/if}
                </button>
              {/each}
            </div>
            {#if placesFor.length > shownPlaces.length || allPlaces}
              <button type="button" class="lk k clmore" aria-expanded={allPlaces} onclick={() => (allPlaces = !allPlaces)}>
                <Icon name={allPlaces ? 'chevron-up' : 'chevron-down'} size={14} />{allPlaces ? WC.fewerPlaces : WC.otherPlaces(placesFor.length - shownPlaces.length)}
              </button>
            {/if}

            <label class="lab" for="cl-name">{WR26S.name}</label>
            <input id="cl-name" class="field mono cl26name" autocomplete="off" autocapitalize="off" spellcheck="false" maxlength="40" value={named ? name : suggested} placeholder={suggested} aria-invalid={nameBad} aria-describedby="cl-name-h" oninput={(e) => { name = (e.currentTarget as HTMLInputElement).value; named = true; }} />
            <p class="hint" id="cl-name-h" class:bad={nameBad}>{nameBad ? WR26S.nameBad : WR26S.nameHelp}</p>
            <p class="hint clwhat cl26what"><Icon name="shield-check" size={14} />{WC.what}</p>
          {/if}
          {#if error}
            <div class="said" role="alert"><b>{error.lead}</b><pre class="mono">{error.text}</pre></div>
          {/if}
        </div>

        <aside class="card cl26sum" aria-label={WR26S.yourServer}>
          <h4>{WR26S.yourServer}</h4>
          <div class="cl26sr"><span>{WC.provider}</span><b>{PROVIDER[provider]}</b></div>
          <div class="cl26sr"><span>{WC.size}</span><b>{chosen ? `${WC.sizeLine(chosen.cpus, chosen.memoryGb)} · ${chosen.diskGb} GB` : '—'}</b></div>
          <div class="cl26sr"><span>{WC.place}</span><b class="ell">{placeName || '—'}</b></div>
          <div class="cl26tot">
            <span>{WR26S.billedBy(PROVIDER[provider])}</span>
            <b class="num">{#if chosen?.monthly}{money(chosen.monthly)} <span>{WR26S.perMonth}</span>{:else}—{/if}</b>
          </div>
          {#if !relay}
            <p class="clcost clno" role="status"><Icon name="wifi-off" size={14} /><span>{WC.noRelay} <button type="button" class="lk k" onclick={() => { close(); onDevices(); }}>{WC.toDevices}</button></span></p>
          {:else if !ready && why}
            <p class="clcost">{why}</p>
          {/if}
          <button type="submit" class="btn pri k cl26go" aria-disabled={!ready} aria-busy={busy} data-tip={!ready ? why : undefined}><Icon name="cl-cloud" size={15} />{busy ? WR26S.creating : WR26S.create}</button>
          <ul class="cl26facts">
            <li><Icon name="clock" size={15} /><span>{WR26S.facts[0]}</span></li>
            <li><Icon name="shield-check" size={15} /><span>{WR26S.facts[1]}</span></li>
            <li><Icon name="link" size={15} /><span>{WR26S.facts[2]}</span></li>
          </ul>
          {#if chosen?.monthly && place}<p class="cl26cost">{WC.cost(money(chosen.monthly), PROVIDER[provider])}</p>{/if}
        </aside>

        <div class="clfoot cl26bar">
          {#if !relay}
            <p class="clcost clno" role="status"><Icon name="wifi-off" size={14} /><span>{WC.noRelay} <button type="button" class="lk k" onclick={() => { close(); onDevices(); }}>{WC.toDevices}</button></span></p>
          {/if}
          <div class="cl26barrow">
            <span class="cl26barp">
              {#if chosen?.monthly && place}<b class="num">{money(chosen.monthly)} <span>{WR26S.perMonth}</span></b><span class="ell">{WR26S.billedBy(PROVIDER[provider])}</span>
              {:else}<span class="cl26why">{has ? WC.costNone : provider === 'azure' ? (azChoosing ? WC.azureChoose : WC.azureNeedsSignIn) : WC.costNeedsToken(PROVIDER[provider])}</span>{/if}
            </span>
            <button type="button" class="btn out k" onclick={close}>{W.cancel}</button>
            <button type="submit" class="btn pri k cl26go" aria-disabled={!ready} aria-busy={busy} data-tip={!ready ? why : undefined}>{busy ? WR26S.creating : WR26S.create}</button>
          </div>
        </div>
      </form>
  </SetPage>
{/if}
