<script lang="ts">
  // THEMES.md, Settings → Appearance. Round 23, settings, lane look (r23-settings index.html "Appearance", polish 1):
  // every look as a card with a real mini Lumen in that look's own colours (its list, a thread and the send key, drawn
  // from the look's tokens, so a saved look and Phosphor show their own), built-in first, then the ones an agent or the
  // person made; pressing a card uses it. Each look's actions are in its … menu: Use it, Copy as your own, Rename,
  // Export a file, History with Restore, Delete for a look that is not built in, then Import a file. The last card,
  // "Your own look…", opens Make it yours (a tweak saves the person's own variant, “My <look>”). On a phone, Follow
  // the computer; what a safe start or a refusal said. Round 26 (lane look, item 52; Sam: "remove 'back to next's
  // look' from the appearance section we literally have the next theme to select there"): no reset key here any more;
  // picking Next does all it did (looks.use). The floating reset key after a refusal or in a safe start, and the
  // command menu's command, stay (THEMES.md, "The reset key"). Round 26 (item 51): a pick always ends in the look on
  // the page or a line saying why not, on top and on the card it was about.
  import { tick } from 'svelte';
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  import { look } from '../look.svelte';
  import { getShell } from '../shell/index';
  import { looks } from './looks.svelte';
  import { BASE, effective } from './base';
  import { fontStack } from './compile';
  import { WT } from './words';
  import { WR28T } from '../words-r28-themes';
  import { fillMotionOf } from './effort';
  import { WL } from '../screens/settings/words-r23s-look';
  import type { Theme, ThemeKept, ThemeVersion } from '../protocol/types-themes';
  import './themes.css';
  import { makeParts } from '../themeshare/parts';

  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  const mode = $derived(look.dark ? 'dark' : 'light');
  const wanted = $derived(looks.safe ? 'lumen' : looks.wantedId);

  function colour(t: Theme, token: string) {
    const c = effective(t.modes[mode] ?? {}, BASE.modes[mode], token);
    return c ? `rgba(${c[0]},${c[1]},${c[2]},${c[3]})` : 'transparent';
  }
  const byWords = (k: ThemeKept) => (k.builtin ? WT.builtIn : k.theme.by === 'agent' ? WT.byAgent : WT.byPerson);

  // Forty themes are a long list: eight show (four on a phone) (the one in use always among them) until Show all.
  const FEW = $derived(touch ? 4 : 8);
  let showAll = $state(false);
  const shownThemes = $derived.by(() => {
    const all = looks.themes;
    if (showAll || all.length <= FEW + 1) return all;
    const few = all.slice(0, FEW);
    const on = all.find((k) => k.theme.id === wanted);
    return on && !few.includes(on) ? [...few, on] : few;
  });

  // ---------- the More menu ----------
  let menuFor = $state<string | null>(null);
  let menuEl = $state<HTMLElement | null>(null);
  let menuKey: HTMLElement | null = null;
  async function openMenu(id: string, e: MouseEvent | KeyboardEvent) {
    menuKey = e.currentTarget as HTMLElement;
    menuFor = id;
    await tick();
    menuEl?.querySelector<HTMLElement>('[role=menuitem]')?.focus();
  }
  function closeMenu(back = true) {
    menuFor = null;
    if (back) menuKey?.focus();
  }
  function menuKeys(e: KeyboardEvent) {
    const items = [...(menuEl?.querySelectorAll<HTMLElement>('[role=menuitem]') ?? [])];
    const i = items.indexOf(document.activeElement as HTMLElement);
    if (e.key === 'Escape') return void (e.preventDefault(), e.stopPropagation(), closeMenu());
    const d = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
    if (d) {
      e.preventDefault();
      items[(i + d + items.length) % items.length]?.focus();
    } else if (e.key === 'Home' || e.key === 'End') {
      e.preventDefault();
      items[e.key === 'Home' ? 0 : items.length - 1]?.focus();
    } else if (e.key === 'Tab') closeMenu(false);
  }

  // ---------- what a card's menu does ----------
  let renaming = $state<string | null>(null);
  let renameTo = $state('');
  let asking = $state<string | null>(null);
  let hist = $state<{ id: string; name: string; versions: ThemeVersion[]; now: number } | null>(null);
  let problem = $state<string | null>(null);

  async function act(kind: string, k: ThemeKept) {
    closeMenu(false);
    problem = null;
    try {
      if (kind === 'use') {
        await looks.use(k.theme.id);
      } else if (kind === 'import') {
        file?.click();
      } else if (kind === 'duplicate') {
        const made = await looks.duplicate(k.theme.id);
        if (made) app.say(WT.copiedFrom(k.theme.name));
      } else if (kind === 'rename') {
        renaming = k.theme.id;
        renameTo = k.theme.name;
        await tick();
        const input = document.querySelector<HTMLInputElement>('.lk-card .lk-rename');
        input?.focus();
        input?.select();
        input?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
      } else if (kind === 'export') {
        const name = `${k.theme.id}.lumen-theme.json`;
        if (await (await getShell()).saveFile(name, looks.exportText(k.theme.id), 'application/json')) app.say(`${name}`);
      } else if (kind === 'history') {
        const r = await looks.history(k.theme.id);
        hist = { id: k.theme.id, name: k.theme.name, versions: r.history, now: r.theme.version };
        await tick();
        document.querySelector<HTMLElement>('.lk-hist [data-v] .k, .lk-hist .lk-histx')?.focus();
      } else if (kind === 'delete') {
        asking = k.theme.id;
        await tick();
        document.querySelector<HTMLElement>('.lk-ask .k')?.focus();
      }
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    }
  }
  async function doRename(id: string) {
    if (renaming !== id) return;
    const to = renameTo.trim();
    renaming = null;
    if (!to || to === looks.find(id)?.theme.name) return;
    try {
      await looks.rename(id, to);
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    }
  }
  async function doRemove(id: string) {
    asking = null;
    try {
      await looks.remove(id);
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    }
  }
  async function restore(v: number) {
    if (!hist) return;
    const id = hist.id;
    try {
      await looks.restore(id, v);
      const r = await looks.history(id);
      hist = { ...hist, versions: r.history, now: r.theme.version };
      app.say(WT.restored(v));
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    }
  }
  const when = (t: number) => (t ? new Date(t).toLocaleString(undefined, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }) : WT.builtIn);

  // ---------- import ----------
  let file = $state<HTMLInputElement | null>(null);
  async function imported(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    (e.currentTarget as HTMLInputElement).value = '';
    if (!f) return;
    problem = null;
    try {
      const k = await looks.importText(await f.text());
      app.say(WT.importedAs(k.theme.name));
    } catch (er) {
      problem = er instanceof Error ? er.message : String(er);
    }
  }

  // A radio group: the arrows move the choice.
  function arrows(e: KeyboardEvent) {
    if (!(e.target as HTMLElement).matches('.lk-use')) return;
    const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const ids = looks.themes.map((k) => k.theme.id);
    const next = ids[(ids.indexOf(wanted) + d + ids.length) % ids.length];
    void looks.use(next);
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`.lk-card[data-id="${next}"] .lk-use`)?.focus();
  }

  // ---------- Make it yours ----------
  let yoursOpen = $state(false);
  async function toggleYours() {
    yoursOpen = !yoursOpen;
    if (!yoursOpen) return;
    await tick();
    document.querySelector<HTMLElement>('.lk-yours')?.scrollIntoView({ block: 'nearest' });
  }
  // The mini Lumen's corners follow the look's own (Phosphor's are square).
  const rx = (t: Theme, n: number) => n * Math.max(0, Math.min(1, t.shape.radius));
  const shown = $derived(looks.shown.theme);
  const yoursName = $derived(shown.by === 'person' && !looks.shown.builtin ? shown.name : WT.mine(shown.name));
  type Seg = { key: string; label: string; opts: [string, string][]; now: string; set: (t: Theme, v: string) => void };
  const segs = $derived<Seg[]>([
    // Round 18 (lane makeit): the fonts and the icon set are rows of their own in this card (themeshare/FontKeys and
    // IconTiles), so they are not segments here.
    { key: 'corners', label: WT.corners, opts: [['0', WT.cornersSquare], ['0.5', WT.cornersSoft], ['1', WT.cornersRound]], now: String(shown.shape.radius === 0 ? 0 : shown.shape.radius < 0.75 ? 0.5 : 1), set: (t, v) => (t.shape.radius = Number(v)) },
    { key: 'density', label: WT.density, opts: Object.entries(WT.densities), now: shown.density, set: (t, v) => (t.density = v as Theme['density']) },
    { key: 'rules', label: WT.rules, opts: Object.entries(WT.ruleses), now: shown.rules, set: (t, v) => (t.rules = v as Theme['rules']) },
    { key: 'material', label: WT.material, opts: Object.entries(WT.materials), now: shown.material, set: (t, v) => (t.material = v as Theme['material']) },
    { key: 'motion', label: WT.motion, opts: Object.entries(WT.motions), now: shown.motion, set: (t, v) => (t.motion = v as Theme['motion']) },
    // Round 28 (items 106, 107): the motion inside the effort capsule's fill.
    { key: 'fillMotion', label: WR28T.fillMotion, opts: Object.entries(WR28T.fillMotions), now: fillMotionOf(shown), set: (t, v) => (t.fillMotion = v as Theme['fillMotion']) },
  ]);
  async function pickSeg(s: Seg, v: string) {
    if (v === s.now) return;
    problem = null;
    try {
      await looks.tweak((t) => s.set(t, v));
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    }
  }
  function segArrows(e: KeyboardEvent, s: Seg) {
    const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const vals = s.opts.map((o) => o[0]);
    const next = vals[(vals.indexOf(s.now) + d + vals.length) % vals.length];
    void pickSeg(s, next).then(() => (e.currentTarget as HTMLElement | null)?.querySelector<HTMLElement>(`[data-v="${next}"]`)?.focus());
  }
