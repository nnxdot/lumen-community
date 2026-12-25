<script lang="ts">
  // Settings as its own pop-up on a computer (POLISH.md, "Settings as its own pop-up"): a dialog over the app on a
  // scrim, the thread behind left as it was. At the left the sections (General, Agents, Projects, Devices,
  // Notifications, Keys, About), each with its icon, with Search settings above them (/ puts the keyboard there) and
  // this computer and the app's version at the foot; at the right the section's name, one line on what it holds, and
  // its rows. Esc and Close close it and the keyboard goes back where it was. Loaded when first opened, with its
  // stylesheet; a phone and a Fold keep Settings as a page (Settings.svelte).
  // r12-settings: a flow inside it (a new cloud server, another agent, a question before Remove) is a page over the
  // right side, never a dialog over this one (set-pages.svelte.ts, SetPage.svelte); and the foot with this computer's
  // name and the app's version is gone (the version is in About).
  import { tick } from 'svelte';
  import { Dialog } from 'bits-ui';
  import { useApp } from '../../state/context';
  import type { SettingsTab } from '../../state/app.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Kbd from '../../ui/Kbd.svelte';
  import { WS } from '../../words-settings';
  import { WSH } from './words-r23s-shell';
  import { bringIntoView, marks, revealSetting, whereOf, type Hit } from './settings-find';
  import { nameOf, settingsHits } from './settings-search';
  import { openMemory } from '../../state/memory.svelte';
  import { PANE_ICON, PANE_TONE, settingsGroups, shownPane, type Pane } from './settings-groups';
  import { paneMotion } from './pane-motion';
  import Parts from './Parts.svelte';
  import '../../tools/icons-tools';
  import '../../cloud/icons-cloud';
  import '../../cloud/tile.css';
  import './narrow.css';
  // Round 14 (R14-DESK.md, Sam's 6 and 17): the bigger floating window, plain icons, one soft fill.
  import './r14-settings.css';
  import './r17-help.css';
  import './press-r27.css';
  import AccountPill from './AccountPill.svelte';
  import './health-tab';
  import '../../import/import-tab';
  import '../../addons-manage/addons-tab';
  import { cover } from '../../ui/beam-budget.svelte';
  import { provideSetPages, type SetPages } from './set-pages.svelte';

  const app = useApp();
  // Desktop and mobile share the grouped index. Only desktop offers Keys.
  type Section = Pane;
  const GROUPS = $derived(settingsGroups((f) => app.has(f), true, !!app.guest));
  const SECTIONS: Section[] = $derived(GROUPS.flatMap((g) => g.panes));
  const TILE = PANE_ICON;
  const open = $derived(!!app.settingsTab);
  // Over the whole app: the beam behind it holds still while it is open.
  $effect(() => (open ? cover() : undefined));
  const shown = $derived<Section>(shownPane(app.settingsTab, SECTIONS));
  const tab = $derived<SettingsTab>(app.settingsTab === 'memory' ? 'memory' : shown);
  const toSignIn = $derived(app.agents.filter((a) => a.installed && a.problem === 'not-signed-in').length);

  // ---------- pages inside Settings (r12-settings) ----------
  const pages = $state<SetPages>({ host: null, open: [], closeAll: () => close() });
  provideSetPages(pages);
  const paged = $derived(pages.open.length > 0);

  // ---------- Search settings (round 23, polish 23): one list, each result with its pane and section ----------
  let q = $state('');
  let findEl: HTMLInputElement | undefined = $state();
  let paneEl: HTMLDivElement | undefined = $state();
  let railEl: HTMLDivElement | undefined = $state();
  const hits = $derived(settingsHits(app, q, SECTIONS));
  /** The result Enter opens: the first, or the one the arrows moved to. */
  let lit = $state(0);
  $effect(() => {
    void q;
    lit = 0;
  });

  let target = $state<Hit | null>(null);
  $effect(() => {
    if (paneEl && target?.label && target.section === tab) return revealSetting(paneEl, target.label);
  });
  function goHit(h: Hit) {
    target = null;
    if (h.memoryId) openMemory(app, h.memoryId);
    else {
      app.settingsTab = h.section as Section;
      target = { ...h };
    }
    paneEl?.scrollTo({ top: 0 });
  }
  function pick(section: Section) {
    if (section === shown && app.settingsTab !== 'memory') return;
    target = null;
    app.settingsTab = section;
    void tick().then(() => paneEl?.scrollTo({ top: 0 }));
  }
  function onFindKey(e: KeyboardEvent) {
    if (!hits?.length) return;
    if (e.key === 'Enter') {
      e.preventDefault();
      goHit(hits[Math.min(lit, hits.length - 1)]);
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      lit = (lit + (e.key === 'ArrowDown' ? 1 : -1) + hits.length) % hits.length;
      void tick().then(() => {
        const el = railEl?.querySelector('.sres.lit');
        if (el) bringIntoView(el, railEl);
      });
    }
  }
  $effect(() => {
    void q;
    target = null;
  });

  // ---------- the keys inside the pop-up ----------
  function onKey(e: KeyboardEvent) {
    const t = e.target as HTMLElement | null;
    const typing = !!t?.matches('textarea, input, select, [contenteditable=true]');
    // "/" puts the keyboard in Search settings, from anywhere in the pop-up but a field.
    if (e.key === '/' && !typing && !e.metaKey && !e.ctrlKey && !e.altKey) {
      e.preventDefault();
      findEl?.focus();
      findEl?.select();
    }
  }
  /** The section list is a list of tabs, top to bottom: the arrows move through it and show each section. */
  function onRailKey(e: KeyboardEvent) {
    if (hits) return;
    const d = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
    const end = e.key === 'Home' ? 0 : e.key === 'End' ? SECTIONS.length - 1 : -1;
    if (!d && end < 0) return;
    e.preventDefault();
    const i = end >= 0 ? end : (SECTIONS.indexOf(shown) + d + SECTIONS.length) % SECTIONS.length;
    pick(SECTIONS[i]);
    void tick().then(() => railEl?.querySelector<HTMLElement>(`[data-s="${SECTIONS[i]}"]`)?.focus());
  }

  // ---------- open and close ----------
  /** Where the keyboard was when Settings opened, to go back to when it closes. */
  let before: HTMLElement | null = null;
  $effect.pre(() => {
    if (open) before ??= document.activeElement instanceof HTMLElement && document.activeElement !== document.body ? document.activeElement : null;
  });
  function close() {
    app.settingsTab = null;
  }
  function onOpenFocus(e: Event) {
    // The selected section takes the keyboard (a ring only when the keyboard opened it, as :focus-visible decides).
    e.preventDefault();
    const active = railEl?.querySelector<HTMLElement>('[aria-selected=true]');
    active?.focus({ preventScroll: true });
    if (active) bringIntoView(active, railEl);
  }
  function onCloseFocus(e: Event) {
    e.preventDefault();
    const b = before;
    before = null;
    q = '';
    // Back to where it was; if that is gone (the command menu that opened it), to the sidebar's gear.
    const to = b?.isConnected ? b : document.querySelector<HTMLElement>('.sfoot [aria-label="Settings"]');
    to?.focus({ preventScroll: true });
  }
  /** The window's own keys on Windows and Linux stay above the scrim and work while Settings is open: a press on them
   *  is the window's, not a press outside Settings. Round 26 (lane pop, Sam's 21): so is a press on a drag region, and
   *  a press on the scrim over the window's bars never reaches Bits UI at all (ui/window-band.ts). */
  function keepForWindowKeys(e: Event) {
    if ((e.target as Element | null)?.closest?.('.wkeys, [data-tauri-drag-region]:not([data-tauri-drag-region="false"])')) e.preventDefault();
  }
  function onEsc(e: KeyboardEvent) {
    // Esc is the app's Back: words in Search settings are cleared first, a project's Memory goes back to Projects
    // (state/memory.svelte.ts), and only then does Settings close. Close and the scrim close it at once.
    e.preventDefault();
    if (q && document.activeElement === findEl) q = '';
    else if (pages.open.length) pages.open[pages.open.length - 1].close();
    else app.back();
  }
