<script lang="ts">
  // Phone replaces the index with a page. Fold keeps the same index opposite the detail page.
  import { tick } from 'svelte';
  import { useApp } from '../state/context';
  import type { SettingsTab } from '../state/app.svelte';
  import Icon from '../ui/Icon.svelte';
  import { WS } from '../words-settings';
  import { n0, plural } from '../words';
  import { paneMotion } from '../screens/settings/pane-motion';
  import Parts from '../screens/settings/Parts.svelte';
  import { holdBack } from './back-stack.svelte';
  import { themeNow } from '../theme';
  import { accentNow } from '../accent';
  import { W14 } from './words-r14';
  import '../screens/settings/health-tab';
  import '../import/import-tab';
  import '../addons-manage/addons-tab';
  import '../tools/icons-tools';
  import '../cloud/icons-cloud';
  import { WSH } from '../screens/settings/words-r23s-shell';
  import { nameOf, settingsHits } from '../screens/settings/settings-search';
  import { openMemory } from '../state/memory.svelte';
  import { bringIntoView, marks, revealSetting, whereOf, type Hit } from '../screens/settings/settings-find';
  import { PANE_ICON, PANE_TONE, settingsGroups, shownPane, type Pane } from '../screens/settings/settings-groups';
  import './psettings-r23.css';
  import '../screens/settings/press-r27.css';
  import { WR26S } from '../words-r26-settings';
  import { deviceKind } from '../screens/settings/device-kind';

  const app = useApp();
  // Round 23 (lane shell, drawing "nav"): the same four groups as a computer's list, with their names over them
  // (settings-groups.ts); the keys are a computer's, so a phone and a Fold do not list them.
  type Part = Pane;
  const ICON = PANE_ICON;
  const groups = $derived(settingsGroups((f) => app.has(f), false, !!app.guest));
  const parts = $derived(groups.flatMap((g) => g.panes));

  let { side, pane = $bindable(), opposite }: {
    side?: 'index' | 'detail';
    pane?: HTMLDivElement;
    opposite?: HTMLDivElement;
  } = $props();
  const selected = $derived(shownPane(app.settingsTab, parts));
  const shown = $derived<SettingsTab>(app.settingsTab === 'memory' ? 'memory' : selected);
  const detail = $derived(side === 'detail' || (!side && !!app.settingsTab && app.settingsTab !== 'general'));
  const heading = $derived(detail ? WS.tabs[selected] : WS.title);
  let target = $state<Hit | null>(null);

  $effect(() => {
    if (detail && !side) return holdBack(toIndex);
  });
  $effect.pre(() => {
    // The index and detail have independent scroll positions on Fold.
    void shown;
    if (detail) pane?.scrollTo({ top: 0 });
  });
  $effect(() => {
    const host = side === 'index' ? opposite : pane;
    if (host && target?.label && target.section === shown) return revealSetting(host, target.label);
  });
  $effect(() => {
    if (side !== 'index' || !pane || hits) return;
    const current = pane.querySelector(`[data-s="${selected}"]`);
    if (current) bringIntoView(current, pane);
  });
  function toIndex() {
    const last = selected;
    target = null;
    app.settingsTab = 'general';
    void tick().then(() => {
      const row = pane?.querySelector<HTMLElement>(`[data-s="${last}"]`);
      row?.focus({ preventScroll: true });
      if (row) bringIntoView(row, pane);
    });
  }
  function open(t: Part, hit?: Hit) {
    target = hit && !hit.memoryId ? { ...hit } : null;
    if (side && !hit?.label) opposite?.scrollTo({ top: 0 });
    if (hit?.memoryId) openMemory(app, hit.memoryId);
    else app.settingsTab = t;
    if (!side) void tick().then(() => pane?.querySelector<HTMLElement>('[role=region]')?.focus({ preventScroll: true }));
  }

  // What each part is set to now, where the app knows it without asking.
  const toSignIn = $derived(app.agents.filter((a) => a.installed && a.problem === 'not-signed-in').length);
  const ready = $derived(app.agents.filter((a) => a.installed && !a.problem && !a.bot && a.id !== 'fake').length);
  const value = (t: Part): { text: string; warn?: boolean } | null => {
    if (t === 'appearance') return { text: `${WS.themes[themeNow()] ?? ''} · ${WS.accents[accentNow()] ?? ''}` };
    if (t === 'agents') return toSignIn ? { text: WS14.toSignIn(toSignIn), warn: true } : ready ? { text: WS14.ready(ready) } : null;
    if (t === 'projects') return app.projects.length ? { text: n0(app.projects.length) } : null;
    if (t === 'devices') return app.machines.length ? { text: plural(app.machines.length, 'computer', 'computers') } : null;
    if (t === 'about') return app.info?.version ? { text: app.info.version } : null;
    return null;
  };
  const WS14 = W14.agentsState;

  // ---------- Search settings (round 23, polish 23): one list, each result with its pane and section ----------
  let q = $state('');
  const hits = $derived(settingsHits(app, q, parts, 4));
  function go(hit: Hit) {
    if (!side) q = '';
    else pane?.querySelector('input')?.blur();
    open(hit.section as Part, hit);
  }
