<script lang="ts">
  // PANELS-15: while a merge (a rebase, a cherry-pick, a revert) is stopped in the thread's checkout, a banner over its
  // changes says so and opens the resolver. Read once as the review opens, and again when the engine says git changed.
  import { onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import type { ConflictsReply } from '../../protocol/types-github';
  import { openGit } from './links';
  import { WG } from './words-git';

  let { id }: { id: string } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  let c = $state.raw<ConflictsReply | null>(null);
  onMount(() => {
    if (!app.has('conflicts') || !s?.projectId) return;
    const read = () => void app.engine.call('git.conflicts', { threadId: id }).then((x) => (c = x), () => {});
    read();
    return app.engine.listen((f) => {
      if (f.event === 'git' && f.data.projectId === s?.projectId) read();
    });
  });
</script>

{#if c?.op && s?.projectId}
  <button class="gbanner k grvn" onclick={() => s?.projectId && openGit(app, s.projectId, { threadId: s.worktree ? id : undefined, item: { k: 'conflicts' } })}>
    <Icon name="git-merge" size={16} />
    <span class="gbt"><b>{WG.banner(c.files.length)}</b><span class="ell">{WG.bringing(c.theirs, c.ours)}</span></span>
    <span class="gbk">{WG.bannerKey}</span>
  </button>
{/if}
