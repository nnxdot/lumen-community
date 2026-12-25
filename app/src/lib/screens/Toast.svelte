<script lang="ts" module>
  // Whether the person's last act was a press of the pointer or a key: a toast after a click rises (polish 58), one a
  // key caused appears where it stands (UI-RULES.md section 8). Read once as each toast is drawn; nothing ticks.
  let pointed = false;
  if (typeof document !== 'undefined') {
    document.addEventListener('pointerdown', () => (pointed = true), { capture: true, passive: true });
    document.addEventListener('keydown', () => (pointed = false), { capture: true, passive: true });
  }
</script>

<script lang="ts">
  // One toast at a time: 2.6 s, or 5 s when it offers Undo. A toast you notice (polish 28): the dark ground, white
  // words and a green tick when it reports something done; a problem has no tick. After a click it rises 8 px with a
  // fade in 200 ms and leaves in 150 ms (58); after a key it neither rises nor fades.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { W } from '../words';

  const app = useApp();
  // Leaving: a fade of 150 ms for a toast that rose and is not replaced by the next; otherwise at once.
  const leave = (n: Element) => ({ duration: n.classList.contains('rise') && !app.toast ? 150 : 0, css: (t: number) => `opacity:${t}` });
</script>

{#if app.toast}
  {#key app.toast.n}
    <!-- low: a pop-up is over the app (New thread, Settings, the command menu), so the composer behind it is not what
         the toast must clear (round 7: lifted, it lay over New thread's menus). -->
    <div class="toast" class:rise={pointed} class:low={!!app.settingsTab || app.menu} role="status" aria-live="polite" out:leave|global>
      {#if !app.toast.note}<span class="tk"><Icon name="check" size={15} /></span>{/if}
      <span class="ell">{app.toast.text}</span>
      {#if app.toast.undo}<button class="lk k" onclick={() => app.toast?.undo?.()}>{app.toast.act ?? W.undo}</button>{/if}
    </div>
  {/key}
{/if}
