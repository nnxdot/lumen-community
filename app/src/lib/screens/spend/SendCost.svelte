<script lang="ts">
  // One quiet line over the message box (lane spend). THREAD-24: while a costly message is written, "About $0.62 for
  // this reply, from 5 recent replies like it", from the engine's estimate (the median of the thread's last priced
  // replies on its model, or its project's, as Lumen's RunEstimate): only where one can be made, from $0.50 (Lumen's
  // NOTABLE), while the agent is not working. And where a budget is spent: why new turns wait, in the engine's words,
  // with the way to Spending (a send would be refused with them, and a toast cuts them on a phone). Mounted once there
  // are words in the box (Composer; mounted on every thread's open it kept the 5,000-entry thread's old nodes alive on a
  // phone, pperf's heap); asked for then and when a reply is counted or a budget set, never on each key. Its words are
  // here so the box does not carry Spending's.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { WSC } from './words-sendcost';
  import type * as P from '../../protocol/types';

  let { id, text }: { id: string; text: string } = $props();
  const app = useApp();
  let t = $state.raw<P.ThreadSpend | undefined>(undefined);
  $effect(() => {
    void app.spend.rev;
    const at = id;
    if (!app.has('spend')) return;
    void app.spend.thread(at).then((x) => {
      if (at === id) t = x;
    });
  });
  // Build 15 (Sam: "this appears randomly … remove it"): the guess of what a reply costs ("About $2.28 for this reply,
  // from 5 recent replies like it") is no longer shown over the box; only a spent budget's reason is. `text` is kept
  // in the props so the Composer's mount line stays as it is.
  // "Not started: this month's agents have spent…" said before anything is sent: "This month's agents have spent…".
  const stop = $derived(t?.stop ? t.stop.replace(/^Not started: (.)/, (_, c: string) => c.toUpperCase()) : '');
</script>

{#if stop}
  <p class="scost scstop" role="status"><Icon name="ban" size={14} /><span>{stop}</span><button class="lk k" onclick={() => app.setNav('spend')}>{WSC.spending}</button></p>
{/if}
