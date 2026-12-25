<script lang="ts">
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import PairCard from './PairCard.svelte';
  import { guestCode } from './set';
  import { pairCancel } from './remote';

  const app = useApp();
  const pairing = $derived(app.remote?.pairing);
  const supported = $derived(app.has('guest-scope'));
  const local = $derived(app.machines.find(m => m.self)?.id);
  const threads = $derived(Array.from(app.shells.values())
    .filter(s => local && s.machineId === local && !s.sideOf && !app.isBot(s.agentId) && !s.archived)
    .sort((a, b) => b.updatedAt - a.updatedAt));
  let guest = $state(false);
  let all = $state(false);
  let chosen = $state('');
  let query = $state('');
  let busy = $state(false);
  const selected = $derived(threads.find(t => t.id === chosen));
  const matches = $derived(threads.filter(t =>
    [t.title, app.project(t.projectId)?.name].join(' ').toLowerCase().includes(query.trim().toLowerCase())));
  function choose(invite: boolean) {
    guest = invite;
    all = false;
    chosen = threads.find(t => t.id === app.sel)?.id ?? '';
    query = '';
  }
  async function invite() {
    if (busy || pairing || (!all && !selected)) return;
    busy = true;
    try {
      await guestCode(app, all ? { all: true } : { threadId: chosen });
      if (app.remote?.pairing) choose(false);
    } finally {
      busy = false;
    }
  }
</script>

<h4 class="hd">Pairing & access</h4>
{#if pairing}
  {#if !supported && (pairing.guest || app.set?.guestCode)}
    <div class="card invite">Update this computer before inviting a guest.
      <button class="btn out k" onclick={() => pairCancel(app)}>Cancel code</button>
    </div>
  {:else}
    <PairCard guest={!!pairing.guest} />
  {/if}
{:else}
  <div class="access" role="group" aria-label="Pairing type">
    <button class="k" aria-pressed={!guest} disabled={busy} onclick={() => choose(false)}>
      <Icon name="smartphone" size={17}/>Pair a device
    </button>
    {#if app.set}
      <button class="k" aria-pressed={guest} disabled={busy} onclick={() => choose(true)}>
        <Icon name="users" size={17}/>Invite guest
      </button>
    {/if}
  </div>
  {#if !guest}
    <PairCard />
  {:else if !supported}
    <div class="card invite">Update this computer to choose which conversations a guest can see.</div>
  {:else}
    <div class="card invite">
      <b><Icon name="shield" size={16} /> Watch & comment</b>
      <p>Guests can read past and future messages and leave comments. They can’t send to agents, approve actions or manage your computer.</p>
      <div class="scope">
        <label><input type="radio" name="guest-scope" checked={!all} onchange={() => all = false} />One conversation</label>
        <label><input type="radio" name="guest-scope" checked={all} onchange={() => all = true} />All on this computer</label>
      </div>
      {#if all}
        <p role="status">Includes archived and future conversations on this computer. Side chats and bot threads stay private. Access stays active until you remove the guest.</p>
      {:else if threads.length}
        {#if threads.length > 6}
          <input class="field" type="search" placeholder="Find by title or project" aria-label="Find a conversation" bind:value={query} oninput={() => chosen = ''}/>
        {/if}
        <select class="field" aria-label="Conversation to share" bind:value={chosen}>
          <option value="" disabled>{matches.length ? 'Choose a conversation' : 'No matches'}</option>
          {#each matches as t (t.id)}
            <option value={t.id}>{[t.title || 'Untitled', app.project(t.projectId)?.name !== t.title ? app.project(t.projectId)?.name : '', t.id.slice(-5)].filter(Boolean).join(' · ')}</option>
          {/each}
        </select>
      {:else}
        <p>Start a conversation on this computer to share it.</p>
      {/if}
      <button class="btn pri k" disabled={busy || (!all && !selected)} onclick={invite}>{all ? 'Create code for all conversations' : 'Show a guest code'}</button>
    </div>
  {/if}
{/if}

<style>
  .access, .scope, .invite b, .invite label, .access button { display:flex; align-items:center; gap:8px; }
  .access { padding:4px; gap:4px; border-radius:var(--radius-10); background:var(--color-s1); margin-bottom:8px; }
  .access button { flex:1; justify-content:center; min-height:40px; font-weight:550; border-radius:var(--radius-8); color:var(--color-m1); }
  .access button[aria-pressed=true] { background:var(--color-acc-pale); color:var(--color-acc-tx); }
  .invite { display:grid; grid-template-columns:minmax(0,1fr); padding:16px; gap:12px; overflow-wrap:anywhere; }
  .invite b { font-size:15px; }
  .invite p { color:var(--color-m1); line-height:1.5; margin:0; }
  .invite label { min-height:40px; padding-inline-end:12px; cursor:pointer; }
  .invite input { accent-color:var(--color-acc); }
  .invite .field { min-height:40px; width:100%; }
  .invite .btn { justify-self:start; min-height:40px; white-space:normal; }
  .scope { flex-wrap:wrap; gap:0 8px; }
</style>
