<script lang="ts" module>
  // When a key was last pressed or the pointer last went down, for every count: a change the person caused (J reading
  // the next row, E marking one done, a click on a tab) never rolls; only the engine's own changes do. One listener of
  // each for the whole page.
  let keyAt = -1e9;
  if (typeof window !== 'undefined') {
    const mark = () => (keyAt = performance.now());
    window.addEventListener('keydown', mark, { capture: true, passive: true });
    window.addEventListener('pointerdown', mark, { capture: true, passive: true });
  }
</script>

<script lang="ts">
  // A number that rolls to its new value when it changes on screen (POLISH.md 75): each digit that changed slides in
  // its own column, 300 ms, by transform, the old digit leaving the other way (up when the number grows). At rest it
  // is plain text; the columns are built for the roll alone (motion/lift.ts `roll`) and give way to the text when they
  // land. Never at first paint nor in a number's first half second (the first snapshot settling), never for a change
  // a key or a click caused, once per change, nothing at rest. Digits are tabular (styles/usage.css). Still under reduced motion and
  // Effects: Off. `text` is the number as written ("62%", "99+", "1,204").
  import { motion } from '../state/motion.svelte';
  let { text }: { text: string } = $props();

  function count(node: HTMLElement, t: string) {
    const born = performance.now();
    let was = t;
    node.textContent = t;
    return {
      update(t: string) {
        if (t === was) return;
        const now = performance.now();
        if (motion.lift && now - born > 500 && now - keyAt > 600) motion.lift.roll(node, was, t);
        else node.textContent = t;
        was = t;
      },
    };
  }
</script>

<span class="cnt" use:count={text}></span>
