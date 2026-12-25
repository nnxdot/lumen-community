<script lang="ts">
  // A list row's picture (POLISH.md, way A): the thread's project's icon, 28 px in a 34 px box on a computer and
  // 34 in 40 on a phone, with the state's badge at its corner. While the agent writes (round 14, lane solar, the
  // comet): a circle of the agent's colour at 15% with its icon in that colour (code while it runs a command, the pen
  // while it writes) and the comet round it, still off screen and under reduced motion. A bot's thread keeps the bot's
  // round face. A thread with no project shows the grey prompt tile.
  import type { Project } from '../protocol/types';
  import Face from './Face.svelte';
  import Icon from './Icon.svelte';
  import ProjectIcon from './ProjectIcon.svelte';
  import Comet from './Comet.svelte';

  // box: 34 on a computer's row, 40 on a phone's, 22 in a short list (inbox zero's working threads, no badge).
  // ringOut: the agent has just stopped writing and the row changes in place (POLISH.md 54): the comet stays, still,
  // and fades out in 300 ms while the badge comes in. colour: the agent's comet colour (ui/comet.ts); icon: what it does.
  let { project, live = false, badge, seed = '', box = 34, bot, ringOut = false, colour = 'var(--color-ag-other)', icon = 'pencil' }: { project?: Project; live?: boolean; badge?: string; seed?: string; box?: number; bot?: { mark: string; colour: string }; ringOut?: boolean; colour?: string; icon?: string } = $props();
  const BADGE: Record<string, string> = { request: 'shield-alert', question: 'message-square', review: 'git-pull-request', failure: 'circle-x', finished: 'circle-check', done: 'circle-check' };
</script>

{#if bot}
  {#if box >= 34}<Face mark={bot.mark} colour={bot.colour} {live} {badge} {seed} {ringOut} />{:else}<Face size="fl" mark={bot.mark} colour={bot.colour} {live} {seed} />{/if}
{:else}
  {#if live}
    <span class="av cw" style:width="{box}px" style:height="{box}px" style:--cm={colour} aria-hidden="true"><Icon name={icon} size={Math.round(box * 0.42)} /><Comet live colour={colour} /></span>
  {:else}
    <span class="av pj" style:width="{box}px" style:height="{box}px" aria-hidden="true">
      {#if ringOut}<Comet colour={colour} out radius="32%" />{/if}
      <ProjectIcon {project} size={box - 6} />
      {#if box >= 34 && badge && BADGE[badge]}<span class="bd {badge}"><Icon name={BADGE[badge]} size={13} /></span>{/if}
    </span>
  {/if}
{/if}
