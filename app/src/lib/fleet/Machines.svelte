<script lang="ts">
  import { untrack } from 'svelte';
  import { SvelteMap, SvelteSet } from 'svelte/reactivity';
  import { useApp } from '../state/context';
  import type { Machine, SetMember } from '../protocol/types';
  import { memberOf } from '../words-set';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import { DropdownMenu } from 'bits-ui';
  import PeerRoutes from '../devices/PeerRoutes.svelte';
  import { removeMember } from '../devices/set';
  import { WD23 } from '../devices/words-r23s-devices';
  import { WSETD } from '../devices/words-set-devices';
  import SetAsk from '../screens/settings/SetAsk.svelte';
  import '../screens/settings/icons-r5';
  import { displayTime, inspectIssue, minuteAt, packages, updateReceipt, updatePhaseLabel, type Request, type Snapshot } from './model';
  import { logo } from './os-logo';
  import './fleet.css';

  let {
    query = '',
    onRenameSelf,
  }: {
    query?: string;
    onRenameSelf?: () => void;
  } = $props();

  const app = useApp();
  const samples = new SvelteMap<string, Snapshot>();
  const errors = new SvelteMap<string, string>();
  const selected = new SvelteSet<string>();

  function checked(s?: Snapshot) {
    return s?.update.checkedAt ? 'Checked ' + new Date(s.update.checkedAt).toLocaleString(undefined, {dateStyle:'short',timeStyle:'short'}) : 'Not checked yet';
  }
  let routing = $state('');
  let reading = $state(false);
  let queuing = $state(false);
  const busy = $derived(reading || queuing);
  let message = $state('');
  let maintenance = $state(false);
  let time = $state('02:00');

  let there = $state<{ machineId: string; name: string } | null>(null);
  let AddThere = $state.raw<typeof import('../projects/FolderPick.svelte').default | null>(null);
  let removing = $state<SetMember | null>(null);
  let removeOpen = $state(false);

  const online = $derived(app.machines.filter((m) => m.online));
  const visible = $derived(
    app.machines.filter((m) => displayName(m).toLowerCase().includes(query.trim().toLowerCase())),
  );
  const others = $derived(app.set ? app.set.members.filter((x) => x.kind === 'computer' && !x.self).length : 0);

  function displayName(m: Machine): string {
    return m.self && !app.client && app.settings?.machineName ? app.settings.machineName : m.name;
  }

  const targets = $derived(visible.filter((m) => m.online));
  const pending = $derived(targets.some(m => {
    const s = samples.get(m.id);
    return !errors.has(m.id) && s && (s.queue.jobs.length || updateReceipt(s.update, s.queue.message)?.state === 'waiting' || ['checking', 'downloading', 'installing'].includes(s.update.phase));
  }));
  const unavailable = $derived(targets.some(m => errors.has(m.id) || samples.get(m.id)?.update.error));
  const offers = $derived(
    targets.flatMap((m) => {
      const s = samples.get(m.id);
      return s && !errors.has(m.id)
        ? packages(s).map((o) => ({ ...o, m, keyId: JSON.stringify([m.id, o.key, o.version]) }))
        : [];
    }),
  );
  const chosen = $derived(offers.filter((o) => selected.has(o.keyId)));
  const count = $derived(offers.length);

  function toggleAllOffers() {
    if (chosen.length === offers.length) {
      selected.clear();
    } else {
      for (const o of offers) selected.add(o.keyId);
    }
  }

  let generation = 0;
  async function refresh(check = false) {
    if (busy || app.status !== 'open') return;
    reading = true;
    const id = ++generation;
    if (check) message = '';
    const hosts = [...(check ? targets : online)];
    async function read() {
      for (let m = hosts.shift(); m; m = hosts.shift()) {
        if (id !== generation) return;
        try {
          const s = await app.engine.call('machine.inspect', { machineId: m.id, check });
          if (id !== generation) return;
          const old = samples.get(m.id);
          if (
            !check &&
            old?.update.checkedAt &&
            old.update.checkedAt > (s.update.checkedAt ?? 0) &&
            s.update.phase === 'idle' &&
            old.update.build === s.update.build
          ) {
            s.update = { ...s.update, offer: old.update.offer, error: old.update.error, checkedAt: old.update.checkedAt };
            for (const a of s.agents) {
              const cached = old.agents.find((prev) => prev.id === a.id && prev.version === a.version);
              if (cached) {
                a.latest = cached.latest;
                a.available = cached.available;
              }
            }
          }
          samples.set(m.id, s);
          errors.delete(m.id);
        } catch (e) {
          if (id !== generation) return;
          errors.set(m.id, e instanceof Error ? e.message : 'Could not inspect this machine.');
        }
      }
    }
    await Promise.all([read(), read(), read()]);
    if (generation !== id) return;
    reading = false;
    if (check) {
      message = unavailable ? 'Some versions could not be checked.' : 'Version check complete.';
    }
  }

  $effect(() => {
    // Read cached versions once, then poll only while an update is pending.
    void online;
    void app.status;
    untrack(() => void refresh());
    const timer = setInterval(() => {
      if (!document.hidden && pending) void refresh();
    }, 8000);
    return () => {
      generation++;
      reading = false;
      clearInterval(timer);
    };
  });

  async function queue(reqs: Request[]) {
    if (busy) return;
    queuing = true;
    let applied = 0;
    const failed: string[] = [];
    for (const req of reqs) {
      try {
        const q = await app.engine.call('machine.queue', req);
        const s = samples.get(req.machineId);
        if (s) samples.set(req.machineId, { ...s, queue: q });
        applied++;
      } catch (e) {
        failed.push(
          (app.machine(req.machineId)?.name ?? 'Machine') +
            ' · ' +
            (e instanceof Error ? e.message : 'Could not update queue'),
        );
      }
    }
    const action = reqs[0] && 'cancel' in reqs[0] ? 'canceled' : 'queued';
    message = (applied ? applied + (applied === 1 ? ' update ' : ' updates ') + action + '. ' : '') + failed.join(' · ');

    queuing = false;
    selected.clear();
  }

  function submit() {
    if (!chosen.length) return;
    try {
      const minute = maintenance ? minuteAt(time) : null;
      void queue(chosen.map((o) => ({ machineId: o.m.id, key: o.key, version: o.version, minute })));
    } catch {
      message = 'Choose a valid time.';
    }
  }

  function viewThreads(m: Machine) {
    app.settingsTab = null;
    app.setFilter({ machineId: m.id }, 'inbox');
  }

  async function addThere(m: Machine) {
    try {
      AddThere ??= (await import('../projects/FolderPick.svelte')).default;
      there = { machineId: m.id, name: displayName(m) };
    } catch (e) {
      app.fail(e);
    }
  }

  function askRemove(mem: SetMember) {
    removing = mem;
    removeOpen = true;
  }

  function confirmRemove() {
    const mem = removing;
    removeOpen = false;
    if (!mem) return;
    void removeMember(app, mem.id, mem.name);
  }
