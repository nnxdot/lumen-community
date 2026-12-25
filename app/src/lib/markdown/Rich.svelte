<script lang="ts">
  // What in a reply is more than words (THREAD-01, 16, 17), loaded the first time a reply has one: pictures, math,
  // Mermaid diagrams and the charts an agent writes as a `lumen-visual` block. Each heavy part loads only when one is
  // drawn. Nothing here runs a script or reaches the network: math, diagrams and charts are read by Lumen's own
  // readers and drawn as elements; pictures come through the engine from the thread's own folders.
  import { getContext } from 'svelte';
  import Pic from '../media/Pic.svelte';
  import GhImg from '../screens/git/GhImg.svelte';
  import { parts } from './parts.svelte';

  type P =
    | { kind: 'pics'; items: { src: string; alt: string }[]; thread?: string; siblings?: { src: string; alt: string }[] }
    | { kind: 'pic-inline'; src: string; alt: string; thread?: string; siblings?: { src: string; alt: string }[] }
    | { kind: 'math'; v: string }
    | { kind: 'math-inline'; v: string; display: boolean }
    | { kind: 'code'; scope:string; lang: string; v: string; thread?: string; open: boolean };
  let p: P = $props();
  // Round 17 (github): in a GitHub page's words (GhView, the Repository's pages), a picture comes through the engine
  // from GitHub's own hosts, or stays its words (GhImg.svelte); never the web, never the thread's folders.
  const gh = getContext('lumen-gh') === true;
  // Round 18 (lane open): each part drawn at once once loaded (parts.svelte.ts); Markdown.svelte mounts this only when
  // the block's parts are all here, and holds a placeholder of the block's size until then. Never its source.
</script>

{#if gh && p.kind === 'pics'}
  <div class="rpics ghpics">{#each p.items as x, i (i)}<GhImg src={x.src} alt={x.alt} />{/each}</div>
{:else if gh && p.kind === 'pic-inline'}
  <GhImg src={p.src} alt={p.alt} inline />
{:else if p.kind === 'pics' && p.items.length > 1}
  <!-- Round 15, lane visuals (part 6): two or more pictures together are one gallery card. -->
  {#if parts.gallery.want()}{@const G = parts.gallery.c!}<G items={p.items} thread={p.thread} siblings={p.siblings} />{/if}
{:else if p.kind === 'pics'}
  <div class="rpics" class:one={p.items.length === 1}>
    {#each p.items as x, i (i)}<Pic src={x.src} alt={x.alt} thread={p.thread} siblings={p.siblings ?? p.items} />{/each}
  </div>
{:else if p.kind === 'pic-inline'}
  <Pic src={p.src} alt={p.alt} thread={p.thread} siblings={p.siblings} inline />
{:else if p.kind === 'math'}
  {#if parts.math.want()}{@const M = parts.math.c!}<M v={p.v} display />{/if}
{:else if p.kind === 'math-inline'}
  {#if parts.math.want()}{@const M = parts.math.c!}<M v={p.v} display={p.display} inline />{/if}
{:else if p.lang === 'mermaid'}
  {#if parts.diagram.want()}{@const D = parts.diagram.c!}{#key [p.thread,p.scope,p.v].join("\\0")}<D v={p.v} scope={p.scope} thread={p.thread} open={p.open} />{/key}{/if}
{:else}
  {#if parts.visual.want()}{@const V = parts.visual.c!}{#key [p.thread,p.scope,p.v].join("\\0")}<V v={p.v} scope={p.scope} thread={p.thread} open={p.open} />{/key}{/if}
{/if}
