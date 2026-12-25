<script lang="ts">
  // A review's summary opens with its numbers (POLISH.md 27): files changed, lines added, lines removed, commits and the
  // time its agents worked. Only the figures Lumen has: commits where the thread has a branch of its own or the project
  // is a repository the engine reads, the time once a reply has ended.
  import { duration } from '../time';
  import { n0 } from '../words';
  import { WRV } from '../words-review';

  // A figure's label comes first (a list's own order); it is drawn under its number.
  let { files, add, del, commits, workedMs }: { files: number; add: number; del: number; commits?: number; workedMs?: number } = $props();
</script>

<dl class="rstats" aria-label={WRV.figures}>
  <div><dt>{WRV.filesChanged(files)}</dt><dd>{n0(files)}</dd></div>
  <div class="g"><dt>{WRV.linesAdded(add)}</dt><dd>+{n0(add)}</dd></div>
  <div class="r"><dt>{WRV.linesRemoved(del)}</dt><dd>−{n0(del)}</dd></div>
  {#if commits !== undefined}<div><dt>{WRV.commits(commits)}</dt><dd>{n0(commits)}</dd></div>{/if}
  {#if workedMs !== undefined}<div><dt>{WRV.worked}</dt><dd>{duration(workedMs)}</dd></div>{/if}
</dl>