</script>

<!-- The app's state says whether it is open; Bits UI only asks to close it. -->
<Dialog.Root bind:open={() => open, (o) => !o && close()}>
  <Dialog.Portal>
    <Dialog.Overlay class="scrim sscrim" />
    <Dialog.Content class="sdlg" aria-describedby={undefined} preventScroll={false} onOpenAutoFocus={onOpenFocus} onCloseAutoFocus={onCloseFocus} onEscapeKeydown={onEsc} onInteractOutside={keepForWindowKeys} onkeydown={onKey}>
      <div class="srail">
        <Dialog.Title level={2} class="srt">{WS.title}</Dialog.Title>
        <label class="ssearch">
          <Icon name="search" size={14} />
          <input bind:this={findEl} bind:value={q} type="search" aria-label={WS.find} placeholder={WS.find} spellcheck="false" autocomplete="off" onkeydown={onFindKey} />
          {#if !q}<Kbd k="/" cap />{/if}
        </label>
        <div class="snav" bind:this={railEl} role={hits ? 'list' : 'tablist'} aria-orientation={hits ? undefined : 'vertical'} aria-label={WS.sections} tabindex="-1" onkeydown={onRailKey}>
          {#if hits}
            <p class="sresn" aria-live="polite">{WSH.results(hits.length)}</p>
            {#each hits as h, i (h.memoryId ?? `${h.section}|${h.label ?? ''}`)}
              {@const where = h.label ? whereOf(h, nameOf) : (WS.lines[h.section] ?? '')}
              <div role="listitem">
                <button class="sres k" class:lit={i === lit} aria-label="{h.label ?? nameOf(h.section)}, {where}" onclick={() => goHit(h)} onpointerenter={() => (lit = i)}>
                  <span class="sico" style:color="var(--color-{PANE_TONE[h.section as Section]})"><Icon name={TILE[h.section as Section] ?? 'settings'} size={16} /></span>
                  <span class="srt2">
                    <b class="ell bidi">{#each marks(h.label ?? nameOf(h.section), q) as p, j (j)}{#if p.m}<mark>{p.t}</mark>{:else}{p.t}{/if}{/each}</b>
                    <small class="ell">{#each marks(where, q) as p, j (j)}{#if p.m}<mark>{p.t}</mark>{:else}{p.t}{/if}{/each}</small>
                  </span>
                  {#if i === lit}<Kbd k="Enter" cap />{/if}
                </button>
              </div>
            {:else}
              <p class="snone" role="listitem">{WS.findNone(q.trim())}</p>
            {/each}
          {:else}
            {#each GROUPS as g (g.id)}
              <p class="sgrp" aria-hidden="true">{WSH.groups[g.id]}</p>
              {#each g.panes as s (s)}
                <button class="sni k" data-s={s} class:on={shown === s} role="tab" aria-selected={shown === s} tabindex={shown === s ? 0 : -1} aria-controls="set-pane" onclick={() => pick(s)}>
                  <span class="sico" style:color="var(--color-{PANE_TONE[s]})"><Icon name={TILE[s]} size={16} /></span>
                  <span class="ell">{WS.tabs[s]}</span>
                  {#if s === 'agents' && toSignIn}<span class="cpill need">{WS.toSignIn(toSignIn)}</span>{/if}
                  {#if s === 'account'}<AccountPill />{/if}
                </button>
              {/each}
            {/each}
          {/if}
        </div>
      </div>
      <div class="spane">
        <div class="shead" inert={paged}>
          <div class="sht">
            <h3>{WS.tabs[shown]}</h3>
            <p>{WS.lines[shown]}</p>
          </div>
          <!-- 66: Close is a round key; its Esc is in the tooltip as a keycap. -->
          <Dialog.Close class="btn cls k scls" aria-label={WS.close} data-tip="{WS.close}|Esc"><Icon name="x" size={16} /></Dialog.Close>
        </div>
        <div class="db sett" id="set-pane" role="tabpanel" tabindex="-1" aria-label={WS.tabs[shown]} bind:this={paneEl} inert={paged}>
          <div class="in" use:paneMotion={SECTIONS.indexOf(shown)}><Parts {tab} /></div>
        </div>
        <div class="spages" bind:this={pages.host}></div>
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>

<style>
  .sico :global(.ic) { color:inherit; }
</style>
