<script lang="ts">
  // A project's icon (POLISH.md, way A): a rounded square, radius 30% of its size. The project's own icon when the
  // engine has one (ICONS.md; shown only as an image), else (round 14, Sam's 32) a tile in its colour, lit from the
  // upper left, with a white mark its id picks from a few (icons-proj.ts), in place of its first letter; the colour
  // made darker only as far as white needs for 4.5:1. No project: a pale prompt tile with a muted mark
  // (round 29, Sam's 124; --color-noproj and --color-noproj-mark). Sizes in use: 16 (crumb, New thread's
  // chips), 18 (sidebar, group heads, Settings), 20 (a request's who line), 28 (a list row), 34 (a phone's row),
  // 36 (a thread's head).
  import type { Project } from '../protocol/types';
  import { useApp } from '../state/context';
  import { tileColour } from '../faces';
  import Icon from './Icon.svelte';
  import { projectMark } from './icons-proj';
  import './face.css';

  let { project, size = 18, cls = '' }: { project?: Project; size?: number; cls?: string } = $props();
  const app = useApp();
  let failed = $state<string>();
  const src = $derived(project?.icon ? app.projectIconUrl(project) : undefined);
  const url = $derived(src && src !== failed ? src : undefined);
  const font = $derived(Math.max(8, Math.round(size * 0.5 + 1)));
  const glyph = $derived(Math.max(9, Math.round(size * 0.62)));
</script>

<span
  class="pji {cls}"
  class:img={!!url}
  class:none={!project}
  class:grad={!url && !!project}
  style:width="{size}px"
  style:height="{size}px"
  style:border-radius="{Math.round(size * 0.3)}px"
  style:font-size="{font}px"
  style:--pc={url || !project ? undefined : tileColour(project.color)}
  aria-hidden="true"
>
  {#if url}<img src={url} alt="" draggable="false" onerror={(e) => failed = e.currentTarget.getAttribute("src") ?? undefined} />{:else if project}<Icon name={projectMark(project.id)} size={glyph} />{:else}<Icon name="pj-prompt" size={Math.round(size * 0.62)} />{/if}
</span>
