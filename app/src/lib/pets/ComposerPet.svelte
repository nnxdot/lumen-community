<script lang="ts">
  // Round 24, lane pets (item 18; drawings/composer-pets.html): the pet that sits on the message box's top edge and
  // shows the thread's own state (state.ts). Mounted by one line in screens/Composer.svelte, which serves the
  // computer, the phone and the Fold alike; with no pet chosen (the default) it draws nothing at all.
  //
  // It never changes the box (Sam, round 24): it is drawn outside the box's layout (absolutely placed, no padding, no
  // height), takes no pointer, sits under every menu and pop-up that opens from the box (first in its order, no layer
  // of its own), and where anything else is where it would sit (the toolbar on the box's edge, a strip or a key above
  // the box, the thread's last words) it hides rather than cover it (`clear`). It holds still while the window is
  // hidden, with Move off, and under reduced motion.
  import { useApp } from '../state/context';
  import type { ThreadShell } from '../protocol/types';
  import { pets } from './pets.svelte';
  import { runs } from './render';
  import { builtInGrid, isBuiltIn, PETS, type Mood } from './sprites';
  import { baseMood, cheers, CHEER_MS, failed, FAIL_SEEN_MS, moodNow, type ThreadNow } from './state';
  import { agentInk } from './tint';
  import { aboveSpot, blocked, keyAt, markBox, ABOVE_H, ABOVE_W, type Box } from './clear';
  import { pokeMood, pokeOf, BLINK_MS, POKE_MS, type Poke } from './poke';
  import './pets.css';

  let { id, text = '' }: { id: string; text?: string } = $props();
  const app = useApp();
  pets.attach(app);

  const s = $derived<ThreadShell | undefined>(app.shells.get(id));
  const now = $derived<ThreadNow | undefined>(s ? { run: s.run, attention: s.attention.kind, done: s.done } : undefined);
  const touch = $derived(app.layout !== 'computer');

  // She is typing: for a moment after the words change.
  let typing = $state(false);
  let typedT: ReturnType<typeof setTimeout> | undefined;
  let lastText: string | undefined;
  $effect(() => {
    const t = text;
    if (lastText !== undefined && t !== lastText) {
      typing = true;
      failSeen = true;
      clearTimeout(typedT);
      typedT = setTimeout(() => (typing = false), 1500);
    }
    lastText = t;
    return () => clearTimeout(typedT);
  });

  // A failure droops until she has had the thread in front of her a while (or typed in it); a new failure droops again.
  let failSeen = $state(false);
  $effect(() => {
    if (!now || !failed(now)) {
      failSeen = false;
      return;
    }
    if (failSeen || pets.hidden) return;
    const t = setTimeout(() => (failSeen = true), FAIL_SEEN_MS);
    return () => clearTimeout(t);
  });

  // Work that ended well: it cheers for a moment, then dozes off.
  let cheerUntil = $state(0);
  let before: ThreadNow | undefined;
  $effect(() => {
    const n = now;
    if (cheers(before, n)) cheerUntil = Date.now() + CHEER_MS;
    before = n ? { ...n } : undefined;
  });
  let tickAt = $state(0);
  $effect(() => {
    if (cheerUntil <= Date.now()) return;
    const t = setTimeout(() => (tickAt = Date.now()), cheerUntil - Date.now() + 10);
    return () => clearTimeout(t);
  });

  const mood = $derived<Mood>((void tickAt, moodNow(baseMood(now, { typing, failSeen }), cheerUntil, Date.now())));

  // Round 26 (Sam's 49): a click or a tap on its body plays its own short reaction (poke.ts), then it is back in the
  // thread's mood. While it reacts it wears that face (`look`); data-mood stays the thread's.
  let poke = $state<Poke | null>(null);
  let pokeFace = $state<Mood | null>(null);
  let pokeTs: ReturnType<typeof setTimeout>[] = [];
  const look = $derived<Mood>(pokeFace ?? mood);
  function endPoke() {
    for (const t of pokeTs) clearTimeout(t);
    pokeTs = [];
    poke = null;
    pokeFace = null;
  }
  $effect(() => endPoke);
  function press(e: PointerEvent) {
    // Its own: the box's field is not focused by it (Composer's focusField), and a mouse keeps the focus where it is.
    e.stopPropagation();
    if (e.pointerType === 'mouse') e.preventDefault();
  }
  function onPoke(e: MouseEvent) {
    e.stopPropagation();
    if (!el || !shown) return;
    // C1's rule: a key that came under it before it looked again takes the click, and the pet steps aside.
    const r = el.getBoundingClientRect();
    const k = keyAt(e.clientX, e.clientY, { left: r.left, top: r.top, width: r.width, height: r.height });
    if (k) {
      shown = false;
      k.click();
      return;
    }
    endPoke();
    const p = pokeOf(chosen);
    // A new frame, so the same reaction twice in a row plays again from its start.
    requestAnimationFrame(() => {
      poke = p;
      pokeFace = pokeMood(p, 0);
      if (p === 'blink') pokeTs.push(setTimeout(() => (pokeFace = pokeMood(p, BLINK_MS)), BLINK_MS));
      pokeTs.push(setTimeout(endPoke, POKE_MS));
    });
  }

  // What is drawn: a grid (built-in or drawn) or a picture's frames.
  const chosen = $derived(pets.chosen);
  const kept = $derived(isBuiltIn(chosen) ? undefined : pets.keptPet(chosen));
  const grid = $derived(isBuiltIn(chosen) ? builtInGrid(chosen, look) : kept?.moods?.[look]);
  const sheet = $derived(kept?.sheet);
  const palette = $derived(isBuiltIn(chosen) ? PETS[chosen].pal : kept?.palette);
  const tint = $derived(pets.prefs.perAgent && !sheet ? agentInk(s?.agentId) : undefined);
  const row = $derived((['sleep', 'watch', 'work', 'ask', 'done', 'fail'] as Mood[]).indexOf(look));

  // Where it sits: beside the toolbar on the left (Left), or at the box's right end (Right); hidden where something
  // else is there. Round 25 (lane feel, Sam's choice A: "pets dont show in mobile cuz the composer is basically full"):
  // on a phone and the Fold a smaller pet stands just above the box, at its right, over the send key: outside the box,
  // where the box's edge (its toolbar of agent, model and access) never is (aboveSpot, clear.ts).
  let el: HTMLElement | undefined = $state();
  let x = $state(0);
  let y = $state(0);
  let shown = $state(false);
  const W = $derived(touch ? ABOVE_W : 48);
  const H = $derived(touch ? ABOVE_H : 40);
  // Round 26 (lane composer, C1): the mood's mark (the "!" while something waits, z z, ···) stands past the pet's own
  // box, so where the pet's box was clear the mark could still sit on a key above the box (a question's Skip on the
  // Fold). The mark's box is judged too, at the place the pet is going to (markBox, clear.ts).
  // C1: the room kept clear round the mark, and round a phone's pet, which stands right under what is over the box.
  const GAP = 4;
  function markBlocked(me: HTMLElement, at: Box, comp: Element) {
    const m = me.querySelector('.cpfx');
    const b = m ? markBox(me.getBoundingClientRect(), m.getBoundingClientRect(), at) : null;
    return !!b && b.width > 0 && blocked(b, comp, GAP);
  }
  function place() {
    const me = el;
    // Round 26 (49): it stays where it is while it reacts (its happy mark is wider than its mood's).
    if (poke) return;
    const cin = me?.parentElement;
    const comp = cin?.closest('.comp');
    if (!me || !cin || !comp) return;
    const c = cin.getBoundingClientRect();
    if (touch) {
      const keys = [...comp.querySelectorAll<HTMLElement>('.send, .stop')].map((k) => k.getBoundingClientRect()).filter((r) => r.width > 0);
      const bars = [...comp.querySelectorAll<HTMLElement>('.ctb')].map((b) => b.getBoundingClientRect()).filter((r) => r.width > 0);
      const spot = aboveSpot(comp.getBoundingClientRect(), keys.at(-1) ?? null, bars);
      x = spot.left - c.left;
      y = spot.top - c.top;
      shown = !blocked(spot, comp, GAP) && !markBlocked(me, spot, comp);
      return;
    }
    const tb = cin.querySelector('.ctb')?.getBoundingClientRect();
    const right = pets.prefs.side === 'right';
    let nx = right ? c.width - W - 6 : (tb ? tb.right - c.left : 0) + 10;
    if (!right && nx + W > c.width - 6) nx = -1;
    x = nx;
    if (nx < 0) return void (shown = false);
    // Its own box, as it would be drawn: read with the pet left out of hit testing (it takes no pointer).
    const r = me.getBoundingClientRect();
    const box: Box = { left: c.left + nx, top: r.top, width: W, height: r.height };
    shown = !blocked(box, comp) && !markBlocked(me, box, comp);
  }
  $effect(() => {
    if (!el || !pets.on || pets.hidden) return;
    void pets.prefs.side;
    void W;
    const cin = el.parentElement;
    const host = cin?.closest('.comp')?.parentElement;
    let raf = 0;
    const soon = () => {
      if (raf) return;
      raf = requestAnimationFrame(() => {
        raf = 0;
        place();
      });
    };
    soon();
    const ro = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(soon);
    if (cin) ro?.observe(cin);
    if (host) ro?.observe(host);
    const tb = cin?.querySelector('.ctb');
    if (tb) ro?.observe(tb);
    addEventListener('scroll', soon, { capture: true, passive: true });
    addEventListener('resize', soon, { passive: true });
    // Strips can appear without resizing the box. Observe only the controls, never the transcript.
    const pet = el;
    const changes = new MutationObserver(records => {
      if (records.some(r => !pet.contains(r.target))) soon();
    });
    if (host) changes.observe(host, { childList: true, subtree: true });
    // A sheet or floating strip can also be mounted directly under the document.
    changes.observe(document.body, { childList: true });
    return () => {
      cancelAnimationFrame(raf);
      ro?.disconnect();
      removeEventListener('scroll', soon, { capture: true });
      removeEventListener('resize', soon);
      changes.disconnect();
    };
  });
  const MARK: Record<Mood, string> = { sleep: 'z z', watch: '', work: '···', ask: '!', done: '✦✦', fail: 'x' };
