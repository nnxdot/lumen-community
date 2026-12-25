<script lang="ts">
  // Round 29 (lane side, item 138, Sam: "yes clock button is cool"): the clock key in a side chat's head, on a computer,
  // a phone and a Fold. It lists the thread's side chats (the engine keeps the newest five), the newest first: each
  // with its agent's mark, the first words asked in it and when it was last at work, the one showing marked. Picking
  // one shows it in the side chat's place, to read it and go on. Nothing is added to the thread.
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Menu from '../../ui/Menu.svelte';
  import AgentPic from '../../ui/AgentPic.svelte';
  import { age } from '../../time';
  import { showSide, sidesOf } from './side.svelte';
  import { WSD } from './words-side';
  import { WS29 } from './words-r29-side';

  let { owner, current, cls = 'ib k', size = 15 }: { owner: string; current: string; cls?: string; size?: number } = $props();
  const app = useApp();
  const sides = sidesOf(app);
  let open = $state(false);
  const chats = $derived(sides.chatsOf(owner));
  // When, read as the list opens, so it says "now" for one that is.
  let now = $state(Date.now());
  $effect(() => {
    if (open) now = Date.now();
  });
  const words = (title: string) => (title && title !== WSD.sideChat ? title : WS29.newChat);
</script>

<Menu label={WS29.recent} tip={WS29.recent} {cls} bind:open popCls="sdrec">
  {#snippet button()}<Icon name="clock" {size} />{/snippet}
  <div class="pgh">{WS29.recent}</div>
  {#each chats as c (c.id)}
    {@const when = age(c.updatedAt, now)}
    <DropdownMenu.Item class={c.id === current ? 'pi sdri on' : 'pi sdri'} aria-label={WS29.recentRow(words(c.title), app.agentName(c.agentId), when)} aria-current={c.id === current ? 'true' : undefined} onSelect={() => showSide(owner, c.id)}>
      <AgentPic agentId={c.agentId} size={15} />
      <span class="sdrt ell bidi" class:sdrnew={!c.title || c.title === WSD.sideChat}>{words(c.title)}</span>
      <span class="sdrw">{when}</span>
    </DropdownMenu.Item>
  {/each}
  {#if chats.length < 2}<div class="sdrn">{WS29.recentNone}</div>{/if}
</Menu>
