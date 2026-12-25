<script lang="ts">
  // An agent's own mark beside its name (POLISH.md 37), not in a circle: an image from static/agents/, loaded by the
  // browser when first shown and never in the first script. An agent with no mark (the Demo agent, an ACP agent added
  // by hand) shows its first letter. Sizes in use: 13 (a row's last line, the usage card), 15 (New thread's chips, the
  // composer, a machine), 16 (above a reply), 18 (a request's who line). Agents only: a bot keeps its round face
  // (Face.svelte) and the bot label.
  // r12-activity (concept 11): every mark sits on a small tile, drawn 2 px outside the mark's box so nothing around it
  // moves; the first instance's tile is a quiet grey, so all marks align, and each further instance's is tinted from a
  // small palette (its `tint`, kept by the engine with the instance) and wears its character, the first of its own
  // name (`claude~work` is "W", `claude~2` is "2"), at the tile's corner. Every place a mark shows comes through here.
  import { acpIcon } from './acp-icons.svelte';
  import { agentMarkFile, firstLetter } from '../faces';
  import { useApp } from '../state/context';
  import { phos } from '../phosphor/look.svelte';
  import { drawnSet, markKey } from '../marks/draw.svelte';

  let { agentId, size = 13 }: { agentId: string | undefined; size?: number } = $props();
  const app = useApp();
  const agent = $derived(app.agent(agentId) ?? (agentId ? { id: agentId, name: app.agentName(agentId) } : undefined));
  const custom = $derived(acpIcon(agentId));
  let remote = $state<{id:string;url:string}>();
  const file = $derived(remote && remote.id === agentId ? remote.url : agentMarkFile(agent));
  $effect(() => {
    const id = agentId;
    broken = false;
    if (!id?.startsWith('acp:') || custom || phos.pixel || mk) return;
    let active = true;
    void import('./registry-icons').then(m => m.registryIcon(id)).then(url => {
      if (active && url) {remote = {id,url};broken=false;}
    }).catch(()=>{});
    return () => {active=false;};
  });
  // Another instance: its own part of the id, its tint (four in the palette; one the engine has not given yet is the
  // first).
  const own = $derived(agent?.id.includes('~') ? agent.id.slice(agent.id.indexOf('~') + 1) : '');
  const tint = $derived(own ? (((agent as { tint?: number }).tint ?? 0) % 4) : -1);
  const ch = $derived(own ? (/^\d/.test(own) ? own[0] : firstLetter(own)) : '');
  let broken = $state(false);
  // Round 17: under pixel icons (Phosphor) the agent's 9x9 mascot in its own ink, never its colour logo. Round 18 (lane
  // marks): the theme's own set of agent marks when it gives one (marks/draw.svelte.ts), Phosphor's under pixel icons
  // otherwise; a pixel set on whole squares, a path set in its one stroke.
  const set = $derived(drawnSet());
  const mk = $derived(set ? markKey(set, agent) : '');
  const cell = $derived(set ? Math.max(1, Math.round((size - 2) / set.grid)) : 1);
</script>

<span class="agi agt t{tint}" style:width="{size}px" style:height="{size}px" style:--ar="{Math.round(size * 0.3) + 1}px" aria-hidden="true"
  >{#if custom && !broken}<img class="agi acp-custom" src={custom} alt="" width={size} height={size} draggable="false" onerror={() => (broken = true)} />{:else if mk && set}{#if set.kind === 'pixel'}<svg class="agi pxm" data-mk={mk} viewBox="0 0 {set.grid} {set.grid}" width={cell * set.grid} height={cell * set.grid} aria-hidden="true"><path d={set.d[mk]} fill="var(--mk-{mk}, currentColor)" shape-rendering="crispEdges" /></svg>{:else}<svg class="agi pxm" data-mk={mk} viewBox="0 0 {set.grid} {set.grid}" width={size - 2} height={size - 2} aria-hidden="true">{#if set.stroke}<path d={set.d[mk]} fill="none" stroke="var(--mk-{mk}, currentColor)" stroke-width={set.stroke} stroke-linecap="round" stroke-linejoin="round" />{:else}<path d={set.d[mk]} fill="var(--mk-{mk}, currentColor)" />{/if}</svg>{/if}{:else if phos.pixel}<span class="agi" style:width="{size - 2}px" style:height="{size - 2}px"></span>{:else if file && !broken}<img class="agi" class:registry39={file.startsWith("blob:")} src={file} alt="" width={size - 2} height={size - 2} draggable="false" onerror={() => (broken = true)} />{:else}<span class="agi lt" style:font-size="{Math.max(7, Math.round(size * 0.6))}px">{firstLetter(agent?.name ?? '?')}</span>{/if}{#if ch}<i class="agc" data-ch={ch} style:font-size="{Math.max(8, Math.round(size * 0.45))}px"></i>{/if}</span
>

<style>
  .agt {
    position: relative;
    display: inline-grid;
    place-items: center;
    flex: none;
    isolation: isolate;
  }
  /* Round 13 (lane phone, 4): on a phone and the Fold the tile was cut on its left wherever the mark began a box that
     clips (a row's line ending in an ellipsis, a sheet's scrolling body): the mark keeps 2 px of room each side, so its
     tile is whole and lines up with the words under it. */
  :global(body[data-layout]) .agt {
    margin-inline: 2px;
  }
  /* Its character sat 6 px above the box, past a line's top, so a row cut it there (her "2" read "?"): it sits at the
     tile's own top corner. */
  :global(body[data-layout]) .agc {
    top: -2px;
  }
  /* The tile: 2 px round the mark's box, so the mark's footprint, and everything laid out round it, stays as it was. */
  .agt::before {
    content: '';
    position: absolute;
    inset: -2px;
    z-index: -1;
    border-radius: var(--ar);
    background: var(--color-s1);
  }
  .agt > img {
    display: block;
  }
  /* An agent with no mark: its letter on the tile's own ground, drawn on the letter's box too, so its contrast is
     read against what it sits on. */
  .agt > .lt {
    background: var(--tb, var(--color-s1));
    border-radius: var(--ar);
    width: 100%;
    height: 100%;
  }
  /* Another instance's tint: its colour's own ground, with a hairline of the colour that holds 3:1 on any ground. */
  .t0 {
    --t: var(--color-ask);
    --tb: var(--color-askbg);
  }
  .t1 {
    --t: var(--color-edited);
    --tb: var(--color-botbg);
  }
  .t2 {
    --t: var(--color-green);
    --tb: var(--color-greenbg);
  }
  .t3 {
    --t: var(--color-amber);
    --tb: var(--color-amberbg);
  }
  :is(.t0, .t1, .t2, .t3)::before {
    background: var(--tb);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--t) 80%, var(--tb));
  }
  /* Its character at the tile's top right corner, in the colour, on the ground it sits on. */
  .agc {
    position: absolute;
    right: -5px;
    top: -6px;
    padding: 0 1px;
    border-radius: 2px;
    font: 800 8px/1 var(--font-sans);
    font-style: normal;
    color: var(--t);
    background: var(--agc-g, var(--color-g));
    pointer-events: none;
  }
  /* Drawn from its attribute, so a row's or a menu item's words stay the name alone (the mark is a picture). */
  .agc::before {
    content: attr(data-ch);
  }
</style>
