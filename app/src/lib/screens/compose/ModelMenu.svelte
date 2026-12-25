<script lang="ts">
  import { fastModel, holdFast } from './fast';
  import DaybreakSwitch from '../../ui/DaybreakSwitch.svelte';
  import { choices, plainName, program, programs } from '../../daybreak';
  import RefreshGlyph from '../../ui/RefreshGlyph.svelte';
  // The model's menu (POLISH.md 62, 63): the agent's current models first (the newest of each family, a quiet
  // "default" beside the agent's own), then "Older models" behind one row with their count; a search field above
  // when the agent has more than eight. With `agents`, the agents come first, so one key holds the agent and its model
  // (the composer's). Round 15 (lane keys): effort left this menu for a key of its own (EffortMenu). The arrow keys
  // move through the rows (nav.ts); a choice closes it. AGENTS-A.md: a model is named with its provider where the
  // engine names one (modelLabel), and the effort offered is the chosen model's own (effortsOf; [] says none).
  // r12-settings (models-r12.ts): each model by its own name only, never `id · provider`; by maker under a quiet heading
  // inside Subscription, Paid API and Free; Free marked; a provider noted on a row only where two offer that name.
  // Round 17 (lane compose, Sam's 05): effort is back in this menu, so one key says "Claude Code · Opus 5.5 · High" and
  // one menu holds the agent, its model and the model's effort: given `onEffort`, a part of its own at the menu's foot
  // (held in view while the models scroll), "Effort for <model>" and that model's levels by name, or, where the model
  // has none (Sam's 03, 11), a quiet line saying so rather than nothing.
  // Round 18 (lane picker, Sam: "you made the effort selector worse"): the models scroll in a part of their own with
  // all the room; effort is one segmented row under them (r18-picker.css); on a phone and the Fold a sheet.
  // Round 18 (lane sheet, polish ideas 7 and 8): one heading per kind of plan, the maker a quiet word at the row's
  // right (no heading of its own), so about twice as many models are in view; effort's first segment is Auto, marked
  // when no level is chosen, and choosing it clears the level (the engine's "no effort", as before) (r18-sheet.css).
  // Round 26 (lane newthread; drawing r26-notes/6-new-thread.html, approved). Sam's 5: "nothing in the agent picker
  // should close the picker": choosing an agent, a model or an effort keeps it open; it closes on a press outside, Esc,
  // or its key again (a sheet: dragged or tapped away). With `agents` it is two columns: the agents down the left, the
  // chosen one's models on the right, effort under them. Sam's 6: a star on each model and each agent; "Favourites",
  // the left column's first tab, lists her starred models (each with its agent) and agents, and is where it opens when
  // she has any (kept with her settings: newthread/stars.svelte.ts). Sam's 7: it opens on the chosen model, in view,
  // and the model the agent says it is on is never among the older ones (newthread/model-groups.ts).
  // Round 27 (lane picker, Sam's 81 with 71, 72, 73, 77 F and 79; drawing r27-notes/12-model-picker.html, picked).
  // On a computer it is 440 by 360 and stays so, and stays where it opened while the key under it changes (79). A
  // search at its top looks through every agent's models, in Favourites through the favourites, each found model
  // with its agent's mark (71); a right-click in it opens Lumen's own small menu for its words (FindMenu, 72). The
  // agents and the models show a thin scroll bar where they are longer than their room (thin-bar.ts). A model from
  // one of several places (OpenCode's) says where on its row. Effort is the warm capsule (EffortCapsule, 77 F). A
  // thread's picker (`onCommit`) holds what is pressed and tells the thread once, when it closes (73, pick.ts), and
  // pressing an agent picks its default model and effort at once, so there is no "pick a model" (Sam's second ask).
  import { Popover } from 'bits-ui';
  import type { Snippet } from 'svelte';
  import { tick, untrack } from 'svelte';
  import type { Agent, Model } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import { offeredOn, refreshModels } from '../../state/machine-agents.svelte';
  import AgentPic from '../../ui/AgentPic.svelte';
  import BotLabel from '../../ui/BotLabel.svelte';
  import Icon from '../../ui/Icon.svelte';
  import LeftWord from '../LeftWord.svelte';
  import { effects } from '../../effects.svelte';
  import { byKey } from '../../ui/input';
  import { W } from '../../words';
  import { WC } from '../../words-compose';
  import { menuKeys } from './nav';
  import { PAID_WORDS, byPaid } from './paid';
  import { isFree, matches, modelName, organise, providerOf, repeated } from '../../models-r12';
  import { WM12 } from './words-models-r12';
  import './models-r12.css';
  import { effortLevels } from './effort-key';
  import { WK } from './words-keys';
  import './r17-compose.css';
  import './r18-picker.css';
  import './r18-sheet.css';
  import { WSH } from './words-sheet';
  import { sheet as sheetAction } from '../../phone/gesture';
  import { currentAndOlder, manyProviders } from '../../newthread/model-groups';
  import { setStars, starsOf } from '../../newthread/stars.svelte';
  import { agentStarred, anyStars, modelStarred, toggleAgent, toggleModel } from '../../newthread/stars';
  import { WNT } from '../../words-r26-newthread';
  import '../../newthread/picker-r26.css';
  import EffortCapsule from './EffortCapsule.svelte';
  import FindMenu from './FindMenu.svelte';
  import { thinBar } from './thin-bar';
  import { pressAgent, pressModel, samePick, searchAll, searchFav, sourceOf, type Held, type Hit } from './pick';
  import { WPK } from '../../words-r27-picker';
  import './r27-picker.css';

  let {
    agentId,
    model,
    agents = false,
    machineId,
    locked = '',
    label,
    tip,
    cls,
    align = 'end',
    side = 'top',
    button,
    onAgent,
    onWhy,
    onModel,
    effort,
    onEffort,
    onCommit,
    fastModels,
    onFast,
  }: {
    agentId: string | undefined;
    model?: string;
    /** List the agents first (the composer's one key). */
    agents?: boolean;
    /** Round 22: the computer the thread runs on; only its agents are offered, with their models there. */
    machineId?: string;
    /** Why the agent cannot change now (it is working); its rows are then off, and it is said under "Agents". */
    locked?: string;
    label: string;
    tip?: string;
    cls: string;
    align?: 'start' | 'end';
    side?: 'top' | 'bottom' | 'right';
    /** The key's words; given the choice the picker holds while it is open (a thread's), else null. */
    button: Snippet<[Held | null]>;
    onAgent?: (id: string) => void;
    /** Round 26: an agent that can't run now, chosen to see why (New thread's sign-in); the menu gives way to it. */
    onWhy?: (id: string) => void;
    onModel: (id: string) => void;
    /** The thread's effort; with `onEffort` the menu has its effort part. */
    effort?: string;
    onEffort?: (e: string) => void;
    /** Round 27 (73): a thread's picker holds what is pressed in it and gives it here once, when it closes, where it
     *  differs from what the thread had (onAgent, onModel and onEffort are then not called). */
    fastModels?: string[];
    onFast?: (id: string, on: boolean) => void;
    onCommit?: (h: Held) => void;
  } = $props();
  const app = useApp();
  let open = $state(false);
  let q = $state('');
  let older = $state(false);
  /** Round 26: Favourites is the tab in view (else the chosen agent's models). */
  let fav = $state(false);
  let root: HTMLElement | null = $state(null);
  let scrim: HTMLElement | null = $state(null);
  let trig: HTMLElement | null = $state(null);
  let findEl: HTMLInputElement | null = $state(null);
  /** Round 27 (73): what a thread's picker holds while it is open, and what the thread had when it opened. */
  let held = $state<Held | null>(null);
  let start = $state<Held | null>(null);
  // What the picker shows as chosen: what it holds, else the thread's (or New thread's) own.
  const curId = $derived(held ? held.agentId : agentId);
  const curModel = $derived(held ? held.model : model);
  const curEffort = $derived(held ? held.effort : effort);
  // Round 22: the agents the chosen computer has (another computer's as it answered), never one it lacks.
  const here = $derived(offeredOn(app, machineId, agentId));
  const sourceAgent = (id?: string) => here.find(a => a.id === id) ?? app.agent(id);
  const agent = $derived(sourceAgent(curId));
  const mode = $derived(program(curModel ?? agent?.defaultModel));
  const daybreak = $derived(programs(agent).length > 0);
  const models = $derived(choices(agent, daybreak ? mode : undefined));
  const groups = $derived(mode ? { current: models, older: [] } : currentAndOlder(models, agent?.defaultModel));
  const many = $derived((agent?.models.length ?? 0) > 8);
  const found = $derived.by(() => {
    const t = q.trim().toLowerCase();
    return t ? models.filter((m) => matches(m, t)) : null;
  });
  // r11-more: under Subscription, Paid API and Free where the agent's models fall in more than one (OpenCode's), the
  // found ones too; then no "Older models" row: every model is in its group.
  const sections = $derived(organise(agent, models, found ?? (older ? groups.older : groups.current)));
  const paid = $derived(byPaid(agent, models) ? organise(agent, models, found ?? models) : null);
  const twice = $derived(repeated(models));
  // Round 26 (Sam's 44): an agent whose models come from several providers says each one's on its row.
  const provs = $derived(manyProviders(models));
  const levels = $derived(effortLevels(agent, curModel));
  // Round 18 (lane sheet): the row marked is the model in use, the agent's own default while the thread names none.
  const inUse = $derived(curModel ?? agent?.defaultModel);
  // Round 18: a sheet from the bottom wherever the app is laid out for a finger (a phone, the Fold).
  const sheet = $derived(app.layout !== 'computer');
  /** Round 29 (Sam's 135): inside Settings' pop-up (a modal dialog) the picker opens in Settings' own layer, not over
   *  it on the page's body, so nothing of the dialog's (its layer, its focus trap, the webview's handling of a modal)
   *  stands between it and the pointer; the message box's picker opens on the body as before. A sheet stays there. */
  const layer = $derived(sheet ? undefined : ((trig as HTMLElement | null)?.closest<HTMLElement>('.sdlg') ?? undefined));
  // Settings' box is also where it must fit (`collisionBoundary`): in a short window it takes the room the box has and
  // its models scroll, rather than being cut at the box's edge.
  /** Inside Settings, its keys stay in the picker (Settings takes "/" for its own search); Esc still closes it. */
  const keep = (e: KeyboardEvent) => layer && e.key !== 'Escape' && e.stopPropagation();
  const fastOffer = $derived(onFast && !app.guest ? fastModel(agent, curModel) : undefined);
  const fastOn = $derived(held?.fast ?? (!!fastOffer && curId === agentId && !!fastModels?.includes(fastOffer.id)));
  function toggleFast() {
    if (!fastOffer) return;
    if (held) held = { ...held, fast: !fastOn };
    else onFast?.(fastOffer.id, !fastOn);
  }
  $effect(() => {
    if (!sheet || !trig || !fastOffer || open) return;
    return holdFast(trig, () => {
      if (!open && fastOffer) onFast?.(fastOffer.id, !fastOn);
    });
  });
  const chosenEffort = $derived(curEffort && levels.includes(curEffort) ? curEffort : undefined);
  const whose = $derived(app.modelName(curId ?? '', curModel ?? agent?.defaultModel, agent) ?? agent?.name ?? '');
  const effortLabel = $derived(onEffort && levels.length ? (chosenEffort ? WPK.level(chosenEffort) : WSH.auto) : '');
  // Scroll the agent list alone. Recheck on rotation, without taking focus
  // from search or interrupting a swipe through the other agents.
  $effect(() => {
    if (!open || !agents || !root) return;
    void curId; void fav; void sheet; void here.length;
    const strip = root.querySelector<HTMLElement>('.mtabs');
    if (!strip) return;
    const reveal = () => {
      const tab = strip.querySelector<HTMLElement>('[aria-selected=true]');
      if (!tab) return;
      const bounds = strip.getBoundingClientRect(), item = tab.getBoundingClientRect();
      if (sheet) strip.scrollLeft += Math.min(0, item.left - bounds.left) || Math.max(0, item.right - bounds.right);
      else strip.scrollTop += Math.min(0, item.top - bounds.top) || Math.max(0, item.bottom - bounds.bottom);
    };
    reveal();
    if (typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(reveal);
    ro.observe(strip);
    return () => ro.disconnect();
  });
  // Round 26: her stars, and those this computer has (a model of an agent it has, an agent it has).
  const stars = $derived(starsOf(app));
  // Preserve the order and membership of the open list while the stars themselves update.
  let wasOpen = $state(false);
  let pinned = $state.raw<typeof stars | undefined>();
  const order = $derived(open && wasOpen ? pinned : stars);
  const available = $derived(new Map(here.map((a) => [a.id, a])));
  const favModels = $derived(
    (order?.models ?? []).flatMap((f) => {
      const a = available.get(f.agent);
      const m = a?.models.find((x) => x.id === f.model);
      return a && m ? [{ a, m }] : [];
    }),
  );
  const favAgents = $derived((order?.agents ?? []).flatMap((id) => available.get(id) ?? []));
  const showFav = $derived(agents && anyStars(order));
  /** Why an agent can't be chosen now; '' when it can (the chosen one always can). */
  const whyOff = (a: Agent) => (a.id === agentId || a.id === curId ? '' : locked || (a.checking ? WM12.checking : a.problem ? W.agentProblem(a.problem) : ''));
  // Round 27 (71): the search at the top. In Favourites it looks through the favourites; elsewhere, where the agents
  // are listed, through every agent's models (each found one with its agent's mark); a side thread's, its agent's.
  const term = $derived(q.trim());
  const favHits = $derived(fav && term ? searchFav(favModels, favAgents, term) : null);
  const hits = $derived(!fav && agents && term && !mode ? searchAll(here, term).filter(h => !program(h.m.id)) : null);
  const hasFind = $derived(agents || many);
  /** Round 27 (72): Lumen's own menu for the search's words, where it is open inside the picker. */
  let cm = $state<{ x: number; y: number; key: boolean } | null>(null);
  let byFinger = false;
  /** Round 27 (79): where the picker opened, kept while it is open, so a key that grows or shrinks under it (another
   *  agent's name) never moves it; read again if the window changes size. */
  let anchor = $state<{ getBoundingClientRect: () => DOMRect } | null>(null);
  const pin = () => {
    const r = trig?.getBoundingClientRect();
    anchor = r ? { getBoundingClientRect: () => r } : null;
  };
  let refreshing = $state(false);
  let lookup = 0;
  function checkModels(force = false) {
    const id = curId;
    const token = ++lookup;
    if (!id || agent?.bot) {
      refreshing = false;
      return;
    }
    refreshing = true;
    void refreshModels(app, machineId, id, force).then((ok) => {
      if (lookup !== token) return;
      refreshing = false;
      if (!ok && force && open) app.say(WM12.refreshFailed);
    });
  }
  $effect(() => {
    if (!open || !curId) return;
    // The response changes the model list. Only the selected provider and
    // machine should trigger a new read, never the returned catalogue.
    void machineId;
    untrack(() => checkModels());
  });

  $effect(() => {
    // Each opening starts on Favourites where she has some here, else where the chosen model is: among the older ones
    // only when it is one of them. Only on opening: a choice made inside it moves nothing.
    const o = open;
    untrack(() => {
      if (o && !wasOpen) {
        pinned = stars;
        q = '';
        cm = null;
        older = !!model && groups.older.some((m) => m.id === model);
        fav = !mode && agents && favModels.length + favAgents.length > 0;
        if (!sheet) pin();
        // Round 27 (73): a thread's picker holds its choices until it closes.
        start = onCommit && agentId ? { agentId, ...(model ? { model } : {}), ...(effort ? { effort } : {}) } : null;
        held = start ? { ...start } : null;
      } else if (!o && wasOpen) {
        // Closed: whether a model was chosen or the picker just left, the thread is told once, where it changed.
        const h = held;
        const s0 = start;
        held = null;
        start = null;
        cm = null;
        if (h && s0 && onCommit && (h.fast !== undefined || !samePick(h, s0, sourceAgent(h.agentId)))) onCommit(h);
      }
      wasOpen = o;
    });
  });
  // R27 gate (r17compose 1): while nothing has been pressed in it, an open picker follows the thread when the thread
  // changes from elsewhere (another device, the engine), so what it shows and what it would keep are the thread's.
  $effect(() => {
    const now = { agentId, model, effort };
    untrack(() => {
      if (!open || !held || !start || !now.agentId) return;
      if (held.fast !== undefined || !samePick(held, start, sourceAgent(held.agentId))) return;
      start = { agentId: now.agentId, ...(now.model ? { model: now.model } : {}), ...(now.effort ? { effort: now.effort } : {}) };
      held = { ...start };
    });
  });
  $effect(() => {
    if (!open || sheet) return;
    addEventListener('resize', pin);
    return () => removeEventListener('resize', pin);
  });
  /** The keyboard on the chosen row of what is in view (else its first), scrolled into view. */
  async function focusIn() {
    await tick();
    const rows = [...(root?.querySelectorAll<HTMLElement>('[data-mscroll] [data-mi][role=radio]') ?? [])];
    const r = rows.find((x) => x.getAttribute('aria-checked') === 'true') ?? rows[0] ?? root?.querySelector<HTMLElement>('[data-mi]');
    if (!r) return;
    r.scrollIntoView({ block: 'nearest' });
    r.focus({ preventScroll: true });
  }
  // Sam: "it shouldn't close when you select a provider, that's just the first part of selecting a model": choosing
  // an agent keeps the menu open on that agent's models, with the one in use (or the first) focused.
  async function chooseAgent(id: string) {
    onAgent?.(id);
    // The thread takes the agent a moment later (its shell event); wait for its models before moving focus.
    for (let i = 0; i < 20 && agentId !== id; i++) await new Promise((r) => setTimeout(r, 25));
    await focusIn();
  }
  function pickAgent(a: Agent) {
    const why = whyOff(a);
    if (why) {
      if (onWhy && !locked && a.problem && a.problem !== 'not-here') {
        open = false;
        onWhy(a.id);
      }
      return;
    }
    fav = false;
    // Round 27 (73 and Sam's second ask): held, an agent pressed is its default model and effort, and nothing else
    // happens until the picker closes.
    if (held) {
      if (a.id !== held.agentId) held = pressAgent(app, a.id, start ?? undefined, a);
      return void focusIn();
    }
    if (a.id !== agentId && onAgent) void chooseAgent(a.id);
    else void focusIn();
  }
  /** A model of the agent in view. */
  function pickModel(id: string) {
    if (held) held = pressModel(agent, held, id);
    else onModel(id);
  }
  /** An effort ('' is Auto). */
  function pickEffort(e: string) {
    if (!held) return onEffort?.(e);
    const { effort: _, ...rest } = held;
    held = e ? { ...rest, effort: e } : rest;
  }
  /** A starred model, or one the search found: its agent first where it is another, then the model. */
  async function pickFav(a: Agent, m: Model) {
    if (whyOff(a)) return;
    if (held) {
      const h = a.id === held.agentId ? held : pressAgent(app, a.id, start ?? undefined, a);
      held = pressModel(a, h, m.id);
      return;
    }
    if (a.id !== agentId) {
      onAgent?.(a.id);
      for (let i = 0; i < 20 && agentId !== a.id; i++) await new Promise((r) => setTimeout(r, 25));
      if (agentId !== a.id) return;
    }
    onModel(m.id);
  }
  function showFavs() {
    fav = true;
    void focusIn();
  }
  // The effort and Fast controls can appear after a favourite is picked.
  // Reveal the choice in the resized list without moving focus or the page.
  $effect(() => {
    if (!open || !fav || !root) return;
    const list = root.querySelector<HTMLElement>('.mscroll');
    if (!list) return;
    const observer = new ResizeObserver(() => {
      const choice = list.querySelector<HTMLElement>('[role=radio][aria-checked=true]');
      if (!choice) return;
      const bounds = list.getBoundingClientRect(), row = choice.getBoundingClientRect();
      list.scrollTop += Math.min(0, row.top - bounds.top) || Math.max(0, row.bottom - bounds.bottom);
    });
    observer.observe(list);
    return () => observer.disconnect();
  });
  // Animate only a deliberate press, never a restored favourite or a recycled search result.
  function pressStar(button: HTMLButtonElement, on: boolean, toggle: () => void) {
    toggle();
    const icon = button.querySelector('svg');
    if (!icon?.animate || !effects.moves) return;
    for (const a of icon.getAnimations()) if (a.id === 'favourite') a.cancel();
    const pop = effects.now === 'full' ? 1.55 : 1.32;
    icon.animate(on ? [
      { transform: 'scale(1)' }, { transform: 'scale(.73)' }, { transform: 'scale(1)' },
    ] : [
      { transform: 'scale(1)' }, { transform: 'scale(.8) rotate(-12deg)', offset: .16 },
      { transform: 'scale(' + pop + ') rotate(12deg)', offset: .46 },
      { transform: 'scale(.94) rotate(-3deg)', offset: .78 }, { transform: 'scale(1)' },
    ], { id: 'favourite', duration: on ? 170 : 360, easing: 'ease-out' });
  }

  const starModel = (a: string, m: string) => void setStars(app, toggleModel(stars, a, m));
  const starAgent = (a: string) => void setStars(app, toggleAgent(stars, a));
  async function showOlder(on: boolean) {
    older = on;
    await tick();
    (root?.querySelector<HTMLElement>(on ? '[data-back]' : '[data-older]') ?? root?.querySelector<HTMLElement>('[data-mi]'))?.focus();
  }
  // Round 26: the arrows between the two columns (← to the agents, → to the models), up and down the agents, → from a
  // model to its star and ← back; a letter typed on a row goes to the search field.
  function keys(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    if (root && !e.altKey && !e.ctrlKey && !e.metaKey) {
      if (t.matches('[data-ti]') && (['ArrowDown', 'ArrowUp', 'Home', 'End', 'ArrowRight'].includes(e.key) || (sheet && e.key === 'ArrowLeft'))) {
        e.preventDefault();
        if (e.key === (sheet ? 'ArrowDown' : 'ArrowRight')) return void focusIn();
        const tabs = [...root.querySelectorAll<HTMLElement>('[data-ti]')];
        const i = tabs.indexOf(t);
        const n = e.key === 'Home' ? 0 : e.key === 'End' ? tabs.length - 1 : (i + (['ArrowDown', 'ArrowRight'].includes(e.key) ? 1 : -1) + tabs.length) % tabs.length;
        return void tabs[n]?.focus();
      }
      if (e.key === 'ArrowRight' && t.matches('.mrow > [data-mi]')) {
        e.preventDefault();
        return void t.parentElement?.querySelector<HTMLElement>('.mstar')?.focus();
      }
      if (e.key === 'ArrowLeft' && t.matches('.mrow > .mstar')) {
        e.preventDefault();
        return void t.parentElement?.querySelector<HTMLElement>('[data-mi]')?.focus();
      }
      if (e.key === 'ArrowLeft' && agents && !t.closest('[data-seg]') && !t.matches('input') && t.closest('.mright')) {
        e.preventDefault();
        return void root.querySelector<HTMLElement>('[data-ti][aria-selected=true]')?.focus();
      }
      const find = root.querySelector<HTMLInputElement>('.mfind input');
      if (find && e.key.length === 1 && /\S/.test(e.key) && !t.matches('input') && !t.closest('.mcm')) find.focus();
    }
    menuKeys(e, root);
  }
  /** Round 27 (72): a right-click in the search (or its Menu key) opens Lumen's own menu for its words, inside the
   *  picker; a finger's hold on a phone keeps the phone's own. */
  function findMenu(e: MouseEvent | KeyboardEvent) {
    e.preventDefault();
    e.stopPropagation();
    if (!root || !findEl) return;
    const r = root.getBoundingClientRect();
    const key = e instanceof KeyboardEvent;
    const f = findEl.getBoundingClientRect();
    const x = key ? f.left + 24 : (e as MouseEvent).clientX;
    const y = key ? f.bottom : (e as MouseEvent).clientY;
    cm = { x: Math.max(4, Math.min(x - r.left, r.width - 176)), y: Math.max(4, Math.min(y - r.top, r.height - 140)), key };
  }
  function findKeys(e: KeyboardEvent) {
    if (e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10')) findMenu(e);
  }
  // Round 26: a sheet stays up until she drags it down or taps its scrim (phone/gesture.ts, as the phone's sheets).
  $effect(() => {
    if (!open || !sheet || !root) return;
    const a = sheetAction(root, { onClose: () => (open = false), scrim: () => scrim });
    return () => a.destroy?.();
  });
</script>


{#snippet star(on: boolean, label: string, fn: () => void)}
  <button class="mstar k" class:on aria-pressed={on} aria-label={label} data-tip={label} tabindex="-1" onclick={(e) => { e.stopPropagation(); pressStar(e.currentTarget, on, fn); }}><Icon name="star" size={14} /></button>
{/snippet}

<!-- Round 27: where a model comes from (OpenCode's OpenRouter, Anthropic…), a small tag on its row; with `a`, the
     agent's mark and name first (a favourite or a found model). -->
{#snippet source(where: string, a?: Agent)}
  <span class="mprov msrc" aria-label={a ? undefined : WPK.from(where)}>{#if a}<AgentPic agentId={a.id} size={fav ? 13 : 11} />{/if}<span class="ell">{[a?.name, where].filter(Boolean).join(' · ')}</span></span>
{/snippet}

{#snippet row(m: Model, underFree: boolean, maker?: string)}
  {@const starred = !!agent && modelStarred(stars, agent.id, m.id)}
  {@const where = (twice.has(modelName(m).toLowerCase()) || provs) && providerOf(m) ? providerOf(m) : ''}
  <div class="mrow" class:starred>
    <button class="pi k" data-mi role="radio" aria-checked={m.id === inUse} onclick={() => pickModel(m.id)}>
      <span class="ell bidi">{plainName(modelName(m))}</span>
      {#if where}{@render source(where)}{/if}
      <span class="sp"></span>
      {#if isFree(m) && !underFree && !/\bfree\b/i.test(modelName(m))}<span class="mfree">{WM12.free}</span>{/if}
      {#if (maker && !provs) || m.id === agent?.defaultModel}<span class="mq mmk">{WSH.makerWord(provs ? undefined : maker, m.id === agent?.defaultModel && WC.isDefault)}</span>{/if}
      {#if m.id === inUse}<Icon name="check" size={14} class="tick" />{/if}
    </button>
    {#if agent}{@render star(starred, starred ? WNT.unstarModel(modelName(m)) : WNT.starModel(modelName(m)), () => starModel(agent.id, m.id))}{/if}
  </div>
{/snippet}

<!-- A model with its agent: a favourite, or one the search found among every agent's. -->
{#snippet hit(h: Hit)}
  {@const why = whyOff(h.a)}
  {@const on = h.a.id === curId && h.m.id === inUse}
  {@const starred = modelStarred(stars, h.a.id, h.m.id)}
  <div class="mrow" class:starred class:fav-model={fav}>
    <button class="pi k" data-mi role="radio" aria-checked={on} aria-disabled={!!why} data-tip={why || undefined} onclick={() => pickFav(h.a, h.m)}>
      <span class="ell bidi">{modelName(h.m)}</span>
      {@render source(sourceOf(h.a, h.m), h.a)}
      {#if !fav}<span class="sp"></span>{/if}
      {#if on}<Icon name="check" size={14} class="tick" />{/if}
    </button>
    {@render star(starred, starred ? WNT.unstarModel(modelName(h.m)) : WNT.starModel(modelName(h.m)), () => starModel(h.a.id, h.m.id))}
  </div>
{/snippet}

<!-- A section's models as one list, still in the makers' order where they come from more than one, each row with its
     maker as a quiet word at its right (round 18, lane sheet: the makers' headings gave most models a heading of
     their own). -->
{#snippet makers(gs: import('../../models-r12').MakerGroup[], over: string, underFree: boolean)}
  <div role="radiogroup" aria-labelledby={over || undefined} aria-label={!over ? (older ? WC.olderModels : WC.models(agent?.name ?? '')) : undefined}>
    {#each gs as g (g.maker ?? '')}
      {#each g.models as m (m.id)}{@render row(m, underFree, g.maker)}{/each}
    {/each}
  </div>
{/snippet}

<!-- Round 26: Favourites: her starred models, each with its agent, then her starred agents (one opens its models).
     Round 27 (71): with words in the search, the favourites they find. -->
{#snippet favourites()}
  {@const ms = favHits?.models ?? favModels}
  {@const fas = favHits?.agents ?? favAgents}
  <div class="pgh" id="mm-fav">{favHits ? WPK.favFound(ms.length + fas.length) : WNT.favouritesOf}</div>
  {#if ms.length || fas.length}
    <div role="radiogroup" aria-labelledby="mm-fav">
      {#each ms as f (f.a.id + '\u0000' + f.m.id)}{@render hit(f)}{/each}
      {#each fas as a (a.id)}
        {@const why = whyOff(a)}
        <div class="mrow starred">
          <button class="pi k" data-mi role="radio" aria-checked={false} aria-disabled={!!why} data-tip={why || undefined} onclick={() => pickAgent(a)}>
            <AgentPic agentId={a.id} size={15} /><span class="ell">{a.name}</span>{#if a.bot}<BotLabel />{/if}
            <span class="sp"></span>
            {#if why}<span class="mq">{why}</span>{:else}<span class="mq">{WNT.favAgent}</span>{/if}
            <Icon name="chevron-right" size={14} />
          </button>
          {@render star(agentStarred(stars,a.id), agentStarred(stars,a.id) ? WNT.unstarAgent(a.name) : WNT.starAgent(a.name), () => starAgent(a.id))}
        </div>
      {/each}
    </div>
  {:else if !favHits}
    <p class="mnone">{WNT.noneHere}</p>
  {/if}
{/snippet}

<!-- Round 27 (71): what the search found among every agent's models, each with its agent. -->
{#snippet found_()}
  <div class="pgh" id="mm-found">{WPK.found(hits?.length ?? 0)}</div>
  {#if hits?.length}
    <div role="radiogroup" aria-labelledby="mm-found">
      {#each hits as h (h.a.id + '\u0000' + h.m.id)}{@render hit(h)}{/each}
    </div>
  {/if}
{/snippet}

<!-- The chosen agent's models: its name, what is left of its limit and its star over them (with the agents beside). -->
{#snippet modelHeader()}
  {#if (agents || daybreak) && agent}
    <div class="mhd" class:hasDaybreak={daybreak}>
      <div class="pgh ell" id="mm-models">{WC.models(agent.name)}</div>
      <span class="sp"></span>
      {#if agents && !agent.problem}<LeftWord agentId={agent.id} {machineId} />{/if}
      {#if agents}{@render star(agentStarred(stars, agent.id), agentStarred(stars, agent.id) ? WNT.unstarAgent(agent.name) : WNT.starAgent(agent.name), () => starAgent(agent.id))}{/if}
      {#if daybreak}<DaybreakSwitch {agent} model={curModel ?? agent.defaultModel} pick={(id) => { older = false; q = ''; pickModel(id); }} />{/if}
    </div>
  {/if}
{/snippet}

{#snippet models_()}
  {#if !daybreak}{@render modelHeader()}{/if}
  {#if models.length}
    {#if paid}
      {#each paid as sec (sec.paid)}
        <div class="pgh mpaid" id="mm-paid-{sec.paid}">{PAID_WORDS[sec.paid ?? 'api']}</div>
        {@render makers(sec.groups, `mm-paid-${sec.paid}`, sec.paid === 'free')}
      {:else}
        <p class="mnone">{WC.noneFound}</p>
      {/each}
    {:else if older && !found}
      <button class="pi k mback" data-mi data-back onclick={() => showOlder(false)} aria-label={WC.back}><Icon name="chevron-left" size={14} />{WC.olderModels}</button>
    {:else if !agents && !daybreak}
      <div class="pgh" id="mm-models">{WC.models(agent?.name ?? '')}</div>
    {/if}
    {#if !paid}
      {#each sections as sec, i (i)}
        {@render makers(sec.groups, '', false)}
      {:else}
        <p class="mnone">{WC.noneFound}</p>
      {/each}
      {#if !found && !older && groups.older.length}
        <div class="sepr"></div>
        <button class="pi k" data-mi data-older aria-label={WC.olderN(groups.older.length)} onclick={() => showOlder(true)}>{WC.olderModels}<span class="sp"></span><span class="mq num">{groups.older.length}</span><Icon name="chevron-right" size={14} /></button>
      {/if}
    {/if}
  {:else if agents && agent}
    <p class="mnone">{WNT.ownModel(agent.name)}</p>
  {/if}
{/snippet}

<!-- Round 27 (71): the search, at the picker's top over both columns (a side thread's: over its one agent's models). -->
{#snippet find()}
  <label class="mfind r27">
    <Icon name="search" size={14} />
    <input
      bind:this={findEl}
      bind:value={q}
      type="search"
      placeholder={fav ? WPK.searchFav : mode ? WC.findModel : agents ? WPK.searchAll : WC.findModel}
      aria-label={fav ? WPK.searchFav : mode ? WC.findModel : agents ? WPK.searchAll : WC.findModel}
      spellcheck="false"
      autocomplete="off"
      data-mi
      onpointerdown={(e) => (byFinger = e.pointerType === 'touch')}
      oncontextmenu={(e) => (byFinger ? e.stopPropagation() : findMenu(e))}
      onkeydown={findKeys}
    />
    {#if curId && !agent?.bot}
      <button class="mclr k" type="button" aria-label={WM12.refresh} data-tip={WM12.refresh} aria-busy={refreshing} disabled={refreshing} onclick={() => checkModels(true)}><RefreshGlyph busy={refreshing} /></button>
    {/if}
    {#if q}<button class="mclr k" type="button" aria-label={WPK.clear} data-tip={WPK.clear} onclick={() => ((q = ''), findEl?.focus())}><Icon name="x" size={11} /></button>{/if}
  </label>
{/snippet}

<!-- Round 18 (lane picker, Sam: "on mobile it doesn't even let you see more than 3 models because of the effort
     selector"): the agents and models scroll in a part of their own and get the room; effort is at the foot, always
     in view; on a phone or the Fold the menu is a sheet from the bottom taking most of the height. -->
{#snippet right()}
  <!-- Keep program controls above the scrolling list, without a second opaque surface. -->
  {#if daybreak && !fav && !hits}{@render modelHeader()}{/if}
  <div class="mscroll" class:favourites={fav} data-mscroll use:thinBar>
    {#if fav}{@render favourites()}{:else if hits}{@render found_()}{:else}{@render models_()}{/if}
  </div>
  <!-- Round 18 (lane effort, Sam's 06): where the model has no levels there is no effort part at all, and no line saying so.
       Round 27 (77 F): the warm capsule. -->
  {#if whose && (sheet || effortLabel)}
    <div class="model39" aria-live="polite" aria-atomic="true">
      <span class="ell">{plainName(whose)}</span>{#if effortLabel}<span>· {effortLabel}</span>{/if}
    </div>
  {/if}
  {#if onEffort && agent && levels.length}
    <EffortCapsule {levels} effort={chosenEffort} whose={plainName(whose)} onEffort={pickEffort} />
  {/if}
  {#if fastOffer}
    <button type="button" class="fast-mode k" role="switch" aria-checked={fastOn} onclick={toggleFast}>
      <Icon name="zap" size={17} />
      <span>Fast mode<small>May cost more or use limits faster.</small></span>
      <i aria-hidden="true"></i>
    </button>
  {/if}
{/snippet}

<!-- Round 26: with the agents, two columns: the agents (Favourites first where she has any) and what the chosen one
     has. Round 9 (p16): while one works, why the others are off, first in the agents' column in the app's own words. -->
{#snippet body()}
  {#if hasFind}{@render find()}{/if}
  {#if agents}
    {#if locked && sheet}<p class="mlock" id="mm-lock"><Icon name="loader-circle" size={14} />{locked}</p>{/if}
    <div class="mcols">
      <div class="mleft">
      {#if locked && !sheet}<p class="mlock" id="mm-lock"><Icon name="loader-circle" size={14} />{locked}</p>{/if}
      <div class="mtabs" role="tablist" aria-orientation={sheet ? 'horizontal' : 'vertical'} aria-label={WC.agents} aria-describedby={locked ? 'mm-lock' : undefined} use:thinBar>
        {#if showFav}
          <button class="mtab k mtfav" data-ti role="tab" aria-selected={fav} onclick={showFavs}><Icon name="star" size={15} class="mtfi" /><span class="ell">{WNT.favourites}</span></button>
        {/if}
        {#each here as a (a.id)}
          {@const why = whyOff(a)}
          <button class="mtab k" class:chosen={a.id === curId} data-ti role="tab" aria-selected={!fav && a.id === curId} aria-disabled={!!why} data-tip={why || undefined} aria-label={why ? `${a.name}: ${why}` : undefined} onclick={() => pickAgent(a)}>
            <AgentPic agentId={a.id} size={15} /><span class="ell">{a.name}</span>{#if a.bot}<BotLabel />{/if}
            {#if agentStarred(stars, a.id)}<Icon name="star" size={11} class="mts" />{/if}
            <!-- What its row said beside its name, for a screen reader and its tip (as round 18's grid of agents). -->
            {#if why}<span class="mq">{why}</span>{:else if !a.checking}<LeftWord agentId={a.id} {machineId} />{/if}
          </button>
        {/each}
      </div>
      </div>
      <div class="mright">{@render right()}</div>
    </div>
  {:else}
    {@render right()}
  {/if}
  {#if cm && findEl}<FindMenu keyboard={!sheet} input={findEl} x={cm.x} y={cm.y} byKey={cm.key} mac={app.os === 'mac'} onClose={() => (cm = null)} />{/if}
{/snippet}

<Popover.Root bind:open>
  <Popover.Trigger bind:ref={trig} class={`${cls}${held && start && !samePick(held, start, sourceAgent(held.agentId)) ? ' mheld' : ''}`} aria-label={label} aria-haspopup="dialog" data-tip={open ? undefined : tip}>
    {@render button(held && start && !samePick(held, start, sourceAgent(held.agentId)) ? held : null)}
  </Popover.Trigger>
  <Popover.Portal to={layer}>
    {#if sheet}
      <Popover.Overlay class="mscrim" bind:ref={scrim} />
      <Popover.ContentStatic
        class={`pop mmenu r18 msheet r26 r27${agents ? ' cols' : ''}${byKey() ? ' still' : ''}`}
        aria-label={label}
        bind:ref={root}
        onOpenAutoFocus={(e) => {
          e.preventDefault();
          void focusIn();
        }}
        onEscapeKeydown={(e) => cm && (e.preventDefault(), (cm = null), findEl?.focus())}
        onkeydown={keys}
      >
        <header class="pick39">
          <button class="btn quiet k" aria-label="Back" onclick={() => { held = null; open = false; }}><Icon name="chevron-left" size={20}/></button>
          <strong class="ell">Choose a model</strong>
          <button class="btn out k" onclick={() => (open = false)}>Done</button>
        </header>
        {@render body()}
      </Popover.ContentStatic>
    {:else}
      <Popover.Content
        class={`pop mmenu r18 r26 r27${agents ? ' cols' : ''}${byKey() ? ' still' : ''}`}
        {side}
        {align}
        sideOffset={6}
        collisionPadding={8}
        collisionBoundary={layer}
        customAnchor={anchor}
        aria-label={label}
        bind:ref={root}
        onOpenAutoFocus={(e) => {
          e.preventDefault();
          void focusIn();
        }}
        onEscapeKeydown={(e) => cm && (e.preventDefault(), (cm = null), findEl?.focus())}
        onkeydown={(e) => (keys(e), keep(e))}
      >
        {@render body()}
      </Popover.Content>
    {/if}
  </Popover.Portal>
</Popover.Root>

<style>
  .fast-mode { width:100%; display:flex; align-items:center; text-align:start; gap:9px; flex:none; padding:7px 10px; border-top:1px solid var(--rule); font-size:13px; font-weight:600; }
  .fast-mode small { display:block; color:var(--m2); font-weight:400; font-size:12px; }
  .fast-mode i { margin-inline-start:auto; flex:none; width:32px; height:20px; border-radius:var(--radius-pill); padding:3px; background:var(--color-ctl); }
  .fast-mode i::after { content:''; display:block; width:14px; height:14px; background:var(--color-knob); border-radius:var(--radius-pill); }
  .fast-mode[aria-checked=true] i { background:var(--color-acc); }
  .fast-mode[aria-checked=true] i::after { margin-inline-start:auto; background:var(--color-knob-on); }
  :global(.msheet) .fast-mode { min-height:58px; font-size:15px; }
  :global(.msheet) .fast-mode i { width:44px; height:26px; }
  :global(.msheet) .fast-mode i::after { width:20px; height:20px; }
  .hasDaybreak { display:flex; align-items:center; flex:none; margin-bottom:4px; gap:4px }
  @media(max-width:370px) {
    .hasDaybreak :global(.nleft) { display:none }
  }
</style>
