<script lang="ts">
  // Round 10 (lane r10-list; locked-2026-11-26/machines-open.png): the machines, opened from the foot's machines key,
  // over the foot. With more than eight a find field with the total; then the machines grouped Working, Offline,
  // Online, each group with its count; a row is the machine's icon, its name, what it is doing (the agents at work
  // there, "this computer", "offline") and its dot. A group of more than five shows three and "n more", which opens
  // it in place; the list scrolls and never grows past the window. A row does what the sidebar's did: it shows that
  // machine's threads, and its tooltip says its state. Devices… at the end, where this computer has Devices.
  // Loaded when first opened (places/lazy.svelte.ts). Round 26 (lane head, item 10): the open Fold's and a tablet's
  // machines key opens this too, anchored to it, as on a computer; there Devices… leads to the Machines page the key
  // used to open (phone/Machines.svelte), where this phone's devices are.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import AgentPic from '../ui/AgentPic.svelte';
  import Pop from './Pop.svelte';
  import { W, n0 } from '../words';
  import { WPL } from './words-places';
  import { machineState } from '../words-who';
  import { WSET, memberOf } from '../words-set';
  import { WAB } from '../words-about';
  import type { Machine } from '../protocol/types';
  import { ctx } from '../context/open.svelte';
  import { CtxMenu } from '../state/lazy.svelte';
  import { leaveBots } from '../bots/open';
  import { steady } from '../devices/steady.svelte';
  import { WH26 } from '../words-r26-head';
  import '../devices/steady.css';

  let { anchor, onClose }: { anchor: HTMLElement; onClose: () => void } = $props();
  const app = useApp();
  const T = WPL.machinesMenu;
  const fold = $derived(app.layout === 'fold');
  const FOLD_OVER = 5;
  const FOLD_TO = 3;
  let q = $state('');
  const opened = $state<Record<string, boolean>>({});
  const icon = (m: Machine) => (m.self ? 'monitor' : m.os === 'linux' ? 'server' : 'laptop');
  // The agents at work on each machine, read once from the threads.
  const at = $derived.by(() => {
    const by = new Map<string, string[]>();
    if (!app.working) return by;
    for (const t of app.shells.values()) {
      if (t.run !== 'working' || !t.machineId) continue;
      const a = by.get(t.machineId) ?? [];
      if (!a.includes(t.agentId)) a.push(t.agentId);
      by.set(t.machineId, a);
    }
    return by;
  });
  // Round 26 (item 48): a machine tried again stays in its group and place, Reconnecting, until it is back or given
  // up (devices/steady.svelte.ts); only then does it move to Offline.
  const st = (m: Machine) => (m.self ? (m.online ? 'up' : 'off') : steady(m.id, m.online));
  const found = $derived(q.trim() ? app.machines.filter((m) => m.name.toLowerCase().includes(q.trim().toLowerCase())) : app.machines);
  const groups = $derived(
    (
      [
        ['working', T.working, found.filter((m) => st(m) !== 'off' && at.has(m.id))],
        ['offline', T.offline, found.filter((m) => st(m) === 'off')],
        ['online', T.online, found.filter((m) => st(m) !== 'off' && !at.has(m.id))],
      ] as [string, string, Machine[]][]
    ).filter(([, , ms]) => ms.length),
  );
  // Round 15 (lane about): seen from a phone, its own computer is the one paired here, not "this computer".
  const stateOf = (m: Machine) => (st(m) === 'reconnecting' ? WH26.reconnecting : m.self && app.client ? WAB.pairedTag : app.set ? WSET.machine(m, memberOf(app.set, m.id)) : machineState(m));
  // A folded group opens in place, and the first row it shows takes the focus the "more" key had.
  let list: HTMLDivElement | undefined = $state();
  function openGroup(id: string) {
    opened[id] = true;
    setTimeout(() => list?.querySelectorAll<HTMLElement>(`[data-g="${id}"]`)[FOLD_TO]?.focus());
  }
  // A machine's own menu (context/items.ts, as the sidebar's row had it), at its row, over the list, which stays open
  // (Sam's 46); the focus goes back to the row.
  function menu(m: Machine, row: HTMLElement, x?: number, y?: number) {
    const r = row.getBoundingClientRect();
    ctx.at = { cx: `h:${m.id}`, el: row, target: row, x: x ?? r.right - 24, y: y ?? r.top + 8, touch: false, key: x === undefined, sel: '', back: row };
    void CtxMenu.get();
  }
  function show(m: Machine) {
    onClose();
    app.setFilter({ machineId: m.id });
  }
</script>

<Pop {anchor} label={T.title} place="above" align="end" width={308} {onClose} cls="pl-mlist">
  {#if app.machines.length > 8}
    <label class="pl-find">
      <Icon name="search" size={14} />
      <input bind:value={q} placeholder={T.find} aria-label={T.find} autocomplete="off" spellcheck="false" />
      <span class="pl-fn">{n0(app.machines.length)}</span>
    </label>
  {/if}
  <div class="pl-scroll" role="menu" aria-label={T.title} bind:this={list}>
    {#each groups as [id, label, ms] (id)}
      {@const folded = !q.trim() && ms.length > FOLD_OVER && !opened[id]}
      <div class="pl-gh" role="presentation"><span>{label}</span><span class="pl-gn">{n0(ms.length)}</span></div>
      {#each folded ? ms.slice(0, FOLD_TO) : ms as m (m.id)}
        {@const who = at.get(m.id) ?? []}
        <button class="pl-r k" class:off={st(m) === 'off'} role="menuitem" data-g={id} data-tip={stateOf(m)} data-cx="h:{m.id}" aria-keyshortcuts="Shift+F10" onclick={() => show(m)} oncontextmenu={(e) => (e.preventDefault(), e.stopPropagation(), menu(m, e.currentTarget as HTMLElement, e.clientX, e.clientY))} onkeydown={(e) => (e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10')) && (e.preventDefault(), e.stopPropagation(), menu(m, e.currentTarget as HTMLElement))}>
          <Icon name={icon(m)} size={15} />
          <span class="pl-nm ell bidi">{m.name}</span>
          <span class="pl-st">
            {#each who.slice(0, 3) as a (a)}<AgentPic agentId={a} size={14} face="machine" />{/each}{#if who.length > 3}<span class="pl-mo">+{who.length - 3}</span>{/if}
            {#if m.self}<span class="ell">{app.client ? WAB.pairedTag : T.thisComputer}</span>{:else if st(m) === 'reconnecting'}<span class="ell">{WH26.reconnecting}</span>{:else if !m.online}<span class="ell">{T.off}</span>{/if}
            <i class="pl-dot" class:off={st(m) === 'off'} class:wait={st(m) === 'reconnecting'} role="img" aria-label={stateOf(m)}></i>
          </span>
        </button>
      {/each}
      {#if folded}<button class="pl-more6 k" role="menuitem" onclick={() => openGroup(id)}>{T.more(ms.length - FOLD_TO)}</button>{/if}
    {:else}
      <p class="pl-none">{T.none}</p>
    {/each}
  </div>
  {#if app.remote || fold}
    <div class="pl-sep"></div>
    <button class="pl-r k pl-dev" role="menuitem" onclick={() => (onClose(), fold ? (leaveBots(app), app.setNav('machines')) : app.showDevices())}><Icon name="smartphone" size={15} /><span class="pl-nm">{app.has('machine-inspect') && !app.guest ? 'Manage machines & devices' : T.devices}</span></button>
  {/if}
</Pop>
