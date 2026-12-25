<script lang="ts">
  // Round 14 (Sam's 18 and 24, drawings r14-major/n-phead.png and o-fold.png): the line under a thread's title in a
  // phone's and the Fold's bar, now that the big head block is gone. While the agent works, what it does and for how
  // long (WorkLine, round 9); otherwise the state as a coloured word ("Asks to run"), then the project. Round 27 (lane motion, item 86, Sam: "get rid
  // of the agent here"): no agent's name, as on a computer's head.
  import HelperHead from '../screens/steps/HelperHead.svelte';
  import { useApp } from '../state/context';
  import StateLabel from '../ui/StateLabel.svelte';
  import WorkLine from '../screens/compose/WorkLine.svelte';
  import { dot, rowLabel } from '../words';

  let { id }: { id: string } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const label = $derived.by(() => {
    if (!s || s.run === 'working') return null;
    const l = rowLabel(s.attention.kind, { detail: s.attention.detail, tool: s.attention.tool, addon: s.attention.addon, run: s.run, done: s.done, helpers: s.waitingOn?.agents });
    return l ? { kind: l.kind, word: l.word } : null;
  });
  const rest = $derived(dot(app.project(s?.projectId)?.name));
</script>

<HelperHead {id} phone>{#snippet children(helpers)}{#if s?.run === 'working'}
  <WorkLine {id} {helpers} />
{:else if label || rest}
  <small class="bst ell">{#if label}<StateLabel kind={label.kind} word={label.word} />{/if}{#if label && rest}{' · '}{/if}<span class="bidi">{rest}</span></small>
{/if}{/snippet}</HelperHead>
