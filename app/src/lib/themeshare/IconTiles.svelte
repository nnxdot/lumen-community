<script lang="ts">
  // Round 18 (lane makeit; Sam: "that … icon set selector is horrible"): Make it yours' Icons row as a grid of tiles.
  // Each tile draws six of Lumen's own icons (inbox, search, settings, git-branch, terminal, check) in that set, above
  // its name and licence; the chosen tile is marked. Solar is the app's own drawing, Pixel Phosphor's pixel glyphs
  // (loaded with this row, about 5 KB), and the six sets the engine carries whole come from samples.json, made from
  // the engine's own packs (tools/iconsets/samples.mjs), so no tile asks the engine or the internet for anything.
  // A theme whose set is none of these (an agent's, with a map) gets a tile of its own: drawn once its glyphs are here,
  // with a quiet "Get it" (the engine fetches it, theme.icons) until then. A radio group: arrows move the choice.
  import { onMount } from 'svelte';
  import Icon from '../ui/Icon.svelte';
  import { ICONS, VIEWS } from '../ui/icons';
  import { more, needMore } from '../ui/icons-more-load.svelte';
  import { pixelBox } from '../phosphor/look.svelte';
  import { iconSet, safeGlyph } from '../theme/iconset.svelte';
  import { useApp } from '../state/context';
  import { looks } from '../theme/looks.svelte';
  import type { ThemeGlyph } from '../protocol/types-themes';
  import SAMPLES from './samples.json';
  import { ICON_SETS_KNOWN, PACKAGED_SETS, type SharedTheme } from './share';
  import { WSH } from './words';
  import './share.css';

  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  const NAMES: string[] = SAMPLES.names;
  const PACKS = SAMPLES.sets as Record<string, Record<string, ThemeGlyph>>;
  const shown = $derived(looks.shown.theme as SharedTheme);
  const setNow = $derived(shown.icons === 'set' ? (shown.iconSet?.set ?? '') : shown.icons);

  type Tile = { id: string; name: string; licence: string; kind: 'solar' | 'pixel' | 'set' };
  const known = (id: string) => ICON_SETS_KNOWN.find((s) => s.set === id);
  const tiles = $derived.by<Tile[]>(() => {
    const out: Tile[] = [
      { id: 'solar', name: WSH.iconsOwn.solar, licence: known('solar')?.licence ?? '', kind: 'solar' },
      { id: 'pixel', name: WSH.iconsOwn.pixel, licence: WSH.lumensOwn, kind: 'pixel' },
      ...PACKAGED_SETS.map((s) => ({ id: s.set, name: s.name, licence: s.licence, kind: 'set' as const })),
    ];
    if (setNow && !out.some((t) => t.id === setNow)) out.push({ id: setNow, name: known(setNow)?.name ?? setNow, licence: known(setNow)?.licence ?? '', kind: 'set' });
    return out;
  });

  // Phosphor's pixel glyphs, for the Pixel tile only (the page's own icons stay as the look says).
  let px = $state<{ paths: Record<string, string>; glyph: Record<string, string> } | null>(null);
  onMount(() => {
    void import('../phosphor/pixel-icons').then((m) => (px = { paths: m.PATHS, glyph: m.GLYPH }));
  });
  // A set that is not carried whole: its glyphs from the set on the page (when it is this theme's and loaded), or
  // from the engine on "Get it".
  let got = $state<Record<string, Record<string, ThemeGlyph>>>({});
  let getting = $state('');
  function glyphsOf(id: string): Record<string, ThemeGlyph> | null {
    if (PACKS[id]) return PACKS[id];
    if (got[id]) return got[id];
    if (id === setNow && iconSet.icons && iconSet.key === JSON.stringify(shown.iconSet)) return iconSet.icons;
    return null;
  }
  async function getIt(id: string) {
    if (getting) return;
    getting = id;
    try {
      const r = await app.engine.call('theme.icons', { iconSet: id === setNow && shown.iconSet ? shown.iconSet : { set: id } });
      got = { ...got, [id]: r.icons };
    } catch (e) {
      app.fail(e);
    } finally {
      getting = '';
    }
  }

  function solar(name: string) {
    void more.v;
    const b = ICONS[name];
    if (b === undefined) needMore(name);
    return b ?? '';
  }
  const PX = pixelBox(18);

  async function pick(id: string) {
    if (id === setNow) return;
    const t = tiles.find((x) => x.id === id);
    if (t?.kind === 'set' && !glyphsOf(id)) return;
    try {
      await looks.tweak((th) => {
        if (id === 'solar' || id === 'pixel') {
          th.icons = id;
          delete th.iconSet;
        } else {
          th.icons = 'set';
          th.iconSet = id === setNow && shown.iconSet ? shown.iconSet : { set: id };
        }
      });
    } catch (e) {
      app.fail(e);
    }
  }
  function arrows(e: KeyboardEvent) {
    const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const ids = tiles.filter((t) => t.kind !== 'set' || glyphsOf(t.id)).map((t) => t.id);
    const next = ids[(ids.indexOf(setNow) + d + ids.length) % ids.length];
    void pick(next);
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-v="${next}"]`)?.focus();
  }
</script>

<div class="srow tsh-row tsh-icons" class:touch data-find={WSH.icons}>
  <span class="sl" id="tsh-icons">{WSH.icons}</span>
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="tsh-sets" role="radiogroup" aria-labelledby="tsh-icons" onkeydown={arrows}>
    {#each tiles as t (t.id)}
      {@const g = t.kind === 'set' ? glyphsOf(t.id) : null}
      {@const on = setNow === t.id}
      {#if t.kind === 'set' && !g}
        <div class="tsh-tile wait" data-v={t.id}>
          <span class="tsh-ics tsh-get">
            <button type="button" class="lk k tsh-getk" disabled={!!getting} aria-label={WSH.getIt(t.name)} onclick={() => void getIt(t.id)}>{getting === t.id ? WSH.getting : WSH.getItKey}</button>
          </span>
          <span class="tsh-tn">{t.name}</span>
          <span class="tsh-tl ell">{t.licence || WSH.noLicence}</span>
        </div>
      {:else}
        <button type="button" class="k tsh-tile" class:on data-v={t.id} role="radio" aria-checked={on} tabindex={on ? 0 : -1} aria-label={t.licence ? `${t.name}, ${t.licence}` : t.name} onclick={() => void pick(t.id)}>
          <span class="tsh-ics" aria-hidden="true">
            {#each NAMES as n (n)}
              {#if t.kind === 'solar'}
                <svg class="ic sol" viewBox={VIEWS[n] ?? '0 0 24 24'} width="18" height="18">{@html `<g fill="currentColor" stroke="none">${solar(n)}</g>`}</svg>
              {:else if t.kind === 'pixel'}
                {@const d = px ? px.paths[px.glyph[n]] : ''}
                <svg class="ic px" viewBox={PX.view} width="18" height="18">{#if d}<path {d} fill="currentColor" shape-rendering="crispEdges" />{/if}</svg>
              {:else if g?.[n] && safeGlyph(g[n].body)}
                <svg class="ic st" viewBox="0 0 {g[n].width} {g[n].height}" width="18" height="18">{@html g[n].body}</svg>
              {:else}
                <svg class="ic" viewBox="0 0 24 24" width="18" height="18"></svg>
              {/if}
            {/each}
          </span>
          <span class="tsh-tn">{t.name}</span>
          <span class="tsh-tl ell">{t.licence || WSH.noLicence}</span>
          {#if on}<span class="tsh-ttick" aria-hidden="true"><Icon name="check" size={12} /></span>{/if}
        </button>
      {/if}
    {/each}
  </div>
</div>