</script>

<section class="fleet" aria-label="Machines">
  <div class="fl-head">
    <h4 class="fl-heading">Computers</h4>
    <button class="fl-link k" disabled={busy || !targets.length} aria-label="Check all versions" onclick={() => refresh(true)}>
      <span class:fl-spin={reading} aria-hidden="true"><Icon name="refresh-cw" size={14} /></span>
      Check all
    </button>
  </div>
  {#if count > 1}
    <button class="fl-link k" disabled={busy} onclick={toggleAllOffers}>
      {chosen.length === count ? 'Clear selection' : 'Select all updates (' + count + ')'}
    </button>
  {/if}
  <div class="fl-card">
    {#each visible as m (m.id)}
      {@const os = logo(m)}
      {@const s = samples.get(m.id)}
      {@const issue = errors.has(m.id) ? inspectIssue(errors.get(m.id)) : null}
      {@const u = s?.update}
      {@const receipt = s && updateReceipt(s.update,s.queue.message)}
      {@const mem = memberOf(app.set, m.id)}
      {@const removable = mem && (!mem.self || others > 0)}
      <div class="fl-item">
        <div class="fl-row fl-device">
          <span class="fl-logo"><svg aria-hidden="true" viewBox="0 0 24 24" width="20" height="20" fill="currentColor"><path d={os.path}/></svg></span>
          <span class="fl-grow">
            <b class="bidi">{displayName(m)}</b>
            <span class="fl-sub">{os.label} · {m.online ? m.self && !app.client ? WD23.thisComputer : 'Online' : 'Offline'}
              {#if u} · {m.online && !issue ? 'Build' : 'Last seen on Build'} {u.build}{/if}
            </span>
            {#if !m.online}<span class="fl-sub" data-update="waiting">Waiting for device</span>
            {:else if issue}<span class="fl-sub">{issue.short}</span>
            {:else if u}
              {#if receipt && receipt.state !== 'confirmed'}<span class="fl-sub" data-update={receipt.state}>{receipt.text}</span>
              {:else if u.phase !== 'idle' || u.offer || u.checkedAt || !u.setUp}
                <span class="fl-sub" data-update={receipt?.state}>{updatePhaseLabel(u)}{u.progress?.total ? ' ' + Math.round(u.progress.done * 100 / u.progress.total) + '%' : ''}</span>
              {/if}
              {#if u.checkedAt || !u.offer}<span class="fl-sub">{checked(s)}</span>{/if}
            {:else}<span class="fl-sub">Reading status…</span>{/if}
          </span>
          <Menu label={'Manage ' + displayName(m)} cls="ib k">
            {#snippet button()}<Icon name="ellipsis" size={20} />{/snippet}
            <DropdownMenu.Item class="pi" onSelect={() => viewThreads(m)}>View in Inbox</DropdownMenu.Item>
            {#if mem?.machine && !mem.self && app.has('tailscale')}
              <DropdownMenu.Item class="pi" onSelect={() => routing = routing === m.id ? '' : m.id}>{routing === m.id ? 'Hide routes' : 'Routes'}</DropdownMenu.Item>
            {/if}
            {#if m.self && !app.client && onRenameSelf}
              <DropdownMenu.Item class="pi" onSelect={() => onRenameSelf?.()}>{WD23.rename}</DropdownMenu.Item>
            {/if}
            {#if !m.self && m.online && mem?.machine}
              <DropdownMenu.Item class="pi" onSelect={() => void addThere(m)}>Add project</DropdownMenu.Item>
            {/if}
            {#if !m.online}
              <DropdownMenu.Item class="pi" onSelect={() => app.watchMachine(m.id)}>
                {app.machineWatches.includes(m.id) ? 'Cancel online alert' : 'Notify when online'}
              </DropdownMenu.Item>
            {/if}
            {#if mem && removable}
              <DropdownMenu.Separator class="sepr" />
              <DropdownMenu.Item class="pi red" onSelect={() => askRemove(mem)}>{mem.self ? WD23.leave : WD23.remove}</DropdownMenu.Item>
            {/if}
          </Menu>
        </div>
        {#if routing === m.id && mem?.machine && !mem.self && app.has('tailscale')}
          <PeerRoutes member={mem} initiallyOpen />
        {/if}
        {#if s && m.online && !issue}
          {#if s.queue.jobs.length}<div class="fl-jobs">
              {#each s.queue.jobs as j (j.key)}
                <div class="fl-job">
                  <span><b>{j.key === 'lumen' ? 'Lumen' : s.agents.find(a => a.id === j.key)?.name ?? j.key}</b> {j.version} · {displayTime(j.minute)}</span>
                  <button
                    class="fl-link red k"
                    disabled={busy}
                    onclick={() => queue([{ machineId: m.id, key: j.key, cancel: true }])}>Cancel</button
                  >
                </div>
              {/each}

          </div>{/if}
          {#each offers.filter(o => o.m.id === m.id) as o (o.keyId)}
            <div class="fl-offer">
              <label class="fl-check-row">
                <input type="checkbox" disabled={busy} checked={selected.has(o.keyId)}
                  onchange={(e) => e.currentTarget.checked ? selected.add(o.keyId) : selected.delete(o.keyId)} />
                <span class="fl-grow">{o.name} · {o.version}</span>
              </label>
              <button class="fl-link k" disabled={busy} onclick={() => queue([{machineId:m.id,key:o.key,version:o.version,minute:null}])}>Update when idle</button>
            </div>
          {/each}
        {/if}
      </div>
    {:else}
      <div class="fl-empty">No matching computers.</div>
    {/each}
  </div>
  {#if message}<div class="fl-notice" role="status">{message}</div>{/if}
  {#if chosen.length}
        <div class="fl-queue-bar">
          <div class="fl-timing">
            <select class="fl-input" aria-label="Installation timing" bind:value={maintenance}>
              <option value={false}>When idle</option>
              <option value={true}>Maintenance window</option>
            </select>
            <span aria-hidden="true"><Icon name="chevron-down" size={14} /></span>
          </div>
          {#if maintenance}
            <input class="fl-input" type="time" aria-label="Maintenance start time" bind:value={time} />
          {/if}
          <button class="fl-btn pri k" disabled={busy} onclick={submit}>
            Queue selected ({chosen.length})
          </button>
        </div>
      {/if}
  {#if chosen.length && maintenance}
    <p class="fl-lead">30 minutes in each machine’s local time. Busy machines wait until the next day.</p>
  {/if}


</section>

{#if there && AddThere}
  <AddThere machineId={there.machineId} name={there.name} onDone={() => (there = null)} />
{/if}
<SetAsk
  bind:open={removeOpen}
  title={removing?.self ? WSETD.removeSelfAsk : WSETD.removeAsk(removing?.name ?? '')}
  text={removing?.self ? WSETD.removeSelfText : WSETD.removeText}
  yes={removing?.self ? WSETD.removeSelf : WSETD.remove}
  kind="danger"
  onYes={confirmRemove}
/>
