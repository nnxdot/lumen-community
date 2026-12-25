<script lang="ts">
  // One second opinion under the reply it read (THREAD-28): who gave it and how long it took, its first paragraph (the
  // verdict, as the opinion is asked to start) and a little of the rest, then Read it all and Remove. While it works, a
  // plain line says it is reading; a failure says so.
  import { replyText } from '../steps/reply-text';
  import { onDestroy } from 'svelte';
  import type * as P from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import AgentPic from '../../ui/AgentPic.svelte';
  import Markdown from '../../markdown/Markdown.svelte';
  import { duration } from '../../time';
  import { removeSide, showSide, sidesOf } from './side.svelte';
  import { sidePane } from './pane.svelte';
  import { WSD } from './words-side';
  import './side.css';

  let { owner, side }: { owner: string; side: P.ThreadShell } = $props();
  const app = useApp();
  const sides = sidesOf(app);
  // svelte-ignore state_referenced_locally
  const sid = side.id;
  const v = sides.hold(sid);
  onDestroy(() => sides.release(sid));
  const s = $derived(sides.shell(sid) ?? side);
  const name = $derived(app.agentName(s.agentId));
  const reply = $derived([...v.entries].reverse().find((e): e is P.AgentEntry => e.type === 'agent'));
  const working = $derived(s.run === 'working' || s.run === 'waiting' || reply?.state === 'working');
  const failed = $derived(reply?.state === 'failed' || s.run === 'failed');
  // The verdict, then what comes after it, at most about four lines' worth.
  const parts = $derived.by(() => {
    const t = replyText(reply?.text ?? '', working).trim();
    const cut = t.indexOf('\n\n');
    const head = cut < 0 ? t : t.slice(0, cut);
    const rest = cut < 0 ? '' : t.slice(cut + 2);
    return { head, rest: rest.length > 420 ? rest.slice(0, 420).replace(/\s+\S*$/, '') + ' …' : rest, more: rest.length > 420 };
  });
  const open = $derived(sidePane.side === sid);
  const read = () => showSide(owner, sid);
</script>

<div class="soc" class:on={open} role="group" aria-label={WSD.opinionTitle(name)}>
  <div class="soh">
    <AgentPic agentId={s.agentId} size={15} />
    <b class="ell">{WSD.opinionTitle(name)}</b>
    {#if working}<span class="sow">{WSD.opinionWorking}</span>{:else if reply?.workedMs !== undefined}<span class="sow">{duration(reply.workedMs)}</span>{/if}
    <span class="sp"></span>
    <button class="ib sm k" aria-label={WSD.remove} data-tip={WSD.remove} onclick={() => removeSide(app, sid)}><Icon name="x" size={14} /></button>
  </div>
  {#if failed}
    <p class="sot bad">{WSD.failed}</p>
  {:else if parts.head}
    <div class="sot sov"><Markdown thread={sid} text={parts.head} /></div>
    {#if parts.rest}<div class="sot sor"><Markdown thread={sid} text={parts.rest} /></div>{/if}
  {:else if working}
    <p class="sot dim">{WSD.reading(name)}</p>
  {/if}
  {#if !working || parts.head}
    <div class="sok">
      <button class="lk k" onclick={read}><Icon name={parts.more ? 'align-left' : 'messages-square'} size={13} />{parts.more ? WSD.readAll : WSD.askAboutIt}</button>
    </div>
  {/if}
</div>
