<script lang="ts">
  import { teamViews } from '../teams/enabled';
  import { useApp } from '../state/context';
  import { HeadWork } from '../state/lazy.svelte';
  import Icon from '../ui/Icon.svelte';
  import Kbd from '../ui/Kbd.svelte';
  import DetailHead from './DetailHead.svelte';
  import { RunKey } from '../projects/run-key.svelte';
  import Conversation from './Conversation.svelte';
  import Composer from './Composer.svelte';
  import Beam from '../ui/Beam.svelte';
  import { cometColour } from '../ui/comet';
  import LeftRunning from './steps/LeftRunning.svelte';
  import TermSlot from '../terminal/TermSlot.svelte';
  import PreviewSlot from '../preview/PreviewSlot.svelte';
  import ToolKeys from './bar/ToolKeys.svelte';
  import FilesSlot from './files/FilesSlot.svelte';
  import OfflineLine from '../offline/OfflineLine.svelte';
  import { farSend } from '../devices/far';
  import { W } from '../words';
  import { toastRoom } from './toast-room';
  import FindBar from '../newthread/FindBar.svelte';
  import SideSlot from './side/SideSlot.svelte';
  import GhSlot from './git/GhSlot.svelte';
  import AddonPaneSlot from '../addons/screens/AddonPaneSlot.svelte';
  import Recover from '../recover/Recover.svelte';
  import { inSideCol } from './side/split-cols.svelte';

  let { id }: { id: string } = $props();
  import { teamRoute } from '../teams/route.svelte';
  const app = useApp();
  const sharing = teamRoute(app);
  let dock = $state<import('svelte').Snippet>();
  let reading = $state<string | null>(null);
  // PROJECTS.md: the Run key, loaded on a computer when a thread's project has scripts.
  $effect(() => {
    if (app.layout === 'computer' && app.has('project-scripts') && app.project(app.shells.get(id)?.projectId)?.scripts?.length) void RunKey.get();
  });
  // Round 2's chips and menu items in the top bar come with a thread or a review.
  void HeadWork.get();
  const s = $derived(app.shells.get(id));
  const kind = $derived(app.decisionKind(id));
  // Round 10: a request, a question and a failure have no screen of their own on a computer (they are the end of this
  // thread), so only a review's screen is gone back to.
  const backWord = $derived(kind === 'review' && !s?.done ? 'review' : '');
  // Round 28 (item 108, way B): a column of Side by Side on a computer has no head; its tab in the window's bar is its
  // head, and the tab's menu holds what the head did (side/TabMenu.svelte). The dialogs the head's More opens (a
  // worktree, memory) are still the column's, drawn here.
  // svelte-ignore state_referenced_locally
  const headless = inSideCol() && app.layout === 'computer';
</script>

{#if !(teamViews && sharing.id === id && !app.guest && !app.client)}
{#if headless}{#if HeadWork.c}<HeadWork.c {id} part="dialogs" />{/if}{:else}
<DetailHead {id} slim={reading === id}>
  {#snippet keys()}
    {#if RunKey.c}<RunKey.c {id} />{/if}
    {#if app.view === 'thread' && backWord}
      <button class="btn out k dhback" onclick={() => app.back()}><Icon name="arrow-left" size={14} /><span class="ell">{W.backTo(backWord)}</span> <Kbd k="Esc" /></button>
    {/if}
    <!-- Round 11: Terminal, Files, Preview and Side by Side, right before More. -->
    <ToolKeys {id} />
  {/snippet}
</DetailHead>
{/if}
<OfflineLine {id} />
{/if}
{#key id}
  {#if teamViews && sharing.id === id && !app.guest && !app.client}
    {#await teamViews.workspace() then Teams}
      <Teams.default {id} {headless} close={() => sharing.id = ''} />
    {/await}
  {:else}
  <FindBar {id} />
  <!-- Round 16 (recover): each part in a boundary of its own (Recover.svelte). -->
  <Recover name="The conversation" fill><Conversation {id} bind:dock onreading={active => reading = active ? id : null} /></Recover>
  <div class="cwrap" use:toastRoom><LeftRunning {id} />{@render dock?.()}<Beam active={s?.run === 'working'} colour={cometColour(s?.agentId, app.isBot(s?.agentId))}><Recover name="The message box" small>{#if app.guest}{#await import('../terms/CommentBox.svelte') then m}<m.default {id} />{/await}{:else}<Composer {id} off={farSend(app, id)} />{/if}</Recover></Beam></div>
  {/if}
  <Recover name="The terminal" small><TermSlot {id} /></Recover>
  <Recover name="Preview" small><PreviewSlot {id} /></Recover>
  <Recover name="Files" small><FilesSlot {id} /></Recover>
  <Recover name="The side chat" small><SideSlot {id} /></Recover>
  <Recover name="GitHub" small><GhSlot {id} /></Recover>
  <Recover name="An add-on" small><AddonPaneSlot {id} /></Recover>
{/key}
