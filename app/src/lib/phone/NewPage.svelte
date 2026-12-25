<script lang="ts">
  import { teamViews } from '../teams/enabled';
  // New thread on a phone (a page, the keyboard up) and the Fold (its right page). Round 25 (lane draft; Sam: "visualize
  // new thread as if an actual thread"; drawing r25/draft-thread.html, the phone): a thread's page with nothing in it
  // yet. Its bar has Back and "New thread" (and "Draft" once it has words); the message box at its foot carries what
  // New thread's sheet carried (round 14, Sam's 27: the project, the agent and where it runs as three pickers above the
  // box; what the access level does; the box with the agent and model key and the access key). Back with words in it:
  // a draft at the top of the Inbox and Threads (state/drafts.svelte.ts).
  import { tick } from 'svelte';
  import { useApp } from '../state/context';
  import { newThreadMachine, offeredOn } from '../state/machine-agents.svelte';
  import Icon from '../ui/Icon.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import AccessNote from '../ui/AccessNote.svelte';
  import Composer from '../screens/Composer.svelte';
  import SignIn from '../screens/SignIn.svelte';
  import EmptyNew from '../newthread/EmptyNew.svelte';
  import { boxRoom } from '../screens/compose/room';
  import { keepDraft } from '../newthread/draft-box.svelte';
  import { W } from '../words';
  import { WP } from '../words-phone';
  import { WDR } from '../words-r25-draft';
  import '../newthread/newthread.css';
  import '../newthread/draft.css';

  let { fold = false }: { fold?: boolean } = $props();
  import { NEW_TEAMS, teamRoute } from '../teams/route.svelte';
  const app = useApp();
  const sharing = teamRoute(app);
  const n = $derived(app.newThread);
  const project = $derived(app.project(n?.projectId));
  const kept = keepDraft(app);
  /** An agent that cannot run, tapped to see why: its sign-in command. */
  let signFor = $state<string | null>(null);
  function pickAgent(aid: string) {
    const cur = app.newThread;
    // Round 22: the agent as the chosen computer has it (another computer's list when it runs there).
    const a = offeredOn(app, newThreadMachine(app), cur?.agentId).find((x) => x.id === aid) ?? app.agent(aid);
    signFor = a?.installed && a.problem ? aid : null;
    if (!cur || !a || !a.installed || a.problem) return;
    app.newThread = { ...cur, agentId: aid, model: undefined, effort: undefined, ...app.startsWith(aid, a) };
  }
  /** Round 26: a tile of the empty page opens the picker above the box for what it names. */
  function openPicker(k: 'project' | 'where' | 'agent') {
    const key = root?.querySelector<HTMLElement>(k === 'agent' ? '.comp .agm' : k === 'where' ? '.ntwh' : '.ntpj');
    if (!key) return;
    key.focus({ preventScroll: true });
    if (k === 'agent') key.click();
    else key.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true, cancelable: true }));
  }
  // Opened (and each draft opened again): the box focused with the caret after its last word, so the keyboard comes up
  // and the task is typed straight away (a recap's "What to do now: " included).
  let root: HTMLElement | undefined = $state();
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
</script>

{#if teamViews && sharing.id === NEW_TEAMS && !app.client && !app.guest}
  {#await teamViews.workspace() then Teams}
    <Teams.default id={NEW_TEAMS} close={() => sharing.id = ''} />
  {/await}
{:else}

{#if n}
  <div class="pnav r14t ntpn">
    <div class="rowx">
      {#if fold}
        <!-- Round 26 (C5): Back at the row's start, as every other pane on the Fold's right page (Schedules, Spending,
             a side chat); it and the back gesture leave it, what was typed kept as a draft (app.back, round 25). -->
        <button class="rb k" aria-label={WP.back} onclick={() => app.back()}><Icon name="chevron-left" size={19} /></button>
        <span class="who fwho"><ProjectIcon {project} size={20} /><span class="fwt"><span class="wl ell unt">{W.newThread}</span>{#if kept.on}<span class="stl grey r10st drl">{WDR.draft}</span>{/if}</span></span>
      {:else}
        <button class="rb k" aria-label={WP.back} onclick={() => app.back()}><Icon name="chevron-left" size={19} /></button>
        <span class="ttl"><h1 class="ell unt">{W.newThread}</h1>{#if kept.on}<span class="stl grey r10st drl">{WDR.draft}</span>{/if}</span>
      {/if}
    </div>
  </div>
  <!-- Round 26 (Sam's 24): the mark, what is worth knowing before she starts, and what she can pick up, under the bar. -->
  <div class="pdet pconv ntempty"><EmptyNew phone onAgent={pickAgent} onOpen={openPicker} /></div>
  <div class="pcomp nts ntpc" bind:this={root} use:boxRoom>
    {#if signFor}<SignIn agentId={signFor} />{/if}
    {#key app.newKey}<Composer nkey={app.newKey} onNewAgent={pickAgent} />{/key}
    <AccessNote agent={app.agent(n.agentId)} access={n.access} />
  </div>
{/if}
{/if}
