<script lang="ts">
  import Icon from '../../../ui/Icon.svelte';
  import Activity from './Activity.svelte';
  import { invoke } from '../../../shell/invoke';
  import { message, providers, readRequest, scope, updated, type Item, type Page, type Provider } from './model';

  let { provider }: { provider: Provider } = $props();
  const config = $derived(providers[provider]);
  const basic = $derived(provider === 'jira' || provider === 'bitbucket');
  let cloud = $state('');
  let project = $state('');
  let search = $state('');
  let pulls = $state(false);
  let page = $state.raw<Page | null>(null);
  let detail = $state.raw<Item | null>(null);
  let history = $state.raw<(string | null)[]>([null]);
  let pending = $state('');
  let error = $state('');
  let notice = $state('');
  let edit = $state(false);

  function reset() {
    page = detail = null;
    history = [null];
    error = notice = '';
  }

  function selectType(next: boolean) {
    if (pulls === next) return;
    pulls = next;
    reset();
  }

  // Only one operation at a time. A provider switch destroys the whole view including credentials and results.
  async function manage(form: HTMLFormElement | null, action: 'save' | 'forget') {
    if (pending || !form) return;
    // Uncontrolled, unnamed fields. Read once on explicit save, then clear before awaiting IPC.
    const token = form.querySelector<HTMLInputElement>('input[type=password]');
    const email = form.querySelector<HTMLInputElement>('input[type=email]');
    if (!token) return;
    reset();
    pending = 'Updating key store…';
    try {
      const credential = action === 'save' ? { email: email?.value.trim() ?? '', token: token.value.trim() } : undefined;
      form.reset();
      await invoke('review_connector', { request: { action, ...scope(provider, cloud), ...(credential && { credential }) } });
      edit = false;
      notice = action === 'save' ? 'Token saved. Browse to check access.' : 'Removal requested. Revoke the token at the service to end access.';
    } catch (e) {
      error = message(e);
    } finally {
      pending = '';
    }
  }

  async function load(stack: (string | null)[] = [null], number?: number) {
    if (pending) return;
    error = notice = '';
    pending = number ? 'Opening…' : 'Reading…';
    const request = readRequest({ provider, cloud, project, pulls, search }, stack.at(-1), number);
    if (!number) page = detail = null;
    try {
      const result = await invoke<Page>('review_connector', { request });
      if (request.read.number) detail = result.rows[0];
      else {
        history = stack;
        page = result;
      }
    } catch (e) {
      error = message(e);
      if (e === 'missing' || e === 'access') {
        page = detail = null;
        edit = true;
      }
    } finally {
      pending = '';
    }
  }
</script>

