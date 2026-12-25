<script lang="ts">
  import { teamViews } from '../../teams/enabled';
  // New thread on a computer. Round 25 (lane draft; Sam: "visualize new thread as if an actual thread"; drawing
  // r25/draft-thread.html, states 1 to 5): it opens where threads open, the thread pane, as an empty conversation with
  // the message box at its foot. The bar names it ("New thread", and "Draft" once it has words), as a
  // thread's bar names a thread. The box carries what New thread's pop-up carried (round 9, p1; POLISH.md 62): one row
  // inside it, the + key (Attach, Saved prompts and Files), the project (with No project and New project…), where it
  // works joined with the computer (WhereOn), the access level, and the agent with its model as one chip whose two
  // halves keep their own menus. Under the box the keys that work there and Start thread. Enter starts it (the
  // drawing's "↵ starts it"), Shift Enter is a new line, Ctrl Enter (⌘Enter) starts it too; Esc goes back to the thread
  // that was open. Nothing is in the lists until it has words: then it is a draft there (state/drafts.svelte.ts), kept
  // with its words, choices and files when another thread is opened.
  import { tick } from 'svelte';
  import { useApp } from '../../state/context';
  import { fitNewThread, newThreadMachine, offeredOn } from '../../state/machine-agents.svelte';
  import Composer from '../Composer.svelte';
  import SignIn from '../SignIn.svelte';
  import AgentMissing from '../settings/AgentMissing.svelte';
  import Kbd from '../../ui/Kbd.svelte';
  import ListKey from '../ListKey.svelte';
  import { W } from '../../words';
  import { WC } from '../../words-compose';
  import { WDR } from '../../words-r25-draft';
  import { dragRegion } from '../../shell/window.svelte';
  import { toastRoom } from '../toast-room';
  import { keepDraft } from '../../newthread/draft-box.svelte';
  import EmptyNew from '../../newthread/EmptyNew.svelte';
  import { fitBox, openChip } from '../../newthread/fit-box';
  import '../../newthread/newthread.css';
  import '../../newthread/draft.css';
  import '../../newthread/size-r26.css';

  import { NEW_TEAMS, teamRoute } from '../../teams/route.svelte';
  const app = useApp();
  const sharing = teamRoute(app);
  const n = $derived(app.newThread);
  const kept = keepDraft(app);
  let comp: { submit: () => void } | undefined = $state();
  /** An agent that cannot run, picked to see why. */
  let signFor = $state<string | null>(null);
  const set = (over: Partial<NonNullable<typeof app.newThread>>) => app.newThread && (app.newThread = { ...app.newThread, ...over });
  // Round 22: a project on a computer without the chosen agent moves New thread to one it has.
  $effect(() => {
    if (n) fitNewThread(app);
  });
  function pickAgent(id: string) {
    const a = offeredOn(app, newThreadMachine(app), n?.agentId).find((x) => x.id === id) ?? app.agent(id);
    if (!a || !n) return;
    if (a.installed && a.problem) return void (signFor = id);
    // r16-devin: one that isn't installed is picked to see why, and how to get it.
    if (!a.installed) return void (signFor = id);
    signFor = null;
    set({ agentId: id, model: undefined, effort: undefined, ...app.startsWith(id, a) });
  }

  // Each New thread opened (and each draft opened again): the box focused, the caret after its last word (a recap's
  // "What to do now: " included), so the task is typed straight away.
  let root: HTMLElement | undefined = $state();
  // Round 25 (lane fix): leaving it gives the keyboard back, as the pop-up's close did (round 5, p1): to what had it
  // before it opened, or, when that is gone (the command menu that opened it), to the list's New thread key. Only when
  // nothing else took it (a row chosen keeps its own focus).
  const before = typeof document !== 'undefined' ? (document.activeElement as HTMLElement | null) : null;
  $effect(() => () => {
    const b = before;
    queueMicrotask(() => {
      const a = document.activeElement;
      if (a && a !== document.body && a.isConnected) return;
      const to = b?.isConnected && b !== document.body ? b : document.querySelector<HTMLElement>('.pl-title .pl-new, .snew, .lh [aria-label="New thread"]');
      to?.focus({ preventScroll: true });
    });
  });
  $effect(() => {
    void app.newKey;
    signFor = null;
    void tick().then(() => {
      const ta = root?.querySelector<HTMLTextAreaElement>('.comp textarea');
      if (!ta) return;
      ta.focus({ preventScroll: true });
      ta.setSelectionRange(ta.value.length, ta.value.length);
      ta.scrollTop = ta.scrollHeight;
    });
  });
  function onKey(e: KeyboardEvent) {
    if (e.isComposing || e.defaultPrevented || (e.target as HTMLElement).closest('[role=menu],[role=dialog]')) return;
    // Esc (the "@" and "/" lists close first, the composer's own Esc): back to the thread that was open.
    if (e.key === 'Escape' && !e.defaultPrevented && !document.querySelector('.ntd .cpop') && !(e.target as HTMLElement).closest('[role=menu]')) {
      e.preventDefault();
      app.back();
      return;
    }
    // Ctrl Enter (⌘Enter) starts it from anywhere in the pane (the box itself starts it on Enter).
    if (e.key === 'Enter' && (app.os === 'mac' ? e.metaKey : e.ctrlKey) && !e.altKey && !(e.target as HTMLElement).matches('textarea')) {
      e.preventDefault();
      comp?.submit();
    }
  }
