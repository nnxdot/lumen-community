<script lang="ts" module>
  import type { ThreadShell } from '../../protocol/types';
  import { WC14 } from './words-r14';
  /** How full the agent's context window is (0 to 1), where the engine says (the shell's `context`, PROTOCOL-2.md). */
  export function contextShare(s: ThreadShell | undefined) {
    const c = s?.context && s.context.size > 0 ? s.context : null;
    return c ? Math.min(1, c.used / c.size) : null;
  }
  /** "41% of the context used", or nothing for an agent that reports no context. */
  export function contextWords(s: ThreadShell | undefined) {
    const sh = contextShare(s);
    return sh === null ? '' : WC14.contextUsed(Math.round(sh * 100));
  }
</script>

<script lang="ts">
  // THREAD-23, redrawn in round 14 (lane r14-thread; Sam's pick 2 of the minimal meters, r14-composer/cx-m2.png): how
  // full the agent's context window is, as a thin ring round the message box's round key (Send, or Stop where it is
  // the one key on a phone). The ring stays passive. The key’s tooltip also has a
  // description for a screen reader (Composer.svelte). The ring is the meter's green to 60%, amber to 85%, then red. An
  // agent that reports no context shows no ring. The thread menu opens usage and context controls.
  import { useApp } from '../../state/context';

  let { id }: { id: string } = $props();
  const app = useApp();
  const share = $derived(contextShare(app.shells.get(id)));
  const tone = $derived(share === null ? 'ok' : share >= 0.85 ? 'low' : share >= 0.6 ? 'mid' : 'ok');
  const tip = $derived(contextWords(app.shells.get(id)));
  // A 44 px square round the 36 px key; the ring's middle 2 px out from the key's edge.
  const R = 20.25;
  const L = 2 * Math.PI * R;
</script>

{#if share !== null}
  <span class="cring cg-{tone}" data-tip={tip} aria-hidden="true">
    <svg viewBox="0 0 44 44" width="44" height="44"><circle class="cgt" cx="22" cy="22" r={R} /><circle class="cgf" cx="22" cy="22" r={R} stroke-dasharray="{L * share} {L}" transform="rotate(-90 22 22)" /><path class="cgt cgq" d="M22 2H42V42H2V2Z" /><path class="cgf cgq" d="M22 2H42V42H2V2Z" pathLength="100" stroke-dasharray="{share * 100} 100" /></svg>
  </span>
{/if}