<section class="rc-box rc-browser" aria-label={config.name}>
  <div class="rc-line rc-heading">
    <div class="rc-mark"><Icon name={config.pulls ? 'git-branch' : 'list-checks'} size={20} /></div>
    <div class="rc-identity">
      <h3>{config.name}</h3>
      <small>{config.host} · Personal · Read only</small>
    </div>
    <button class="btn out k" disabled={!!pending} aria-expanded={edit} onclick={() => { reset(); edit = !edit; }}>
      <Icon name={edit ? 'x' : 'key-round'} size={15} />{edit ? 'Cancel' : 'Manage token'}
    </button>
  </div>

  {#if provider === 'jira'}
    <label>Cloud ID
      <input class="field" required autocomplete="off" spellcheck="false" disabled={!!pending} placeholder="UUID from your site’s /_edge/tenant_info" bind:value={cloud} oninput={reset} />
    </label>
  {/if}
  {#if edit}
    {#key cloud}
      <form autocomplete="off" onsubmit={(e) => { e.preventDefault(); void manage(e.currentTarget, 'save'); }}>
        {#if basic}
          <label>Atlassian email<input class="field" type="email" required autocomplete="off" spellcheck="false" disabled={!!pending} /></label>
        {/if}
        <label>{config.scope}
          <input class="field" type="password" required maxlength="2048" autocomplete="off" spellcheck="false" disabled={!!pending} />
        </label>
        <div class="rc-line rc-actions">
          <button type="button" class="btn danger k" disabled={!!pending} onclick={(e) => manage(e.currentTarget.form, 'forget')}>Forget saved token</button>
          <button type="submit" class="btn pri k" disabled={!!pending}>Save token</button>
        </div>
      </form>
    {/key}
    <p class="rc-note"><Icon name="lock" size={15} />Replaces the token for {config.host}{provider === 'jira' ? ' and this Cloud ID' : ''} in this computer’s system key store.</p>
  {:else}
    <form onsubmit={(e) => { e.preventDefault(); void load(); }}>
      <div class="rc-line rc-fields">
        <label>{config.field}
          <input class="field" required autocomplete="off" spellcheck="false" disabled={!!pending} placeholder={config.hint} bind:value={project} oninput={reset} />
        </label>
        {#if config.pulls && provider !== 'bitbucket'}
          <div class="seg3" role="group" aria-label="Type">
            <button type="button" class="k" class:on={!pulls} aria-pressed={!pulls} disabled={!!pending} onclick={() => selectType(false)}>Issues</button>
            <button type="button" class="k" class:on={pulls} aria-pressed={pulls} disabled={!!pending} onclick={() => selectType(true)}>{config.pulls}</button>
          </div>
        {/if}
      </div>
      <div class="rc-line rc-fields">
        <label>{provider === 'bitbucket' ? config.pulls : 'Search (optional)'}
          <input class="field" type="search" autocomplete="off" spellcheck="false" disabled={!!pending} maxlength="120" placeholder={!config.pulls ? 'Title or issue key' : basic ? 'Title or #number' : 'Keywords or #number'} bind:value={search} oninput={reset} />
        </label>
        <button class="btn pri k" type="submit" disabled={!!pending}>
          <Icon name={search.trim() ? 'search' : 'arrow-right'} size={15} />{search.trim() ? 'Search' : 'Browse'}
        </button>
      </div>
    </form>
    <p class="rc-note"><Icon name="shield" size={15} />Your query goes directly to {config.name} using your saved token. Results stay here.</p>
  {/if}
</section>
{#if pending || notice}<p role="status">{pending || notice}</p>{/if}
{#if error}<p role="alert"><Icon name="circle-alert" size={15} /> {error}</p>{/if}

{#snippet meta(row: Item)}
  <small>{[row.key, row.state, row.person && (config.pulls ? 'By ' : 'Assigned to ') + row.person, updated(row.updated)].filter(Boolean).join(' · ')}</small>
{/snippet}
{#if detail}
  <article class="rc-box">
    <div><button class="btn out k" onclick={() => (detail = null)}><Icon name="arrow-left" size={15} />{page ? 'Back to results' : 'Close'}</button></div>
    {@render meta(detail)}
    <h3 dir="auto">{detail.title}</h3>
    {#if detail.source && detail.target}<code>{detail.source} → {detail.target}</code>{/if}
    <div class="rc-description" dir="auto">{detail.description || 'No description.'}</div>
    {#key detail.number}
      <Activity filters={{provider, cloud, project, pulls, search}} number={detail.number} />
    {/key}
  </article>
{:else if page}
  <div class="rc-results">
    {#each page.rows as row}
      <button class="rc-item k" disabled={!!pending} onclick={() => load(history, row.number)}>
        <strong dir="auto">{row.title}</strong>
        <Icon name="chevron-right" size={15} />
        {@render meta(row)}
      </button>
    {:else}
      <p role="status">No results on this page.</p>
    {/each}
  </div>
  <div class="rc-line rc-actions">
    <button class="btn out k" disabled={!!pending || history.length === 1} onclick={() => load(history.slice(0, -1))}>Previous</button>
    <span>Page {history.length}</span>
    <button class="btn out k" disabled={!!pending || !page.next} onclick={() => page?.next && load([...history, page.next])}>Next</button>
  </div>
{/if}
