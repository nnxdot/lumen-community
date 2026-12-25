<script lang="ts">
  import { holdBack } from '../phone/back-stack.svelte';
  // Round 15, lane visuals (part 3): the one frame every visual in a reply sits in, in Solar's look as drawn
  // (lumen-next-drawings/r15-visuals/pass3): a card on --color-raise with no border, 18 px corners, its head on
  // --color-raise-bar with the kind's icon, its title and a line about it, the kind's own keys and Expand; the body;
  // a foot for the legend, the caption or a note. Expand shows the same card large: a pop-up over the window on a
  // computer, the whole screen on a phone and the Fold; Esc, the key again or the scrim put it back, and the focus
  // returns to the key. Moving the card keeps what it holds (a model's turn, a diagram's zoom): it is the same node.
  import { tick, type Snippet } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import './icons-visual';
  import './visual-card.css';
  import { WM } from '../media/words-media';

  import type { Grid } from './inspect';
  import { appendVisual } from '../screens/compose/capture';
  let {
    more, grid, vector=false, selection, thread,
    icon,
    path,
    title,
    meta,
    kind,
    keys,
    foot,
    children,
    full = $bindable(false),
    expand = true,
    flush = false,
  }: {
    more?:Snippet; grid?:Grid; vector?:boolean; selection?:string; thread?:string;
    icon: string;
    path?: string;
    title: string;
    meta?: string;
    kind: string;
    keys?: Snippet<[boolean]>;
    foot?: Snippet<[boolean]>;
    children: Snippet<[boolean]>;
    full?: boolean;
    expand?: boolean;
    flush?: boolean;
  } = $props();
  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  $effect(() => {
    if (full && touch) return holdBack(() => { if (full) void toggle(); });
  });
  let card: HTMLElement | undefined = $state();
  let mark: HTMLElement | undefined = $state();
  let key: HTMLButtonElement | undefined = $state();

  /** Puts the card over everything while it is large, and back in its place after. */
  function place(node: HTMLElement, on: boolean) {
    const go = (v: boolean) => {
      if (v && node.parentElement !== document.body) document.body.appendChild(node);
      else if (!v && mark && node.parentElement === document.body) mark.after(node);
    };
    go(on);
    return { update: go, destroy: () => node.parentElement === document.body && node.remove() };
  }
  async function toggle() {
    actions=false;
    full = !full;
    await tick();
    key?.focus({ preventScroll: true });
    if (!full) card?.scrollIntoView({ block: 'nearest' });
  }
  let actions=$state(false);
  let swipe:number|undefined;
  function reply(){
    if(!thread||!selection||!appendVisual(app,thread,title+' — '+selection)){app.warn('Open the conversation first.');return;}
    actions=false;
    if(full)void toggle();
    app.say('Added to your draft.');
  }
  async function save(format:'svg'|'png'|'csv'){
    try{
      const {exportCard}=await import('./visual-export');
      if(card)await exportCard(app,card,title,format,grid);
    }catch{app.warn('Unable to export this visual.');}
  }
  // Handle Escape after a plot's own key handler but before the app's
  // window-level Back shortcut, even if focus wandered to the page body.
  $effect(()=>{
    if(!full&&!actions)return;
    function keydown(e: KeyboardEvent) {
      if(e.key!=='Escape'||e.defaultPrevented)return;
      const target=e.target instanceof Element?e.target:null;
      const inside=!!target&&card?.contains(target);
      if(!inside&&(!full||target?.closest('[role=menu],[role=dialog],[role=alertdialog]')))return;
      e.preventDefault();
      e.stopPropagation();
      if(actions)actions=false;
      else void toggle();
    }
    document.addEventListener('keydown',keydown);
    return ()=>document.removeEventListener('keydown',keydown);
  });
</script>


<span class="vc-mark" bind:this={mark} hidden></span>
<!-- The scrim is a pointer's way out; the keyboard's is Esc and the key in the head. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
{#if full}<div class="vc-scrim" aria-hidden="true" use:place={true} onclick={toggle}></div>{/if}
<figure
  class="vc k-{kind}"
  data-reply-file={path}
  class:vc-ph={touch}
  class:vc-full={full}
  bind:this={card}
  use:place={full}
  role={full ? 'dialog' : undefined}
  aria-modal={full ? 'true' : undefined}
  aria-label={title}
>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <figcaption class="vc-h" ontouchstart={e=>swipe=full&&touch&&e.touches.length===1&&!(e.target as Element).closest('button')?e.touches[0].clientY:undefined}
    ontouchend={e=>{if(swipe!==undefined&&e.changedTouches[0].clientY-swipe>75)void toggle();swipe=undefined;}}>
    <span class="vc-ki"><Icon name={icon} size={touch ? 18 : 16} /></span>
    <span class="vc-tm"><span class="vc-t">{title}</span>{#if meta}<span class="vc-m">{meta}</span>{/if}</span>
    <span class="vc-sp"></span>
    {@render keys?.(full)}
    {#if more||grid||vector}
      <button class="vc-k" aria-label="More actions" data-tip="More actions" aria-expanded={actions}
        onclick={()=>{actions=!actions;}}><Icon name="ellipsis" size={18}/></button>
    {/if}
    {#if expand}
      <button bind:this={key} class="vc-k" aria-label={full ? WM.shrink : WM.expand} data-tip={full ? WM.shrink : WM.expand} aria-pressed={full} onclick={toggle}><Icon name={full ? 'vz-shrink' : 'vz-expand'} size={touch ? 18 : 16} /></button>
    {/if}
  </figcaption>
  {#if actions}
    <div class="vc-tools">
      {@render more?.()}
      {#if grid}<button onclick={()=>save('csv')}>Export CSV</button>{/if}
      {#if vector}<button onclick={()=>save('png')}>Export PNG</button><button onclick={()=>save('svg')}>Export SVG</button>{/if}
    </div>
  {/if}
  <div class="vc-b" class:flush>{@render children(full)}</div>
  {#if selection&&thread&&!app.guest&&!app.newOpen&&app.sel===thread&&app.detail?.id===thread}
    <div class="vc-tools"><button class="iv-reply" onclick={reply}>Use in reply</button></div>
  {/if}
  {#if foot}<div class="vc-f">{@render foot(full)}</div>{/if}
</figure>

<style>
 .vc-f:not(:has(*)) { display:none; }
</style>
