<script lang="ts">
  // A thread's own rows in its More sheet on a phone and a Fold (round 9, lane windows): its side chat, a second
  // opinion on its last reply, and sharing it out through the system's share sheet or as a secret gist.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { askGist, askOpinion, gisted, openSideChat, opinionAgents, shareThread, toSplit } from './side.svelte';
  import { inColumn, split } from './split.svelte';
  import { WSD } from './words-side';

  let { id, onPick, section }: { id: string; section?: 'conversation' | 'sharing'; onPick?: () => void } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const others = $derived(opinionAgents(app, s?.agentId, s?.machineId));
  const replied = $derived(!!app.detail?.entries.some((e) => e.type === 'agent' && e.state !== 'working' && e.text.trim()));
  const pick = (f: () => unknown) => {
    onPick?.();
    void f();
  };
</script>

{#if s && !s.sideOf}
  {#if section !== 'sharing'}
  {#if app.has('side-chats')}<button class="mrow k" onclick={() => pick(() => openSideChat(app, id))}><Icon name="messages-square" size={15} />{WSD.sideChat}</button>{/if}
  {#if app.has('second-opinion') && replied}<button class="mrow k" onclick={() => pick(() => askOpinion(app, id, undefined, others[0]?.id))}><Icon name="users" size={15} />{others[0] ? WSD.opinionFrom(others[0].name) : WSD.opinionSame(app.agentName(s.agentId))}</button>{/if}
  <!-- Round 13 (Sam's 11): a page of Side by Side has the thread's own More, so taking it out is a row there. -->
  {#if app.layout === 'fold' && !inColumn() && split.ids.includes(id)}<button class="mrow k" onclick={() => pick(() => (split.ids = split.ids.filter((x) => x !== id)))}><Icon name="x" size={15} />{WSD.takeOut}</button>
  {:else if app.layout === 'fold' && !inColumn()}<button class="mrow k" onclick={() => pick(() => toSplit(app, id))}><Icon name="columns-2" size={15} />{split.ids.length ? WSD.addToSide : WSD.sideBySide}</button>{/if}
  {/if}
  {#if section !== 'conversation'}
  {#if app.has('export')}<button class="mrow k" onclick={() => pick(() => shareThread(app, id))}><Icon name="share-2" size={15} />{WSD.share}</button>{/if}
  {#if app.has('gist')}<button class="mrow k" onclick={() => pick(() => askGist(app, id))}><Icon name="link" size={15} />{gisted.has(id) ? WSD.gistAgain : WSD.gist}</button>{/if}
  {/if}
{/if}
