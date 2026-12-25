<script lang="ts">
  import { onDestroy } from 'svelte';
  import { useApp } from '../../state/context';
  import { applyUpdate, callOn, machinesOf, there, verifyUpdate } from '../../agents-there/store.svelte';
  import { lumenItem } from '../../agents-there/rules';
  import { lumenProgress } from '../../agents-there/progress';
  import type { Machine, UpdateState } from '../../protocol/types';
  import { updateError } from '../../state/updates.svelte';
  import { WU } from '../../words-updates';
  import Icon from '../../ui/Icon.svelte';

  const app = useApp();
  const store = there(app);
  const others = $derived(machinesOf(app).filter(m => !m.self));
  const pending = $state<Record<string, boolean>>({});
  const result = $state<Record<string, string>>({});
  let closed = false;
  onDestroy(() => { closed = true; });

  // A check can initially return the previous offer, even in Ready. Wait for a
  // fresh timestamp before telling the user the result belongs to this check.
  async function check(id: string) {
    if (pending[id] || app.guest) return;
    const attempt = store.verifying[id];
    if (attempt?.timedOut) return verifyUpdate(app, id, attempt.build);
    pending[id] = true;
    result[id] = WU.checking;
    delete store.verifying[id];
    try {
      const before = await callOn(app, id, 'update.get', {});
      let u = before;
      if (!['checking', 'installing', 'downloading'].includes(u.phase) && !u.restartAsked) {
        u = await callOn(app, id, 'update.check', {});
      }
      for (let i = 0; i < 30 && !closed && !u.restartAsked && !['installing', 'downloading'].includes(u.phase)
        && (u.phase === 'checking' || u.checkedAt === before.checkedAt); i++) {
        await new Promise(resolve => setTimeout(resolve, 1000));
        if (closed || !others.some(m => m.id === id)) return;
        u = await callOn(app, id, 'update.get', {});
      }
      if (closed) return;
      store.by[id] = { ...store.by[id], agents: store.by[id]?.agents ?? [], cached: false, update: u, at: Date.now() };
      const active = u.offer && (u.restartAsked || ['installing', 'downloading'].includes(u.phase) || (u.carrier === 'engine' && u.phase === 'ready'));
      result[id] = active ? '' : u.error || (u.checkedAt === before.checkedAt ? WU.requested : '');
      // A server can start installing during the check. A peer desktop can start
      // downloading too. Neither sends its update events to this connection.
      if (active && u.offer) void verifyUpdate(app, id, u.offer.build, u.carrier === 'app' && !u.restartAsked);
    } catch (e) {
      result[id] = updateError(e);
    } finally {
      pending[id] = false;
    }
  }

  function summary(u?: UpdateState | null) {
    if (!u) return '';
    if (!u.setUp) return WU.notSetUp;
    const status = lumenProgress(u)?.words || u.error || (u.offer ? WU.buildAvailable(u.offer.build) : u.checkedAt ? WU.upToDate : WU.neverChecked);
    return `Build ${u.build} · ${status}`;
  }

  async function install(m: Machine) {
    const item = lumenItem(m, store.by[m.id]?.update);
    if (!item || item.working || pending[m.id] || app.guest) return;
    result[m.id] = '';
    pending[m.id] = true;
    try { await applyUpdate(app, item); }
    finally { pending[m.id] = false; }
  }
</script>

{#each others as m (m.id)}
  {@const u = store.by[m.id]?.update}
  {@const blocked = !m.online || app.status !== 'open' || pending[m.id] || !!u?.restartAsked || !!u && ['checking','installing','downloading'].includes(u.phase)}
  <div class="peer-update" data-machine={m.id}>
    <div class="peer-name" role="status">
      <b>{m.name}</b>
      <small>{store.verifying[m.id]?.status || (!m.online ? WU.offline : result[m.id] || summary(u))}</small>
    </div>
    <div class="fl">
      <button class="btn out k" disabled={store.verifying[m.id]?.timedOut ? !m.online || app.status !== 'open' : blocked} aria-label={WU.checkOn(m.name)} onclick={() => check(m.id)}>
        <Icon name="refresh-cw" size={14} />{WU.checkNow}
      </button>
      {#if u?.offer && u.setUp && !u.restartAsked && u.phase !== 'installing' && u.phase !== 'downloading' && !(u.carrier === 'engine' && u.phase === 'ready')}
        <button class="btn pri k" disabled={blocked || store.by[m.id]?.cached} aria-label={WU.updateOn(m.name)} onclick={() => install(m)}>{u.carrier === 'app' ? WU.remoteUpdate : WU.install}</button>
      {/if}
    </div>
  </div>
{/each}

<style>
  .peer-update { display:flex; flex-wrap:wrap; align-items:center; gap:8px; padding:10px 12px; border-bottom:1px solid var(--rule); }
  .peer-name { flex:1 1 155px; min-width:0; overflow-wrap:anywhere; font-size:13px; color:var(--tx); }
  small { display:block; margin-top:3px; font-size:12px; color:var(--m1); }
  .fl { gap:6px; flex-wrap:wrap; }
</style>