</script>

<svelte:window onpointerdown={(e) => menuFor && !(e.target as Element).closest('.lk-pop, .lk-more') && closeMenu(false)} />

{#if looks.safe || looks.refused}
  <p class="lk-note" role="status">{looks.safe ? WT.safe[looks.safe] : looks.refused}</p>
{/if}
{#if problem}<p class="lk-note lk-bad" role="alert"><b>{WT.notSaved}</b> {problem}</p>{/if}
<div class="lk-grid" class:touch>
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="lk-list" role="radiogroup" aria-label={WL.looks} onkeydown={arrows}>
    {#each shownThemes as k (k.theme.id)}
      {@const t = k.theme}
      {@const on = wanted === t.id}
      {@const r = t.shape.radius}
      <div class="lk-card" class:on data-id={t.id}>
        <button class="lk-use k" role="radio" data-tip={t.name} aria-checked={on} tabindex={on ? 0 : -1} aria-label={t.name} aria-describedby={renaming === t.id ? undefined : `lk-by-${t.id}`} onclick={() => void looks.use(t.id)}>
          <!-- Polish 1: a mini Lumen in the look's own colours: its list with the chosen row, a thread with a reply and
               the person's message, the message box and the send key. -->
          <svg class="lk-mini" viewBox="0 0 120 70" preserveAspectRatio="none" aria-hidden="true">
            <rect width="120" height="70" fill={colour(t, 'ground-detail')} />
            <rect width="42" height="70" fill={colour(t, 'ground-list')} />
            <rect x="42" width="1" height="70" fill={colour(t, 'rule')} />
            <rect x="4" y="6" width="34" height="11" rx={rx(t, 3)} fill={colour(t, 'sel')} />
            <rect x="7" y="9.5" width="16" height="2" fill={colour(t, 'tx')} /><rect x="7" y="13" width="10" height="1.5" fill={colour(t, 'acc')} />
            <rect x="7" y="23" width="20" height="2" fill={colour(t, 'm1')} /><rect x="7" y="26.5" width="13" height="1.5" fill={colour(t, 'm2')} />
            <rect x="7" y="34" width="17" height="2" fill={colour(t, 'm1')} /><rect x="7" y="37.5" width="11" height="1.5" fill={colour(t, 'm2')} />
            <rect x="7" y="45" width="22" height="2" fill={colour(t, 'm1')} /><rect x="7" y="48.5" width="9" height="1.5" fill={colour(t, 'm2')} />
            <rect x="50" y="8" width="44" height="2.5" fill={colour(t, 'tx')} /><rect x="50" y="13" width="54" height="2" fill={colour(t, 'm1')} /><rect x="50" y="17" width="36" height="2" fill={colour(t, 'm1')} />
            <rect x="78" y="25" width="34" height="9" rx={rx(t, 4.5)} fill={colour(t, 'mine')} /><rect x="82" y="28.5" width="24" height="2" fill={colour(t, 'mine-tx')} />
            <rect x="48.5" y="49.5" width="65" height="15" rx={rx(t, 6)} fill={colour(t, 'raise')} stroke={colour(t, 'line')} />
            <rect x="53" y="55.5" width="22" height="2" fill={colour(t, 'm2')} />
            <rect x="101" y="52" width="10" height="10" rx={r === 0 ? 0 : 5} fill={colour(t, 'send')} />
          </svg>
          {#if on}<span class="lk-tick" aria-hidden="true"><Icon name="check" size={12} /></span>{/if}
        </button>
        <div class="lk-foot1">
          {#if renaming === t.id}
            <input
              class="lk-rename"
              aria-label={WT.renameTo}
              bind:value={renameTo}
              maxlength="60"
              enterkeyhint="done"
              onkeydown={(e) => {
                if (e.isComposing) return;
                if (e.key === 'Enter' || e.key === 'Escape') {
                  e.preventDefault();
                  e.stopPropagation();
                  if (e.key === 'Escape') renaming = null;
                  else void doRename(t.id);
                }
              }}
              onblur={() => void doRename(t.id)}
            />
          {:else}
            <span class="lk-txt">
              <span class="lk-name ell" style:font-family={fontStack(t.fonts.title)} class:upper={t.fonts.titleCase === 'upper'}>{t.name}</span>
              <span class="lk-by ell" class:lk-no={looks.refusedId === t.id && looks.preparing !== t.id} id="lk-by-{t.id}">{looks.preparing === t.id ? WT.gettingReady : looks.refusedId === t.id ? WT.notUsed : on ? WL.inUse : byWords(k)}</span>
            </span>
            <button class="ib k lk-more" aria-label={WT.more(t.name)} aria-haspopup="menu" aria-expanded={menuFor === t.id} onclick={(e) => (menuFor === t.id ? closeMenu() : openMenu(t.id, e))}><Icon name="ellipsis" size={15} /></button>
          {/if}
        </div>
        {#if menuFor === t.id}
          <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
          <div class="pop lk-pop" role="menu" tabindex="-1" aria-label={WT.more(t.name)} bind:this={menuEl} onkeydown={menuKeys}>
            {#if !on}<button class="k" role="menuitem" data-act="use" onclick={() => act('use', k)}><Icon name="check" size={14} />{WL.useIt}</button>{/if}
            <button class="k" role="menuitem" data-act="duplicate" onclick={() => act('duplicate', k)}><Icon name="copy" size={14} />{WL.copyAsYours}</button>
            {#if !k.builtin}<button class="k" role="menuitem" data-act="rename" onclick={() => act('rename', k)}><Icon name="pencil" size={14} />{WT.rename}</button>{/if}
            <button class="k" role="menuitem" data-act="export" onclick={() => act('export', k)}><Icon name="download" size={14} />{WT.exportFile}</button>
            {#if !k.builtin}<button class="k" role="menuitem" data-act="history" onclick={() => act('history', k)}><Icon name="rotate-ccw" size={14} />{WT.history}</button>{/if}
            {#if !k.builtin}<button class="k danger" role="menuitem" data-act="delete" onclick={() => act('delete', k)}><Icon name="x" size={14} />{WT.remove}</button>{/if}
            <span class="lk-sep" role="separator"></span>
            <button class="k" role="menuitem" data-act="import" onclick={() => act('import', k)}><Icon name="file-plus" size={14} />{WT.importFile}</button>
          </div>
        {/if}
        {#if asking === t.id}
          <div class="lk-ask" role="alertdialog" aria-label={WT.removeAsk(t.name)}>
            <p>{WT.removeAsk(t.name)}</p>
            <span><button class="btn k danger" onclick={() => doRemove(t.id)}>{WT.remove}</button><button class="btn k" onclick={() => (asking = null)}>{WT.close}</button></span>
          </div>
        {/if}
      </div>
    {/each}
  </div>
  <!-- The last card: Your own look… opens Make it yours (the drawing: "now the third card"). -->
  <div class="lk-card lk-own" class:on={yoursOpen}>
    <button class="lk-use k" aria-label={WL.ownLook} aria-expanded={yoursOpen} aria-controls="lk-yours" onclick={toggleYours}>
      <span class="lk-mini lk-plus" aria-hidden="true"><Icon name="plus" size={20} /></span>
      <span class="lk-foot1">
        <span class="lk-txt">
          <span class="lk-name ell">{WL.ownLook}</span>
          <span class="lk-by ell">{WL.ownFrom(shown.name)}</span>
        </span>
      </span>
    </button>
  </div>
</div>
<input bind:this={file} class="sr" type="file" accept=".json,application/json" tabindex="-1" aria-hidden="true" onchange={imported} />
{#if shownThemes.length < looks.themes.length}
  <button class="lnk k lk-all" onclick={() => (showAll = true)}>{WL.showAll(looks.themes.length)}</button>
{/if}
{#if !looks.local && looks.app}
  <div class="lk-foot">
    <p class="lk-sub">
      {#if looks.choice}{WT.phoneChoice} <button class="lnk k" onclick={() => void looks.follow()}>{WT.follow}</button>{:else}{WT.following(looks.find(looks.defaultId)?.theme.name ?? WT.next)}{/if}
    </p>
  </div>
{/if}

{#if hist}
  <div class="lk-hist" role="region" aria-label={WT.historyOf(hist.name)}>
    <div class="lk-histh"><b>{WT.historyOf(hist.name)}</b><button class="ib k lk-histx" aria-label={WT.close} onclick={() => (hist = null)}><Icon name="x" size={14} /></button></div>
    <ol>
      {#each hist.versions as v (v.version)}
        <li data-v={v.version}>
          <span class="lk-hv"><b>{WT.version(v.version)}</b><span class="ell">{v.note ?? ''}</span></span>
          <span class="lk-hw ell">{WT.savedBy(WT.by[v.savedBy] ?? v.savedBy, when(v.savedAt))}</span>
          {#if v.version === hist.now}<span class="lk-hnow">{WT.inUse}</span>{:else}<button class="btn k" onclick={() => restore(v.version)}>{WT.restore}</button>{/if}
        </li>
      {/each}
    </ol>
  </div>
{/if}

{#if yoursOpen}
  <div class="lk-yours" id="lk-yours" role="region" aria-label={WL.ownOpen}>
    <div class="lk-yoursh">
      <span><b>{WL.ownOpen}</b><small>{WL.ownSub(yoursName)}</small></span>
      <button class="ib k lk-histx" aria-label={WL.ownClose} onclick={() => (yoursOpen = false)}><Icon name="x" size={14} /></button>
    </div>
    <!-- Round 18 (lane makeit): Fonts, Icons, then the shape and the rest, then the look's details (About, Credits,
         Share). The parts load as it first opens. -->
    {#await makeParts() then [FontKeys, IconTiles, Details]}
      <FontKeys.default />
      <IconTiles.default />
      {#each segs as s (s.key)}
        <div class="srow lk-seg">
          <span class="sl" id="lk-s-{s.key}">{s.label}</span>
          {#if touch}<span class="accnow" aria-hidden="true">{s.opts.find((o) => o[0] === s.now)?.[1] ?? ''}</span>{/if}
          <span class="seg3" class:many={s.opts.length > 4} role="radiogroup" aria-labelledby="lk-s-{s.key}" tabindex="-1" onkeydown={(e) => segArrows(e, s)}>
            {#each s.opts as [v, label] (v)}
              <button class="k" role="radio" data-v={v} tabindex={s.now === v ? 0 : -1} class:on={s.now === v} aria-checked={s.now === v} onclick={() => pickSeg(s, v)}>{label}</button>
            {/each}
          </span>
        </div>
      {/each}
      <Details.default />
    {/await}
  </div>
{/if}