</script>

{#if pets.on && (grid || sheet)}
  <span
    bind:this={el}
    class="cpet {look}"
    class:pk={!!poke}
    class:touch
    class:mv={pets.moves}
    class:hid={pets.hidden}
    class:shown
    class:right={touch || pets.prefs.side === 'right'}
    class:above={touch}
    style:--pet-x="{x}px"
    style:--pet-y={touch ? `${y}px` : undefined}
    style:--pet-a={tint ? tint.a : palette?.a}
    style:--pet-s={tint ? tint.s : palette?.s}
    style:--pet-c={palette?.c}
    data-pet={chosen}
    data-mood={mood}
    data-poke={poke}
    aria-hidden="true"
  >
    <!-- Round 26 (49): only its body takes a click, and only while it is shown (pets.css). It is a decoration, hidden
         from a screen reader, so it is no key of the keyboard's. -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <span class="cpb" onpointerdown={press} onclick={onPoke}>
      {#if grid}
        <svg viewBox="0 0 12 10" width={W} height={H} shape-rendering="crispEdges">{#each runs(grid) as r (r.x + ',' + r.y)}<rect x={r.x} y={r.y} width={r.w} height="1" class={r.cls} />{/each}</svg>
      {:else if sheet}
        <span class="cps" style:--fw={sheet.frameW} style:--fh={sheet.frameH} style:--n={sheet.frames[row]} style:--row={row} style:--cols={Math.max(...sheet.frames)}><span class="cpss" style:background-image="url({sheet.png})"></span></span>
      {/if}
    </span>
    {#if MARK[look]}<span class="cpfx">{MARK[look]}</span>{/if}
  </span>
{/if}