</script>

<div class="pnav s14n">
  <div class="rowx">
    {#if detail && !side}
      <button class="rb k" aria-label={WS.title} onclick={toIndex}><Icon name="chevron-left" size={19} /></button>
    {:else if side === 'detail'}
      <span class="rb sp14" aria-hidden="true"></span>
    {:else}
      <button class="rb k" aria-label={WS.close} onclick={() => app.back()}><Icon name={app.layout === 'fold' ? 'x' : 'chevron-left'} size={19} /></button>
    {/if}
    <h1 class="mid ell">{heading}</h1>
    <span class="rb sp14" aria-hidden="true"></span>
  </div>
</div>
<div class="pdet sett s14" bind:this={pane} use:paneMotion={detail ? parts.indexOf(selected) : -1}>
  {#if detail}
    <div role="region" tabindex="-1" aria-label={heading}><Parts tab={shown} /></div>
  {:else}
    <label class="sfind">
      <Icon name="search" size={17} />
      <input type="search" bind:value={q} placeholder={W14.findSettings} aria-label={W14.findSettings} autocomplete="off" enterkeyhint="search" onkeydown={(e) => e.key === 'Enter' && hits?.length && (e.preventDefault(), go(hits[0]))} />
    </label>
    {#if hits}
      {#if hits.length}
        <p class="sresn" aria-live="polite">{WSH.results(hits.length)}</p>
        <div class="sgrp" role="list">
          {#each hits as h, i (h.memoryId ?? `${h.section}|${h.label ?? ''}`)}
            {@const where = h.label ? whereOf(h, nameOf) : (WS.lines[h.section] ?? '')}
            <div role="listitem">
              <button class="srw sres k" style:--pane-ink="var(--color-{PANE_TONE[h.section as Part]})" class:lit={i === 0} aria-label="{h.label ?? nameOf(h.section)}, {where}" onclick={() => go(h)}>
                <Icon name={ICON[h.section as Part] ?? 'settings'} size={19} />
                <span class="srt2">
                  <span class="sn ell bidi">{#each marks(h.label ?? nameOf(h.section), q) as p, j (j)}{#if p.m}<mark>{p.t}</mark>{:else}{p.t}{/if}{/each}</span>
                  <small class="ell">{#each marks(where, q) as p, j (j)}{#if p.m}<mark>{p.t}</mark>{:else}{p.t}{/if}{/each}</small>
                </span>
                <Icon name="chevron-right" size={16} class="chev" />
              </button>
            </div>
          {/each}
        </div>
      {:else}
        <p class="snone">{W14.noSettings(q.trim())}</p>
      {/if}
    {:else}
      {#each groups as g (g.id)}
        <!-- Round 26 (C4): the group of this device's own parts names the device it is on, never a computer on a phone. -->
        {@const gname = g.id === 'here' ? WR26S.hereGroup(deviceKind(app.layout)) : WSH.groups[g.id]}
        <h2 class="sgh">{gname}</h2>
        <div class="sgrp" role="list" aria-label={gname}>
          {#each g.panes as t (t)}
            {@const v = value(t)}
            <div role="listitem">
              <button class="srw k" data-s={t} style:--pane-ink="var(--color-{PANE_TONE[t]})" aria-current={side && selected === t ? 'page' : undefined} onclick={() => open(t)}>
                <Icon name={ICON[t] ?? 'settings'} size={19} />
                <span class="sn ell">{WS.tabs[t]}</span>
                {#if v}<span class="sv ell" class:warn={v.warn}>{v.text}</span>{/if}
                <Icon name="chevron-right" size={16} class="chev" />
              </button>
            </div>
          {/each}
        </div>
      {/each}
    {/if}
  {/if}
</div>

<style>
  :global(:root) .srw.k > :global(.ic:first-child) { color:var(--pane-ink); }
</style>
