<script lang="ts">
  // Snake (SHELL-44): About's version line pressed seven times. Square cells on the card's ground, the snake in ink with
  // its head in the accent, the food a small square of the accent. The arrow keys turn it, and on a touch screen a
  // clear swipe on the board. It moves only while it is shown, playing and the window is visible: no timer otherwise.
  import './r9.css';
  import { onDestroy, onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import R9Sheet from './R9Sheet.svelte';
  import { SnakeGame, type Way } from './snake-game';
  import { W9 } from './words-r9';
  import { r9 } from './r9-state.svelte';

  const app = useApp();
  const game = new SnakeGame();
  // What the board draws, set after each move.
  let cells = $state<Uint8Array>(new Uint8Array(game.columns * game.rows));
  let score = $state(0);
  let over = $state(false);
  let won = $state(false);
  let board: HTMLDivElement | undefined = $state();
  // It waits for the first arrow key or swipe (in Lumen it ran at once and met the wall before a hand was on the keys).
  let started = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let gone = false;
  function draw() {
    const c = new Uint8Array(game.columns * game.rows);
    game.body.forEach(([x, y], i) => (c[y * game.columns + x] = i === 0 ? 2 : 1));
    if (game.food) c[game.food[1] * game.columns + game.food[0]] = 3;
    cells = c;
    score = game.score;
    over = game.over;
    won = game.won;
  }
  function run() {
    clearTimeout(timer);
    timer = undefined;
    if (gone || !started || game.over || document.hidden) return;
    timer = setTimeout(() => {
      game.step();
      draw();
      run();
    }, game.pace);
  }
  function again() {
    game.again();
    started = false;
    draw();
    board?.focus();
  }
  const KEYS: Record<string, Way> = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right' };
  function onKey(e: KeyboardEvent) {
    const w = KEYS[e.key];
    if (!w) return;
    e.preventDefault();
    go(w);
  }
  function go(w: Way) {
    game.turn(w);
    if (!started && !game.over) {
      started = true;
      run();
    }
  }
  // One turn for each clear swipe: the longer side of it says which way.
  let from: { x: number; y: number } | null = null;
  function down(e: PointerEvent) {
    from = { x: e.clientX, y: e.clientY };
    (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!from) return;
    const dx = e.clientX - from.x,
      dy = e.clientY - from.y;
    if (Math.max(Math.abs(dx), Math.abs(dy)) < 24) return;
    go(Math.abs(dx) > Math.abs(dy) ? (dx > 0 ? 'right' : 'left') : dy > 0 ? 'down' : 'up');
    from = { x: e.clientX, y: e.clientY };
  }
  const up = () => (from = null);
  onMount(() => {
    draw();
    run();
    document.addEventListener('visibilitychange', run);
    requestAnimationFrame(() => board?.focus());
  });
  onDestroy(() => {
    gone = true;
    clearTimeout(timer);
    document.removeEventListener('visibilitychange', run);
  });
  const close = () => (r9.snake = false);
</script>

<!-- The arrow keys are the game's while it shows, wherever the keyboard is in its dialog (its Close key has it first). -->
<svelte:window onkeydown={onKey} />

<R9Sheet title={W9.snake} onClose={close} cls="r9snake">
  <div class="snk">
    <p class="snks num" aria-live="polite">{W9.score(score)}</p>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div class="snkb" bind:this={board} role="application" aria-label="{W9.snake}. {app.layout === 'computer' ? W9.snakeHelp : W9.snakeHelpTouch}" tabindex="0" style:--cols={game.columns} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
      {#each cells as c, i (i)}<span class="c{c}"></span>{/each}
    </div>
    <p class="snkh" role="status">{won ? W9.snakeWon : over ? W9.snakeOver : app.layout === 'computer' ? (started ? W9.snakeHelp : W9.snakeStart) : started ? W9.snakeHelpTouch : W9.snakeStartTouch}</p>
    <div class="row snkk">
      {#if over}<button class="btn pri k" onclick={again}>{W9.again}</button>{/if}
      <button class="btn out k" onclick={close}>{W9.close}</button>
    </div>
  </div>
</R9Sheet>
