<script lang="ts">
  // R22 (drawing r22-agents p1-chooser): which computer's agents Settings → Agents shows. A key with the computer's
  // name (This computer by default); it opens a searchable pop-up on a computer and a sheet on a phone: This computer
  // first, then Needs a look (something failed or waits for a sign-in), Online and Offline, each computer with what it
  // has ("4 agents · 1 update · 1 failed"). Twenty computers fit; there is never one mark per computer.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Pop from '../places/Pop.svelte';
  import R9Sheet from '../screens/settings/R9Sheet.svelte';
  import type { Machine } from '../protocol/types';
  import { n0 } from '../words';
  import { WAV } from './words-agentsview';
  import { allUpdates, machineAgents, machinesOf, loadAll } from './store.svelte';
  import { summaryOf } from './rules';

  let { chosen, onPick }: { chosen: string; onPick: (id: string) => void } = $props();
  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  let open = $state(false);
  let key: HTMLButtonElement | undefined = $state();
  let q = $state('');
  const all = $derived(machinesOf(app));
  const by = $derived(machineAgents(app));
  const failedOn = $derived.by(() => {
    const m = new Map<string, number>();
    for (const g of allUpdates(app).groups) m.set(g.machine.id, g.items.filter((i) => i.failed).length);
    return m;
  });
  const sum = (m: Machine) => {
    const d = by[m.id];
    if (!d) return null;
    const x = summaryOf(d.agents);
    return { ...x, failed: failedOn.get(m.id) ?? 0 };
  };
  const icon = (m: Machine) => (m.self ? 'monitor' : m.os === 'linux' ? 'server' : 'laptop');
  const needle = $derived(q.trim().toLocaleLowerCase());
  const found = $derived(needle ? all.filter((m) => m.name.toLocaleLowerCase().includes(needle)) : all);
  const look = (m: Machine) => {
    const x = sum(m);
    return !!x && m.online && (x.failed > 0 || x.signIn > 0);
  };
  const groups = $derived(
    (
      [
        ['self', WAV.thisComputer, found.filter((m) => m.self)],
        ['look', WAV.needsLook, found.filter((m) => !m.self && look(m))],
        ['online', WAV.online, found.filter((m) => !m.self && m.online && !look(m))],
        ['offline', WAV.offline, found.filter((m) => !m.self && !m.online)],
      ] as [string, string, Machine[]][]
    ).filter(([, , ms]) => ms.length),
  );
  const current = $derived(all.find((m) => m.id === chosen) ?? all[0]);
  function show() {
    loadAll(app);
    q = '';
    open = true;
  }
  function pick(id: string) {
    open = false;
    onPick(id);
  }
</script>

{#snippet parts(m: Machine)}
  {@const x = sum(m)}
  {#if x}
    <span class="avc-n">{WAV.agents(x.agents)}</span>{#if x.updates}<span class="avc-u">{' · '}{WAV.updates(x.updates)}</span>{/if}{#if x.failed}<span class="avc-f">{' · '}{WAV.failed(x.failed)}</span>{/if}{#if x.signIn}<span class="avc-s">{' · '}{WAV.toSignIn(x.signIn)}</span>{/if}
  {:else if !m.online}<span class="avc-n">{WAV.offlineTag}</span>{/if}
{/snippet}

{#snippet list()}
  {#if all.length > 6}
    <label class="avc-find">
      <Icon name="search" size={14} />
      <input bind:value={q} placeholder={WAV.find} aria-label={WAV.find} autocomplete="off" spellcheck="false" />
      <span class="avc-fn num">{n0(all.length)}</span>
    </label>
  {/if}
  <div class="avc-scroll" role="menu" aria-label={WAV.choose}>
    {#each groups as [id, label, ms] (id)}
      <div class="avc-gh" role="presentation"><span>{label}</span>{#if id !== 'self'}<span class="avc-gn num">{n0(ms.length)}</span>{/if}</div>
      {#each ms as m (m.id)}
        <button class="avc-r k" class:on={m.id === current?.id} class:off={!m.online} role="menuitemradio" aria-checked={m.id === current?.id} data-machine={m.id} onclick={() => pick(m.id)}>
          <Icon name={icon(m)} size={15} />
          <span class="avc-nm ell bidi">{m.name}</span>
          <span class="avc-st ell">{@render parts(m)}</span>
          <i class="avc-dot" class:off={!m.online}></i>
        </button>
      {/each}
    {:else}
      <p class="avc-none">{WAV.noneFound}</p>
    {/each}
  </div>
{/snippet}

{#if touch}
  <button class="avc-card k" bind:this={key} aria-label="{WAV.choose}: {current?.name}" onclick={show}>
    <Icon name={current ? icon(current) : 'monitor'} size={18} />
    <span class="avc-cw">
      <b class="ell bidi">{current?.name}</b>
      <span class="avc-cs ell">{current?.self ? `${WAV.thisComputer} · ` : ''}{#if current}{@render parts(current)}{/if}</span>
    </span>
    <Icon name="chevron-right" size={16} />
  </button>
  {#if open}<R9Sheet title={WAV.choose} onClose={() => (open = false)} cls="avc-sheet">{@render list()}</R9Sheet>{/if}
{:else}
  <button class="avc-key k" bind:this={key} aria-haspopup="dialog" aria-expanded={open} aria-label="{WAV.choose}: {current?.name}" onclick={() => (open ? (open = false) : show())}>
    <Icon name={current ? icon(current) : 'monitor'} size={15} />
    <b class="ell bidi">{current?.name}</b>{#if current?.self}<span class="avc-this">{WAV.thisComputer}</span>{:else if current && !current.online}<span class="avc-this">{WAV.offlineTag}</span>{/if}
    <Icon name="chevron-down" size={14} />
  </button>
  {#if open && key}<Pop anchor={key} label={WAV.choose} place="below" align="start" width={460} onClose={() => (open = false)} cls="avc-pop">{@render list()}</Pop>{/if}
{/if}
