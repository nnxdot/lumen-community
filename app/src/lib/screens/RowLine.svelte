<script lang="ts">
  // A list row's second line (POLISH.md 1, lane A): the state's label, then the rest of the line (a command in mono,
  // the question, "14 files", the error, the time or the summary). Inbox and Threads on a computer, a phone and the
  // Fold. When the label changes in place from Running or Working to another state (POLISH.md 54), by itself and not
  // by a key, the old line fades out with a 2 px blur while the new one fades in (200 ms); `onswap` tells the row, so
  // its picture's ring fades and its badge comes in. Under reduced motion the new line shows at once.
  import type { Snippet } from 'svelte';
  import StateLabel from '../ui/StateLabel.svelte';
  import type { RowLabel } from '../words';
  import { useApp } from '../state/context';
  import { QUIET_KINDS } from '../words-inbox';

  // lead: what comes before the label on a phone (the agent's mark and name), drawn in both copies so they line up.
  // quiet (round 23, Sam's 1): a finished or done row shows its last line alone, without the state's word. A working
  // row's `after` (how long its step has run) follows its rest in plain type.
  // Round 26 (lane inbox, Sam's 31; drawing r26-notes/2-inbox.html): a row leads with its state in colour, then the
  // rest. A finished row says "Finished" quietly in green before its last line (one with no line says where it runs,
  // as before); a done row stays quiet, since the Done group says it.
  let { lab, onswap, lead, quiet = false }: { lab: RowLabel | null; onswap?: () => void; lead?: Snippet; quiet?: boolean } = $props();
  const said = (l: RowLabel) => !(quiet && QUIET_KINDS.has(l.kind) && l.kind !== 'finished');
  const cls = (l: RowLabel) => (l.kind === 'running' || l.kind === 'working' ? 'wk' : l.kind === 'finished' ? 'fin' : '');
  const app = useApp();
  let old = $state.raw<RowLabel | null>(null);
  let prev: RowLabel | null = null;
  const work = (l: RowLabel | null) => l?.kind === 'running' || l?.kind === 'working';
  $effect(() => {
    const was = prev;
    prev = lab;
    if (!work(was) || !lab || work(lab) || performance.now() - app.lastKey < 600 || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    old = was;
    onswap?.();
  });
</script>

{#if old}<span class="rl-old" aria-hidden="true" onanimationend={(e) => e.animationName === 'rl-out' && (old = null)}>{@render lead?.()}<StateLabel kind={old.kind} word={old.word} /><span class:mono={old.mono}>{old.rest}</span>{#if old.after}<span class="rla">{'\u00a0· '}{old.after}</span>{/if}</span>{/if}<span class="rl" class:rl-new={!!old}>{@render lead?.()}{#if lab}{#if said(lab)}<StateLabel kind={lab.kind} word={lab.word} cls={cls(lab)} />{/if}<span class:mono={lab.mono}>{lab.rest}</span>{#if lab.after}<span class="rla">{'\u00a0· '}{lab.after}</span>{/if}{:else}{' '}{/if}</span>
