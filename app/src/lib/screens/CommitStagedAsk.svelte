<script lang="ts">
  // Commit Staged (PANELS-02): a message (the agent can propose one), and the files that go in as the index has them.
  import { useApp } from '../state/context';
  import Ask from './Ask.svelte';
  import Path from '../ui/Path.svelte';
  import { navFor } from '../review/nav.svelte';
  import type { ReviewView } from '../state/review.svelte';
  import { proposeMessage } from '../state/work.svelte';
  import { WW } from '../words-work';
  import { WRG } from '../words-review';

  let { rv, onDone }: { rv: ReviewView; onDone: () => void } = $props();
  const app = useApp();
  const nav = $derived(navFor(app, rv));
  const s = $derived(app.shells.get(rv.threadId));
  const branch = $derived(s?.worktree?.branch ?? app.project(s?.projectId)?.branch ?? '');
  const staged = $derived((rv.review?.files ?? []).filter((f) => f.staged));
  let message = $state('');
  let proposing = $state(false);
  let error = $state<{ lead: string; text: string } | null>(null);
  async function propose() {
    proposing = true;
    const m = await proposeMessage(app, rv.threadId);
    proposing = false;
    if (m !== null) message = m;
  }
  // The agent proposes a message as the dialog opens, as Commit's does.
  $effect(() => {
    if (!message) void propose();
  });
  async function yes() {
    if (!message.trim() || !staged.length) return;
    error = null;
    const r = await nav.commitStaged(message.trim());
    if (r.ok) onDone();
    else error = { lead: WW.commitRefused, text: r.text };
  }
</script>

<Ask title={WRG.commitStaged} text={WRG.commitStagedText(staged.length, branch)} yes={WW.commit} wide busy={nav.committing} {error} disabled={!message.trim() || !staged.length} why={!staged.length ? WW.commitNothing : WW.commitMsg} onYes={yes} {onDone}>
  <div class="labrow"><label class="lab" for="cs-msg">{WW.commitMsg}</label><button type="button" class="lk k" aria-busy={proposing} onclick={propose}>{proposing ? WW.commitProposing : WW.propose}</button></div>
  <textarea id="cs-msg" class="field area mono" rows="4" bind:value={message} placeholder={proposing ? WW.commitProposing : ''}></textarea>
  <div class="lab">{WRG.stagedFiles}</div>
  <div class="cfl">
    {#each staged as f (f.path)}
      <div class="tick"><Path path={f.path} />{#if f.staged === 'part'}<span class="hint">{WRG.partOf}</span>{/if}</div>
    {/each}
  </div>
</Ask>
