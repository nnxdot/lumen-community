<script lang="ts">
  // Licences (SHELL-43; Lumen's About, Panes.kt): every font, icon set and library Lumen Next ships, each with its
  // licence, its version and a link to its page, from licence-list.json, which tools/licences.mjs makes from the lock
  // files and what the build really bundles (it is read here only when this opens). A field finds one by its name.
  import './r9.css';
  import { getShell, knownShell } from '../../shell/index';
  import R9Sheet from './R9Sheet.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { W9 } from './words-r9';
  import { n0 } from '../../words';
  import { r9 } from './r9-state.svelte';
  import { looks } from '../../theme/looks.svelte';
  import { fillCredits, type SharedTheme } from '../../themeshare/share';

  type Item = { n: string; v?: string; l: string; u?: string };
  type List = { made: string; groups: { id: string; items: Item[] }[] };
  let list = $state.raw<List | null>(null);
  void import('./licence-list.json').then((m) => (list = m.default as List));
  let q = $state('');
  const shown = $derived.by(() => {
    if (!list) return [];
    const t = q.trim().toLowerCase();
    // Round 18 (Sam: "just put these under licenses"): the theme in use's credits first, as their own group.
    const theme: Item[] = fillCredits(looks.shown.theme as SharedTheme).map((c) => ({ n: c.author ? `${c.name} · ${c.author}` : c.name, l: c.licence ?? '', u: c.link }));
    const groups = theme.length ? [{ id: 'theme', items: theme }, ...list.groups] : list.groups;
    return groups.map((g) => ({ ...g, items: t ? g.items.filter((x) => `${x.n} ${x.l}`.toLowerCase().includes(t)) : g.items })).filter((g) => g.items.length);
  });
  function open(url?: string) {
    if (!url || !/^https?:\/\//.test(url)) return;
    const s = knownShell;
    if (s) void s.openLink(url);
    else void getShell().then((x) => x.openLink(url));
  }
  const close = () => (r9.licences = false);
  const THEME = W9.licThisTheme;
</script>

<R9Sheet title={W9.licTitle} onClose={close} wide cls="r9lic">
  <p class="licp">{W9.licIntro}</p>
  <label class="licf">
    <Icon name="search" size={14} />
    <input type="search" bind:value={q} aria-label={W9.licFind} placeholder={W9.licFind} spellcheck="false" autocomplete="off" />
  </label>
  {#if !list}
    <p class="licp">{W9.licLoading}</p>
  {:else if !shown.length}
    <p class="licp">{W9.licNone(q.trim())}</p>
  {:else}
    <div class="licl">
      {#each shown as g (g.id)}
        <h6 class="lich">{g.id === 'theme' ? THEME : (W9.licGroups[g.id] ?? g.id)}<span class="num">{n0(g.items.length)}</span></h6>
        <ul>
          {#each g.items as x (x.n + (x.v ?? ''))}
            <li>
              {#if x.u}
                <button class="licr k" aria-label="{W9.licOpen(x.n)}, {x.l}" onclick={() => open(x.u)}>
                  <span class="licn ell bidi">{x.n}{#if x.v}<span class="num">{' '}{x.v}</span>{/if}</span><span class="licl2">{x.l}</span><Icon name="external-link" size={13} />
                </button>
              {:else}
                <span class="licr"><span class="licn ell bidi">{x.n}{#if x.v}<span class="num">{' '}{x.v}</span>{/if}</span><span class="licl2">{x.l}</span></span>
              {/if}
            </li>
          {/each}
        </ul>
      {/each}
    </div>
  {/if}
</R9Sheet>
