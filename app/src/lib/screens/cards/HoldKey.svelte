<script lang="ts">
  // A key that is held, never pressed (UI-RULES.md 14, as Full access in an access menu): 600 ms by the pointer or by
  // Enter or Space; letting go sooner chooses nothing. Its ground fills while held, by transform only, and nothing
  // runs once it is let go.
  import Icon from '../../ui/Icon.svelte';
  import Kbd from '../../ui/Kbd.svelte';
  import { WKR as WK } from '../../words-cards-req';

  const HOLD_MS = 600;
  let { label, icon = 'lock-open', tip, cls = '', onDone }: { label: string; icon?: string; tip?: string; cls?: string; onDone: () => void } = $props();
  let holding = $state(false);
  let t: ReturnType<typeof setTimeout> | null = null;
  function start() {
    if (t) return;
    holding = true;
    t = setTimeout(() => {
      t = null;
      holding = false;
      onDone();
    }, HOLD_MS);
  }
  function end() {
    if (t) clearTimeout(t);
    t = null;
    holding = false;
  }
  const isKey = (e: KeyboardEvent) => e.key === 'Enter' || e.key === ' ';
  $effect(() => end);
</script>

<button
  class="btn out hold k {cls}"
  class:holding
  data-tip={tip}
  onpointerdown={(e) => e.button === 0 && start()}
  onpointerup={end}
  onpointerleave={end}
  onpointercancel={end}
  oncontextmenu={(e) => e.preventDefault()}
  onkeydown={(e) => {
    if (isKey(e)) {
      e.preventDefault();
      if (!e.repeat) start();
    }
  }}
  onkeyup={(e) => isKey(e) && end()}
  onblur={end}
  onclick={(e) => e.preventDefault()}
><span class="hfill" aria-hidden="true"></span><Icon name={icon} size={15} />{label}<Kbd k={holding ? WK.holding : WK.hold} cap /></button>