</script>

{#if teamViews && sharing.id === NEW_TEAMS && !app.client && !app.guest}
  {#await teamViews.workspace() then Teams}
    <Teams.default id={NEW_TEAMS} close={() => sharing.id = ''} />
  {/await}
{:else}

<!-- `ntd` (display: contents) keeps the box's own rules and every selector that reached it in the pop-up; the bar,
     the conversation's ground and the box are the detail column's own rows, as in a thread. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="ntd ntp" bind:this={root} onkeydown={onKey} role="region" aria-label={WC.title}>
  {#if n}
    <div class="dh lsk ntph" data-tauri-drag-region={dragRegion}>
      <ListKey />
      <div class="crumb">
        <h2 class="ell unt ntt">{WC.title}</h2>
        {#if kept.on}<span class="stl grey r10st drl">{WDR.draft}</span>{/if}
      </div>
    </div>
    <!-- Round 26 (Sam's 24): the mark, what is worth knowing before she starts, and what she can pick up. -->
    <div class="db conv ntempty"><EmptyNew onAgent={pickAgent} onOpen={(k) => openChip(root, k)} /></div>
    <!-- Round 26 (Sam's 22): one width (760 px or the pane less 48) and one height (her words'), whatever the window. -->
    <div class="cwrap ntb" use:toastRoom use:fitBox>
      {#key app.newKey}<Composer big nkey={app.newKey} bind:this={comp} onNewAgent={pickAgent} />{/key}
    </div>
    {#if signFor}{@const sa = app.agent(signFor)}<div class="ntn">{#if sa && !sa.installed && sa.problem !== 'not-here'}<AgentMissing agent={sa} compact onAct={() => (signFor = null)} />{:else}<SignIn agentId={signFor} />{/if}</div>{/if}
    {#if n.agentId === 'fake'}<p class="ntn demohint">{W.demoHint}</p>{/if}
    <div class="ntf">
      <span class="ntkeys"><span><Kbd k="Enter" cap />{WC.startsIt}</span><span><span class="dotsep" aria-hidden="true">·</span><Kbd k="Shift" cap /><Kbd k="Enter" cap />{WDR.newLine}</span>{#if app.has('mentions')}<span><span class="dotsep" aria-hidden="true">·</span><Kbd k="@" cap />{WC.filesHint}</span>{/if}{#if app.prompts?.length}<span><span class="dotsep" aria-hidden="true">·</span><Kbd k="/" cap />{WC.commands}</span>{/if}</span>
      <span class="sp"></span>
    </div>
  {/if}
</div>
{/if}
