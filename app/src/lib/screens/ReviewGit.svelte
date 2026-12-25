<script lang="ts">
  // The review's git keys, drawn as the prototype's Merge: a primary key with a second half that opens the other
  // ways to finish. A thread in a worktree merges (Commit, Push, Open a pull request and Discard in its menu); one in
  // the project's folder commits (Push and Open a pull request in its menu). Each asks first, saying what happens.
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import GitAsk, { type GitWhat } from './GitAsk.svelte';
  import type { ReviewFile } from '../protocol/types';
  import { WW } from '../words-work';
  import { byKey } from '../ui/input';
  import CommitStagedAsk from './CommitStagedAsk.svelte';
  import { WRG } from '../words-review';

  let { id, files }: { id: string; files: ReviewFile[] } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const wt = $derived(app.has('worktrees') && !!s?.worktree);
  const working = $derived(s?.run === 'working' || s?.run === 'waiting');
  const prs = $derived(app.has('pull-requests') && !s?.pr);
  let asking = $state<GitWhat | null>(null);
  // Commit Staged (round 9), where the engine stages and something is staged.
  const anyStaged = $derived(app.has('review-stage') && files.some((f) => f.staged));
  let stagedAsk = $state(false);
  let open = $state(false);
</script>

<span class="split">
  {#if wt}
    <button class="btn pri k" aria-disabled={working} data-tip={working ? WW.mergeWorking : undefined} onclick={() => !working && (asking = 'merge')}><Icon name="git-merge" size={14} />{WW.merge}</button>
  {:else}
    <button class="btn pri k" aria-disabled={!files.length || working} data-tip={!files.length ? WW.commitNothing : working ? WW.commitWorking : undefined} onclick={() => files.length && !working && (asking = 'commit')}><Icon name="git-commit-horizontal" size={14} />{WW.commit}</button>
  {/if}
  <DropdownMenu.Root bind:open>
    <DropdownMenu.Trigger class="btn pri k" aria-label={WW.mergeWays} data-tip={open ? undefined : WW.mergeWays}><Icon name="chevron-down" size={14} /></DropdownMenu.Trigger>
    <DropdownMenu.Portal>
      <DropdownMenu.Content class={byKey() ? 'pop still' : 'pop'} sideOffset={4} align="end" collisionPadding={8} loop>
        {#if wt}
          <DropdownMenu.Item class="pi" disabled={!files.length} onSelect={() => (asking = 'commit')}><Icon name="git-commit-horizontal" />{WW.commit}…</DropdownMenu.Item>
        {/if}
        {#if anyStaged}
          <DropdownMenu.Item class="pi" disabled={working} onSelect={() => (stagedAsk = true)}><Icon name="git-commit-horizontal" />{WRG.commitStaged}…</DropdownMenu.Item>
        {/if}
        <DropdownMenu.Item class="pi" onSelect={() => (asking = 'push')}><Icon name="arrow-up" />{WW.push}…</DropdownMenu.Item>
        {#if prs}<DropdownMenu.Item class="pi" onSelect={() => (asking = 'pr')}><Icon name="git-pull-request" />{WW.openPr}…</DropdownMenu.Item>{/if}
        {#if wt}
          <DropdownMenu.Separator class="sepr" />
          <DropdownMenu.Item class="pi red" onSelect={() => (asking = 'discard')}><Icon name="x" />{WW.discard}…</DropdownMenu.Item>
        {/if}
      </DropdownMenu.Content>
    </DropdownMenu.Portal>
  </DropdownMenu.Root>
</span>
{#if asking}
  <GitAsk {id} what={asking} {files} onDone={() => (asking = null)} />
{/if}
{#if stagedAsk && app.review}
  <CommitStagedAsk rv={app.review} onDone={() => (stagedAsk = false)} />
{/if}
